//! 線番(ワイヤ番号)の自動採番。
//!
//! 線番は**プロジェクトのネット単位**の属性で、同一ネットの全Wireの [`crate::model::Wire::net`] へ
//! 同じ文字列を書き込む。同じ名前のラベルでシートをまたぐネットも1つのネット。採番順は
//! 「シート順、上→下、同じ高さなら左→右」で決定的。

use std::borrow::Cow;
use std::cell::OnceCell;
use std::sync::Arc;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::cable_cross::CrossCores;
use crate::command::Command;
use crate::model::{Entity, EntityId, Project, Sheet, SheetId, WireNumber};
use crate::netlist::{
    extract_wire_nets_without_jumpers, join_sheets, sheet_netlist, wire_no_order,
    wire_number_conflicts, SheetNetlist, WireNumberConflict,
};
use crate::number_table::per_sheet;
use crate::numbering_rule::{NumberingRule, Reset, Scope, ThroughTerminal};
use crate::supply_net::{mark_names, supply_name};
use crate::symbol::sheet_symbol_defs;
use crate::wire_number::{WireNumberId, WireNumberState};

/// 自動採番の方式 (IEC 62491 / ACADE慣行: 既定は連番)。確定した (発行済みの) 線番はどの方式でも変えない。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RenumberMode {
    /// 追い番 (`new` とも書く): 配線に書いてある線番は変えず、未採番のネットにだけ新しい番号を振る。
    /// 1つのネットに2つ以上の番号があるときは、自動の番号だけを勝ちの番号にそろえる。
    #[serde(alias = "new")]
    Append,
    /// 手動を除く振り直し: 自動の番号を捨てて振り直す。手動の番号は保持する。
    ExceptManual,
    /// すべて振り直し (`all` とも書く): 自動と手動の番号を捨てて振り直す。確定した番号は保持する。
    #[serde(alias = "all")]
    Renumber,
}

/// 開始番号の既定値 (JSONで省略されたとき)。
pub fn default_start() -> u32 {
    1
}

/// 自動採番が生成する形 (数字だけ) の線番か。手動で付けた名前と区別するために使う。
pub fn is_generated_number(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

/// 配線の場所。
type WireKey = (SheetId, EntityId);

/// 番号の発行器。既に使われている名前・線番を避けて、線番の書式の番号を配る。
pub(crate) struct Numberer<'r> {
    rule: &'r NumberingRule,
    start: u64,
    /// 連番の次の値 (戻す単位ごと: シートか、電位名)。
    next: HashMap<(Option<SheetId>, Option<String>), u64>,
    /// どのシートでも使えない番号 (固定として渡した番号)。
    everywhere: BTreeSet<String>,
    /// シートで使っている番号。
    used: HashMap<SheetId, BTreeSet<String>>,
}

impl<'r> Numberer<'r> {
    pub(crate) fn new(rule: &'r NumberingRule, start: u32, everywhere: BTreeSet<String>) -> Self {
        let start = if start == 0 { rule.start } else { start };
        Self { rule, start: start.into(), next: HashMap::new(), everywhere, used: HashMap::new() }
    }

    pub(crate) fn reserve(&mut self, sheet: SheetId, name: &str) {
        self.used.entry(sheet).or_default().insert(name.to_string());
    }

    fn taken(&self, sheets: &[SheetId], name: &str) -> bool {
        let used = |id: &SheetId| self.used.get(id).is_some_and(|names| names.contains(name));
        self.everywhere.contains(name)
            || match self.rule.unique_in {
                Scope::Project => self.used.keys().any(used),
                Scope::Sheet => sheets.iter().any(used),
            }
    }

    /// 次の未使用番号を発行する。`sheets` は番号を書くシート、`at` は代表位置のシート番号とゾーン。
    pub(crate) fn issue(&mut self, home: SheetId, sheets: &[SheetId], at: (usize, &str), potential: Option<&str>) -> String {
        let key = (
            (self.rule.reset == Reset::Sheet).then_some(home),
            potential.filter(|_| self.rule.reset == Reset::Potential).map(str::to_string),
        );
        // 連番の戻らない書式 (固定の文字とシート番号だけ違う) でも、番号は連番が進めば必ず変わる
        let mut counter = self.next.get(&key).copied().unwrap_or(self.start);
        loop {
            counter = self.rule.allowed(counter);
            let candidate = self.rule.text(counter, at.0, at.1, potential);
            counter += u64::from(self.rule.step);
            if !self.taken(sheets, &candidate) {
                self.next.insert(key.clone(), counter);
                for sheet in sheets {
                    self.reserve(*sheet, &candidate);
                }
                return candidate;
            }
        }
    }
}

/// 採番から見た配線1本。
struct Info<'a> {
    /// 書いてある線番 (前後の空白なし)。
    text: Option<&'a str>,
    /// 固定 (発行済み) の印がある。
    marked: bool,
    auto: bool,
    id: Option<WireNumberId>,
    rank: (u8, u64),
    /// 最も上、同じ高さなら最も左の点 (y, x)。
    at: (f64, f64),
}

/// プロジェクトのネット1つ (端子の渡りを含む)。
pub(crate) struct Unit {
    pub(crate) wires: Vec<WireKey>,
    /// 電源・接地の名前を持つ ([`crate::supply_net`])。採番は番号を付けない。
    pub(crate) supply: bool,
    /// 電源・接地の名前。
    pub(crate) supply_name: Option<String>,
}

impl Unit {
    /// 採番の対象 (`target` のシートと、`picked` があればその配線) にかかるネットか。
    pub(crate) fn targeted(&self, target: Option<SheetId>, picked: &HashSet<EntityId>) -> bool {
        self.wires.iter().any(|k| target.is_none_or(|t| k.0 == t) && (picked.is_empty() || picked.contains(&k.1)))
    }
}

/// 線番を書く配線の集まり1つ。`keep` が None なら新しい番号を振る。
struct Item {
    wires: Vec<WireKey>,
    keep: Option<String>,
    mark: bool,
    /// 発行順を決める代表位置: (シートの順, y, x, 配線id)。
    anchor: (usize, f64, f64, EntityId),
}

pub(crate) struct Plan<'a> {
    project: &'a Project,
    /// ネットを結ぶシート (複製シートを採番するときは、その1枚)。
    sheets: Vec<&'a Sheet>,
    netlists: Arc<Vec<SheetNetlist>>,
    info: HashMap<WireKey, Info<'a>>,
    mode: RenumberMode,
    fixed: BTreeSet<String>,
    rule: &'a NumberingRule,
    /// 配線の電位名 (書式が使うときだけ調べる)。
    potentials: OnceCell<HashMap<WireKey, String>>,
    /// [`Plan::direct`] の控え (番号が2種類残るネットがあるときだけ調べる)。
    direct: OnceCell<Direct>,
}

/// 端子の渡りを越えないまとまり: シートごとと、ラベルでシートをつないだもの。
struct Direct {
    local: Vec<Vec<Vec<WireKey>>>,
    across: Vec<Vec<WireKey>>,
}

/// シートをまたぐケーブルの芯。複製シートは1枚だけで採番するので、ほかのシートとつながない。
fn cross_cores(sheets: &[&Sheet]) -> CrossCores {
    CrossCores::collect(sheets.iter().copied().filter(|s| !s.is_variant()))
}

impl<'a> Plan<'a> {
    pub(crate) fn new(project: &'a Project, sheet_id: Option<SheetId>, mode: RenumberMode, fixed: &BTreeSet<String>) -> Self {
        let list = |sheets: &[&Sheet]| {
            let cross = cross_cores(sheets);
            per_sheet(sheets, |s| cross.netlist(s, false))
        };
        let (sheets, netlists) = match sheet_id.and_then(|id| project.sheet(id)) {
            Some(s) if s.is_variant() => (vec![s], Arc::new(list(&[s]))),
            _ => {
                let sheets: Vec<&Sheet> = project.real_sheets().collect();
                let netlists = crate::derived::sheet_netlists(project, || list(&sheets));
                (sheets, netlists)
            }
        };
        let mut info = HashMap::new();
        for sheet in &sheets {
            for entity in sheet.entities.values() {
                let Entity::Wire(w) = entity else { continue };
                let text = w.net.as_deref().map(str::trim).filter(|s| !s.is_empty());
                let entry = text.and(w.number).and_then(|r| project.wire_numbers.get(&r.id));
                let at = w.points.iter().map(|p| (p.y, p.x)).fold((f64::MAX, f64::MAX), |a, b| if b < a { b } else { a });
                info.insert(
                    (sheet.id, w.id),
                    Info {
                        text,
                        marked: w.net_fixed && text.is_some(),
                        auto: entry.is_some_and(|e| e.state == WireNumberState::Auto),
                        id: entry.map(|e| e.id),
                        rank: entry.map_or((u8::MAX, u64::MAX), |e| e.rank()),
                        at,
                    },
                );
            }
        }
        let fixed = fixed.iter().map(|f| f.trim().to_string()).collect();
        let rule = &project.wire_numbering;
        Self { project, sheets, netlists, info, mode, fixed, rule, potentials: OnceCell::new(), direct: OnceCell::new() }
    }

    /// 別の書式で調べる (書式の例と、接続ごとの採番)。
    pub(crate) fn use_rule(&mut self, rule: &'a NumberingRule) {
        self.rule = rule;
    }

    /// 配線の電位名 (`wires` のうち最初に見つかるもの)。
    pub(crate) fn potential(&self, wires: &[WireKey]) -> Option<&str> {
        if !self.rule.uses_potential() {
            return None;
        }
        let names = self.potentials.get_or_init(|| crate::potential::wire_names(self.project));
        wires.iter().find_map(|w| names.get(w)).map(String::as_str)
    }

    pub(crate) fn units(&self) -> Vec<Unit> {
        let marks: BTreeSet<String> =
            self.sheets.iter().flat_map(|s| mark_names(s, &sheet_symbol_defs(s))).collect();
        let nets = join_sheets(&self.netlists.iter().collect::<Vec<_>>())
            .into_iter()
            .filter_map(|group| {
                let mut wires: Vec<WireKey> = group
                    .iter()
                    .flat_map(|(i, net, _)| net.wire_ids.iter().map(|id| (self.sheets[*i].id, *id)))
                    .collect();
                wires.sort();
                wires.dedup();
                let found = group.iter().find_map(|m| supply_name(&m.2.names, &marks)).cloned();
                (!wires.is_empty()).then_some(Unit { wires, supply: found.is_some(), supply_name: found })
            });
        if self.rule.through_terminal == ThroughTerminal::Keep {
            return nets.collect();
        }
        // 端子で番号を変える。電源・接地の名前は、ネット全体のものを両側に使う
        let sides = crate::connection::wire_sides(&self.sheets);
        nets.flat_map(|unit| {
            let Unit { wires, supply, supply_name } = unit;
            crate::number_table::split_by_side(&sides, vec![wires])
                .into_iter()
                .map(move |wires| Unit { wires, supply, supply_name: supply_name.clone() })
        })
        .collect()
    }

    fn sheet_order(&self, id: SheetId) -> usize {
        self.sheets.iter().position(|s| s.id == id).unwrap_or(usize::MAX)
    }

    fn place(&self, key: &WireKey) -> (usize, f64, f64, EntityId) {
        let at = self.info[key].at;
        (self.sheet_order(key.0), at.0, at.1, key.1)
    }

    pub(crate) fn anchor(&self, wires: &[WireKey], target: Option<SheetId>) -> (usize, f64, f64, EntityId) {
        let order = |a: &(usize, f64, f64, EntityId), b: &(usize, f64, f64, EntityId)| {
            a.0.cmp(&b.0)
                .then_with(|| (a.1, a.2).partial_cmp(&(b.1, b.2)).unwrap_or(std::cmp::Ordering::Equal))
                .then(a.3.cmp(&b.3))
        };
        let on_target = |k: &&WireKey| target.is_none_or(|t| k.0 == t);
        wires
            .iter()
            .filter(on_target)
            .map(|k| self.place(k))
            .min_by(order)
            .or_else(|| wires.iter().map(|k| self.place(k)).min_by(order))
            .unwrap_or((usize::MAX, f64::MAX, f64::MAX, EntityId::nil()))
    }

    /// 2つ以上のネットに分かれた自動の番号 → 番号を持ち続けるネット (一番上の配線があるネット)。
    fn owners(&self, units: &[Unit]) -> HashMap<WireNumberId, usize> {
        let mut holders: BTreeMap<WireNumberId, Vec<(usize, WireKey)>> = BTreeMap::new();
        for (n, unit) in units.iter().enumerate() {
            for key in &unit.wires {
                let info = &self.info[key];
                if let (true, Some(id)) = (info.auto, info.id) {
                    holders.entry(id).or_default().push((n, *key));
                }
            }
        }
        holders
            .into_iter()
            .filter_map(|(id, list)| {
                let first = list.iter().min_by(|a, b| {
                    let (a, b) = (self.place(&a.1), self.place(&b.1));
                    (a.0, a.1, a.2, a.3).partial_cmp(&(b.0, b.1, b.2, b.3)).unwrap_or(std::cmp::Ordering::Equal)
                })?;
                list.iter().any(|(n, _)| *n != first.0).then_some((id, first.0))
            })
            .collect()
    }

    /// `wires` のうち、書いてある番号の中で勝つもの (状態、発行順)。
    fn winner<'w>(&self, wires: impl Iterator<Item = &'w WireKey>) -> Option<&'a str> {
        wires
            .filter_map(|k| Some((self.info[k].rank, self.info[k].text?)))
            .min_by(|a, b| a.0.cmp(&b.0).then_with(|| wire_no_order(a.1, b.1)))
            .map(|(_, text)| text)
    }

    fn marked_as(&self, wires: &[WireKey], text: &str) -> bool {
        wires.iter().any(|k| self.info[k].marked && self.info[k].text == Some(text))
    }

    /// 1つのネットに書くもの。`foreign` は、別のネットが持ち続ける番号を持つ配線 (追い番だけ)。
    fn items_of(&self, unit: &Unit, foreign: &HashSet<WireKey>) -> Vec<(Vec<WireKey>, Option<String>, bool)> {
        let listed = |k: &WireKey| self.info[k].text.is_some_and(|t| self.fixed.contains(t));
        if self.mode == RenumberMode::Renumber {
            let marked = self.winner(unit.wires.iter().filter(|k| self.info[*k].marked));
            let given = self.winner(unit.wires.iter().filter(|k| listed(k)));
            let keep = marked.or(given);
            // 確定した別の番号を持つWireは書き換えない
            let wires = unit
                .wires
                .iter()
                .copied()
                .filter(|k| !((self.info[k].marked || listed(k)) && self.info[k].text != keep))
                .collect();
            return vec![(wires, keep.map(str::to_string), marked.is_some())];
        }
        let numbered = || unit.wires.iter().filter(|k| self.info[*k].text.is_some() && !foreign.contains(*k));
        let winner = self.winner(numbered());
        let replaced: HashSet<WireKey> = numbered()
            .copied()
            .filter(|k| {
                let info = &self.info[k];
                info.auto && !info.marked && !listed(k) && (self.mode == RenumberMode::ExceptManual || info.text != winner)
            })
            .collect();
        let kept: Vec<WireKey> = numbered().copied().filter(|k| !replaced.contains(k)).collect();
        let texts: BTreeSet<&str> = kept.iter().filter_map(|k| self.info[k].text).collect();
        let mut texts = texts.into_iter();
        match (texts.next(), texts.next()) {
            (None, _) => vec![(unit.wires.clone(), None, false)],
            (Some(only), None) => vec![(unit.wires.clone(), Some(only.to_string()), self.marked_as(&unit.wires, only))],
            _ => {
                // 2つ以上の番号が残る: 自動の番号は勝ちの番号へ、番号の無い配線は直接つながる番号へ
                let winner = self.winner(kept.iter()).expect("残る番号がある");
                let mut items = Vec::new();
                let moved: Vec<WireKey> =
                    unit.wires.iter().copied().filter(|k| replaced.contains(k) || foreign.contains(k)).collect();
                if !moved.is_empty() {
                    items.push((moved, Some(winner.to_string()), self.marked_as(&unit.wires, winner)));
                }
                let effective = |k: &WireKey| {
                    if replaced.contains(k) || foreign.contains(k) {
                        Some(winner)
                    } else {
                        self.info[k].text
                    }
                };
                items.extend(self.fill(unit, effective));
                items
            }
        }
    }

    /// 番号が2種類以上残るネットの、番号の無い配線。同じシートで渡りを越えずに直接つながる配線の番号が
    /// ちょうど1種類ならそれを付ける。そのシートに番号が無ければ、ラベルでつながるシートまで調べる。
    fn fill<'b>(
        &self,
        unit: &Unit,
        effective: impl Fn(&WireKey) -> Option<&'b str>,
    ) -> Vec<(Vec<WireKey>, Option<String>, bool)> {
        let inside: HashSet<WireKey> = unit.wires.iter().copied().collect();
        let sheets: BTreeSet<usize> = unit.wires.iter().map(|k| self.sheet_order(k.0)).collect();
        let direct = self.direct();
        let local: Vec<Vec<WireKey>> = sheets
            .iter()
            .flat_map(|&i| &direct.local[i])
            .map(|net| net.iter().copied().filter(|k| inside.contains(k)).collect::<Vec<_>>())
            .filter(|wires| !wires.is_empty())
            .collect();
        let texts = |wires: &[WireKey]| wires.iter().filter_map(&effective).collect::<BTreeSet<&str>>();
        local
            .into_iter()
            .filter_map(|wires| {
                let empty: Vec<WireKey> = wires.iter().copied().filter(|k| effective(k).is_none()).collect();
                if empty.is_empty() {
                    return None;
                }
                let mut source = wires.clone();
                if texts(&source).is_empty() {
                    source = direct.across.iter().find(|g| g.contains(&empty[0])).cloned().unwrap_or(source);
                }
                let found = texts(&source);
                let only = *found.iter().next().filter(|_| found.len() == 1)?;
                let mark = self.marked_as(&source, only);
                Some((empty, Some(only.to_string()), mark))
            })
            .collect()
    }

    fn direct(&self) -> &Direct {
        self.direct.get_or_init(|| {
            let local = self
                .sheets
                .iter()
                .map(|s| {
                    extract_wire_nets_without_jumpers(s, &sheet_symbol_defs(s))
                        .into_iter()
                        .map(|net| net.wire_ids.iter().map(|id| (s.id, *id)).collect())
                        .collect()
                })
                .collect();
            let cross = cross_cores(&self.sheets);
            let lists: Vec<SheetNetlist> = self.sheets.iter().map(|s| cross.netlist_without_jumpers(s)).collect();
            let across = join_sheets(&lists.iter().collect::<Vec<_>>())
                .into_iter()
                .map(|g| {
                    g.iter().flat_map(|(i, net, _)| net.wire_ids.iter().map(|id| (self.sheets[*i].id, *id))).collect()
                })
                .collect();
            Direct { local, across }
        })
    }

    /// 書くものを決める。`target` が None なら全シート。
    fn items(&self, target: Option<SheetId>, picked: &[EntityId]) -> Vec<Item> {
        let picked: &HashSet<EntityId> = &picked.iter().copied().collect();
        let units = self.units();
        let owners = if self.mode == RenumberMode::Append { self.owners(&units) } else { HashMap::new() };
        let mut out = Vec::new();
        for (n, unit) in units.iter().enumerate() {
            // 電源・接地のネットは名前を番号の代わりに書くので、ある番号もそのままにする
            if !unit.targeted(target, picked) || unit.supply {
                continue;
            }
            let foreign: HashSet<WireKey> = unit
                .wires
                .iter()
                .copied()
                .filter(|k| self.info[k].id.and_then(|id| owners.get(&id)).is_some_and(|owner| *owner != n))
                .collect();
            for (wires, keep, mark) in self.items_of(unit, &foreign) {
                if !wires.is_empty() {
                    let anchor = self.anchor(&wires, target);
                    out.push(Item { wires, keep, mark, anchor });
                }
            }
        }
        out.sort_by(|a, b| {
            let (a, b) = (a.anchor, b.anchor);
            a.0.cmp(&b.0)
                .then_with(|| (a.1, a.2).partial_cmp(&(b.1, b.2)).unwrap_or(std::cmp::Ordering::Equal))
                .then(a.3.cmp(&b.3))
        });
        out
    }

    /// 代表位置のシート番号 (何枚目か) とゾーン。
    pub(crate) fn address(&self, anchor: (usize, f64, f64, EntityId)) -> (&Sheet, usize, String) {
        let sheet = self.sheets[anchor.0];
        let original = sheet.variant_of.unwrap_or(sheet.id);
        let number = self.project.real_sheets().position(|s| s.id == original).map_or(1, |i| i + 1);
        let zone = crate::xref::zone_at(sheet, crate::geometry::Point::new(anchor.2, anchor.1));
        (sheet, number, zone)
    }

    fn issue(&self, numberer: &mut Numberer, wires: &[WireKey], anchor: (usize, f64, f64, EntityId)) -> String {
        let (sheet, number, zone) = self.address(anchor);
        let sheets: Vec<SheetId> = wires.iter().map(|w| w.0).collect::<BTreeSet<_>>().into_iter().collect();
        numberer.issue(sheet.id, &sheets, (number, &zone), self.potential(wires))
    }

    /// プロジェクト全体で使えない名前・線番を予約した発行器。予約するのは `fixed` の線番、ラベル名、
    /// この採番で書き換えない配線の線番 (追い番は書いてある番号すべて)、保持する番号。
    ///
    /// 整えバリアントの複製とその元のシート・複製どうしは同じ回路で同じ番号を持つので、1枚だけ振るときは
    /// 互いに予約しない。
    fn numberer<'r>(&'r self, target: Option<SheetId>, items: &[Item], start: u32) -> Numberer<'r> {
        let mut numberer = Numberer::new(self.rule, start, self.fixed.clone());
        // 書式の単位をネットに戻した図面で、対象の外の接続が前から持つ番号
        for id in crate::number_table::connection_numbers(self.project) {
            if let Some(entry) = self.project.wire_numbers.get(&id) {
                self.sheets.iter().for_each(|s| numberer.reserve(s.id, &entry.text));
            }
        }
        let rewritten: HashSet<WireKey> = items.iter().flat_map(|i| i.wires.iter().copied()).collect();
        for item in items {
            if let Some(keep) = &item.keep {
                for (sheet, _) in &item.wires {
                    numberer.reserve(*sheet, keep);
                }
            }
        }
        let original = |s: &Sheet| s.variant_of.unwrap_or(s.id);
        let target = target.and_then(|id| self.project.sheet(id));
        for sheet in &self.project.sheets {
            let relevant = match target {
                Some(t) => sheet.id == t.id || original(sheet) != original(t),
                None => !sheet.is_variant(),
            };
            if !relevant {
                continue;
            }
            // 計画で調べたシートは、その結果を使う
            let known = self.sheets.iter().position(|s| s.id == sheet.id).map(|i| &self.netlists[i]);
            let list = known.map_or_else(|| Cow::Owned(sheet_netlist(sheet, &sheet_symbol_defs(sheet), false)), Cow::Borrowed);
            for label in list.nets.iter().filter_map(|net| net.label.as_deref()) {
                numberer.reserve(sheet.id, label);
            }
            for entity in sheet.entities.values() {
                let Entity::Wire(w) = entity else { continue };
                let replaced = self.mode != RenumberMode::Append && rewritten.contains(&(sheet.id, w.id));
                if let Some(text) = w.net.as_deref().map(str::trim).filter(|t| !t.is_empty() && !replaced) {
                    numberer.reserve(sheet.id, text);
                }
            }
        }
        numberer
    }
}

/// `rule` で図面の配線に番号を付けるとしたときの、先頭の `limit` 件 (シート番号, ゾーン, 番号)。
/// 付いている番号は考えない。
pub(crate) fn preview_format<'p>(project: &'p Project, rule: &'p NumberingRule, limit: usize) -> Vec<(usize, String, String)> {
    let fixed = BTreeSet::new();
    let mut plan = Plan::new(project, None, RenumberMode::Append, &fixed);
    plan.use_rule(rule);
    let mut items: Vec<_> = plan
        .units()
        .into_iter()
        .filter(|u| !u.supply)
        .map(|u| (plan.anchor(&u.wires, None), u.wires))
        .collect();
    items.sort_by(|(a, _), (b, _)| {
        a.0.cmp(&b.0)
            .then_with(|| (a.1, a.2).partial_cmp(&(b.1, b.2)).unwrap_or(std::cmp::Ordering::Equal))
            .then(a.3.cmp(&b.3))
    });
    let mut numberer = Numberer::new(rule, 0, BTreeSet::new());
    items
        .into_iter()
        .take(limit)
        .map(|(anchor, wires)| {
            let number = plan.issue(&mut numberer, &wires, anchor);
            let (_, sheet, zone) = plan.address(anchor);
            (sheet, zone, number)
        })
        .collect()
}

/// 採番でシートごとに書き込む線番 (対象のシートが先)。ネットはプロジェクト全体で1つと数えるので、
/// 1枚だけ採番しても、ラベルで別のシートへ続くネットの配線にも書く。
/// `Command::RenumberWires` と [`preview_renumber`] が共有する。
pub(crate) fn plan_renumber(
    project: &Project,
    sheet_id: Option<SheetId>,
    wires: &[EntityId],
    mode: RenumberMode,
    start: u32,
    fixed: &BTreeSet<String>,
) -> Vec<(SheetId, Vec<WireNumber>)> {
    if sheet_id.is_some_and(|id| project.sheet(id).is_none()) {
        return Vec::new();
    }
    let plan = Plan::new(project, sheet_id, mode, fixed);
    let items = plan.items(sheet_id, wires);
    let mut numberer = plan.numberer(sheet_id, &items, start);
    let mut out: Vec<(SheetId, Vec<WireNumber>)> = plan.sheets.iter().map(|s| (s.id, Vec::new())).collect();
    out.sort_by_key(|(id, _)| Some(*id) != sheet_id);
    let kept = items.iter().filter(|i| i.keep.is_some());
    for item in kept.chain(items.iter().filter(|i| i.keep.is_none())) {
        let number = item.keep.clone().unwrap_or_else(|| plan.issue(&mut numberer, &item.wires, item.anchor));
        for (sheet_id, wire_id) in &item.wires {
            if let Some((_, list)) = out.iter_mut().find(|(id, _)| id == sheet_id) {
                list.push(WireNumber { wire_id: *wire_id, number: Some(number.clone()), fixed: item.mark.then_some(true) });
            }
        }
    }
    out
}

/// 採番の対象になるシート。`sheet_id` が None なら複製シートを除く全シート。存在しないシートなら空。
fn renumber_targets(project: &Project, sheet_id: Option<SheetId>) -> Vec<&Sheet> {
    match sheet_id {
        Some(id) => project.sheet(id).into_iter().collect(),
        None => project.real_sheets().collect(),
    }
}

/// 採番で変わる線番1件。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct WireNumberChange {
    pub sheet_id: SheetId,
    pub wire_id: EntityId,
    pub old: Option<String>,
    pub new: String,
}

/// 採番を実行せずに、変わる線番だけを返す。計画は `Command::RenumberWires` と同じ ([`plan_renumber`])。
/// `fixed` の線番と確定の印がある線番は保持し、ほかのネットには配らない。
/// `sheet_id` が None なら複製シートを除く全シート。存在しないシートなら空。
pub fn preview_renumber(
    project: &Project,
    sheet_id: Option<SheetId>,
    mode: RenumberMode,
    start: u32,
    fixed: &BTreeSet<String>,
) -> Vec<WireNumberChange> {
    changes_of(project, plan_renumber(project, sheet_id, &[], mode, start, fixed))
}

/// 採番の計画のうち、今の線番と違うもの。
pub(crate) fn changes_of(project: &Project, plan: Vec<(SheetId, Vec<WireNumber>)>) -> Vec<WireNumberChange> {
    let mut out = Vec::new();
    for (sheet_id, numbers) in plan {
        let Some(sheet) = project.sheet(sheet_id) else { continue };
        for WireNumber { wire_id, number, .. } in numbers {
            let (Some(Entity::Wire(w)), Some(new)) = (sheet.entities.get(&wire_id), number) else { continue };
            if w.net.as_deref().map(str::trim) != Some(new.as_str()) {
                out.push(WireNumberChange { sheet_id, wire_id, old: w.net.clone(), new });
            }
        }
    }
    out
}

/// 1シート分の、線番が食い違っているネット。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct SheetWireNumberConflicts {
    pub sheet_id: SheetId,
    pub conflicts: Vec<WireNumberConflict>,
}

/// 追い番では直さない、線番が食い違っているネットの一覧。プレビューと一緒に知らせるためのもので、
/// 今はコアの外から呼ぶ所は無い (画面・CLI・MCPはまだ表示しない)。
/// 対象のシートは [`preview_renumber`] と同じで、食い違いの無いシートは載らない。
pub fn renumber_conflicts(project: &Project, sheet_id: Option<SheetId>) -> Vec<SheetWireNumberConflicts> {
    renumber_targets(project, sheet_id)
        .into_iter()
        .filter_map(|sheet| {
            let conflicts = wire_number_conflicts(sheet, &sheet_symbol_defs(sheet));
            (!conflicts.is_empty()).then_some(SheetWireNumberConflicts { sheet_id: sheet.id, conflicts })
        })
        .collect()
}

/// preview の結果をそのまま書き込むコマンド列 (シートごとに `Command::SetWireNumbers` 1件)。
pub fn changes_to_commands(changes: &[WireNumberChange]) -> Vec<Command> {
    let mut by_sheet: Vec<(SheetId, Vec<WireNumber>)> = Vec::new();
    for change in changes {
        let number = WireNumber { wire_id: change.wire_id, number: Some(change.new.clone()), fixed: None };
        match by_sheet.iter_mut().find(|(id, _)| *id == change.sheet_id) {
            Some((_, numbers)) => numbers.push(number),
            None => by_sheet.push((change.sheet_id, vec![number])),
        }
    }
    by_sheet
        .into_iter()
        .map(|(sheet_id, numbers)| Command::SetWireNumbers { sheet_id, numbers })
        .collect()
}

#[cfg(test)]
mod tests {
    use crate::command::{Command, Engine};
    use crate::geometry::Point;
    use crate::model::*;
    use crate::wire_no::{changes_to_commands, preview_renumber, renumber_conflicts, RenumberMode, WireNumberChange};
    use std::collections::BTreeSet;
    use uuid::Uuid;

    fn wire(points: &[(f64, f64)], net: Option<&str>) -> Entity {
        Entity::Wire(Wire {
            id: Uuid::new_v4(),
            points: points.iter().map(|&(x, y)| Point::new(x, y)).collect(),
            color: "black".into(),
            sq: 0.3,
            length_m: None,
            length_source: Default::default(),
            part_no: None,
            net: net.map(|s| s.to_string()),
            dashed: false, weight_mm: None,
            net_fixed: false,
            number: None,
            net_name: None,
        })
    }

    /// 横一直線のワイヤ (id順に返す) をシートへ入れ、engineとwire idを返す。
    fn engine_with(wires: Vec<Entity>) -> (Engine, SheetId, Vec<EntityId>) {
        let mut project = Project::new("t");
        let sheet_id = project.sheets[0].id;
        let ids: Vec<EntityId> = wires.iter().map(|e| e.id()).collect();
        let sheet = project.sheet_mut(sheet_id).unwrap();
        for e in wires {
            sheet.entities.insert(e.id(), e);
        }
        (Engine::new(project), sheet_id, ids)
    }

    /// 3本の独立した横線 (y=10 / 20 / 30)。真ん中だけ既存線番を持たせられる。
    fn three_rows(middle_net: Option<&str>) -> (Engine, SheetId, Vec<EntityId>) {
        engine_with(vec![
            wire(&[(0.0, 10.0), (20.0, 10.0)], None),
            wire(&[(0.0, 20.0), (20.0, 20.0)], middle_net),
            wire(&[(0.0, 30.0), (20.0, 30.0)], None),
        ])
    }

    fn net_of(engine: &Engine, sheet_id: SheetId, id: EntityId) -> Option<String> {
        let Entity::Wire(w) = &engine.project().sheet(sheet_id).unwrap().entities[&id] else {
            panic!("not a wire")
        };
        w.net.clone()
    }

    fn renumber(engine: &mut Engine, sheet_id: Option<SheetId>, mode: RenumberMode, start: u32) {
        engine
            .execute(Command::RenumberWires {
                sheet_id,
                mode,
                start,
                fixed: Vec::new(),
                wires: Vec::new(),
            })
            .unwrap();
    }

    fn marked(engine: &Engine, sheet_id: SheetId, id: EntityId) -> bool {
        let Entity::Wire(w) = &engine.project().sheet(sheet_id).unwrap().entities[&id] else {
            panic!("not a wire")
        };
        w.net_fixed
    }

    fn set_number(engine: &mut Engine, sheet_id: SheetId, wire_id: EntityId, number: Option<&str>, fixed: Option<bool>) {
        let numbers = vec![WireNumber { wire_id, number: number.map(str::to_string), fixed }];
        engine.execute(Command::SetWireNumbers { sheet_id, numbers }).unwrap();
    }

    fn renumber_keeping(engine: &mut Engine, sheet_id: Option<SheetId>, mode: RenumberMode, start: u32, fixed: &[&str]) {
        let fixed = fixed.iter().map(|s| s.to_string()).collect();
        engine.execute(Command::RenumberWires { sheet_id, mode, start, fixed, wires: Vec::new() }).unwrap();
    }

    /// Marking a wire number as fixed, changing it without mentioning the mark, and unmarking it each do only what they say, and undo restores each step.
    /// 線番の確定は、印の指定があるときだけ付け外しされ、指定なしの線番変更では印が残る。各操作はundoで元に戻る。
    #[test]
    fn the_fixed_mark_is_set_kept_cleared_and_undone() {
        let (mut engine, sid, ids) = three_rows(Some("5"));
        set_number(&mut engine, sid, ids[1], Some("5"), Some(true));
        assert!(marked(&engine, sid, ids[1]));
        set_number(&mut engine, sid, ids[1], Some("6"), None);
        assert!(marked(&engine, sid, ids[1]), "指定なしなら印は残る");
        set_number(&mut engine, sid, ids[1], Some("6"), Some(false));
        assert!(!marked(&engine, sid, ids[1]));
        engine.undo().unwrap();
        assert!(marked(&engine, sid, ids[1]));
        engine.undo().unwrap();
        assert_eq!(net_of(&engine, sid, ids[1]).as_deref(), Some("5"));
        engine.undo().unwrap();
        assert!(!marked(&engine, sid, ids[1]));
        engine.redo().unwrap();
        assert!(marked(&engine, sid, ids[1]));
    }

    /// Clearing a wire number also removes its fixed mark, and undo brings both back.
    /// 線番を消すと確定の印も外れ、undoで両方とも戻る。
    #[test]
    fn clearing_a_wire_number_removes_the_fixed_mark() {
        let (mut engine, sid, ids) = three_rows(Some("5"));
        set_number(&mut engine, sid, ids[1], Some("5"), Some(true));
        set_number(&mut engine, sid, ids[1], None, None);
        assert!(!marked(&engine, sid, ids[1]));
        engine.undo().unwrap();
        assert!(marked(&engine, sid, ids[1]));
        assert_eq!(net_of(&engine, sid, ids[1]).as_deref(), Some("5"));
    }

    /// Marking a wire that has no wire number as fixed is refused and nothing on the drawing changes.
    /// 線番の無い配線を確定しようとすると拒否され、図面は何も変わらない。
    #[test]
    fn fixing_a_wire_without_a_number_is_refused() {
        let (mut engine, sid, ids) = three_rows(Some("5"));
        let numbers = vec![
            WireNumber { wire_id: ids[1], number: Some("5".into()), fixed: Some(true) },
            WireNumber { wire_id: ids[0], number: None, fixed: Some(true) },
        ];
        assert!(engine.execute(Command::SetWireNumbers { sheet_id: sid, numbers }).is_err());
        assert!(!marked(&engine, sid, ids[1]));
    }

    /// A wire number marked as fixed survives a full renumber and is not given to any other net.
    /// 確定の印がある線番は全振り直しでも変わらず、ほかのネットには配られない。
    #[test]
    fn a_marked_number_survives_renumbering_and_is_not_reused() {
        let (mut engine, sid, ids) = three_rows(Some("2"));
        set_number(&mut engine, sid, ids[1], Some("2"), Some(true));
        renumber(&mut engine, Some(sid), RenumberMode::Renumber, 1);
        assert_eq!(net_of(&engine, sid, ids[0]).as_deref(), Some("1"));
        assert_eq!(net_of(&engine, sid, ids[1]).as_deref(), Some("2"));
        assert_eq!(net_of(&engine, sid, ids[2]).as_deref(), Some("3"));
        assert!(marked(&engine, sid, ids[1]));
    }

    /// A number passed as fixed to the renumber command is kept for that one run and not given to any other net.
    /// 採番コマンドに確定として渡した線番は、その回は変わらず、ほかのネットにも配られない。
    #[test]
    fn a_number_passed_to_the_command_is_kept_and_not_reused() {
        let (mut engine, sid, ids) = three_rows(Some("100"));
        renumber_keeping(&mut engine, Some(sid), RenumberMode::Renumber, 100, &["100"]);
        assert_eq!(net_of(&engine, sid, ids[0]).as_deref(), Some("101"));
        assert_eq!(net_of(&engine, sid, ids[1]).as_deref(), Some("100"));
        assert_eq!(net_of(&engine, sid, ids[2]).as_deref(), Some("102"));
        assert!(!marked(&engine, sid, ids[1]), "一回限りの指定は印を付けない");
    }

    /// Two nets that both carry the fixed mark with the same number both keep it.
    /// 同じ線番に確定の印がある2つのネットは、どちらもその線番のままになる。
    #[test]
    fn two_marked_nets_with_the_same_number_both_keep_it() {
        let (mut engine, sid, ids) = three_rows(Some("5"));
        set_number(&mut engine, sid, ids[1], Some("5"), Some(true));
        set_number(&mut engine, sid, ids[2], Some("5"), Some(true));
        renumber(&mut engine, Some(sid), RenumberMode::Renumber, 1);
        assert_eq!(net_of(&engine, sid, ids[1]).as_deref(), Some("5"));
        assert_eq!(net_of(&engine, sid, ids[2]).as_deref(), Some("5"));
    }

    /// An unmarked net that shares its number with a marked one gets a new number when renumbering, even when it comes first on the drawing.
    /// 確定した線番と同じ番号を持つ印の無いネットは、振り直しでは、図面で先にあっても新しい番号になる。
    #[test]
    fn renumber_changes_an_unmarked_duplicate_of_a_marked_number() {
        let (mut engine, sid, ids) = three_rows(Some("5"));
        set_number(&mut engine, sid, ids[0], Some("5"), None);
        set_number(&mut engine, sid, ids[1], Some("5"), Some(true));
        renumber(&mut engine, Some(sid), RenumberMode::Renumber, 5);
        assert_eq!(numbers_of(&engine, sid, &ids), some(&["6", "5", "7"]));
    }

    /// Top-up numbering never changes a written number, so an unmarked net keeps the number it shares with a marked one.
    /// 追い番は書いてある番号を変えないので、確定した線番と同じ番号を持つ印の無いネットも、その番号のままになる。
    #[test]
    fn append_keeps_an_unmarked_duplicate_of_a_marked_number() {
        let (mut engine, sid, ids) = three_rows(Some("5"));
        set_number(&mut engine, sid, ids[0], Some("5"), None);
        set_number(&mut engine, sid, ids[1], Some("5"), Some(true));
        renumber(&mut engine, Some(sid), RenumberMode::Append, 5);
        assert_eq!(numbers_of(&engine, sid, &ids), some(&["5", "5", "6"]));
        assert!(!marked(&engine, sid, ids[0]), "別のネットに印は付かない");
    }

    /// Renumbering the whole project gives a new number to an unmarked net that shares its number with a marked net on another sheet, whichever sheet comes first. Top-up numbering leaves both as they are.
    /// 図面全体の振り直しでは、別のシートで確定した線番と同じ番号を持つ印の無いネットは、シートの順番に関係なく新しい番号になる。追い番では、どちらの番号も変わらない。
    #[test]
    fn an_unmarked_duplicate_of_a_number_marked_on_another_sheet_changes_only_when_renumbering() {
        for (mode, expected) in [(RenumberMode::Renumber, "6"), (RenumberMode::Append, "5")] {
            for marked_first in [false, true] {
                let (engine, s1, ids) = engine_with(vec![wire(&[(0.0, 10.0), (20.0, 10.0)], Some("5"))]);
                let mut project = engine.project().clone();
                let mut second = Sheet::new("S2", PaperSize::A3, Orientation::Landscape);
                let other = wire(&[(0.0, 10.0), (20.0, 10.0)], Some("5"));
                let (s2, other_id) = (second.id, other.id());
                second.entities.insert(other_id, other);
                project.sheets.push(second);
                let mut engine = Engine::new(project);
                let (fixed, free) = if marked_first { ((s1, ids[0]), (s2, other_id)) } else { ((s2, other_id), (s1, ids[0])) };
                set_number(&mut engine, fixed.0, fixed.1, Some("5"), Some(true));
                renumber(&mut engine, None, mode, 5);
                assert_eq!(net_of(&engine, fixed.0, fixed.1).as_deref(), Some("5"), "{mode:?}");
                assert_eq!(net_of(&engine, free.0, free.1).as_deref(), Some(expected), "{mode:?}");
            }
        }
    }

    /// Wires on two sheets joined by the same net label keep the number they share, even when it is fixed on one of the sheets.
    /// 同じネットラベルで2枚のシートにまたがるネットは、片方のシートで線番を確定していても、両方の配線が同じ線番のままになる。
    #[test]
    fn a_number_shared_through_a_net_label_stays_on_both_sheets() {
        let entities = || {
            let label = NetLabel { id: Uuid::new_v4(), at: Point::new(0.0, 10.0), name: "P24".into(), rotation: 0, attrs: Default::default() };
            vec![wire(&[(0.0, 10.0), (20.0, 10.0)], Some("5")), Entity::NetLabel(label)]
        };
        let (engine, s1, ids) = engine_with(entities());
        let mut project = engine.project().clone();
        let mut second = Sheet::new("S2", PaperSize::A3, Orientation::Landscape);
        let s2 = second.id;
        let more = entities();
        let other_id = more[0].id();
        second.entities.extend(more.into_iter().map(|e| (e.id(), e)));
        project.sheets.push(second);
        let mut engine = Engine::new(project);
        set_number(&mut engine, s2, other_id, Some("5"), Some(true));
        renumber(&mut engine, None, RenumberMode::Append, 1);
        assert_eq!(net_of(&engine, s1, ids[0]).as_deref(), Some("5"));
        assert_eq!(net_of(&engine, s2, other_id).as_deref(), Some("5"));
    }

    /// An unnumbered wire newly joined to a fixed net takes the fixed number and the mark in both numbering modes, and undo removes both.
    /// 確定したネットに後からつないだ番号の無い配線には、追い番でも振り直しでも確定の線番と印が付き、undoで両方とも外れる。
    #[test]
    fn an_unnumbered_wire_joined_to_a_marked_net_takes_the_number_and_the_mark() {
        for mode in [RenumberMode::Append, RenumberMode::Renumber] {
            let (mut engine, sid, ids) = engine_with(vec![
                wire(&[(0.0, 10.0), (20.0, 10.0)], None),
                wire(&[(20.0, 10.0), (20.0, 40.0)], Some("7")),
            ]);
            set_number(&mut engine, sid, ids[1], Some("7"), Some(true));
            renumber(&mut engine, Some(sid), mode, 1);
            assert_eq!(numbers_of(&engine, sid, &ids), some(&["7", "7"]), "{mode:?}");
            assert!(marked(&engine, sid, ids[0]), "{mode:?}");
            engine.undo().unwrap();
            assert_eq!(numbers_of(&engine, sid, &ids), some(&["", "7"]), "{mode:?}");
            assert!(!marked(&engine, sid, ids[0]), "{mode:?}");
        }
    }

    /// A wire that has another number when it is joined to a fixed net takes the fixed number and the mark only when renumbering. Top-up numbering leaves its number alone.
    /// 別の番号を持つ配線を確定したネットにつなぐと、振り直しでは確定の線番と印が付く。追い番では、その配線の番号は変わらない。
    #[test]
    fn a_numbered_wire_joined_to_a_marked_net_changes_only_when_renumbering() {
        for (mode, expected) in [(RenumberMode::Renumber, "7"), (RenumberMode::Append, "3")] {
            let (mut engine, sid, ids) = engine_with(vec![
                wire(&[(0.0, 10.0), (20.0, 10.0)], Some("3")),
                wire(&[(20.0, 10.0), (20.0, 40.0)], Some("7")),
            ]);
            set_number(&mut engine, sid, ids[1], Some("7"), Some(true));
            renumber(&mut engine, Some(sid), mode, 1);
            assert_eq!(numbers_of(&engine, sid, &ids), some(&[expected, "7"]), "{mode:?}");
            assert_eq!(marked(&engine, sid, ids[0]), mode == RenumberMode::Renumber, "{mode:?}");
        }
    }

    /// When a jumper joins wires numbered 5 and 6 and the 6 is fixed, top-up numbering gives an unnumbered wire on that side the number 6 and the mark, and undo removes both.
    /// 渡りでつないだ線番5と6の配線のうち6が確定のとき、追い番では6の側の番号の無い配線に6と確定の印が付き、undoで両方とも外れる。
    #[test]
    fn append_marks_a_wire_that_takes_a_marked_number_in_a_net_with_two_numbers() {
        let (mut engine, sid, ids) = jumpered(Some("5"), Some("6"), Some(None));
        set_number(&mut engine, sid, ids[1], Some("6"), Some(true));
        renumber(&mut engine, Some(sid), RenumberMode::Append, 1);
        assert_eq!(numbers_of(&engine, sid, &ids), some(&["5", "6", "6"]));
        assert_eq!(ids.iter().map(|id| marked(&engine, sid, *id)).collect::<Vec<_>>(), [false, true, true]);
        engine.undo().unwrap().unwrap();
        assert_eq!(numbers_of(&engine, sid, &ids), some(&["5", "6", ""]));
        assert!(!marked(&engine, sid, ids[2]));
    }

    /// When a jumper joins two fixed numbers, renumbering keeps both and gives neither of them to another net.
    /// 渡りでつないだ2つの線番がどちらも確定なら、振り直しでも両方の番号が残り、ほかのネットには使われない。
    #[test]
    fn renumber_keeps_two_marked_numbers_of_a_jumpered_net() {
        let (mut engine, sid, ids) = jumpered(Some("5"), Some("6"), None);
        set_number(&mut engine, sid, ids[0], Some("5"), Some(true));
        set_number(&mut engine, sid, ids[1], Some("6"), Some(true));
        let extra = wire(&[(0.0, 200.0), (20.0, 200.0)], None);
        let extra_id = extra.id();
        engine.execute(Command::AddEntity { sheet_id: sid, entity: extra }).unwrap();
        renumber(&mut engine, Some(sid), RenumberMode::Renumber, 5);
        assert_eq!(numbers_of(&engine, sid, &ids), some(&["5", "6"]));
        assert_eq!(net_of(&engine, sid, extra_id).as_deref(), Some("7"));
    }

    /// The preview shows exactly what renumbering one sheet would write, including numbers reserved by other sheets and by fixed marks.
    /// プレビューは1シートの採番で実際に書かれる内容と一致し、ほかのシートの線番と確定の印も同じように避ける。
    #[test]
    fn preview_matches_the_command_for_one_sheet() {
        let (mut engine, sid, ids) = three_rows(Some("2"));
        set_number(&mut engine, sid, ids[1], Some("2"), Some(true));
        engine.execute(Command::AddSheet {
            id: None,
            name: "Sheet2".into(),
            size: PaperSize::A3,
            orientation: Orientation::Landscape,
            kind: Default::default(),
        }).unwrap();
        let second = engine.project().sheets[1].id;
        engine.execute(Command::AddEntity { sheet_id: second, entity: wire(&[(0.0, 10.0), (20.0, 10.0)], Some("1")) }).unwrap();
        let changes = preview_renumber(engine.project(), Some(sid), RenumberMode::Renumber, 1, &BTreeSet::new());
        renumber(&mut engine, Some(sid), RenumberMode::Renumber, 1);
        assert_eq!(changes.len(), 2);
        for c in &changes {
            assert_eq!(net_of(&engine, sid, c.wire_id), Some(c.new.clone()));
        }
        assert_eq!(net_of(&engine, sid, ids[0]).as_deref(), Some("3"), "1は他シート、2は固定");
    }

    /// The renumber command accepts the fixed list as plain JSON and works without it.
    /// 採番コマンドは確定する線番の一覧を素のJSONで受け取り、省略もできる。
    #[test]
    fn the_renumber_command_reads_the_fixed_list_from_json() {
        let cmd: Command = serde_json::from_value(serde_json::json!({"type": "renumber_wires", "mode": "renumber", "fixed": ["100"]})).unwrap();
        assert!(matches!(&cmd, Command::RenumberWires { fixed, .. } if fixed == &["100".to_string()]));
        let cmd: Command = serde_json::from_value(serde_json::json!({"type": "renumber_wires", "mode": "append"})).unwrap();
        assert!(matches!(&cmd, Command::RenumberWires { fixed, .. } if fixed.is_empty()));
    }

    /// Append mode numbers only the nets that have no number yet, leaving already numbered nets untouched.
    /// 追い番モードは線番の無いネットにだけ番号を振り、すでに線番を持つネットはそのまま残す。
    #[test]
    fn append_numbers_only_unnumbered_nets() {
        let (mut engine, sid, ids) = three_rows(Some("5"));
        renumber(&mut engine, Some(sid), RenumberMode::Append, 1);
        assert_eq!(net_of(&engine, sid, ids[0]).as_deref(), Some("1"));
        assert_eq!(net_of(&engine, sid, ids[1]).as_deref(), Some("5"), "既存線番は保持");
        assert_eq!(net_of(&engine, sid, ids[2]).as_deref(), Some("2"));
    }

    /// New numbers never collide with numbers that are already used on the drawing.
    /// 新しく振る番号は、図面ですでに使われている番号とは決して衝突しない。
    #[test]
    fn append_skips_numbers_already_in_use() {
        let (mut engine, sid, ids) = three_rows(Some("1"));
        renumber(&mut engine, Some(sid), RenumberMode::Append, 1);
        assert_eq!(net_of(&engine, sid, ids[0]).as_deref(), Some("2"));
        assert_eq!(net_of(&engine, sid, ids[1]).as_deref(), Some("1"));
        assert_eq!(net_of(&engine, sid, ids[2]).as_deref(), Some("3"));
    }

    /// Renumber mode throws away every numeric wire number and assigns fresh consecutive numbers from the start value.
    /// 振り直しモードは数字の線番を全て捨て、開始番号から順に新しい連番を振り直す。
    #[test]
    fn renumber_reassigns_every_numeric_wire_number() {
        let (mut engine, sid, ids) = three_rows(Some("5"));
        renumber(&mut engine, Some(sid), RenumberMode::Renumber, 1);
        assert_eq!(net_of(&engine, sid, ids[0]).as_deref(), Some("1"));
        assert_eq!(net_of(&engine, sid, ids[1]).as_deref(), Some("2"));
        assert_eq!(net_of(&engine, sid, ids[2]).as_deref(), Some("3"));
    }

    /// A full renumber also replaces a typed number that is not plain digits (for example "24V_1").
    /// 全振り直しは、数字ではない手動の番号 (例: "24V_1") も置き換える。
    #[test]
    fn renumber_replaces_a_typed_number_that_is_not_digits() {
        let (mut engine, sid, ids) = three_rows(Some("24V_1"));
        renumber(&mut engine, Some(sid), RenumberMode::Renumber, 1);
        assert_eq!(net_of(&engine, sid, ids[0]).as_deref(), Some("1"));
        assert_eq!(net_of(&engine, sid, ids[1]).as_deref(), Some("2"));
        assert_eq!(net_of(&engine, sid, ids[2]).as_deref(), Some("3"));
    }

    /// A net named by an ordinary signal label is numbered like any other net, and a net named by a supply label is not.
    /// 信号の名前のネットラベルが付いたネットには、ほかのネットと同じように線番が付き、電源の名前のネットには付かない。
    #[test]
    fn a_signal_label_does_not_stop_numbering_and_a_supply_label_does() {
        let label = |y: f64, name: &str| {
            Entity::NetLabel(NetLabel {
                id: Uuid::new_v4(),
                at: Point::new(0.0, y),
                name: name.into(),
                rotation: 0,
                attrs: Default::default(),
            })
        };
        let (mut engine, sid, ids) = engine_with(vec![
            wire(&[(0.0, 10.0), (20.0, 10.0)], None),
            wire(&[(0.0, 20.0), (20.0, 20.0)], None),
            wire(&[(0.0, 30.0), (20.0, 30.0)], None),
            label(20.0, "N-P1"),
            label(30.0, "N24"),
        ]);
        renumber(&mut engine, Some(sid), RenumberMode::Renumber, 1);
        assert_eq!(numbers_of(&engine, sid, &ids[..3]), vec![Some("1".into()), Some("2".into()), None]);
    }

    /// All wires of one net receive the very same wire number, even when they were drawn as separate segments.
    /// 1つのネットに属する全ワイヤには、別々に描かれていても同じ線番が入る。
    #[test]
    fn every_wire_of_a_net_gets_the_same_number() {
        let (mut engine, sid, ids) = engine_with(vec![
            wire(&[(0.0, 10.0), (20.0, 10.0)], None),
            wire(&[(20.0, 10.0), (20.0, 40.0)], None),
        ]);
        renumber(&mut engine, Some(sid), RenumberMode::Append, 1);
        assert_eq!(net_of(&engine, sid, ids[0]).as_deref(), Some("1"));
        assert_eq!(net_of(&engine, sid, ids[1]).as_deref(), Some("1"));
    }

    /// Undo after an automatic renumbering restores every previous wire number, including wires that had none.
    /// 自動採番のundoは、線番が無かったワイヤも含めて全ての線番を元の状態へ戻す。
    #[test]
    fn undo_restores_previous_wire_numbers() {
        let (mut engine, sid, ids) = three_rows(Some("5"));
        renumber(&mut engine, Some(sid), RenumberMode::Renumber, 1);
        engine.undo().unwrap().unwrap();
        assert_eq!(net_of(&engine, sid, ids[0]), None);
        assert_eq!(net_of(&engine, sid, ids[1]).as_deref(), Some("5"));
        assert_eq!(net_of(&engine, sid, ids[2]), None);
    }

    /// Numbering runs top to bottom, and left to right within the same height, so the same drawing always yields the same numbers.
    /// 採番は上から下へ、同じ高さなら左から右へ進むため、同じ図面なら常に同じ線番になる。
    #[test]
    fn numbering_order_is_top_to_bottom_then_left_to_right() {
        let (mut engine, sid, ids) = engine_with(vec![
            wire(&[(0.0, 30.0), (20.0, 30.0)], None),
            wire(&[(50.0, 10.0), (70.0, 10.0)], None),
            wire(&[(0.0, 10.0), (20.0, 10.0)], None),
        ]);
        renumber(&mut engine, Some(sid), RenumberMode::Append, 1);
        assert_eq!(net_of(&engine, sid, ids[2]).as_deref(), Some("1"), "最上段の左");
        assert_eq!(net_of(&engine, sid, ids[1]).as_deref(), Some("2"), "最上段の右");
        assert_eq!(net_of(&engine, sid, ids[0]).as_deref(), Some("3"), "下の段");
    }

    /// Numbering can start from any number, for example 100 for a second panel.
    /// 開始番号は自由に指定でき、例えば2面目の盤を100番から始められる。
    #[test]
    fn numbering_starts_at_the_given_start_number() {
        let (mut engine, sid, ids) = three_rows(None);
        renumber(&mut engine, Some(sid), RenumberMode::Append, 100);
        assert_eq!(net_of(&engine, sid, ids[0]).as_deref(), Some("100"));
        assert_eq!(net_of(&engine, sid, ids[2]).as_deref(), Some("102"));
    }

    /// Without a sheet id every sheet of the project is numbered in sheet order with numbers unique across the whole project.
    /// シートを指定しない採番はプロジェクトの全シートをシート順に処理し、番号は図面全体で重複しない。
    #[test]
    fn numbering_without_a_sheet_covers_the_whole_project() {
        let mut project = Project::new("t");
        let s1 = project.sheets[0].id;
        let w1 = wire(&[(0.0, 10.0), (20.0, 10.0)], None);
        let (id1, id2) = (w1.id(), Uuid::new_v4());
        project.sheet_mut(s1).unwrap().entities.insert(w1.id(), w1);
        let mut sheet2 = Sheet::new("S2", PaperSize::A3, Orientation::Landscape);
        let s2 = sheet2.id;
        let mut w2 = wire(&[(0.0, 10.0), (20.0, 10.0)], None);
        if let Entity::Wire(w) = &mut w2 {
            w.id = id2;
        }
        sheet2.entities.insert(id2, w2);
        project.sheets.push(sheet2);

        let mut engine = Engine::new(project);
        renumber(&mut engine, None, RenumberMode::Append, 1);
        assert_eq!(net_of(&engine, s1, id1).as_deref(), Some("1"));
        assert_eq!(net_of(&engine, s2, id2).as_deref(), Some("2"), "シートを跨いで一意");
    }

    /// A single wire number can be edited directly, and undo puts the previous value back.
    /// 線番は1本ずつ直接編集でき、undoで以前の値に戻る。
    #[test]
    fn set_wire_numbers_edits_one_wire_and_is_undoable() {
        let (mut engine, sid, ids) = three_rows(None);
        engine
            .execute(Command::SetWireNumbers {
                sheet_id: sid,
                numbers: vec![WireNumber {
                    wire_id: ids[0],
                    number: Some("W7".into()),
                    fixed: None,
                }],
            })
            .unwrap();
        assert_eq!(net_of(&engine, sid, ids[0]).as_deref(), Some("W7"));
        engine.undo().unwrap().unwrap();
        assert_eq!(net_of(&engine, sid, ids[0]), None);
    }

    /// The renumber command is plain JSON ({"type":"renumber_wires","mode":"append","start":1}), so AI agents and the CLI can send it.
    /// 採番コマンドは素のJSON ({"type":"renumber_wires","mode":"append","start":1}) で表現でき、AIやCLIから送れる。
    #[test]
    fn renumber_command_is_plain_json() {
        let cmd: Command =
            serde_json::from_str(r#"{"type":"renumber_wires","mode":"append","start":1}"#).unwrap();
        let Command::RenumberWires {
            sheet_id,
            mode,
            start,
            fixed: _,
            wires: _,
        } = cmd
        else {
            panic!("renumber_wiresとして解釈されない")
        };
        assert_eq!(sheet_id, None, "省略時は全シート");
        assert_eq!(mode, RenumberMode::Append);
        assert_eq!(start, 1);
        let back = serde_json::to_string(&Command::RenumberWires {
            sheet_id: None,
            mode: RenumberMode::Renumber,
            start: 10,
            fixed: Vec::new(),
            wires: Vec::new(),
        })
        .unwrap();
        assert!(back.contains("\"mode\":\"renumber\""), "{back}");
    }

    /// Renumbering wires on a sheet with a connector-to-connector single-line cable numbers the drawn wires 1, 2 with no gap left by the cable's wire-less core nets.
    /// コネクタ同士を結ぶ1本線ケーブルがあるシートで線番を振り直しても、配線は1, 2と飛ばずに番号が付く (配線の無い芯のネットは番号を使わない)。
    #[test]
    fn core_only_nets_take_no_wire_number() {
        let (aux, _) = crate::cable::test_support::aux_sheet();
        let w1 = wire(&[(0.0, 200.0), (20.0, 200.0)], None);
        let w2 = wire(&[(0.0, 210.0), (20.0, 210.0)], None);
        let (id1, id2) = (w1.id(), w2.id());
        let mut all: Vec<Entity> = aux.entities.into_values().collect();
        all.push(w1);
        all.push(w2);
        let (mut engine, sid, _) = engine_with(all);
        renumber(&mut engine, Some(sid), RenumberMode::Renumber, 1);
        assert_eq!(net_of(&engine, sid, id1).as_deref(), Some("1"));
        assert_eq!(net_of(&engine, sid, id2).as_deref(), Some("2"));
    }

    /// A wire between two USB ports carries four contact nets but gets one wire number, and the next wire gets the next number.
    /// 2つの USB ポートの間の配線は接点のネットを4つ運ぶが線番は1つで、次の配線には次の番号が付く。
    #[test]
    fn a_usb_wire_between_two_ports_gets_one_wire_number() {
        use crate::block::port_fixtures::{port_block, USB};
        let hub = Entity::Symbol(port_block("39", 100.0, 100.0, "right", "U3", &USB));
        let dongle = Entity::Symbol(port_block("LTE1", 200.0, 100.0, "left", "P1", &USB));
        // ブロックのピンは外形から 2.5mm 外 (右ピン = x+10、左ピン = x-10)
        let usb = wire(&[(110.0, 100.0), (190.0, 100.0)], None);
        let other = wire(&[(0.0, 150.0), (20.0, 150.0)], None);
        let (mut engine, sheet_id, ids) = engine_with(vec![hub, dongle, usb, other]);
        renumber(&mut engine, Some(sheet_id), RenumberMode::Renumber, 1);
        assert_eq!(net_of(&engine, sheet_id, ids[2]).as_deref(), Some("1"));
        assert_eq!(net_of(&engine, sheet_id, ids[3]).as_deref(), Some("2"));
    }

    /// Terminals joined by a jumper are one net, so automatic numbering gives the wires on both of them the same number.
    /// 渡りでつないだ端子は1つのネットなので、自動採番では両方の端子の配線に同じ線番が入る。
    #[test]
    fn jumpered_terminals_get_one_wire_number() {
        let def = crate::symbol::resolve_symbol("terminal_block_3p").unwrap();
        let tb = SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: "terminal_block_3p".into(),
            at: Point::new(100.0, 50.0),
            rotation: 0,
            mirror: false,
            reference: "TB1".into(),
            value: String::new(),
            attrs: [("jumpers".to_string(), "1-2".to_string())].into_iter().collect(),
        };
        let pins = crate::netlist::pin_positions(&tb, &def);
        let wires: Vec<Entity> = ["1", "2"]
            .iter()
            .map(|no| {
                let at = pins
                    .iter()
                    .filter(|(n, _)| n == no)
                    .map(|(_, p)| *p)
                    .min_by(|p, q| p.x.total_cmp(&q.x))
                    .unwrap();
                wire(&[(at.x - 20.0, at.y), (at.x, at.y)], None)
            })
            .collect();
        let (id1, id2) = (wires[0].id(), wires[1].id());
        let mut all = wires;
        all.push(Entity::Symbol(tb));
        let (mut engine, sid, _) = engine_with(all);
        renumber(&mut engine, Some(sid), RenumberMode::Append, 1);
        assert_eq!(net_of(&engine, sid, id1).as_deref(), Some("1"));
        assert_eq!(net_of(&engine, sid, id2).as_deref(), Some("1"));
        assert_eq!(crate::xref::extract_netlist_project(engine.project()).nets.len(), 1);
    }

    /// When two separate nets carry the same number (for example after a net was cut in two), append mode leaves both as they are.
    /// 別々の2つのネットに同じ番号がある場合 (ネットを2つに分けた後など) も、追い番ではどちらの番号も変わりません。
    #[test]
    fn append_keeps_a_duplicate_number_on_two_nets() {
        let (mut engine, sid, ids) = engine_with(vec![
            wire(&[(0.0, 20.0), (20.0, 20.0)], Some("5")),
            wire(&[(0.0, 10.0), (20.0, 10.0)], Some("5")),
        ]);
        renumber(&mut engine, Some(sid), RenumberMode::Append, 1);
        assert_eq!(numbers_of(&engine, sid, &ids), vec![Some("5".into()), Some("5".into())]);
    }

    /// In renumber mode, a number listed as fixed that is found on two separate nets stays on both.
    /// 振り直しでは、確定する線番に指定した番号が別々の2つのネットにある場合、どちらのネットもその番号のままになります。
    #[test]
    fn renumber_keeps_a_duplicate_fixed_number_on_both_nets() {
        let (engine, sid, _) = engine_with(vec![
            wire(&[(0.0, 20.0), (20.0, 20.0)], Some("5")),
            wire(&[(0.0, 10.0), (20.0, 10.0)], Some("5")),
        ]);
        assert!(preview_renumber(engine.project(), Some(sid), RenumberMode::Renumber, 1, &fixed(&["5"])).is_empty());
    }

    /// The same hand-written name on two separate nets is left as it is.
    /// 別々の2つのネットに付いた同じ手書きの名前は、そのまま残る。
    #[test]
    fn a_hand_written_name_on_two_nets_is_left_alone() {
        let (mut engine, sid, ids) = engine_with(vec![
            wire(&[(0.0, 10.0), (20.0, 10.0)], Some("P24")),
            wire(&[(0.0, 20.0), (20.0, 20.0)], Some("P24")),
        ]);
        renumber(&mut engine, Some(sid), RenumberMode::Append, 1);
        assert_eq!(net_of(&engine, sid, ids[0]).as_deref(), Some("P24"));
        assert_eq!(net_of(&engine, sid, ids[1]).as_deref(), Some("P24"));
    }

    fn fixed(numbers: &[&str]) -> BTreeSet<String> {
        numbers.iter().map(|s| s.to_string()).collect()
    }

    fn numbers_of(engine: &Engine, sid: SheetId, ids: &[EntityId]) -> Vec<Option<String>> {
        ids.iter().map(|id| net_of(engine, sid, *id)).collect()
    }

    /// The renumber preview lists a hand-typed number as changing when it is not on the fixed list.
    /// 確定する線番に入れていない手動の番号は、振り直しのプレビューに「変わる線番」として出る。
    #[test]
    fn preview_lists_a_number_that_is_not_fixed() {
        let (engine, sid, ids) = three_rows(Some("100"));
        let changes = preview_renumber(engine.project(), Some(sid), RenumberMode::Renumber, 1, &fixed(&[]));
        assert!(changes.contains(&WireNumberChange { sheet_id: sid, wire_id: ids[1], old: Some("100".into()), new: "2".into() }));
        assert_eq!(changes.len(), 3);
    }

    /// A fixed number stays on its wire and is not given to any other net.
    /// 確定した線番はその配線に残り、ほかのネットには使われない。
    #[test]
    fn a_fixed_number_is_kept_and_not_reused() {
        let (engine, sid, ids) = three_rows(Some("100"));
        let changes = preview_renumber(engine.project(), Some(sid), RenumberMode::Renumber, 100, &fixed(&["100"]));
        let new: Vec<(EntityId, &str)> = changes.iter().map(|c| (c.wire_id, c.new.as_str())).collect();
        assert_eq!(new, vec![(ids[0], "101"), (ids[2], "102")]);
    }

    /// Previewing a renumber does not change the drawing.
    /// 振り直しのプレビューをしても、図面は変わらない。
    #[test]
    fn preview_changes_nothing() {
        let (engine, sid, ids) = three_rows(Some("100"));
        preview_renumber(engine.project(), None, RenumberMode::Renumber, 1, &fixed(&[]));
        assert_eq!(numbers_of(&engine, sid, &ids), vec![None, Some("100".into()), None]);
    }

    /// Applying the previewed changes writes exactly the numbers the preview showed.
    /// プレビューの内容を反映すると、プレビューに出たとおりの線番が書き込まれる。
    #[test]
    fn applying_the_preview_writes_the_previewed_numbers() {
        let (mut engine, sid, ids) = three_rows(Some("100"));
        let changes = preview_renumber(engine.project(), None, RenumberMode::Renumber, 100, &fixed(&["100"]));
        for command in changes_to_commands(&changes) {
            engine.execute(command).unwrap();
        }
        assert_eq!(
            numbers_of(&engine, sid, &ids),
            vec![Some("101".into()), Some("100".into()), Some("102".into())]
        );
    }

    /// With no fixed numbers the preview gives the same result as actually renumbering.
    /// 確定する線番が無ければ、プレビューは実際の振り直しと同じ結果になる。
    #[test]
    fn preview_without_fixed_numbers_matches_renumbering() {
        for mode in [RenumberMode::Append, RenumberMode::Renumber] {
            let (engine, sid, ids) = three_rows(Some("2"));
            let changes = preview_renumber(engine.project(), None, mode, 1, &fixed(&[]));
            let mut applied = Engine::new(engine.project().clone());
            for command in changes_to_commands(&changes) {
                applied.execute(command).unwrap();
            }
            let mut renumbered = Engine::new(engine.project().clone());
            renumber(&mut renumbered, None, mode, 1);
            assert_eq!(numbers_of(&applied, sid, &ids), numbers_of(&renumbered, sid, &ids));
        }
    }

    /// Numbering the whole project leaves the wires on a layout-comparison copy sheet untouched.
    /// 図面全体の採番では、配置比較用の複製シートの配線は変わらない。
    #[test]
    fn numbering_the_project_skips_layout_comparison_copies() {
        let (engine, s1, ids) = three_rows(None);
        let mut project = engine.project().clone();
        let mut copy = Sheet::new("案1", PaperSize::A3, Orientation::Landscape);
        copy.variant_of = Some(s1);
        let extra = wire(&[(0.0, 10.0), (20.0, 10.0)], None);
        let (copy_id, extra_id) = (copy.id, extra.id());
        copy.entities.insert(extra_id, extra);
        project.sheets.push(copy);
        let mut engine = Engine::new(project);
        renumber(&mut engine, None, RenumberMode::Append, 1);
        assert_eq!(net_of(&engine, s1, ids[0]).as_deref(), Some("1"));
        assert_eq!(net_of(&engine, copy_id, extra_id), None);
    }

    /// In append mode, a net numbered 5 keeps its number even when another net on the sheet is labelled 5; the labelled net gets the next free number.
    /// 追い番では、ラベル名が5のネットが別にあっても、線番5のネットの番号は変わりません。ラベルのネットには空いている次の番号が付きます。
    #[test]
    fn append_keeps_a_number_that_is_the_label_of_another_net() {
        let label = Entity::NetLabel(NetLabel {
            id: Uuid::new_v4(),
            at: Point::new(0.0, 20.0),
            name: "5".into(),
            rotation: 0,
            attrs: Default::default(),
        });
        let (mut engine, sid, ids) = engine_with(vec![
            wire(&[(0.0, 10.0), (20.0, 10.0)], Some("5")),
            wire(&[(0.0, 20.0), (20.0, 20.0)], None),
            label,
        ]);
        renumber(&mut engine, Some(sid), RenumberMode::Append, 1);
        assert_eq!(numbers_of(&engine, sid, &ids[..2]), vec![Some("5".into()), Some("1".into())]);
    }

    /// 端子台 TB1 (端子1と2を渡りでつなぐ) と、端子ごとの左側の配線。3本目は端子2の配線の先につながる。
    fn jumpered(first: Option<&str>, second: Option<&str>, third: Option<Option<&str>>) -> (Engine, SheetId, Vec<EntityId>) {
        let def = crate::symbol::resolve_symbol("terminal_block_3p").unwrap();
        let tb = SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: "terminal_block_3p".into(),
            at: Point::new(100.0, 50.0),
            rotation: 0,
            mirror: false,
            reference: "TB1".into(),
            value: String::new(),
            attrs: [("jumpers".to_string(), "1-2".to_string())].into_iter().collect(),
        };
        let pins = crate::netlist::pin_positions(&tb, &def);
        let left = |no: &str| {
            pins.iter().filter(|(n, _)| n == no).map(|(_, p)| *p).min_by(|p, q| p.x.total_cmp(&q.x)).unwrap()
        };
        let (a, b) = (left("1"), left("2"));
        let mut wires = vec![
            wire(&[(a.x - 20.0, a.y), (a.x, a.y)], first),
            wire(&[(b.x - 20.0, b.y), (b.x, b.y)], second),
        ];
        if let Some(net) = third {
            wires.push(wire(&[(b.x - 20.0, b.y), (b.x - 20.0, b.y + 30.0)], net));
        }
        let ids: Vec<EntityId> = wires.iter().map(|e| e.id()).collect();
        wires.push(Entity::Symbol(tb));
        let (engine, sid, _) = engine_with(wires);
        (engine, sid, ids)
    }

    fn some(numbers: &[&str]) -> Vec<Option<String>> {
        numbers.iter().map(|n| (!n.is_empty()).then(|| n.to_string())).collect()
    }

    /// In append mode, wires numbered 5 and 6 keep their own numbers even when a jumper joins them into one net.
    /// 追い番では、渡りで1つのネットになった線番5と6の配線は、どちらも番号が変わりません。
    #[test]
    fn append_keeps_both_numbers_of_a_jumpered_net() {
        let (mut engine, sid, ids) = jumpered(Some("5"), Some("6"), None);
        renumber(&mut engine, Some(sid), RenumberMode::Append, 1);
        assert_eq!(numbers_of(&engine, sid, &ids), some(&["5", "6"]));
    }

    /// In a net with two numbers, an unnumbered wire gets the number of the wires it is directly connected to, not across the jumper.
    /// 番号が2種類あるネットの番号の無い配線には、渡りを越えずに直接つながる配線の番号が付きます。
    #[test]
    fn append_gives_a_wire_the_number_of_its_own_side_of_a_jumper() {
        let (mut engine, sid, ids) = jumpered(Some("5"), Some("6"), Some(None));
        renumber(&mut engine, Some(sid), RenumberMode::Append, 1);
        assert_eq!(numbers_of(&engine, sid, &ids), some(&["5", "6", "6"]));
    }

    /// An unnumbered wire whose own side of the jumper has no number stays unnumbered when the net has two numbers.
    /// 番号が2種類あるネットで、渡りを越えずにつながる配線に番号が無い配線は、番号が無いままになります。
    #[test]
    fn append_leaves_a_wire_empty_when_its_side_has_no_number() {
        let (mut engine, sid, ids) = jumpered(None, Some("5"), Some(Some("6")));
        renumber(&mut engine, Some(sid), RenumberMode::Append, 1);
        assert_eq!(numbers_of(&engine, sid, &ids), some(&["", "5", "6"]));
    }

    /// In append mode, wires numbered 5 and 6 that meet at a junction keep their numbers, and an unnumbered wire touching both stays empty.
    /// 追い番では、接続点で出会う線番5と6の配線は番号が変わらず、両方につながる番号の無い配線は空のままになります。
    #[test]
    fn append_leaves_an_ambiguous_wire_at_a_junction_empty() {
        let junction = Entity::Junction(Junction { id: Uuid::new_v4(), at: Point::new(20.0, 10.0) });
        let (mut engine, sid, ids) = engine_with(vec![
            wire(&[(0.0, 10.0), (20.0, 10.0)], Some("5")),
            wire(&[(20.0, 10.0), (40.0, 10.0)], Some("6")),
            wire(&[(20.0, 10.0), (20.0, 30.0)], None),
            junction,
        ]);
        renumber(&mut engine, Some(sid), RenumberMode::Append, 1);
        assert_eq!(numbers_of(&engine, sid, &ids[..3]), some(&["5", "6", ""]));
    }

    /// In append mode, a number printed on a wire of a labelled net is not given to another net.
    /// 追い番では、ネットラベルが付いたネットの配線に書いた番号は、ほかのネットには使いません。
    #[test]
    fn append_does_not_reuse_a_number_printed_on_a_labelled_net() {
        let label = Entity::NetLabel(NetLabel {
            id: Uuid::new_v4(),
            at: Point::new(0.0, 20.0),
            name: "P24".into(),
            rotation: 0,
            attrs: Default::default(),
        });
        let (mut engine, sid, ids) = engine_with(vec![
            wire(&[(0.0, 10.0), (20.0, 10.0)], None),
            wire(&[(0.0, 20.0), (20.0, 20.0)], Some("1")),
            label,
        ]);
        renumber(&mut engine, Some(sid), RenumberMode::Append, 1);
        assert_eq!(numbers_of(&engine, sid, &ids[..2]), some(&["2", "1"]));
    }

    /// Renumber mode gives all wires of a jumpered net one new number, even when they carried 5 and 6.
    /// 振り直しでは、線番5と6だった渡りのネットの配線すべてに、同じ新しい番号が付きます。
    #[test]
    fn renumber_gives_a_jumpered_net_one_new_number() {
        let (mut engine, sid, ids) = jumpered(Some("5"), Some("6"), None);
        renumber(&mut engine, Some(sid), RenumberMode::Renumber, 1);
        assert_eq!(numbers_of(&engine, sid, &ids), some(&["1", "1"]));
    }

    /// Undo after an append numbering of a net with two numbers puts every wire back as it was.
    /// 番号が2種類あるネットの追い番を元に戻すと、すべての配線が実行前の状態に戻ります。
    #[test]
    fn undo_restores_a_net_with_two_numbers() {
        let (mut engine, sid, ids) = jumpered(Some("5"), Some("6"), Some(None));
        renumber(&mut engine, Some(sid), RenumberMode::Append, 1);
        engine.undo().unwrap().unwrap();
        assert_eq!(numbers_of(&engine, sid, &ids), some(&["5", "6", ""]));
    }

    /// The append preview lists only the wire that gets a number, never a wire that already has one.
    /// 追い番のプレビューには番号が付く配線だけが出て、番号のある配線は出ません。
    #[test]
    fn append_preview_never_lists_a_numbered_wire() {
        let (engine, sid, ids) = jumpered(Some("5"), Some("6"), Some(None));
        let changes = preview_renumber(engine.project(), Some(sid), RenumberMode::Append, 1, &fixed(&[]));
        assert_eq!(changes, vec![WireNumberChange { sheet_id: sid, wire_id: ids[2], old: None, new: "6".into() }]);
    }

    /// The list of conflicts names each sheet and the numbers that meet in one net.
    /// 食い違いの一覧には、シートと、1つのネットで出会っている番号が出ます。
    #[test]
    fn conflicting_numbers_are_listed_per_sheet() {
        let (engine, sid, ids) = jumpered(Some("6"), Some("5"), None);
        let found = renumber_conflicts(engine.project(), None);
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].sheet_id, &found[0].conflicts[0].numbers), (sid, &vec!["5".to_string(), "6".to_string()]));
        assert_eq!(found[0].conflicts[0].wire_ids.len(), ids.len());
    }

    /// A drawing whose nets each carry one number has no conflicts to report.
    /// どのネットの番号も1種類の図面では、食い違いは出ません。
    #[test]
    fn a_clean_drawing_has_no_conflicts() {
        let (engine, sid, _) = jumpered(Some("5"), Some("5"), None);
        assert!(renumber_conflicts(engine.project(), Some(sid)).is_empty());
    }

    /// Asking for the conflicts of a sheet that does not exist gives an empty list.
    /// 存在しないシートの食い違いを調べると、空の一覧になります。
    #[test]
    fn conflicts_of_an_unknown_sheet_are_empty() {
        let (engine, _, _) = jumpered(Some("5"), Some("6"), None);
        assert!(renumber_conflicts(engine.project(), Some(Uuid::new_v4())).is_empty());
    }

    /// 2枚のシートに線番の無い横線を3本ずつ置き、1枚目に`first`の線番を書いた図面。
    fn two_sheets(first: [&str; 3]) -> (Engine, SheetId, SheetId, Vec<EntityId>) {
        let (engine, s1, _) = engine_with(vec![
            wire(&[(0.0, 10.0), (20.0, 10.0)], Some(first[0])),
            wire(&[(0.0, 20.0), (20.0, 20.0)], Some(first[1])),
            wire(&[(0.0, 30.0), (20.0, 30.0)], Some(first[2])),
        ]);
        let mut project = engine.project().clone();
        let mut second = Sheet::new("2", PaperSize::A3, Orientation::Landscape);
        let mut ids = Vec::new();
        for y in [10.0, 20.0, 30.0] {
            let e = wire(&[(0.0, y), (20.0, y)], None);
            ids.push(e.id());
            second.entities.insert(e.id(), e);
        }
        let s2 = second.id;
        project.sheets.push(second);
        (Engine::new(project), s1, s2, ids)
    }

    /// Previewing one sheet skips the numbers used on the other sheets.
    /// 1枚のシートだけのプレビューでは、ほかのシートで使っている番号を避けた番号が出ます。
    #[test]
    fn preview_of_one_sheet_skips_numbers_used_on_other_sheets() {
        for mode in [RenumberMode::Append, RenumberMode::Renumber] {
            let (engine, _, s2, ids) = two_sheets(["1", "2", "4"]);
            let changes = preview_renumber(engine.project(), Some(s2), mode, 1, &fixed(&[]));
            let new: Vec<(EntityId, &str)> = changes.iter().map(|c| (c.wire_id, c.new.as_str())).collect();
            assert_eq!(new, vec![(ids[0], "3"), (ids[1], "5"), (ids[2], "6")], "{mode:?}");
        }
    }

    /// Applying the preview of one sheet gives the same drawing as actually numbering that sheet.
    /// 1枚のシートのプレビューを反映した図面は、そのシートを実際に採番した図面と同じになります。
    #[test]
    fn preview_of_one_sheet_matches_numbering_that_sheet() {
        for mode in [RenumberMode::Append, RenumberMode::Renumber] {
            let (engine, s1, s2, _) = two_sheets(["1", "P24", "4"]);
            for target in [s1, s2] {
                let mut applied = Engine::new(engine.project().clone());
                for command in changes_to_commands(&preview_renumber(engine.project(), Some(target), mode, 1, &fixed(&[]))) {
                    applied.execute(command).unwrap();
                }
                let mut numbered = Engine::new(engine.project().clone());
                renumber(&mut numbered, Some(target), mode, 1);
                assert_eq!(
                    serde_json::to_value(&applied.project().sheets).unwrap(),
                    serde_json::to_value(&numbered.project().sheets).unwrap(),
                    "{mode:?}"
                );
            }
        }
    }

    /// Previewing a sheet does not avoid the numbers on its own layout-comparison copy, which is the same circuit.
    /// シートのプレビューでは、同じ回路である配置比較用の複製シートの番号は避けません。
    #[test]
    fn preview_of_one_sheet_ignores_its_own_layout_copy() {
        let (engine, s1, s2, ids) = two_sheets(["1", "2", "3"]);
        let mut project = engine.project().clone();
        project.sheet_mut(s1).unwrap().variant_of = Some(s2);
        let changes = preview_renumber(&project, Some(s2), RenumberMode::Append, 1, &fixed(&[]));
        assert_eq!(changes.iter().map(|c| (c.wire_id, c.new.as_str())).collect::<Vec<_>>(), vec![(ids[0], "1"), (ids[1], "2"), (ids[2], "3")]);
    }

    /// Previewing a sheet that does not exist gives an empty list.
    /// 存在しないシートのプレビューは、空の一覧になります。
    #[test]
    fn preview_of_an_unknown_sheet_is_empty() {
        let (engine, _, _, _) = two_sheets(["1", "2", "3"]);
        assert!(preview_renumber(engine.project(), Some(Uuid::new_v4()), RenumberMode::Append, 1, &fixed(&[])).is_empty());
    }
}

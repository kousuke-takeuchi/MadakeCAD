//! 接続ごとの線番 (線番の書式の単位が [`NumberingScope::Connection`] のとき)。
//!
//! 番号は接続のデータ ([`crate::connection_content::ConnectionData::number`]) が持つ。ネットの配線は、ネットの接続
//! すべてが同じ1つの番号を持つときだけその番号を指し、それ以外は指さない (番号は接続の表から描く)。
//! 接続を持たないネット (端子に届かない配線だけ) は、ネットごとに番号を付ける。
//!
//! 図面と帳票が同じ番号を出すように、接続の番号は1か所 ([`current`]) で決める:
//! 1. その接続だけの区間の配線が指す番号 (採番のあとで配線に直接書いた番号)
//! 2. 接続のデータの番号
//! 3. どの接続もデータの番号を持たないネットでは、配線の番号 (書式を保存しただけでは、図面は変わらない)
//!
//! 書式の単位をネットに戻しても、次に採番するか番号を入力するまで、接続の番号を使い続ける ([`push_down`])。

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use crate::command::{Command, PatchOp};
use crate::connection::{Conductor, Connection, ConnectionTable};
use crate::connection_content::{ConnectionData, ConnectionKey};
use crate::geometry::Point;
use crate::model::{Entity, EntityId, Project, SheetId, Wire};
use crate::number_table::{Index, Journal, WireKey};
use crate::numbering_rule::{NumberingRule, NumberingScope, Scope, ThroughTerminal};
use crate::wire_no::{Numberer, Plan, RenumberMode, Unit};
use crate::wire_number::{WireNumberEntry, WireNumberId, WireNumberState};
use crate::{CoreError, Result};

/// 番号を付ける対象を、接続ごとにする書式か。整えバリアントのシートは、そのシートの中だけをネットごとに扱う。
pub(crate) fn per_connection(project: &Project, sheet_id: Option<SheetId>) -> bool {
    project.wire_numbering.scope == NumberingScope::Connection
        && !sheet_id.and_then(|id| project.sheet(id)).is_some_and(|s| s.is_variant())
}

fn numbered(c: &Connection) -> bool {
    matches!(c.conductor, Conductor::Wire | Conductor::Core)
}

fn wire<'a>(project: &'a Project, key: WireKey) -> Option<&'a Wire> {
    match project.sheet(key.0)?.entities.get(&key.1)? {
        Entity::Wire(w) => Some(w),
        _ => None,
    }
}

/// 接続のデータに番号がある図面か。単位をネットに戻した図面にも、次の採番まで残っている。
pub(crate) fn has_numbers(project: &Project) -> bool {
    crate::number_table::connection_numbers(project).any(|id| project.wire_numbers.contains_key(&id))
}

/// 接続1件の今の番号。
#[derive(Clone, Copy, Default)]
struct Current<'a> {
    entry: Option<&'a WireNumberEntry>,
    /// 接続のデータの番号を使っている。
    owned: bool,
    /// 番号を接続の表から描く (その接続だけの区間の配線は、番号を指していない)。
    placed: bool,
}

/// 接続ごとの今の番号と、データの番号を持つ接続のあるまとまり。
fn current<'a>(project: &'a Project, table: &ConnectionTable) -> (Vec<Current<'a>>, HashSet<usize>) {
    let held: Vec<Option<&WireNumberEntry>> = crate::connection_data::assign(project, table)
        .into_iter()
        .map(|h| project.wire_numbers.get(&h?.0.data.number?))
        .collect();
    let nets: HashSet<usize> =
        table.connections.iter().zip(&held).filter(|(c, h)| numbered(c) && h.is_some()).map(|(c, _)| table.net_of(c.ends[0])).collect();
    let list = table
        .connections
        .iter()
        .zip(held)
        .map(|(c, held)| {
            if !numbered(c) {
                return Current::default();
            }
            match (winner(project, &c.data.own_wires), held) {
                (Some(own), held) => Current { entry: Some(own), owned: held.is_some_and(|h| h.id == own.id), placed: false },
                (None, Some(held)) => Current { entry: Some(held), owned: true, placed: true },
                (None, None) if nets.contains(&table.net_of(c.ends[0])) => Current::default(),
                (None, None) => Current { entry: winner(project, &c.data.wires), ..Default::default() },
            }
        })
        .collect();
    (list, nets)
}

/// 配線の集まりが指す番号のうち、勝つもの (状態、発行順)。
fn winner<'a>(project: &'a Project, wires: &[WireKey]) -> Option<&'a WireNumberEntry> {
    wires
        .iter()
        .filter_map(|k| project.wire_numbers.get(&wire(project, *k)?.number?.id))
        .min_by_key(|e| e.rank())
}

/// 代表位置: (シートの順, y, x, 配線かシンボルのid)。
type Anchor = (usize, f64, f64, EntityId);

fn before(a: &Anchor, b: &Anchor) -> std::cmp::Ordering {
    a.0.cmp(&b.0)
        .then_with(|| (a.1, a.2).partial_cmp(&(b.1, b.2)).unwrap_or(std::cmp::Ordering::Equal))
        .then(a.3.cmp(&b.3))
}

/// 番号を付ける接続1件。
struct Item {
    key: ConnectionKey,
    /// 電気的なまとまり。
    net: usize,
    sheets: Vec<SheetId>,
    /// 道の配線。
    wires: Vec<WireKey>,
    /// この接続だけの区間の配線と、同じ端子の間の2本目以降の配線。
    own_wires: Vec<WireKey>,
    /// `own_wires` のうち、同じ端子の間の2本目以降の配線 (同じ番号にする)。
    twins: Vec<WireKey>,
    anchor: Anchor,
    /// 今の番号 ([`current`])。
    entry: Option<WireNumberEntry>,
    /// 接続のデータの番号を使っている。
    owned: bool,
    /// `own_wires` に書いてある、`entry` でない番号。
    losers: Vec<WireNumberEntry>,
    /// 電源・接地の名前 (採番は番号を付けない)。
    supply_name: Option<String>,
}

struct View {
    /// 接続 (読み順)。
    items: Vec<Item>,
    /// まとまりごとの、ネットの配線すべて。
    net_wires: BTreeMap<usize, Vec<WireKey>>,
    /// 接続の無いネット。
    open: Vec<Unit>,
}

/// 端子で番号を変えない書式 (接続ごとでは、接続がすでに端子で分かれる)。
fn whole_nets(rule: &NumberingRule) -> NumberingRule {
    NumberingRule { through_terminal: ThroughTerminal::Keep, ..rule.clone() }
}

fn view(project: &Project, table: &ConnectionTable, units: Vec<Unit>) -> View {
    let order: HashMap<SheetId, usize> = project.real_sheets().enumerate().map(|(i, s)| (s.id, i)).collect();
    let mut unit_of: HashMap<WireKey, usize> = HashMap::new();
    for (n, unit) in units.iter().enumerate() {
        unit_of.extend(unit.wires.iter().map(|w| (*w, n)));
    }
    let held = crate::connection_data::assign(project, table);
    let (now, kept) = current(project, table);
    // 接続の鍵。同じ端子を2か所に描いた図面では、同じ端子の間の接続が2件あり得るので、鍵を分ける
    let mut keys: HashSet<ConnectionKey> = held.iter().flatten().map(|(e, _)| e.key.clone()).collect();
    let mut twins: HashMap<[usize; 2], Vec<WireKey>> = HashMap::new();
    for open in &table.open {
        if let Some(ends) = open.parallel(&table.ends) {
            twins.entry(ends).or_default().extend(&open.data.wires);
        }
    }
    let on_path: HashSet<WireKey> = match twins.is_empty() {
        true => HashSet::new(),
        false => table.connections.iter().flat_map(|c| c.data.wires.iter().copied()).collect(),
    };
    let mut items = Vec::new();
    let mut net_units: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
    for (i, c) in table.connections.iter().enumerate() {
        if !numbered(c) {
            continue;
        }
        let net = table.net_of(c.ends[0]);
        let units_here: BTreeSet<usize> = c.data.wires.iter().filter_map(|w| unit_of.get(w)).copied().collect();
        net_units.entry(net).or_default().extend(units_here.iter().copied());
        let key = held[i].map(|(e, _)| e.key.clone()).unwrap_or_else(|| {
            let [a, b] = c.ends.map(|e| &table.ends[e].refs);
            let mut free = a.iter().flat_map(|a| b.iter().map(move |b| (a.clone(), b.clone()))).map(|(a, b)| match a <= b {
                true => ConnectionKey { a, b },
                false => ConnectionKey { a: b, b: a },
            });
            let first = free.next().expect("端点には鍵が1つ以上ある");
            let key = if keys.contains(&first) { free.find(|k| !keys.contains(k)).unwrap_or(first) } else { first };
            keys.insert(key.clone());
            key
        });
        let same = |e: &[usize; 2]| *e == c.ends || *e == [c.ends[1], c.ends[0]];
        let twins: Vec<WireKey> =
            twins.iter().filter(|(e, _)| same(e)).flat_map(|(_, w)| w).copied().filter(|w| !on_path.contains(w)).collect();
        let own_wires: Vec<WireKey> = c.data.own_wires.iter().chain(&twins).copied().collect();
        let Current { entry, owned, .. } = now[i];
        let written: BTreeMap<_, &WireNumberEntry> = own_wires
            .iter()
            .filter_map(|k| project.wire_numbers.get(&wire(project, *k)?.number?.id))
            .filter(|e| Some(e.id) != entry.map(|e| e.id))
            .map(|e| (e.rank(), e))
            .collect();
        let losers = written.into_values().cloned().collect();
        let points = c.data.pieces.iter().filter_map(|(s, w, a, b)| {
            let at = order.get(s)?;
            Some([(*at, a.y, a.x, *w), (*at, b.y, b.x, *w)])
        });
        let anchor = points.flatten().min_by(before).unwrap_or_else(|| {
            let end = &table.ends[c.ends[0]];
            let sheet = table.sheets.get(end.sheet).and_then(|s| order.get(s)).copied().unwrap_or(usize::MAX);
            (sheet, end.pos.y, end.pos.x, end.entity)
        });
        let mut sheets: Vec<SheetId> = c.data.wires.iter().map(|w| w.0).collect();
        sheets.extend(c.ends.iter().filter_map(|&e| table.sheets.get(table.ends[e].sheet)));
        sheets.sort();
        sheets.dedup();
        items.push(Item {
            key,
            net,
            sheets,
            wires: c.data.wires.clone(),
            own_wires,
            twins,
            anchor,
            entry: entry.cloned(),
            owned,
            losers,
            supply_name: units_here
                .iter()
                .find_map(|&n| units[n].supply_name.clone())
                .or_else(|| Some(c.data.net_name.clone()).filter(|n| crate::supply_net::is_supply_name(n))),
        });
    }
    // 接続ごとの番号がまだ無いまとまりでは、番号の無い配線も同じまとまりの番号を使う (帳票の表示と同じ)
    let net_wires: BTreeMap<usize, Vec<WireKey>> = net_units
        .iter()
        .map(|(net, list)| (*net, list.iter().flat_map(|&n| units[n].wires.iter().copied()).collect()))
        .collect();
    for item in &mut items {
        if item.entry.is_none() && !kept.contains(&item.net) {
            item.entry = winner(project, &net_wires[&item.net]).cloned();
        }
    }
    items.sort_by(|a, b| before(&a.anchor, &b.anchor));
    let used: HashSet<usize> = net_units.values().flatten().copied().collect();
    let open = units.into_iter().enumerate().filter(|(n, _)| !used.contains(n)).map(|(_, u)| u).collect();
    View { items, net_wires, open }
}

fn units_of<'a>(project: &'a Project, rule: &'a NumberingRule, fixed: &BTreeSet<String>) -> (Plan<'a>, Vec<Unit>) {
    let mut plan = Plan::new(project, None, RenumberMode::Append, fixed);
    plan.use_rule(rule);
    let units = plan.units();
    (plan, units)
}

/// 決まった番号: 接続の番号 → 接続、ネットの番号 → 配線。
#[derive(Default)]
struct Decided {
    /// `View::items` の番号 → 番号 (None は消す)。
    connections: BTreeMap<usize, Option<WireNumberEntry>>,
    /// 接続の無いネットの配線と番号。
    open: Vec<(Vec<WireKey>, WireNumberEntry)>,
    /// 書いてある番号が2つ以上あり、どれも変えられない接続。配線の番号をそのまま残す。
    frozen: HashSet<usize>,
}

struct Target<'a> {
    sheet: Option<SheetId>,
    picked: HashSet<EntityId>,
    mode: RenumberMode,
    fixed: &'a BTreeSet<String>,
}

impl Target<'_> {
    fn wants(&self, sheets: &[SheetId], wires: &[WireKey]) -> bool {
        self.sheet.is_none_or(|s| sheets.contains(&s))
            && (self.picked.is_empty() || wires.iter().any(|w| self.picked.contains(&w.1)))
    }

    /// 今の番号を持ち続けるか。自動の番号は「未採番のみ」で、最初に持つ1件だけが残す。
    fn keeps(&self, entry: &WireNumberEntry, first: bool) -> bool {
        self.fixed.contains(&entry.text)
            || match entry.state {
                WireNumberState::Issued => true,
                WireNumberState::Manual => self.mode != RenumberMode::Renumber,
                WireNumberState::Auto => self.mode == RenumberMode::Append && first,
            }
    }
}

/// 採番の結果を決める。図面は変えない。
fn decide(project: &Project, table: &ConnectionTable, plan: &Plan, view: &View, target: &Target, start: u32) -> Decided {
    let rule = &project.wire_numbering;
    let owned: HashSet<WireNumberId> = view.items.iter().filter(|i| i.owned).filter_map(|i| Some(i.entry.as_ref()?.id)).collect();
    let mut claimed = HashSet::new();
    // 接続の無くなったデータの手動と確定の番号は、つなぎ直すと戻るので、ほかに使わない
    let mut reserved = target.fixed.clone();
    let orphans = crate::connection_data::all_orphans(project, table);
    let orphans = orphans.into_iter().filter_map(|e| project.wire_numbers.get(&e.data.number?));
    reserved.extend(orphans.filter(|e| e.state != WireNumberState::Auto).map(|e| e.text.clone()));
    let mut numberer = Numberer::new(rule, start, reserved);
    let mut waiting: Vec<usize> = Vec::new();
    let mut out = Decided::default();
    for (n, item) in view.items.iter().enumerate() {
        let wanted = item.supply_name.is_none() && target.wants(&item.sheets, &item.wires);
        // 対象の外の接続が先に使う自動の番号も、2件目からは振り直す
        let first = item.entry.as_ref().is_some_and(|e| (item.owned || !owned.contains(&e.id)) && claimed.insert(e.id));
        let keep = item.entry.as_ref().filter(|e| !wanted || target.keeps(e, first));
        if item.losers.iter().any(|e| !wanted || target.keeps(e, false)) {
            out.frozen.insert(n);
            for (sheet, e) in item.sheets.iter().flat_map(|s| item.losers.iter().map(move |e| (s, e))) {
                numberer.reserve(*sheet, &e.text);
            }
        }
        if let Some(e) = keep {
            for sheet in &item.sheets {
                numberer.reserve(*sheet, &e.text);
            }
        }
        if wanted {
            match keep {
                Some(e) => {
                    out.connections.insert(n, Some(e.clone()));
                }
                None => waiting.push(n),
            }
        }
    }
    // 接続の無いネット
    let mut open_waiting = Vec::new();
    for (n, unit) in view.open.iter().enumerate() {
        let sheets: Vec<SheetId> = unit.wires.iter().map(|w| w.0).collect::<BTreeSet<_>>().into_iter().collect();
        let wanted = !unit.supply && target.wants(&sheets, &unit.wires);
        match winner(project, &unit.wires).filter(|e| !wanted || target.keeps(e, true)) {
            Some(e) => {
                for sheet in &sheets {
                    numberer.reserve(*sheet, &e.text);
                }
            }
            None if wanted => open_waiting.push(n),
            None => {}
        }
    }
    for sheet in project.real_sheets() {
        for entity in sheet.entities.values() {
            if let Entity::NetLabel(l) = entity {
                numberer.reserve(sheet.id, l.name.trim());
            }
        }
    }
    let mut seq = crate::number_table::next_seq(project);
    let mut new_entry = |first: Option<EntityId>, text: String| {
        let id = crate::number_table::new_id(first, &text, seq);
        let entry = WireNumberEntry { id, text, state: WireNumberState::Auto, seq };
        seq = seq.saturating_add(1);
        entry
    };
    // 接続と接続の無いネットを、合わせて読み順に発行する
    let mut queue: Vec<(Anchor, bool, usize)> = waiting.iter().map(|&n| (view.items[n].anchor, false, n)).collect();
    queue.extend(open_waiting.iter().map(|&n| (plan.anchor(&view.open[n].wires, target.sheet), true, n)));
    queue.sort_by(|a, b| before(&a.0, &b.0));
    for (anchor, open, n) in queue {
        let (sheet, number, zone) = plan.address(anchor);
        let wires = if open { &view.open[n].wires } else { &view.items[n].wires };
        let sheets = if open {
            wires.iter().map(|w| w.0).collect::<BTreeSet<_>>().into_iter().collect()
        } else {
            view.items[n].sheets.clone()
        };
        let text = numberer.issue(sheet.id, &sheets, (number, &zone), plan.potential(wires));
        let first = wires.first().map(|w| w.1).or(Some(anchor.3));
        let entry = new_entry(first, text);
        if open {
            out.open.push((wires.clone(), entry));
        } else {
            out.connections.insert(n, Some(entry));
        }
    }
    out
}

/// 決まった番号を書く。対象の接続があるまとまりは、すべての接続に今の番号を持たせてから、ネットの配線を揃える。
fn write(project: &mut Project, view: &View, decided: Decided) -> (Vec<PatchOp>, Vec<Command>) {
    let mut journal = Journal::default();
    let mut index = Index::all(project);
    let nets: BTreeSet<usize> = decided.connections.keys().map(|&n| view.items[n].net).collect();
    let mut previous = Vec::new();
    let mut uniform: BTreeMap<usize, Vec<Option<WireNumberId>>> = BTreeMap::new();
    let mut entries: BTreeMap<WireNumberId, WireNumberEntry> = BTreeMap::new();
    for (n, item) in view.items.iter().enumerate().filter(|(_, i)| nets.contains(&i.net)) {
        let entry = decided.connections.get(&n).cloned().unwrap_or_else(|| item.entry.clone());
        uniform.entry(item.net).or_default().push(entry.as_ref().map(|e| e.id));
        if let Some(e) = &entry {
            entries.insert(e.id, e.clone());
        }
        let data = crate::connection_data::get(project, &item.key).cloned().unwrap_or_default();
        let data = ConnectionData { number: entry.map(|e| e.id), ..data };
        previous.extend(crate::connection_data::put(project, &item.key, Some(data)));
    }
    for (id, entry) in &entries {
        if project.wire_numbers.get(id) != Some(entry) {
            journal.set_entry(project, *id, Some(entry.clone()));
        }
    }
    // 消してはいけない番号のある配線: 直せない食い違いのある接続の配線と、接続に載らない配線の手動・確定の番号
    let mut left: HashSet<WireKey> = decided.frozen.iter().flat_map(|&n| view.items[n].own_wires.iter().copied()).collect();
    let on_path: HashSet<WireKey> = view.items.iter().flat_map(|i| i.wires.iter().chain(&i.own_wires)).copied().collect();
    for (net, ids) in uniform {
        let one = ids.first().copied().flatten().filter(|id| ids.iter().all(|i| *i == Some(*id)));
        let entry = one.and_then(|id| entries.get(&id));
        for key in &view.net_wires[&net] {
            let written = wire(project, *key).and_then(|w| project.wire_numbers.get(&w.number?.id));
            if written.is_some_and(|e| e.state != WireNumberState::Auto && !on_path.contains(key) && !ids.contains(&Some(e.id))) {
                left.insert(*key);
            }
            if !left.contains(key) {
                index.point(project, &mut journal, *key, entry);
            }
        }
    }
    for (n, item) in view.items.iter().enumerate().filter(|(_, i)| nets.contains(&i.net) && !i.twins.is_empty()) {
        let entry = decided.connections.get(&n).cloned().unwrap_or_else(|| item.entry.clone());
        for key in item.twins.iter().filter(|k| !left.contains(k)) {
            index.point(project, &mut journal, *key, entry.as_ref());
        }
    }
    for (wires, entry) in &decided.open {
        journal.set_entry(project, entry.id, Some(entry.clone()));
        for key in wires {
            index.point(project, &mut journal, *key, Some(entry));
        }
    }
    let (mut ops, mut inverse) = journal.finish(project);
    ops.extend(crate::connection_data::ops(project, !previous.is_empty()));
    inverse.extend(crate::connection_data::restore_command(previous));
    (ops, inverse)
}

/// 接続が無くなった記録の、自動の番号を消す。番号のほかに内容の無い記録は、記録ごと消す。
fn drop_stale(project: &mut Project, table: &ConnectionTable) -> (Vec<PatchOp>, Vec<Command>) {
    let state = |id| project.wire_numbers.get(&id).map(|e| e.state);
    let stale: Vec<(ConnectionKey, ConnectionData)> = crate::connection_data::all_orphans(project, table)
        .into_iter()
        .filter(|e| e.data.number.is_some_and(|id| state(id).is_none_or(|s| s == WireNumberState::Auto)))
        .map(|e| (e.key.clone(), ConnectionData { number: None, ..e.data.clone() }))
        .collect();
    let previous: Vec<_> =
        stale.into_iter().filter_map(|(key, data)| crate::connection_data::put(project, &key, Some(data))).collect();
    (crate::connection_data::ops(project, !previous.is_empty()), crate::connection_data::restore_command(previous))
}

/// どの配線も接続も指さなくなった番号を消す。
pub(crate) fn drop_unused(project: &mut Project) -> (Vec<PatchOp>, Vec<Command>) {
    let used: HashSet<WireNumberId> = project
        .sheets
        .iter()
        .flat_map(|s| s.entities.values())
        .filter_map(|e| match e {
            Entity::Wire(w) => Some(w.number?.id),
            _ => None,
        })
        .chain(crate::number_table::connection_numbers(project))
        .collect();
    let unused: Vec<WireNumberId> = project.wire_numbers.keys().copied().filter(|id| !used.contains(id)).collect();
    let mut journal = Journal::default();
    for id in unused {
        journal.set_entry(project, id, None);
    }
    journal.finish(project)
}

/// 接続ごとの [`Command::RenumberWires`]。変わった番号 (前, 後) も返す。
pub(crate) fn renumber(
    project: &mut Project,
    sheet_id: Option<SheetId>,
    wires: &[EntityId],
    mode: RenumberMode,
    start: u32,
    fixed: &BTreeSet<String>,
) -> (Vec<PatchOp>, Vec<Command>, Vec<(String, String)>) {
    let table = crate::connection::connection_table(project);
    let fixed: BTreeSet<String> = fixed.iter().map(|f| f.trim().to_string()).collect();
    let rule = whole_nets(&project.wire_numbering);
    let (view, decided) = {
        let (plan, units) = units_of(project, &rule, &fixed);
        let view = view(project, &table, units);
        let target = Target { sheet: sheet_id, picked: wires.iter().copied().collect(), mode, fixed: &fixed };
        let decided = decide(project, &table, &plan, &view, &target, start);
        (view, decided)
    };
    let changed: Vec<(String, String)> = decided
        .connections
        .iter()
        .filter_map(|(&n, e)| Some((view.items[n].entry.as_ref()?.text.clone(), e.as_ref()?.text.clone())))
        .filter(|(old, new)| old != new)
        .collect();
    let (mut ops, mut inverse) = write(project, &view, decided);
    for (more, back) in [drop_stale(project, &table), drop_unused(project)] {
        ops.extend(more);
        inverse.splice(0..0, back);
    }
    (ops, inverse, changed)
}

/// 接続ごとの [`Command::SetWireNumber`]: `anchors` の配線を通る接続に、1つの番号を付ける。
/// 接続の無い配線なら None (ネットごとに付ける)。
pub(crate) fn set_number(
    project: &mut Project,
    anchors: &[EntityId],
    text: &str,
    state: Option<WireNumberState>,
    allow_duplicate: bool,
    change_issued: bool,
) -> Result<Option<(Vec<PatchOp>, Vec<Command>)>> {
    let invalid = |m: String| Err(CoreError::InvalidCommand(m));
    let table = crate::connection::connection_table(project);
    let rule = whole_nets(&project.wire_numbering);
    let none = BTreeSet::new();
    let view = {
        let (_, units) = units_of(project, &rule, &none);
        view(project, &table, units)
    };
    // 配線を区間に持つ接続。無ければ、その配線を通る接続
    let of_anchor = |id: &EntityId| -> Vec<usize> {
        let holding = |list: fn(&Item) -> &[WireKey]| -> Vec<usize> {
            (0..view.items.len()).filter(|&n| list(&view.items[n]).iter().any(|w| w.1 == *id)).collect()
        };
        let own = holding(|i| &i.own_wires);
        if own.is_empty() { holding(|i| &i.wires) } else { own }
    };
    let found: Vec<Vec<usize>> = anchors.iter().map(of_anchor).collect();
    let chosen: Vec<usize> = found.iter().flatten().copied().collect::<BTreeSet<_>>().into_iter().collect();
    for (id, _) in anchors.iter().zip(&found).filter(|(_, list)| list.is_empty()) {
        if !project.sheets.iter().any(|s| matches!(s.entities.get(id), Some(Entity::Wire(_)))) {
            return Err(CoreError::EntityNotFound(*id));
        }
        if !chosen.is_empty() {
            return invalid("指定した配線が別々のネットにあります".into());
        }
        if view.net_wires.values().flatten().any(|w| w.1 == *id) {
            return invalid("端子から端子への接続にない配線には、接続ごとの線番を付けられません。配線の端を端子につないでください".into());
        }
    }
    let Some(&first) = chosen.first() else { return Ok(None) };
    if chosen.iter().any(|&n| view.items[n].net != view.items[first].net) {
        return invalid("指定した配線が別々のネットにあります".into());
    }
    let text = text.trim();
    if text.is_empty() && state == Some(WireNumberState::Issued) {
        return invalid("線番の無い配線は確定できません".into());
    }
    let issued: Vec<&WireNumberEntry> = chosen
        .iter()
        .flat_map(|&n| view.items[n].entry.iter().chain(&view.items[n].losers))
        .filter(|e| e.state == WireNumberState::Issued)
        .collect();
    if let Some(lost) = issued.iter().find(|e| e.text != text).filter(|_| !change_issued) {
        return invalid(format!(
            "線番 {} は確定しています。変更するには change_issued を true にするか、先に確定を解除してください",
            lost.text
        ));
    }
    let state = state.unwrap_or(match issued.is_empty() || issued.iter().any(|e| e.text != text) {
        true => WireNumberState::Manual,
        false => WireNumberState::Issued,
    });
    // この指定で使う番号: 選んだ接続だけが使っていて同じ文字のものがあれば、それを使う
    let others: HashSet<WireNumberId> = (0..view.items.len())
        .filter(|n| !chosen.contains(n))
        .filter_map(|n| Some(view.items[n].entry.as_ref()?.id))
        .collect();
    let entry = (!text.is_empty()).then(|| {
        let held = chosen
            .iter()
            .filter_map(|&n| view.items[n].entry.as_ref())
            .filter(|e| !others.contains(&e.id))
            .min_by_key(|e| (e.text != text, e.rank()));
        match held {
            Some(e) => WireNumberEntry { text: text.to_string(), state, ..e.clone() },
            None => {
                let seq = crate::number_table::next_seq(project);
                let id = crate::number_table::new_id(Some(anchors[0]), text, seq);
                WireNumberEntry { id, text: text.to_string(), state, seq }
            }
        }
    });
    if !text.is_empty() && !allow_duplicate {
        let everywhere = project.wire_numbering.unique_in == Scope::Project;
        let sheets: BTreeSet<SheetId> = chosen.iter().flat_map(|&n| view.items[n].sheets.iter().copied()).collect();
        let near = |list: &[SheetId]| everywhere || list.iter().any(|s| sheets.contains(s));
        let used = view
            .items
            .iter()
            .enumerate()
            .any(|(n, i)| !chosen.contains(&n) && near(&i.sheets) && i.entry.as_ref().is_some_and(|e| e.text == text && Some(e.id) != entry.as_ref().map(|e| e.id)))
            || view.open.iter().any(|u| {
                let list: Vec<SheetId> = u.wires.iter().map(|w| w.0).collect();
                near(&list) && winner(project, &u.wires).is_some_and(|e| e.text == text)
            });
        if used {
            return invalid(format!("線番 {text} は別の接続で使われています"));
        }
    }
    let mut decided = Decided::default();
    for n in chosen {
        decided.connections.insert(n, entry.clone());
    }
    if decided.connections.iter().all(|(&n, e)| view.items[n].entry == *e && view.items[n].losers.is_empty()) {
        return Ok(Some(Default::default()));
    }
    let (mut ops, mut inverse) = write(project, &view, decided);
    let (more, back) = drop_unused(project);
    ops.extend(more);
    inverse.splice(0..0, back);
    Ok(Some((ops, inverse)))
}

/// 接続の表の線番を、接続の今の番号 ([`current`]) にする。データの番号を持つ接続のないまとまりは変えない。
pub(crate) fn apply_numbers(project: &Project, table: &mut ConnectionTable) {
    if !has_numbers(project) {
        return;
    }
    // 番号の無い接続が、同じまとまりのほかの接続の番号を借りないようにする (電源・接地の名前は残す)
    let texts: HashSet<&str> = project.wire_numbers.values().map(|e| e.text.as_str()).collect();
    let (now, nets) = current(project, table);
    let numbers: Vec<Option<Vec<String>>> = table
        .connections
        .iter()
        .zip(&now)
        .map(|(c, now)| {
            if !numbered(c) || !nets.contains(&table.net_of(c.ends[0])) {
                return None;
            }
            Some(match now.entry {
                Some(e) if now.placed => vec![e.text.clone()],
                Some(_) => {
                    let mut own = Vec::new();
                    for text in c.data.own_wires.iter().filter_map(|k| wire(project, *k)?.net.as_deref()).map(str::trim) {
                        if !text.is_empty() && !own.iter().any(|o| o == text) {
                            own.push(text.to_string());
                        }
                    }
                    own
                }
                None => c.data.numbers.iter().filter(|n| !texts.contains(n.as_str())).cloned().collect(),
            })
        })
        .collect();
    let of_ends: HashMap<[usize; 2], usize> =
        table.connections.iter().enumerate().filter(|(_, c)| numbered(c)).map(|(i, c)| (sorted(c.ends), i)).collect();
    let open: Vec<Option<Vec<String>>> = table
        .open
        .iter()
        .map(|o| {
            if !o.ends.first().is_some_and(|&e| nets.contains(&table.net_of(e))) {
                return None;
            }
            let written = o.data.wires.iter().any(|k| wire(project, *k).is_some_and(|w| w.number.is_some()));
            let twin = o.parallel(&table.ends).and_then(|ends| numbers[*of_ends.get(&sorted(ends))?].clone());
            match twin {
                _ if written => None,
                Some(twin) => Some(twin),
                None => Some(o.data.numbers.iter().filter(|n| !texts.contains(n.as_str())).cloned().collect()),
            }
        })
        .collect();
    let set = |data: &mut crate::connection::WireData, list: Option<Vec<String>>| {
        if let Some(list) = list {
            data.numbers = list;
            data.net_number = data.net_number.take().filter(|n| !texts.contains(n.as_str()));
        }
    };
    table.connections.iter_mut().zip(numbers).for_each(|(c, list)| set(&mut c.data, list));
    table.open.iter_mut().zip(open).for_each(|(o, list)| set(&mut o.data, list));
}

fn sorted([a, b]: [usize; 2]) -> [usize; 2] {
    [a.min(b), a.max(b)]
}

pub use crate::model::NumberPlacement as Placement;

/// 接続の表から描く番号。
#[derive(Default)]
pub(crate) struct Drawn {
    pub(crate) placements: Vec<Placement>,
    /// 接続の表から番号を描く接続の区間の配線。ネットのほかの番号を写さない。
    pub(crate) placed: HashSet<WireKey>,
    /// 番号の無い接続の区間の配線。電源・接地の名前だけを写す。
    pub(crate) unnumbered: HashSet<WireKey>,
    /// 番号の代わりに電源・接地の名前も書かない配線 (`placed` と、帳票の線番が空の接続の区間の配線)。
    pub(crate) bare: HashSet<WireKey>,
}

/// 接続の番号を描く位置。シートごとに、その接続だけの区間の一番長い線分 (`every_wire` なら配線ごと)。
pub(crate) fn drawn(project: &Project) -> std::sync::Arc<Drawn> {
    crate::derived::drawn_numbers(project, || match has_numbers(project) {
        true => build_drawn(project),
        false => Drawn::default(),
    })
}

pub fn placements(project: &Project) -> Vec<Placement> {
    drawn(project).placements.clone()
}

fn build_drawn(project: &Project) -> Drawn {
    let every_wire = project.wire_numbering.show == crate::numbering_rule::Show::EveryWire;
    let table = crate::connection::connection_table(project);
    let (now, nets) = current(project, &table);
    let mut out = Drawn::default();
    for (c, now) in table.connections.iter().zip(now).filter(|(c, _)| numbered(c)) {
        let Some(entry) = now.entry else {
            if nets.contains(&table.net_of(c.ends[0])) {
                out.unnumbered.extend(&c.data.own_wires);
                if c.data.numbers.is_empty() {
                    out.bare.extend(&c.data.own_wires);
                }
            }
            continue;
        };
        if !now.placed {
            continue;
        }
        out.placed.extend(&c.data.own_wires);
        if c.data.wires.iter().any(|w| wire(project, *w).and_then(|w| w.number).is_some_and(|r| r.id == entry.id)) {
            continue;
        }
        let mut longest: BTreeMap<(SheetId, Option<EntityId>), (f64, EntityId, Point, Point)> = BTreeMap::new();
        for (sheet, wire_id, a, b) in &c.data.pieces {
            let key = (*sheet, every_wire.then_some(*wire_id));
            let len = a.distance_to(b);
            if longest.get(&key).is_none_or(|l| len > l.0 + 1e-9) {
                longest.insert(key, (len, *wire_id, *a, *b));
            }
        }
        out.placements.extend(longest.into_iter().map(|((sheet_id, _), (_, wire_id, a, b))| Placement {
            sheet_id,
            text: entry.text.clone(),
            number: entry.id,
            wire_ids: match every_wire {
                true => vec![wire_id],
                false => c.data.own_wires.iter().filter(|w| w.0 == sheet_id).map(|w| w.1).collect(),
            },
            wire_id,
            a,
            b,
        }));
    }
    let placed = &out.placed;
    out.unnumbered.retain(|w| !placed.contains(w));
    out.bare.extend(placed);
    out
}

/// 配線と、それを含むまとまり。接続の配線と、端点に着いている接続のない配線。
fn nets_of_wires(table: &ConnectionTable) -> HashMap<WireKey, usize> {
    let connections = table.connections.iter().flat_map(|c| c.data.wires.iter().map(|w| (*w, table.net_of(c.ends[0]))));
    let open = table.open.iter().filter_map(|o| Some((&o.data.wires, table.net_of(*o.ends.first()?))));
    connections.chain(open.flat_map(|(wires, net)| wires.iter().map(move |w| (*w, net)))).collect()
}

/// 接続のデータの番号を、その接続だけの区間の配線へ移す (ネットごとに番号を付ける前に使う)。`wanted` の配線を
/// 含むネットだけを変える。`None` なら図面全体 (配線の無い接続と、接続が無くなった記録も)。2つ以上の番号があるネットは、ネットごとの採番の規則 (状態、発行順) で1つになる。
/// 配線の無い接続は、確定の番号だけデータに残す。
pub(crate) fn push_down(project: &mut Project, wanted: Option<&dyn Fn(&WireKey) -> bool>) -> (Vec<PatchOp>, Vec<Command>) {
    let table = crate::connection::connection_table(project);
    let nets: Option<HashSet<usize>> =
        wanted.map(|wanted| nets_of_wires(&table).into_iter().filter(|(w, _)| wanted(w)).map(|(_, net)| net).collect());
    let targeted = |c: &Connection| nets.as_ref().is_none_or(|nets| nets.contains(&table.net_of(c.ends[0])));
    let mut moves: Vec<(Vec<WireKey>, WireNumberEntry)> = Vec::new();
    let mut cleared: Vec<ConnectionKey> = Vec::new();
    {
        let (now, _) = current(project, &table);
        let held = crate::connection_data::assign(project, &table);
        for ((c, now), held) in table.connections.iter().zip(now).zip(held) {
            let Some((held, _)) = held.filter(|(e, _)| e.data.number.is_some() && targeted(c)) else {
                continue;
            };
            if let Some(entry) = now.entry.filter(|_| now.placed) {
                if c.data.own_wires.is_empty() && entry.state == WireNumberState::Issued {
                    continue;
                }
                moves.push((c.data.own_wires.clone(), entry.clone()));
            }
            cleared.push(held.key.clone());
        }
    }
    let mut journal = Journal::default();
    let mut index = Index::all(project);
    for (wires, entry) in &moves {
        for key in wires {
            index.point(project, &mut journal, *key, Some(entry));
        }
    }
    let mut previous = Vec::new();
    for key in cleared {
        let data = crate::connection_data::get(project, &key).cloned().unwrap_or_default();
        previous.extend(crate::connection_data::put(project, &key, Some(ConnectionData { number: None, ..data })));
    }
    let (mut ops, mut inverse) = journal.finish(project);
    ops.extend(crate::connection_data::ops(project, !previous.is_empty()));
    inverse.extend(crate::connection_data::restore_command(previous));
    if nets.is_none() {
        let (more, back) = drop_stale(project, &table);
        ops.extend(more);
        inverse.splice(0..0, back);
    }
    (ops, inverse)
}

/// ネットごとに調べるための図面。接続のデータに番号が残っていれば、配線へ移した写し ([`push_down`])。
pub(crate) fn by_net(project: &Project) -> Cow<'_, Project> {
    if !has_numbers(project) || per_connection(project, None) {
        return Cow::Borrowed(project);
    }
    let mut copy = project.clone();
    push_down(&mut copy, None);
    Cow::Owned(copy)
}

/// `text` の番号を、`anchors` の配線のネットの外の接続がデータに持つか。
pub(crate) fn used_elsewhere(project: &Project, anchors: &[EntityId], text: &str) -> bool {
    if text.is_empty() || !has_numbers(project) {
        return false;
    }
    let table = crate::connection::connection_table(project);
    let own: HashMap<WireKey, usize> = nets_of_wires(&table).into_iter().filter(|(w, _)| anchors.contains(&w.1)).collect();
    let nets: HashSet<usize> = own.values().copied().collect();
    let everywhere = project.wire_numbering.unique_in == Scope::Project;
    let near = |c: &Connection| {
        everywhere || c.data.wires.iter().any(|w| project.sheet(w.0).is_some_and(|s| anchors.iter().any(|a| s.entities.contains_key(a))))
    };
    let (now, _) = current(project, &table);
    table
        .connections
        .iter()
        .zip(now)
        .any(|(c, now)| now.entry.is_some_and(|e| e.text == text) && !nets.contains(&table.net_of(c.ends[0])) && near(c))
}

/// 旧形式の [`Command::SetWireNumbers`] の1件を、配線を通る接続に付ける。接続の無い配線なら None。
pub(crate) fn set_legacy(project: &mut Project, edit: &crate::model::WireNumber) -> Result<Option<(Vec<PatchOp>, Vec<Command>)>> {
    let text = edit.number.as_deref().map(str::trim).unwrap_or_default();
    let numbers = crate::number_query::wire_number_info(project, edit.wire_id, "").map(|i| i.numbers).unwrap_or_default();
    let was_fixed = numbers.iter().any(|e| e.state == WireNumberState::Issued);
    let fixed = !text.is_empty() && edit.fixed.unwrap_or(was_fixed);
    let same = match numbers.as_slice() {
        [] => text.is_empty(),
        [e] => e.text == text && was_fixed == fixed,
        _ => false,
    };
    if same {
        return Ok(Some(Default::default()));
    }
    let state = if fixed { WireNumberState::Issued } else { WireNumberState::Manual };
    set_number(project, &[edit.wire_id], text, Some(state), true, true)
}

/// 状況と検査に使う、番号を持つもの1件 (接続か、接続の無いネット)。
pub(crate) struct Holder {
    pub(crate) net: usize,
    pub(crate) sheets: Vec<SheetId>,
    pub(crate) wires: Vec<WireKey>,
    pub(crate) own_wires: Vec<WireKey>,
    pub(crate) entry: Option<WireNumberEntry>,
    pub(crate) supply_name: Option<String>,
}

/// 接続 (読み順) と、接続の無いネット。
pub(crate) fn holders(project: &Project) -> Vec<Holder> {
    let table = crate::connection::connection_table(project);
    let rule = whole_nets(&project.wire_numbering);
    let none = BTreeSet::new();
    let (_, units) = units_of(project, &rule, &none);
    let view = view(project, &table, units);
    let connections = view.items.into_iter().map(|i| Holder {
        net: i.net,
        sheets: i.sheets,
        wires: i.wires,
        own_wires: i.own_wires,
        entry: i.entry,
        supply_name: i.supply_name,
    });
    // 接続の無いネットは、接続のまとまりと重ならない番号にする
    let open = view.open.into_iter().enumerate().map(|(n, u)| Holder {
        net: usize::MAX - n,
        sheets: u.wires.iter().map(|w| w.0).collect::<BTreeSet<_>>().into_iter().collect(),
        entry: winner(project, &u.wires).cloned(),
        own_wires: u.wires.clone(),
        supply_name: u.supply_name,
        wires: u.wires,
    });
    connections.chain(open).collect()
}

/// 配線ごとの、そのネットの接続が持つ番号 (接続のデータに番号があるときだけ。クロスリファレンス表が使う)。
pub(crate) fn numbers_by_wire(project: &Project) -> HashMap<WireKey, Vec<String>> {
    let mut out: HashMap<WireKey, Vec<String>> = HashMap::new();
    if !has_numbers(project) {
        return out;
    }
    for holder in holders(project) {
        let Some(entry) = holder.entry else { continue };
        for wire in holder.wires {
            out.entry(wire).or_default().push(entry.text.clone());
        }
    }
    out
}

/// 変わる番号の一覧 (自動採番のダイアログの「変わるものがあるか」)。
pub(crate) fn changes(project: &Project, sheet_id: Option<SheetId>, wires: &[EntityId], mode: RenumberMode) -> bool {
    let mut copy = project.clone();
    let none = BTreeSet::new();
    let (ops, _, changed) = renumber(&mut copy, sheet_id, wires, mode, 0, &none);
    !changed.is_empty() || ops.iter().any(|op| matches!(op, PatchOp::WireNumberUpserted { .. }))
}

/// 書式の例: 読み順の接続に、番号を付けるとしたときの先頭の `limit` 件 (シート番号, ゾーン, 番号)。
pub(crate) fn preview(project: &Project, rule: &NumberingRule, limit: usize) -> Vec<(usize, String, String)> {
    let table = crate::connection::connection_table(project);
    let rule = whole_nets(rule);
    let none = BTreeSet::new();
    let (plan, units) = units_of(project, &rule, &none);
    let view = view(project, &table, units);
    let mut queue: Vec<(Anchor, &[WireKey], Vec<SheetId>)> = view
        .items
        .iter()
        .filter(|i| i.supply_name.is_none())
        .map(|i| (i.anchor, i.wires.as_slice(), i.sheets.clone()))
        .collect();
    queue.extend(view.open.iter().filter(|u| !u.supply).map(|u| {
        let sheets = u.wires.iter().map(|w| w.0).collect::<BTreeSet<_>>().into_iter().collect();
        (plan.anchor(&u.wires, None), u.wires.as_slice(), sheets)
    }));
    queue.sort_by(|a, b| before(&a.0, &b.0));
    let mut numberer = Numberer::new(&rule, 0, BTreeSet::new());
    queue
        .into_iter()
        .take(limit)
        .map(|(anchor, wires, sheets)| {
            let (sheet, number, zone) = plan.address(anchor);
            let text = numberer.issue(sheet.id, &sheets, (number, &zone), plan.potential(wires));
            (number, zone, text)
        })
        .collect()
}

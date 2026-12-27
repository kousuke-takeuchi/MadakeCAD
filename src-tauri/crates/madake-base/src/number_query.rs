//! 線番の画面が問い合わせる値: 配線の番号の状況と、採番の対象の状態ごとの件数。図面は変えない。

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::connection_number::{self, per_connection};
use crate::model::{Entity, EntityId, Project, SheetId, Wire};
use crate::numbering_rule::{NumberingRule, NumberingScope, Scope};
use crate::wire_no::{changes_of, plan_renumber, preview_format, Plan, RenumberMode, Unit};
use crate::wire_number::{WireNumberEntry, WireNumberState};

/// 配線1本のネットの線番の状況。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct WireNumberInfo {
    /// ネットの配線が指す線番 (重複なし。表示する番号が先)。
    pub numbers: Vec<WireNumberEntry>,
    /// ネットの配線の本数。
    pub net_wires: usize,
    /// 表示する番号の文字を持つネットの数 (つながっていない別のネットがあれば2以上、番号が無ければ0)。
    pub shared_nets: usize,
    /// 指定した文字を、別のネットが使っている。
    pub duplicate: bool,
    /// 電源・接地のネットの名前。
    pub supply_name: Option<String>,
}

/// 書式のプレビュー1行。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct PreviewRow {
    /// 何枚目のシートか。
    pub sheet: usize,
    /// 図枠のゾーン (例 "A2")。
    pub zone: String,
    pub number: String,
}

/// `rule` で採番するときの例 (最大5件)。図面は変えない。使えない書式は空。
pub fn preview_numbering(project: &Project, rule: &NumberingRule) -> Vec<PreviewRow> {
    if rule.validate().is_err() {
        return Vec::new();
    }
    let rows = match rule.scope {
        NumberingScope::Net => preview_format(project, rule, 5),
        NumberingScope::Connection => connection_number::preview(project, rule, 5),
    };
    rows.into_iter().map(|(sheet, zone, number)| PreviewRow { sheet, zone, number }).collect()
}

/// 採番の対象にあるネットの、状態ごとの件数。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct NumberCounts {
    pub unnumbered: usize,
    pub auto: usize,
    pub manual: usize,
    pub issued: usize,
    /// 「未採番のみ」の採番で変わる線番がある。
    pub changes: bool,
}

impl NumberCounts {
    fn add(&mut self, state: Option<WireNumberState>) {
        match state {
            Some(WireNumberState::Auto) => self.auto += 1,
            Some(WireNumberState::Manual) => self.manual += 1,
            Some(WireNumberState::Issued) => self.issued += 1,
            None => self.unnumbered += 1,
        }
    }
}

fn wire<'a>(project: &'a Project, key: (SheetId, EntityId)) -> Option<&'a Wire> {
    match project.sheet(key.0)?.entities.get(&key.1)? {
        Entity::Wire(w) => Some(w),
        _ => None,
    }
}

/// ネットの配線が指す線番 (重複なし、勝ちが先)。
fn entries<'a>(project: &'a Project, wires: &[(SheetId, EntityId)]) -> Vec<&'a WireNumberEntry> {
    let ids: BTreeSet<_> = wires.iter().filter_map(|k| Some(wire(project, *k)?.number?.id)).collect();
    let mut out: Vec<&WireNumberEntry> = ids.iter().filter_map(|id| project.wire_numbers.get(id)).collect();
    out.sort_by_key(|e| e.rank());
    out
}

/// 図面のネットごとの線番の状況。1つの版の図面では1回だけ作る ([`crate::derived`])。
pub(crate) struct NumberNets {
    units: Vec<Unit>,
    of_wire: HashMap<(SheetId, EntityId), usize>,
    /// 線番の文字 → その番号を持つネット。
    holders: HashMap<String, Vec<usize>>,
}

impl NumberNets {
    fn build(project: &Project, sheet_id: Option<SheetId>) -> Self {
        let units = Plan::new(project, sheet_id, RenumberMode::Append, &BTreeSet::new()).units();
        let mut of_wire = HashMap::new();
        let mut holders: HashMap<String, Vec<usize>> = HashMap::new();
        for (n, unit) in units.iter().enumerate() {
            of_wire.extend(unit.wires.iter().map(|k| (*k, n)));
            let texts: BTreeSet<&str> = entries(project, &unit.wires).into_iter().map(|e| e.text.as_str()).collect();
            for text in texts {
                holders.entry(text.to_string()).or_default().push(n);
            }
        }
        Self { units, of_wire, holders }
    }

    /// 複製シートはその1枚、ほかは図面全体のネット。
    fn of(project: &Project, sheet_id: Option<SheetId>) -> Arc<Self> {
        match sheet_id.and_then(|id| project.sheet(id)).filter(|s| s.is_variant()) {
            Some(sheet) => Arc::new(Self::build(project, Some(sheet.id))),
            None => crate::derived::number_nets(project, || Self::build(project, None)),
        }
    }
}

/// 配線 `wire_id` の線番の状況。`text` は入力中の番号 (空なら重複を調べない)。配線でなければ None。
pub fn wire_number_info(project: &Project, wire_id: EntityId, text: &str) -> Option<WireNumberInfo> {
    let sheet = project.sheets.iter().find(|s| matches!(s.entities.get(&wire_id), Some(Entity::Wire(_))))?;
    if per_connection(project, Some(sheet.id)) {
        return connection_info(project, wire_id, text.trim());
    }
    let sheet = sheet.id;
    let project = &*connection_number::by_net(project);
    let nets = NumberNets::of(project, Some(sheet));
    let own = *nets.of_wire.get(&(sheet, wire_id))?;
    let unit = &nets.units[own];
    let numbers: Vec<WireNumberEntry> = entries(project, &unit.wires).into_iter().cloned().collect();
    let text = text.trim();
    let everywhere = project.wire_numbering.unique_in == Scope::Project;
    let sheets: BTreeSet<SheetId> = unit.wires.iter().map(|w| w.0).collect();
    let others = |wanted: &str| {
        let near = |n: usize| everywhere || nets.units[n].wires.iter().any(|w| sheets.contains(&w.0));
        nets.holders.get(wanted).into_iter().flatten().filter(|&&n| n != own && near(n)).count()
    };
    Some(WireNumberInfo {
        shared_nets: numbers.first().map_or(0, |e| others(&e.text) + 1),
        duplicate: !text.is_empty() && numbers.iter().all(|e| e.text != text) && others(text) > 0,
        net_wires: unit.wires.len(),
        supply_name: unit.supply_name.clone(),
        numbers,
    })
}

/// 接続ごとの書式の状況。配線を通る接続の番号を、1つの番号を「1本の配線」と同じように扱う。
fn connection_info(project: &Project, wire_id: EntityId, text: &str) -> Option<WireNumberInfo> {
    let holders = connection_number::holders(project);
    let alone = !holders.iter().any(|h| h.own_wires.iter().any(|w| w.1 == wire_id));
    let own: Vec<usize> = (0..holders.len())
        .filter(|&n| {
            let list = if alone { &holders[n].wires } else { &holders[n].own_wires };
            list.iter().any(|w| w.1 == wire_id)
        })
        .collect();
    // 端子から端子への接続にない配線には、番号が無い
    let Some(first) = own.first().map(|&n| &holders[n]) else { return Some(WireNumberInfo::default()) };
    let numbers: Vec<WireNumberEntry> = own
        .iter()
        .filter_map(|&n| holders[n].entry.as_ref())
        .map(|e| (e.rank(), e.clone()))
        .collect::<BTreeMap<_, _>>()
        .into_values()
        .collect();
    let everywhere = project.wire_numbering.unique_in == Scope::Project;
    let sheets: BTreeSet<SheetId> = own.iter().flat_map(|&n| holders[n].sheets.iter().copied()).collect();
    let near = |n: usize| everywhere || holders[n].sheets.iter().any(|s| sheets.contains(s));
    // 同じ文字の、別の番号を持つもの
    let others = |wanted: &str| {
        (0..holders.len())
            .filter(|n| !own.contains(n) && near(*n))
            .filter_map(|n| holders[n].entry.as_ref())
            .filter(|e| e.text == wanted && numbers.iter().all(|mine| mine.id != e.id))
            .map(|e| e.id)
            .collect::<BTreeSet<_>>()
            .len()
    };
    Some(WireNumberInfo {
        shared_nets: numbers.first().map_or(0, |e| others(&e.text) + 1),
        duplicate: !text.is_empty() && numbers.iter().all(|e| e.text != text) && others(text) > 0,
        net_wires: own.iter().flat_map(|&n| holders[n].wires.iter()).collect::<BTreeSet<_>>().len(),
        supply_name: first.supply_name.clone(),
        numbers,
    })
}

/// 採番の対象 (`sheet_id` のシート、`wires` があればその配線のネット) の、状態ごとの件数。
pub fn number_counts(project: &Project, sheet_id: Option<SheetId>, wires: &[EntityId]) -> NumberCounts {
    crate::derived::shared(project, || counts(project, sheet_id, wires))
}

fn counts(project: &Project, sheet_id: Option<SheetId>, wires: &[EntityId]) -> NumberCounts {
    let picked: HashSet<EntityId> = wires.iter().copied().collect();
    let mut out = NumberCounts::default();
    if per_connection(project, sheet_id) {
        let holders = connection_number::holders(project);
        let targeted = |h: &&connection_number::Holder| {
            h.supply_name.is_none()
                && sheet_id.is_none_or(|s| h.sheets.contains(&s))
                && (picked.is_empty() || h.wires.iter().any(|w| picked.contains(&w.1)))
        };
        for holder in holders.iter().filter(targeted) {
            out.add(holder.entry.as_ref().map(|e| e.state));
        }
        out.changes = out.unnumbered > 0 || connection_number::changes(project, sheet_id, wires, RenumberMode::Append);
        return out;
    }
    let project = &*connection_number::by_net(project);
    let nets = NumberNets::of(project, sheet_id);
    for unit in nets.units.iter().filter(|u| !u.supply && u.targeted(sheet_id, &picked)) {
        out.add(entries(project, &unit.wires).first().map(|e| e.state));
    }
    out.changes = out.unnumbered > 0 || {
        let plan = plan_renumber(project, sheet_id, wires, RenumberMode::Append, 1, &BTreeSet::new());
        !changes_of(project, plan).is_empty()
    };
    out
}

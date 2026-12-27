//! 線番の画面が問い合わせる値: 配線の番号の状況と、採番の対象の状態ごとの件数。図面は変えない。

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::model::{Entity, EntityId, Project, SheetId, Wire};
use crate::numbering_rule::{NumberingRule, Scope};
use crate::wire_no::{changes_of, plan_renumber, preview_format, Plan, RenumberMode, Unit};
use crate::wire_number::{WireNumberEntry, WireNumberState};

/// 配線1本のネットの線番の状況。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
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
    preview_format(project, rule, 5).into_iter().map(|(sheet, zone, number)| PreviewRow { sheet, zone, number }).collect()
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
    let nets = NumberNets::of(project, Some(sheet.id));
    let own = *nets.of_wire.get(&(sheet.id, wire_id))?;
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

/// 採番の対象 (`sheet_id` のシート、`wires` があればその配線のネット) の、状態ごとの件数。
pub fn number_counts(project: &Project, sheet_id: Option<SheetId>, wires: &[EntityId]) -> NumberCounts {
    let nets = NumberNets::of(project, sheet_id);
    let picked: HashSet<EntityId> = wires.iter().copied().collect();
    let mut out = NumberCounts::default();
    for unit in nets.units.iter().filter(|u| !u.supply && u.targeted(sheet_id, &picked)) {
        match entries(project, &unit.wires).first().map(|e| e.state) {
            Some(WireNumberState::Auto) => out.auto += 1,
            Some(WireNumberState::Manual) => out.manual += 1,
            Some(WireNumberState::Issued) => out.issued += 1,
            None => out.unnumbered += 1,
        }
    }
    out.changes = out.unnumbered > 0 || {
        let plan = plan_renumber(project, sheet_id, wires, RenumberMode::Append, 1, &BTreeSet::new());
        !changes_of(project, plan).is_empty()
    };
    out
}

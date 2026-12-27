//! 線番の画面が問い合わせる値: 配線の番号の状況と、採番の対象の状態ごとの件数。図面は変えない。

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::model::{Entity, EntityId, Project, SheetId, Wire};
use crate::numbering_rule::{NumberingRule, Scope};
use crate::wire_no::{preview_format, preview_renumber, Plan, RenumberMode};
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

/// 配線 `wire_id` の線番の状況。`text` は入力中の番号 (空なら重複を調べない)。配線でなければ None。
pub fn wire_number_info(project: &Project, wire_id: EntityId, text: &str) -> Option<WireNumberInfo> {
    let sheet = project.sheets.iter().find(|s| matches!(s.entities.get(&wire_id), Some(Entity::Wire(_))))?;
    let fixed = BTreeSet::new();
    let plan = Plan::new(project, Some(sheet.id), RenumberMode::Append, &fixed);
    let units = plan.units();
    let own = units.iter().position(|u| u.wires.contains(&(sheet.id, wire_id)))?;
    let numbers: Vec<WireNumberEntry> = entries(project, &units[own].wires).into_iter().cloned().collect();
    let text = text.trim();
    let everywhere = project.wire_numbering.unique_in == Scope::Project;
    let sheets: BTreeSet<SheetId> = units[own].wires.iter().map(|w| w.0).collect();
    let others = |wanted: &str| {
        let has = |u: &&crate::wire_no::Unit| {
            (everywhere || u.wires.iter().any(|w| sheets.contains(&w.0)))
                && entries(project, &u.wires).iter().any(|e| e.text == wanted)
        };
        units.iter().enumerate().filter(|(n, _)| *n != own).map(|(_, u)| u).filter(has).count()
    };
    Some(WireNumberInfo {
        shared_nets: numbers.first().map_or(0, |e| others(&e.text) + 1),
        duplicate: !text.is_empty() && numbers.iter().all(|e| e.text != text) && others(text) > 0,
        net_wires: units[own].wires.len(),
        supply_name: units[own].supply_name.clone(),
        numbers,
    })
}

/// 採番の対象 (`sheet_id` のシート、`wires` があればその配線のネット) の、状態ごとの件数。
pub fn number_counts(project: &Project, sheet_id: Option<SheetId>, wires: &[EntityId]) -> NumberCounts {
    let fixed = BTreeSet::new();
    let plan = Plan::new(project, sheet_id, RenumberMode::Renumber, &fixed);
    let append = Plan::new(project, sheet_id, RenumberMode::Append, &fixed);
    let mut out = NumberCounts::default();
    for unit in plan.units().iter().filter(|u| plan.targeted(u, sheet_id, wires)) {
        match entries(project, &unit.wires).first().map(|e| e.state) {
            // 固定の番号だけを持つラベル付きのネットも数える
            Some(state) if !unit.supply => match state {
                WireNumberState::Auto => out.auto += 1,
                WireNumberState::Manual => out.manual += 1,
                WireNumberState::Issued => out.issued += 1,
            },
            None if !append.skipped(unit) => out.unnumbered += 1,
            _ => {}
        }
    }
    out.changes = out.unnumbered > 0
        || wires.is_empty()
            && !preview_renumber(project, sheet_id, RenumberMode::Append, 1, &fixed).is_empty();
    out
}

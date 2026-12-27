//! プロジェクト全体の直流の計算 (設計 `2026-12-25-electrical-model-design.md` 段階3)。
//!
//! 回路図シートを全部1枚にまとめ ([`merged_sheet`])、回路 (デッキ) を1回だけ作って解く。同じ名前の
//! ネットラベルと電源の印、端子台の渡り、ケーブルの芯がつながる。シートの指定は、結果の絞り込みだけに使う。
//! 整えバリアントと盤レイアウトのシートは、そのシートだけで解く。

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use crate::model::{Entity, Orientation, PaperSize, Project, Sheet, SheetId};
use crate::netlist::{extract_netlist, extract_wire_nets, Net};
use crate::rating::{rating_issues, RatingError};
use crate::sim::{self, SimError, SimFinding, SimOpResult, SimOptions};
use crate::spice::{ContactMode, DeckOptions, ElementKind, SpiceDeck, SpiceError};
use crate::symbol::{sheet_symbol_defs, ContactPosition, SymbolDef};
use crate::verify::Severity;
use crate::EntityId;

/// シートを離して並べる間隔 (mm)。座標が重ならないので、シートどうしは名前でしかつながらない。
const SHEET_SPACING_MM: f64 = 100_000.0;

/// 回路図シートを、互いに離して1枚に並べたシート。シンボル定義と、エンティティの元のシートも返す。
pub(crate) fn merged_sheet<'a>(
    sheets: impl Iterator<Item = (&'a Sheet, &'a [SymbolDef])>,
) -> (Sheet, Vec<SymbolDef>, BTreeMap<EntityId, SheetId>) {
    let mut merged = Sheet::new("project", PaperSize::A3, Orientation::Landscape);
    let mut owner: BTreeMap<EntityId, SheetId> = BTreeMap::new();
    let mut defs: Vec<SymbolDef> = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for (index, (sheet, own)) in sheets.enumerate() {
        for def in own {
            if seen.insert(def.id.clone()) {
                defs.push(def.clone());
            }
        }
        for (id, entity) in &sheet.entities {
            let mut entity = entity.clone();
            entity.translate(index as f64 * SHEET_SPACING_MM, 0.0);
            merged.entities.insert(*id, entity);
            owner.insert(*id, sheet.id);
        }
    }
    (merged, defs, owner)
}

/// まとめて解くシートか (盤レイアウトと整えバリアントは含めない)。
fn solved_together(sheet: &Sheet) -> bool {
    !sheet.is_panel() && !sheet.is_variant()
}

/// 計算ケースの条件を、まとめて解くシート全部に当てはめる。整えバリアントや盤だけにある対象は外す。
pub fn options_for_project_case(project: &Project, case_id: Option<uuid::Uuid>, base: SimOptions) -> Result<SimOptions, String> {
    let here: Vec<&Sheet> = project.sheets.iter().filter(|s| solved_together(s)).collect();
    sim::options_for_sheets(project, &here, case_id, base)
}

/// `view` の条件。まとめて解くシート (指定なしを含む) はプロジェクト全体、それ以外はそのシートの条件。
pub fn options_for_view(
    project: &Project,
    view: Option<SheetId>,
    case_id: Option<uuid::Uuid>,
    base: SimOptions,
) -> Result<SimOptions, String> {
    match view.and_then(|id| project.sheet(id)) {
        Some(sheet) if !solved_together(sheet) => sim::options_for_case(project, view, case_id, base),
        _ => options_for_project_case(project, case_id, base),
    }
}

/// プロジェクトの直流の動作点。`view` はそのシートの分だけを返す指定 (None はプロジェクト全体)。
pub fn simulate_project(project: &Project, view: Option<SheetId>, opts: &SimOptions) -> Result<SimOpResult, SimError> {
    let exe = crate::ngspice::find_ngspice().ok_or(SimError::NgspiceNotFound)?;
    simulate_project_with(&exe, project, view, opts)
}

/// 回路計算が読む写し (印字する線番と、入力した電気特性を足したもの)。
fn calculated<'a>(project: &Project, sheet: &'a Sheet) -> Sheet {
    let printed = crate::number_table::printed_sheet(project, sheet);
    let resolved = crate::electrical::resolved_sheet(project, &printed);
    match resolved {
        Cow::Owned(s) => s,
        Cow::Borrowed(_) => printed.into_owned(),
    }
}

/// [`simulate_project`] の、実行ファイルを指定する版。
pub fn simulate_project_with(
    exe: &std::path::Path,
    project: &Project,
    view: Option<SheetId>,
    opts: &SimOptions,
) -> Result<SimOpResult, SimError> {
    if let Some(sheet) = view.and_then(|id| project.sheet(id)).filter(|s| !solved_together(s)) {
        let sheet = calculated(project, sheet);
        return sim::simulate_op_opts_with(exe, &sheet, &sheet_symbol_defs(&sheet), opts);
    }
    let sheets: Vec<Sheet> = project.sheets.iter().filter(|s| solved_together(s)).map(|s| calculated(project, s)).collect();
    let own: Vec<Vec<SymbolDef>> = sheets.iter().map(sheet_symbol_defs).collect();
    let (mut merged, defs, owner) = merged_sheet(sheets.iter().zip(&own).map(|(s, d)| (s, d.as_slice())));
    merged.electrical = project.electrical.clone();
    let shown = view.and_then(|id| sheets.iter().position(|s| s.id == id));
    if view.is_some() && shown.is_none() {
        return Err(SimError::Deck(SpiceError::NoSource));
    }
    let on_view = |id: &EntityId| view.is_none_or(|v| owner.get(id) == Some(&v));

    // 表示しないシートの交流の電源は外して、直流の回路を計算する (外したことは知らせる)
    let alternating: Vec<_> = rating_issues(&merged, &defs, &DeckOptions { overrides: opts.overrides.clone(), ..Default::default() })
        .into_iter()
        .filter(|i| i.error == RatingError::Alternating)
        .collect();
    let left_out: BTreeSet<EntityId> =
        alternating.iter().map(|i| i.entity_id).filter(|id| view.is_none() || !on_view(id)).collect();
    let mut circuit = merged.clone();
    circuit.entities.retain(|id, _| !left_out.contains(id));

    let ranks = sheets.iter().enumerate().flat_map(|(i, s)| s.entities.keys().map(move |id| (*id, i))).collect();
    // 短絡のネット名は、表示するシートの名前を先に探す
    let mut order: Vec<usize> = (0..sheets.len()).collect();
    order.sort_by_key(|&i| Some(i) != shown);
    let short_nets = (!opts.shorts.is_empty()).then(|| order.iter().flat_map(|&i| extract_netlist(&sheets[i], &own[i])).collect());
    let nets = match shown {
        Some(i) => extract_wire_nets(&sheets[i], &own[i]),
        None => project_wire_nets(&sheets, &own),
    };
    let listed = shown.map(|i| {
        sheets[i]
            .entities
            .values()
            .filter_map(|e| match e {
                Entity::Symbol(s) => Some(s.reference.clone()),
                _ => None,
            })
            .collect()
    });
    let extras = sim::Project { source_rank: ranks, short_nets, nets: Some(nets), listed };

    let solved = sim::solve(exe, &circuit, &defs, opts, &extras).map_err(|e| match e {
        SimError::Deck(SpiceError::NoSource) => {
            let e = sim::name_ac_source(e, &merged, &defs);
            match (view, &e) {
                (None, SimError::Deck(SpiceError::NoSource)) => SimError::Deck(SpiceError::NoProjectSource),
                _ => e,
            }
        }
        e => e,
    })?;
    let sim::Solved { mut result, deck } = solved;

    for issue in alternating.iter().filter(|i| left_out.contains(&i.entity_id)) {
        if result.findings.iter().any(|f| f.entity_ids == [issue.entity_id] && f.code == "sim.not_judged") {
            continue;
        }
        result.warnings.push(issue.message.clone());
        result.findings.push(SimFinding {
            code: "sim.not_judged".into(),
            severity: Severity::Warning,
            reference: issue.reference.clone(),
            entity_ids: vec![issue.entity_id],
            value: 0.0,
            limit: 0.0,
            message: issue.message.clone(),
        });
    }
    if sheets.len() > 1 {
        result.assumptions.push("回路図の全シートを、配線、ジャンパ、ケーブルの芯、ネットラベルでつないで計算しています。".into());
    }

    let Some(view) = view else { return Ok(result) };
    let ids: BTreeSet<EntityId> = owner.iter().filter(|(_, sheet)| **sheet == view).map(|(id, _)| *id).collect();
    if !fed(&circuit, &defs, &deck, &ids) {
        return Err(SimError::Deck(SpiceError::NotFed));
    }
    result.voltage = view_voltage(&deck, &ids).unwrap_or(result.voltage);
    result.components.retain(|c| ids.contains(&c.entity_id));
    result.loads.retain(|l| ids.contains(&l.entity_id));
    result.devices.retain(|d| ids.contains(&d.entity_id));
    result.findings.retain(|f| {
        // 状態が定まらないことは、どのシートの結果にも出す
        f.code == "sim.contacts_unstable" || f.entity_ids.is_empty() || f.entity_ids.iter().any(|id| ids.contains(id))
    });
    Ok(result)
}

/// シートをまたいで同じ名前のラベルをつないだ、配線のネット。同じ名前が残るネットにはシート名を添える。
fn project_wire_nets(sheets: &[Sheet], defs: &[Vec<SymbolDef>]) -> Vec<Net> {
    let lists: Vec<_> = sheets.iter().zip(defs).map(|(s, d)| crate::netlist::sheet_netlist(s, d, false)).collect();
    let mut nets = crate::netlist::flat_nets(&lists.iter().collect::<Vec<_>>());
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    for net in &nets {
        *seen.entry(net.name.clone()).or_default() += 1;
    }
    for net in &mut nets {
        if seen[&net.name] < 2 {
            continue;
        }
        let sheet = sheets.iter().find(|s| net.wire_ids.first().is_some_and(|id| s.entities.contains_key(id)));
        if let Some(sheet) = sheet {
            net.name = format!("{} ({})", net.name, sheet.name);
        }
    }
    nets
}

/// 回路の素子のうち、`ids` の部品・電線が持つ節点。
fn nodes_of<'a>(deck: &'a SpiceDeck, ids: &'a BTreeSet<EntityId>) -> impl Iterator<Item = &'a str> {
    let elements = deck.wire_elements.iter().chain(&deck.cable_elements).chain(&deck.component_elements);
    elements
        .filter(|el| ids.contains(&el.entity_id) && !matches!(el.kind, ElementKind::Short(_) | ElementKind::Tie))
        .flat_map(|el| [el.node_a.as_str(), el.node_b.as_str()])
}

/// `ids` のシートの電源の電圧。そのシートの導体に + 側がつながる最初の電源。
fn view_voltage(deck: &SpiceDeck, ids: &BTreeSet<EntityId>) -> Option<f64> {
    let groups = deck.conductor_groups();
    // 同じ節点は、間に素子が無くてもつながっている (ラベル・ピンの直結)
    let nodes: BTreeSet<&str> = nodes_of(deck, ids).collect();
    let here: BTreeSet<usize> = nodes.iter().filter_map(|n| groups.get(n).copied()).collect();
    let feeds = deck.supplies.iter().find(|s| {
        nodes.contains(s.plus.as_str()) || groups.get(s.plus.as_str()).is_some_and(|g| here.contains(g))
    });
    feeds.map(|s| s.volts)
}

/// `ids` のシートに電源があるか、その回路が (接点を閉じれば) 電源につながるか。
fn fed(sheet: &Sheet, defs: &[SymbolDef], deck: &SpiceDeck, ids: &BTreeSet<EntityId>) -> bool {
    let reaches = |deck: &SpiceDeck| {
        if deck.supplies.iter().any(|s| ids.contains(&s.entity_id)) {
            return true;
        }
        let groups = deck.groups_of(|kind| !matches!(kind, ElementKind::Short(_) | ElementKind::Tie));
        let powered: BTreeSet<usize> =
            deck.supplies.iter().filter_map(|s| groups.get(s.plus.as_str()).copied()).collect();
        let reached = nodes_of(deck, ids).any(|n| groups.get(n).is_some_and(|g| powered.contains(g)));
        reached
    };
    reaches(deck)
        || [ContactPosition::Rest, ContactPosition::Operated].into_iter().any(|changeover| {
            let opts = DeckOptions { contacts: ContactMode::AllClosed { changeover }, ..Default::default() };
            crate::spice::build_deck_with(sheet, defs, &opts).is_ok_and(|d| reaches(&d))
        })
}

#[cfg(test)]
#[path = "project_sim_tests.rs"]
mod tests;

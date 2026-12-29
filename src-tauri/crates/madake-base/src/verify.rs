//! 検証エンジン (spec §3.5)。ERC+電気検証をネットリストの上に構築する。
//! 読み取り専用の純関数で、モデルは変更しない。

use crate::voltage_drop::{DropReason, Drops, LoadDrop};
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::contact_short::{connected, split_shorts, Closes, Contact, Edge};
pub use crate::diagnostic::{Diagnostic, Severity};
use crate::geometry::Point;
use crate::model::{Entity, Sheet, SheetId};
use crate::cable_cross::CrossCores;
use crate::netlist::{on_wire, pin_positions, same_point as near, sheet_netlist, Net, SheetNetlist, CONNECT_EPS};
use crate::lang::{Lang, Text};
use crate::t;
use crate::rating::{ampacity, rating_issues, unchecked_message, AMPACITY_SHORT, AMPACITY_SHORT_EN};
use crate::relay_xref::{relay_role, RelayRole};
use crate::spice::{is_fuse, load_current, potential_groups, ContactMode, DeckOptions, SpiceDeck, SpiceError};
use crate::symbol::{ContactKind, ContactPosition, SimRole, SymbolDef};
use crate::EntityId;

/// 回路計算 (ngspice) の状態。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum SolveStatus {
    /// 回路計算の結果で判定した。
    Solved,
    /// 回路計算を実行したが失敗した。
    Failed {
        reason: Text,
        #[serde(default)]
        cause: FailCause,
    },
    /// 回路計算を実行していない。
    NotRun {
        reason: Text,
        #[serde(default)]
        cause: NotRunCause,
    },
}

impl crate::lang::Localize for SolveStatus {
    fn localize(&mut self, lang: Lang) {
        match self {
            SolveStatus::Solved => {}
            SolveStatus::Failed { reason, .. } | SolveStatus::NotRun { reason, .. } => reason.localize(lang),
        }
    }
}

/// 回路計算が失敗した理由の分類。計算プログラムが無いのは [`NotRunCause::NoSolver`]。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FailCause {
    /// 回路を組み立てられない (電源か変換器の値を読み取れない)。
    Deck,
    /// 計算プログラムが失敗した (一部の値しか返さないときを含む)。
    #[default]
    Solver,
}

/// 回路計算を実行していない理由の分類。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NotRunCause {
    /// 電源がない。
    NoSource,
    /// ngspiceが見つからない。
    NoSolver,
    /// 回路計算の対象ではない (盤レイアウト、回路図シートがない)。
    #[default]
    NotApplicable,
}

/// シート1枚の検証結果と、回路計算の状態・前提。
#[derive(Debug, Clone, Serialize, schemars::JsonSchema)]
pub struct VerifyReport {
    pub diagnostics: Vec<Diagnostic>,
    pub solve: SolveStatus,
    /// 計算の前提。電流と電圧を評価していなければ空。
    pub assumptions: Vec<Text>,
    /// この検証で行う検査の種類の数。盤レイアウトだけの図面では盤の検査だけ、検査するものがなければ 0。
    pub checks: CheckCounts,
    /// 一部の回路だけを近似計算で判定し、ほかの回路は回路計算の結果で判定したか。
    pub partial: bool,
}

impl crate::lang::Localize for VerifyReport {
    fn localize(&mut self, lang: Lang) {
        self.diagnostics.iter_mut().for_each(|d| d.localize(lang));
        self.solve.localize(lang);
        self.assumptions.localize(lang);
    }
}

/// 検査の種類の数。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct CheckCounts {
    pub drawing: usize,
    pub electrical: usize,
}

/// シート1枚で行う図面の検査の種類 (指摘コード)。
const SHEET_CHECKS: &[&str] = &[
    "potential.conflict",
    "erc.cable_core_duplicate",
    "erc.cable_core_free",
    "erc.cable_core_unknown",
    "erc.cable_core_overflow",
    "erc.cable_core_unassigned",
    "erc.cable_cores_shorted",
    "erc.cable_run_end_detached",
    "erc.contact_pole_repeated",
    "erc.dangling_label",
    "erc.dangling_wire",
    "device.tag_duplicate",
    "erc.empty_net_name",
    "erc.empty_reference",
    "erc.label_conflict",
    "erc.leader_target_missing",
    "erc.outside_paper",
    "erc.pin_group_invalid",
    "erc.pin_group_overlap",
    "erc.pin_group_unknown_pin",
    "erc.pin_group_unsupported",
    "erc.pin_on_wire",
    "erc.port_contact_unmatched",
    "erc.port_to_plain_pin",
    "erc.unconnected_pin",
    "erc.view_part_mismatch",
    "erc.view_pin_repeated",
    "erc.wire_overlap",
    "wireno.duplicate_text",
    "wireno.net_has_two",
    "wireno.shared_by_nets",
];

/// プロジェクト全体の検証で追加する図面の検査の種類 (指摘コード)。
const PROJECT_CHECKS: &[&str] = &[
    "conn.attribute_conflict",
    "conn.data_orphaned",
    "conn.sequence_stale",
    "conn.terminal_many_wires",
    "conn.terminal_overfilled",
    "erc.coil_without_contact",
    "erc.contact_overflow",
    "erc.invalid_contact_config",
    "device.function_unassigned",
    "device.generated_terminals",
    "device.invalid_function_template",
    "erc.mate_one_sided",
    "erc.mate_pole_mismatch",
    "erc.mate_unknown",
    "erc.orphan_contact",
    "erc.port_contact_by_label",
    "erc.port_label_unsplit",
    "erc.terminal_swap_unknown",
    "terminal.accessory_invalid",
    "terminal.jumper_invalid",
    "strip.jumper_unknown_terminal",
];

/// 盤レイアウトの検査の種類 (指摘コード)。プロジェクト全体の検証で行う。
const PANEL_CHECKS: &[&str] = &[
    "panel.off_rail",
    "panel.orphan_footprint",
    "panel.overlap",
    "panel.rail_fill",
];

/// 電気の検査の種類 (指摘コード)。
const ELECTRICAL_CHECKS: &[&str] = &[
    "elec.breaking_capacity",
    "elec.coil_voltage",
    "elec.fuse_rating",
    "elec.load_not_energized",
    "elec.pe_missing",
    "elec.protection_exceeds_wire",
    "elec.unreachable_load",
    "elec.unreadable_value",
    "elec.voltage_class_mixed",
    "elec.voltage_drop",
    "elec.wire_ampacity",
];

/// シート1枚の検証。指摘に加えて、回路計算の状態と計算の前提を返す (UI向け)。
pub fn verify_sheet_report(sheet: &Sheet, symbols: &[SymbolDef]) -> VerifyReport {
    report_with(sheet, symbols, crate::ngspice::find_ngspice().as_deref())
}

/// [`verify_sheet_report`] の、ほかのシートのケーブルの芯が届くピンを接続済みとする版。
pub(crate) fn sheet_report_in(project: &crate::model::Project, sheet: &Sheet) -> VerifyReport {
    let cross = if sheet.is_variant() { CrossCores::default() } else { CrossCores::collect(project.real_sheets()) };
    let mut report =
        report_linked(sheet, &crate::symbol::sheet_symbol_defs(sheet), &cross, crate::ngspice::find_ngspice().as_deref());
    recheck_wire_numbers(project, sheet, &mut report.diagnostics);
    report
}

/// ngspiceの実行ファイルを指定して検証する (None は未検出)。
fn report_with(sheet: &Sheet, symbols: &[SymbolDef], exe: Option<&std::path::Path>) -> VerifyReport {
    let mut report = report_linked(sheet, symbols, &CrossCores::default(), exe);
    crate::protection::apply_to_sheet(sheet, &mut report);
    report
}

fn report_linked(sheet: &Sheet, symbols: &[SymbolDef], cross: &CrossCores, exe: Option<&std::path::Path>) -> VerifyReport {
    if sheet.is_panel() {
        return VerifyReport {
            diagnostics: Vec::new(),
            solve: SolveStatus::NotRun {
                reason: crate::lang::Text::new("盤レイアウトシートは回路計算の対象外です", "Panel layout sheets are not subject to circuit calculation"),
                cause: NotRunCause::NotApplicable,
            },
            assumptions: Vec::new(),
            checks: CheckCounts::default(),
            partial: false,
        };
    }
    let mut netlist = sheet_netlist(sheet, symbols, true);
    cross.link(sheet, symbols, &mut netlist);
    report_scoped(sheet, symbols, &netlist, exe, Scope::Sheet, &mut Drops::unused())
}

/// 検証する範囲。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Scope {
    /// シート1枚 (ERC・電気検証・ケーブル・ポート)。
    Sheet,
    /// 回路図シートを全部まとめた1枚の電気検証だけ。
    Project,
}

/// `netlist` は `sheet` のネットリスト (接点の状態によらないので、c接点の両側の計算で使い回す)。
fn report_scoped(
    sheet: &Sheet,
    symbols: &[SymbolDef],
    netlist: &SheetNetlist,
    exe: Option<&std::path::Path>,
    scope: Scope,
    drops: &mut Drops,
) -> VerifyReport {
    // 値を読み取れない電源と変換器は、外して計算する。それらの部品につながらない回路は、その結果で判定する
    // 交流の電源も外す。計算しない理由は、電源の指摘が示す
    let ac_sources: BTreeSet<EntityId> = crate::rating::rating_issues(sheet, symbols, &DeckOptions::default())
        .into_iter()
        .filter(|i| i.error == crate::rating::RatingError::Alternating)
        .map(|i| i.entity_id)
        .collect();
    let without_ac = DeckOptions { left_out: ac_sources.clone(), ..Default::default() };
    let unreadable = crate::spice::unreadable_supplies(sheet, symbols, &without_ac);
    // 計算しない電源につながる変換器は、入力の電圧が足りているものとして、その先の回路を計算する
    let skipped: BTreeSet<EntityId> = unreadable.iter().map(|d| d.0).collect();
    let left_out: BTreeSet<EntityId> = match exe {
        Some(_) => skipped.union(&ac_sources).copied().collect(),
        None => ac_sources.clone(),
    };
    let mut partly = false;
    let nets = &netlist.nets;
    // ngspiceがあるときは、接点を閉じて電源が短絡する回路を、同時に閉じない組に分けて計算する (近似計算には短絡がない)
    let plan = |changeover| match exe {
        Some(_) => plan_contacts(sheet, symbols, changeover, &left_out),
        None => ContactPlan::default(),
    };
    let mut plans = vec![(ContactPosition::Rest, plan(ContactPosition::Rest))];
    let mut passes: Option<(Solve, Vec<Finding>)> = None;
    let mut all_solved = true;
    let mut index = 0;
    while index < plans.len() {
        let (changeover, open_sets) = (plans[index].0, plans[index].1.open_sets.clone());
        for open in &open_sets {
            let mut pass = simulate(all_closed_deck(sheet, symbols, changeover, open, &left_out), exe);
            if !skipped.is_empty() && !pass.has_source {
                // ほかに電源がなければ、計算できる回路はない
                pass = simulate(all_closed_deck(sheet, symbols, changeover, open, &ac_sources), exe);
            }
            all_solved &= pass.result.is_some();
            let findings = match &pass.result {
                Some(sim) if !skipped.is_empty() => {
                    partly = true;
                    pass.status = SolveStatus::Failed { reason: partly_reason(sheet, &skipped), cause: FailCause::Deck };
                    partly_solved(sheet, symbols, nets, sim, scope, &skipped, drops)
                }
                result => electrical(sheet, symbols, nets, result.as_ref(), scope, drops),
            };
            match &mut passes {
                None => passes = Some((pass, findings)),
                Some((solved, found)) => {
                    merge_findings(found, findings, all_solved);
                    for warning in pass.device_warnings {
                        if !solved.device_warnings.contains(&warning) {
                            solved.device_warnings.push(warning);
                        }
                    }
                    if matches!(pass.status, SolveStatus::Failed { .. }) && !matches!(solved.status, SolveStatus::Failed { .. }) {
                        solved.status = pass.status;
                    }
                }
            }
        }
        // c接点があるシートは切り替えた側も計算し、初めて出た指摘を足す (近似計算は接点の側を区別しないので1回でよい)
        let has_source = passes.as_ref().is_some_and(|p| p.0.has_source);
        if index == 0 && exe.is_some() && has_source && has_switching_contact(sheet, symbols) {
            plans.push((ContactPosition::Operated, plan(ContactPosition::Operated)));
        }
        index += 1;
    }
    let (mut solved, found) = passes.expect("状態は1つ以上ある");
    let electrical = found.into_iter().map(|f| f.diagnostic);
    let mut diagnostics = match scope {
        Scope::Sheet => {
            let mut connected = connected_pins(nets);
            // ほかのシートのケーブルの芯だけがつながるピン
            let reached = netlist.loose.iter().filter(|(_, names)| names.names.iter().any(|n| crate::cable_cross::is_cross(n)));
            connected.extend(reached.flat_map(|(net, _)| net.pins.iter().map(|p| (p.entity_id, p.pin.as_str()))));
            let mut all = erc(sheet, symbols, netlist, &connected);
            all.extend(electrical);
            // 多芯ケーブルの芯数超過 (M4 §5)
            all.extend(crate::cable::check_cables(sheet));
            all.extend(crate::port::check_ports(sheet));
            all.extend(crate::potential::sheet_conflicts(sheet, symbols));
            all
        }
        Scope::Project => electrical.collect(),
    };

    for (id, message) in &solved.device_warnings {
        diagnostics.push(Diagnostic {
            severity: Severity::Warning,
            code: "elec.device_excluded".into(),
            message: message.clone(),
            sheet_id: sheet.id,
            entity_ids: vec![*id],
        });
    }

    if partly {
        diagnostics.push(Diagnostic {
            severity: Severity::Info,
            code: NOT_JUDGED.into(),
            message: partly_reason(sheet, &skipped),
            sheet_id: sheet.id,
            entity_ids: skipped.iter().copied().collect(),
        });
    }

    let mut assumptions = Vec::new();
    if solved.has_source {
        let mut note = |severity: Severity, code: &str, message: Text| {
            diagnostics.push(Diagnostic { severity, code: code.into(), message, sheet_id: sheet.id, entity_ids: Vec::new() });
        };
        match &solved.status {
            SolveStatus::Solved => {}
            SolveStatus::Failed { reason, .. } if partly => note(Severity::Warning, "elec.solve_failed", sentence(reason)),
            SolveStatus::Failed { reason, .. } => note(
                Severity::Warning,
                "elec.solve_failed",
                Text::new(
                    format!("回路計算に失敗しました。電流と電圧は近似計算で判定しています (原因: {reason})"),
                    format!("The circuit calculation failed. Current and voltage are judged by approximate calculation (cause: {})", reason.get(Lang::En)),
                ),
            ),
            SolveStatus::NotRun { .. } => note(
                Severity::Info,
                "elec.approximate_mode",
                crate::lang::Text::new("ngspiceが見つからないため、電流と電圧は近似計算で判定しています。ngspiceを導入すると回路計算で判定します", "ngspice was not found, so current and voltage are judged by approximate calculation. Install ngspice to judge by circuit calculation"),
            ),
        }
        assumptions = crate::sim::assumptions_for(ContactMode::AllClosed { changeover: ContactPosition::Rest }, &sheet.electrical);
        for note in contact_notes(&plans.iter().map(|p| &p.1).collect::<Vec<_>>()) {
            if note.assumed {
                assumptions.push(sentence(&note.message));
            }
            diagnostics.push(Diagnostic {
                severity: note.severity,
                code: EXCLUSIVE_CONTACTS.into(),
                message: note.message,
                sheet_id: sheet.id,
                entity_ids: note.contacts,
            });
        }
        let mut note = |severity: Severity, code: &str, message: Text| {
            diagnostics.push(Diagnostic { severity, code: code.into(), message, sheet_id: sheet.id, entity_ids: Vec::new() });
        };
        note(Severity::Info, "elec.assumptions", assumptions_message(&assumptions));
    } else {
        let defs = crate::symbol::DefIndex::new(symbols);
        let has_load = sheet
            .entities
            .values()
            .any(|e| matches!(e, Entity::Symbol(s) if defs.get(s).is_some_and(|d| draws_current(&d))));
        // 交流の電源だけのときは、その電源と負荷ごとの指摘が理由を示す
        if has_load && ac_sources.is_empty() {
            let message = match scope {
                Scope::Sheet => Text::new(
                    "このシートに電源がないため、電流と電圧は計算していません。別のシートから給電される回路は、プロジェクト全体の検証で計算します",
                    "This sheet has no power supply, so current and voltage are not calculated. Circuits supplied from another sheet are calculated by the project-wide verification",
                ),
                Scope::Project => Text::new("電源がないため、電流と電圧は計算していません", "There is no power supply, so current and voltage are not calculated"),
            };
            diagnostics.push(Diagnostic {
                severity: Severity::Info,
                code: "elec.not_evaluated".into(),
                message,
                sheet_id: sheet.id,
                entity_ids: Vec::new(),
            });
        }
        if !ac_sources.is_empty() {
            let reason = t!("計算できる電源がありません。交流の電源は計算しません: {}", "There is no power supply that can be calculated. AC supplies are not calculated: {}"; part_names(sheet, &ac_sources));
            solved.status = SolveStatus::NotRun { reason, cause: NotRunCause::NoSource };
        } else if scope == Scope::Project {
            solved.status = SolveStatus::NotRun { reason: crate::lang::Text::new("プロジェクトに電源がありません", "The project has no power supply"), cause: NotRunCause::NoSource };
        }
    }
    let checks = CheckCounts { drawing: SHEET_CHECKS.len(), electrical: ELECTRICAL_CHECKS.len() };
    VerifyReport { diagnostics, solve: solved.status, assumptions, checks, partial: partly }
}

/// 文を「。」(英語は ".") で終える。
fn sentence(text: &Text) -> Text {
    Text::new(format!("{text}。"), format!("{}.", text.get(Lang::En)))
}

/// 「計算の前提」の指摘の文。
fn assumptions_message(assumptions: &[Text]) -> Text {
    let all = Text::join(assumptions, " ", " ");
    Text::new(format!("計算の前提: {all}"), format!("Calculation assumptions: {}", all.get(Lang::En)))
}

/// 部品の参照記号 (無ければシンボルの種類) を並べた文字。
fn part_names(sheet: &Sheet, ids: &BTreeSet<EntityId>) -> String {
    let names: BTreeSet<&str> = ids
        .iter()
        .filter_map(|id| match sheet.entities.get(id) {
            Some(Entity::Symbol(s)) if s.reference.is_empty() => Some(s.symbol_id.as_str()),
            Some(Entity::Symbol(s)) => Some(s.reference.as_str()),
            _ => None,
        })
        .collect();
    names.into_iter().collect::<Vec<_>>().join(", ")
}

/// 値を読み取れない部品につながる回路だけを、近似計算で判定したことの説明。
fn partly_reason(sheet: &Sheet, skipped: &BTreeSet<EntityId>) -> Text {
    let names = part_names(sheet, skipped);
    t!("電源か変換器の値を読み取れないため、{names} につながる回路は近似計算で判定しています。ほかの回路は回路計算の結果で判定しています", "The value of a supply or converter cannot be read, so the circuits connected to {names} are judged by approximate calculation. Other circuits are judged by the circuit calculation results")
}

/// 値を読み取れない電源と変換器 (`skipped`) を外して解いた結果での電気検証。
///
/// 外した部品につながる回路には、解に入っていない電流が流れる (共通の 0V の電線など)。そこは近似計算でも判定し、
/// 重いほうの指摘を残す。
fn partly_solved(
    sheet: &Sheet,
    symbols: &[SymbolDef],
    nets: &[Net],
    sim: &SimResult,
    scope: Scope,
    skipped: &BTreeSet<EntityId>,
    drops: &mut Drops,
) -> Vec<Finding> {
    let affected = connected_to(sheet, symbols, nets, sim, skipped);
    let touches = |f: &Finding| f.diagnostic.entity_ids.first().is_some_and(|id| affected.contains(id));
    let mut solved_drops = drops.like();
    let mut found = electrical(sheet, symbols, nets, Some(sim), scope, &mut solved_drops);
    found.retain(|f| ![LOAD_NOT_ENERGIZED, VOLTAGE_DROP_NO_SUPPLY].contains(&f.diagnostic.code.as_str()) || !touches(f));
    let mut approximate_drops = drops.like();
    let mut approximate = electrical(sheet, symbols, nets, None, scope, &mut approximate_drops);
    for f in approximate.iter_mut().filter(|f| f.diagnostic.code == VOLTAGE_DROP_UNEVALUATED) {
        f.diagnostic.entity_ids.retain(|id| affected.contains(id));
        f.diagnostic.message = unevaluated_message(f.diagnostic.entity_ids.len());
    }
    approximate.retain(touches);
    merge_findings(&mut found, approximate, false);
    // 値も指摘と同じように選ぶ
    let unconnected = [Some(DropReason::NotEnergized), Some(DropReason::NoSupply)];
    solved_drops.loads.retain(|id, d| !unconnected.contains(&d.reason) || !affected.contains(id));
    approximate_drops.loads.retain(|id, _| affected.contains(id));
    solved_drops.merge(approximate_drops);
    drops.merge(solved_drops);
    found
}

/// `skipped` の部品から、導通部品と、解で電流が流れていない負荷をたどってつながる電線・ケーブル・部品。
fn connected_to(
    sheet: &Sheet,
    symbols: &[SymbolDef],
    nets: &[Net],
    sim: &SimResult,
    skipped: &BTreeSet<EntityId>,
) -> BTreeSet<EntityId> {
    let defs = crate::symbol::DefIndex::new(symbols);
    let opts = DeckOptions::default();
    let mut pin_net: BTreeMap<(EntityId, &str), Vec<usize>> = BTreeMap::new();
    for (ni, net) in nets.iter().enumerate() {
        for p in &net.pins {
            pin_net.entry((p.entity_id, p.pin.as_str())).or_default().push(ni);
        }
    }
    let mut flowing: BTreeMap<EntityId, f64> = BTreeMap::new();
    for el in sim.deck.component_elements.iter().filter(|el| el.kind == crate::spice::ElementKind::Load) {
        flowing.insert(el.entity_id, sim.amps(el));
    }
    let mut links: Vec<Vec<usize>> = Vec::new();
    for e in sheet.entities.values() {
        let Entity::Symbol(s) = e else { continue };
        let Some(def) = defs.get(s) else { continue };
        let of_pins = |pins: &[&str]| -> Vec<usize> { pins.iter().filter_map(|no| pin_net.get(&(s.id, *no))).flatten().copied().collect() };
        if is_conductor(&def) || is_bridging(&def) {
            links.extend(potential_groups(&def).iter().map(|group| of_pins(group)));
        } else if draws_current(&def) {
            let idle = load_current(s, &opts)
                .is_none_or(|rated| flowing.get(&s.id).copied().unwrap_or(0.0) < rated * ENERGIZED_RATIO);
            if idle {
                links.push(of_pins(&def.pins.iter().map(|p| p.number.as_str()).collect::<Vec<_>>()));
            }
        }
    }
    let mut reached: Vec<bool> = nets.iter().map(|net| net.pins.iter().any(|p| skipped.contains(&p.entity_id))).collect();
    let mut changed = true;
    while changed {
        changed = false;
        for link in links.iter().filter(|link| link.iter().any(|&ni| reached[ni])).collect::<Vec<_>>() {
            for &ni in link {
                changed |= !std::mem::replace(&mut reached[ni], true);
            }
        }
    }
    let mut out = skipped.clone();
    for (net, _) in nets.iter().zip(&reached).filter(|(_, reached)| **reached) {
        out.extend(&net.wire_ids);
        out.extend(net.pins.iter().map(|p| p.entity_id));
        out.extend(net.cable_cores.iter().map(|c| c.cable_id));
    }
    out
}

/// 電気検証の指摘と、同じ指摘どうしで重さを比べる値 (電流や電圧降下の割合。比べるものがなければ 0)。
struct Finding {
    diagnostic: Diagnostic,
    magnitude: f64,
    /// 同じ部品に複数の指摘があるときの区別 (ケーブルの芯の呼び)。
    key: Option<String>,
}

impl Finding {
    /// 重い順に比べるための値 (エラーが先、同じなら値の大きいほう)。
    fn is_worse_than(&self, other: &Finding) -> bool {
        let rank = |f: &Finding| match f.diagnostic.severity {
            Severity::Error => 2,
            Severity::Warning => 1,
            Severity::Info => 0,
        };
        rank(self).cmp(&rank(other)).then(self.magnitude.total_cmp(&other.magnitude)).is_gt()
    }
}

/// c接点を切り替えた側の指摘を足す。同じ指摘は1回だけにし、重いほうを残す。
/// `both_solved` は両側とも回路計算ができたとき。
fn merge_findings(found: &mut Vec<Finding>, other: Vec<Finding>, both_solved: bool) {
    // 電流が流れない負荷は、両側のどちらでも流れないものだけを知らせる
    if both_solved {
        let idle = |list: &[Finding]| -> BTreeSet<EntityId> {
            let of_code = list.iter().filter(|f| f.diagnostic.code == LOAD_NOT_ENERGIZED);
            of_code.flat_map(|f| f.diagnostic.entity_ids.iter().copied()).collect()
        };
        let in_other = idle(&other);
        found.retain(|f| f.diagnostic.code != LOAD_NOT_ENERGIZED || in_other.contains(&f.diagnostic.entity_ids[0]));
    }
    for f in other {
        let d = &f.diagnostic;
        if both_solved && d.code == LOAD_NOT_ENERGIZED {
            continue;
        }
        let same = found.iter_mut().find(|g| {
            let (g, key) = (&g.diagnostic, &g.key);
            g.code == d.code
                && key == &f.key
                && match d.code.as_str() {
                    VOLTAGE_DROP_UNEVALUATED => true,
                    // 電圧降下は負荷 (先頭) ごと
                    VOLTAGE_DROP => g.entity_ids.first() == d.entity_ids.first(),
                    _ => g.entity_ids == d.entity_ids,
                }
        });
        match same {
            None => found.push(f),
            // 長さが未入力の電線は、両側の分をまとめて1件にする
            Some(g) if d.code == VOLTAGE_DROP_UNEVALUATED => {
                let ids = &mut g.diagnostic.entity_ids;
                for id in &d.entity_ids {
                    if !ids.contains(id) {
                        ids.push(*id);
                    }
                }
                g.diagnostic.message = unevaluated_message(ids.len());
            }
            Some(g) => {
                if f.is_worse_than(g) {
                    *g = f;
                }
            }
        }
    }
}

/// シート1枚のERC+電気検証。電流・電圧はngspiceのDC動作点解析を優先し、
/// ngspice未導入または計算の失敗ならグラフ近似へフォールバックする (その旨を指摘に出す)。
///
/// **盤レイアウトシート ([`crate::model::SheetKind::Panel`]) は対象外**。配線を持たない
/// シートなので、未接続ピンや宙ぶらりんの配線として指摘されるものが無い。盤の検査は
/// プロジェクト全体で行う ([`verify_project`] → [`crate::panel::panel_diagnostics`])。
pub fn verify_sheet(sheet: &Sheet, symbols: &[SymbolDef]) -> Vec<Diagnostic> {
    verify_sheet_report(sheet, symbols).diagnostics
}

/// プロジェクト全体のERC+電気検証。シートごとの検証に加え、ネットラベル関連のチェック
/// (`erc.label_conflict`) は**シートを跨いだ統合ネット** ([`crate::xref`]) で評価する。
/// これにより、同名ラベルで繋がった複数シートのネットは1ネットとして扱われ、
/// 1件の指摘にまとまる。コイル⇔接点のクロスリファレンス
/// ([`crate::relay_xref::relay_diagnostics`]) も同じ理由でここで評価する。
pub fn verify_project(project: &crate::model::Project) -> Vec<Diagnostic> {
    verify_project_report(project).diagnostics
}

/// [`verify_project`] の指摘に加えて、回路図全体の回路計算の状態と計算の前提を返す。
///
/// 電気検証は、盤レイアウトと整えバリアントを除く全シートをまとめて1回行う (同名のネットラベルでつながる)。
/// 整えバリアントの複製シートは、そのシート単体で検証する。
pub fn verify_project_report(project: &crate::model::Project) -> VerifyReport {
    project_report_with(project, crate::ngspice::find_ngspice().as_deref())
}

fn project_report_with(project: &crate::model::Project, exe: Option<&std::path::Path>) -> VerifyReport {
    let project = &*crate::device_view::distinct_view(project);
    let mut diags = Vec::new();
    let project = &*crate::connection_data::with_connection_lengths(project);
    // 電気特性を属性として読めるようにしたシート
    let resolved: Vec<std::borrow::Cow<Sheet>> =
        project.sheets.iter().map(|s| crate::electrical::resolved_sheet(project, s)).collect();
    // 盤レイアウトと整えバリアントを除く、回路図シートのネットリスト (電気検証でも使う)
    let schematic = schematic_nets(&resolved);
    let cables = crate::cable_check::CableIndex::new(project);
    let joined = joined_nets(&schematic);
    let connected = connected_pins(&joined);
    let mut own_nets = schematic.iter();
    for sheet in resolved.iter().map(|s| &**s).filter(|s| !s.is_panel()) {
        let found = if sheet.is_variant() {
            // 計算についての通知は、プロジェクト全体の分だけを出す
            let mut found = report_with(sheet, &crate::symbol::sheet_symbol_defs(sheet), exe).diagnostics;
            crate::cable::recheck_cables(&cables, sheet, &mut found);
            recheck_wire_numbers(project, sheet, &mut found);
            found.retain(|d| {
                // すべて閉じた状態で計算した警告は残し、分けて計算した通知は出さない
                let split_note = d.code == EXCLUSIVE_CONTACTS && d.severity == Severity::Info;
                !split_note && !["elec.assumptions", "elec.not_evaluated", "elec.approximate_mode"].contains(&d.code.as_str())
            });
            found
        } else {
            let own = own_nets.next().expect("回路図シートごとに1つある");
            let mut found = erc(sheet, &own.defs, &own.netlist, &connected);
            found.extend(crate::cable::check_cables_with(&cables, sheet));
            found.extend(crate::port::check_ports(sheet));
            found
        };
        // ラベル競合・接点の極の重なりは、シート単位ではなくプロジェクト全体で評価し直す
        // (ラベルでつながったシートを跨ぐネットを1つとして数えるため。二重に出さない)。
        // 参照記号の重複と線番も同じ。ただし整えバリアントはプロジェクト全体の対象外なので、そのシートの分を残す
        let variant = sheet.is_variant();
        diags.extend(found.into_iter().filter(|d| {
            d.code != LABEL_CONFLICT
                && d.code != CONTACT_POLE_REPEATED
                && (variant || ![DUPLICATE_REFERENCE, WIRE_NUMBER_DUPLICATE, WIRE_NUMBER_SHARED, WIRE_NUMBER_CONFLICT].contains(&d.code.as_str()))
        }));
    }
    let mut electrical = project_electrical(&schematic, exe, &mut Drops::unused());
    diags.extend(electrical.diagnostics);
    diags.extend(crate::potential::project_potentials(project).conflicts);
    let netlist = crate::xref::extract_netlist_project(project);
    diags.extend(project_label_conflicts(&netlist));
    diags.extend(project_contact_poles(project, &netlist));
    // 1つの機器を複数の図に分けて描く部分表示は、ピンの重なりと型番の食い違いをプロジェクト全体で見る
    diags.extend(view_diagnostics(project));
    // 参照記号の重複と線番は、シートを跨いで数える
    diags.extend(project_duplicate_references(project));
    diags.extend(project_wire_numbers(project));
    // コイル⇔接点も1デバイスがシートを跨ぐので、プロジェクト全体で評価する
    diags.extend(crate::relay_xref::relay_diagnostics(project));
    diags.extend(crate::relay_xref::generated_terminal_notices(project));
    let charts = crate::terminal_chart::ProjectCharts::new(project);
    diags.extend(crate::terminal_chart::terminal_diagnostics(project, &charts));
    // 盤レイアウト (回路図と盤の突き合わせ) もプロジェクト全体で評価する
    diags.extend(crate::panel::panel_diagnostics(project));
    // 嵌合コネクタ対 (G14) もmates_withが他シートの参照記号を指しうるので、プロジェクト全体で評価する
    diags.extend(crate::mate::mate_diagnostics(project));
    // ポートのラベルはシートを跨ぐので、プロジェクト全体で評価する
    diags.extend(crate::port::port_label_diagnostics(project));
    // 1つの接続の配線で線色・線径・品番が違う
    diags.extend(crate::connection::conflict_diagnostics(charts.table()));
    diags.extend(crate::connection_data::diagnostics(project, charts.table()));
    if let Some(note) = crate::net_sequence::calculation_note(charts.table()).filter(|_| !electrical.assumptions.is_empty()) {
        electrical.assumptions.push(note.clone());
        for d in diags.iter_mut().filter(|d| d.code == "elec.assumptions") {
            d.message.push(&format!(" {note}"), &format!(" {}", note.get(Lang::En)));
        }
    }
    crate::device_function::name_terminals(project, &mut diags);
    let checks = if project.sheets.iter().any(|s| !s.is_panel()) {
        CheckCounts {
            drawing: SHEET_CHECKS.len() + PROJECT_CHECKS.len() + PANEL_CHECKS.len(),
            electrical: ELECTRICAL_CHECKS.len(),
        }
    } else if !project.sheets.is_empty() {
        // 盤レイアウトだけの図面では、盤の検査だけをする
        CheckCounts { drawing: PANEL_CHECKS.len(), electrical: 0 }
    } else {
        CheckCounts::default()
    };
    let mut report =
        VerifyReport { diagnostics: diags, solve: electrical.solve, assumptions: electrical.assumptions, checks, partial: electrical.partial };
    crate::ac_calc::apply_to_report(project, &mut report, None);
    crate::protection::apply_to_report(project, &mut report, None);
    report
}

/// 盤レイアウトと整えバリアントを除くシートの、ラベルとケーブルでつないだネットリスト。
fn schematic_nets<'a>(resolved: &'a [std::borrow::Cow<'a, Sheet>]) -> Vec<SheetNets<'a>> {
    let mut schematic: Vec<SheetNets> =
        resolved.iter().map(|s| &**s).filter(|s| !s.is_panel() && !s.is_variant()).map(SheetNets::new).collect();
    let cross = CrossCores::collect(schematic.iter().map(|s| s.sheet));
    for s in &mut schematic {
        cross.link(s.sheet, &s.defs, &mut s.netlist);
    }
    schematic
}

/// 直流の電圧降下の値。[`verify_project_report`] の電気検証をそのまま行い、指摘の代わりに値を受け取る。
/// `variant` はその整えバリアントのシートの検証。
pub(crate) fn dc_drops(
    project: &crate::model::Project,
    variant: Option<SheetId>,
    exe: Option<&std::path::Path>,
    detail: Option<EntityId>,
) -> Drops {
    let project = &*crate::device_view::distinct_view(project);
    let project = &*crate::connection_data::with_connection_lengths(project);
    let resolved: Vec<std::borrow::Cow<Sheet>> =
        project.sheets.iter().map(|s| crate::electrical::resolved_sheet(project, s)).collect();
    let mut drops = Drops::of(detail);
    match variant {
        Some(id) => {
            if let Some(sheet) = resolved.iter().find(|s| s.id == id) {
                let symbols = crate::symbol::sheet_symbol_defs(sheet);
                let netlist = sheet_netlist(sheet, &symbols, true);
                report_scoped(sheet, &symbols, &netlist, exe, Scope::Sheet, &mut drops);
            }
        }
        None => {
            project_electrical(&schematic_nets(&resolved), exe, &mut drops);
        }
    }
    drops
}

/// 回路図シートを1枚にまとめて電気検証し、指摘を元のシートに割り当てる。
fn project_electrical(sheets: &[SheetNets], exe: Option<&std::path::Path>, drops: &mut Drops) -> VerifyReport {
    let Some(first) = sheets.first() else {
        return VerifyReport {
            diagnostics: Vec::new(),
            solve: SolveStatus::NotRun { reason: Text::new("回路図シートがありません", "There is no schematic sheet"), cause: NotRunCause::NotApplicable },
            assumptions: Vec::new(),
            checks: CheckCounts::default(),
            partial: false,
        };
    };
    let (mut merged, defs, owner) = crate::project_sim::merged_sheet(sheets.iter().map(|s| (s.sheet, s.defs.as_slice())));
    merged.electrical = first.sheet.electrical.clone();
    let nets = SheetNetlist { nets: joined_nets(sheets), ..Default::default() };
    let mut report = report_scoped(&merged, &defs, &nets, exe, Scope::Project, drops);
    for d in &mut report.diagnostics {
        d.sheet_id = d.entity_ids.first().and_then(|id| owner.get(id)).copied().unwrap_or(first.sheet.id);
    }
    report
}

/// シート1枚と、そのシンボル定義・ネットリスト。
struct SheetNets<'a> {
    sheet: &'a Sheet,
    defs: Vec<SymbolDef>,
    netlist: SheetNetlist,
}

impl<'a> SheetNets<'a> {
    fn new(sheet: &'a Sheet) -> Self {
        let defs = crate::symbol::sheet_symbol_defs(sheet);
        let netlist = sheet_netlist(sheet, &defs, true);
        Self { sheet, defs, netlist }
    }
}

/// シートごとのネットを、同じ名前のネットラベル (と電源の印) でつないだネットリスト。
///
/// 全シートを1枚に描いた図面の [`extract_netlist`] と同じまとまりになる。
fn joined_nets(sheets: &[SheetNets]) -> Vec<Net> {
    crate::netlist::flat_nets(&sheets.iter().map(|s| &s.netlist).collect::<Vec<_>>())
}

/// 1つのネットに異なるネットラベルが混在している状態 (異電位ネットの直結) を
/// プロジェクト全体の統合ネットで探す。シートを跨いで繋がったネットも1件にまとまる。
fn project_label_conflicts(netlist: &crate::xref::ProjectNetlist) -> Vec<Diagnostic> {
    let mut diags = Vec::new();
    for net in &netlist.nets {
        if net.label_names.len() < 2 {
            continue;
        }
        let sheet_id = net
            .members
            .first()
            .map(|m| m.sheet_id)
            .unwrap_or_else(uuid::Uuid::nil);
        let entity_ids: Vec<EntityId> =
            net.members.iter().flat_map(|m| m.label_ids.clone()).collect();
        diags.push(Diagnostic {
            severity: Severity::Error,
            code: LABEL_CONFLICT.into(),
            message: t!("1つのネットに異なるネットラベルが混在しています: {}", "One net has different net labels: {}"; net.label_names.join(", ")),
            sheet_id,
            entity_ids,
        });
    }
    diags
}

/// 同じコネクタ (参照記号) の同じ極の接点が、プロジェクト全体の統合ネットで別々のネットにある、の指摘。
/// ネットラベルでつながったシートを跨ぐネットは1つのネットとして数える。1組につき1件だけ出す。
fn project_contact_poles(project: &crate::model::Project, netlist: &crate::xref::ProjectNetlist) -> Vec<Diagnostic> {
    let mut by_pole: BTreeMap<(String, String), BTreeMap<usize, Vec<(SheetId, EntityId)>>> = BTreeMap::new();
    let mut through_by_sheet: BTreeMap<SheetId, BTreeSet<String>> = BTreeMap::new();
    for sheet in &project.sheets {
        let throughs = crate::symbol::sheet_symbol_defs(sheet)
            .into_iter()
            .filter(|d| d.through)
            .map(|d| d.id)
            .collect();
        through_by_sheet.insert(sheet.id, throughs);
    }
    for (ni, net) in netlist.nets.iter().enumerate() {
        for member in &net.members {
            let (Some(sheet), Some(throughs)) =
                (project.sheet(member.sheet_id), through_by_sheet.get(&member.sheet_id))
            else {
                continue;
            };
            for p in &member.net.pins {
                if p.reference.trim().is_empty() {
                    continue;
                }
                let Some(Entity::Symbol(s)) = sheet.entities.get(&p.entity_id) else { continue };
                if !throughs.contains(&s.symbol_id) {
                    continue;
                }
                let ids = by_pole.entry((p.reference.clone(), p.pin.clone())).or_default().entry(ni).or_default();
                if !ids.iter().any(|(_, id)| *id == p.entity_id) {
                    ids.push((sheet.id, p.entity_id));
                }
            }
        }
    }
    let mut diags = Vec::new();
    for ((reference, pole), by_net) in &by_pole {
        if by_net.len() < 2 {
            continue;
        }
        let members: Vec<(SheetId, EntityId)> = by_net.values().flatten().copied().collect();
        diags.push(Diagnostic {
            severity: Severity::Error,
            code: CONTACT_POLE_REPEATED.into(),
            message: t!("コネクタ {reference} の極 {pole} の接点が、別々の{}つのネットにあります。極の番号を変えるか、同じネットにつなぐ", "The contacts of pole {pole} of connector {reference} are on {} separate nets. Change the pole number or connect them to the same net"; by_net.len()),
            sheet_id: members[0].0,
            entity_ids: members.iter().map(|(_, id)| *id).collect(),
        });
    }
    diags
}

/// 端子台のシンボルの分類。
const STRIP_KIND: &str = "terminal_strip";

/// 参照記号を使っているシンボル1個。
struct RefMember {
    sheet_id: SheetId,
    entity_id: EntityId,
    /// 参照記号を分け合える種類の分類。
    kind: String,
    /// リレーのコイルか ([`crate::relay_xref::relay_role`])。
    coil: bool,
    /// 接点構成を持つシンボルか (接点ブロックのある押しボタン)。
    blocks: bool,
    device: Option<crate::device::DeviceId>,
}

/// シートのシンボルを参照記号ごとに集める。空の参照記号と、ネットの印 (接地・電源) は数えない。
fn collect_references(sheet: &Sheet, symbols: &[SymbolDef], by_ref: &mut BTreeMap<String, Vec<RefMember>>) {
    let defs = crate::symbol::DefIndex::new(symbols);
    for e in sheet.entities.values() {
        let Entity::Symbol(s) = e else { continue };
        let reference = s.reference.trim();
        let def = defs.get(s);
        if reference.is_empty() || def.as_ref().is_some_and(|d| d.is_net_mark()) {
            continue;
        }
        let kind = if crate::plc::is_plc_module(&s.symbol_id) {
            // PLCモジュールは、配置したものとI/O図面に生成したもの (分割片を含む) が1つの参照記号を分け合う
            PLC_KIND.to_string()
        } else if crate::block::is_view(s) || crate::block::is_unit(s) {
            // 部分表示は、同じ参照記号どうしなら何個あっても1つの部品 (普通のシンボルと分け合えば重複)
            VIEW_KIND.to_string()
        } else if crate::mate::is_mate_half(&s.symbol_id) {
            MATE_HALF.to_string()
        } else if def.as_ref().is_some_and(|d| d.through) {
            // 貫通のシンボル (コネクタの接点) は、同じ参照記号 (コネクタ名) で何個置いてもよい
            format!("{THROUGH_KIND}:{}", s.symbol_id)
        } else if crate::terminal_chart::is_terminal_block(&s.symbol_id) {
            STRIP_KIND.to_string()
        } else if crate::device_table::has_aux_contacts(&s.symbol_id) {
            BREAKER_KIND.to_string()
        } else if crate::device_table::is_push_button(&s.symbol_id) {
            BUTTON_KIND.to_string()
        } else {
            def.as_ref().map(|d| d.category.clone()).unwrap_or_default()
        };
        by_ref.entry(reference.to_string()).or_default().push(RefMember {
            sheet_id: sheet.id,
            entity_id: s.id,
            kind,
            coil: crate::relay_xref::relay_role(&s.symbol_id) == Some(crate::relay_xref::RelayRole::Coil),
            blocks: s.attrs.get(crate::relay_xref::CONTACT_CONFIG_ATTR).is_some_and(|v| !v.trim().is_empty()),
            device: s.device,
        });
    }
}

/// 参照記号の重複 (`device.tag_duplicate`)。1枚のシートとプロジェクト全体で同じ規則を使う。
/// 指摘の文には、その参照記号を使うデバイスの数を書く。
/// 分け合えるのは、部分表示どうし、嵌合するプラグ+ソケット、同じ貫通シンボル、
/// コイルが1個以下のリレー (コイル+接点)、別々のモジュールではないPLCモジュール
/// (`separate_plc` = [`crate::plc::duplicate_module_refs`] の規則で別々と見なした参照記号)。
fn duplicate_reference_findings(
    by_ref: &BTreeMap<String, Vec<RefMember>>,
    separate_plc: &[String],
    sheet_name: impl Fn(SheetId) -> String,
) -> Vec<Diagnostic> {
    let mut diags = Vec::new();
    for (reference, members) in by_ref {
        let all = |kind: &str| members.iter().all(|m| m.kind == kind);
        let relay = all("relay");
        let coils = members.iter().filter(|m| m.coil).count();
        let breaker = members.iter().filter(|m| m.kind == BREAKER_KIND).count() == 1
            && coils == 0
            && members.iter().all(|m| m.kind == BREAKER_KIND || m.kind == "relay");
        let button = all(BUTTON_KIND) && members.iter().any(|m| m.blocks);
        let shared_ok = (relay && coils <= 1)
            || breaker
            || button
            || all(MATE_HALF)
            || all(VIEW_KIND)
            // 描く極の重ならない端子台のシンボルは、1台の端子台を分け合う (機器表が同じ機器にする)
            || (all(STRIP_KIND)
                && members.iter().all(|m| m.device.is_some() && m.device == members[0].device))
            || (all(PLC_KIND) && !separate_plc.contains(reference))
            // 貫通のシンボルだけが、同じ種類どうしで1つの参照記号を分け合う
            || (members[0].kind.starts_with(THROUGH_KIND) && all(&members[0].kind));
        if members.len() < 2 || shared_ok {
            continue;
        }
        let mut sheets: Vec<SheetId> = Vec::new();
        for m in members {
            if !sheets.contains(&m.sheet_id) {
                sheets.push(m.sheet_id);
            }
        }
        let devices: std::collections::BTreeSet<_> = members.iter().filter_map(|m| m.device).collect();
        let message = if relay && coils > 1 {
            t!("リレー {reference} のコイルが{coils}個あります。コイルは1つの参照記号に1個だけ置けます", "Relay {reference} has {coils} coils. Only one coil can be placed per reference")
        } else if devices.len() > 1 {
            t!("{reference} を{}つのデバイスで使用しています", "{reference} is used by {} devices"; devices.len())
        } else if sheets.len() > 1 {
            let names: Vec<String> = sheets.iter().map(|id| sheet_name(*id)).collect();
            Text::new(
                format!("参照記号 {reference} が{}回使われています (シート: {})", members.len(), names.join("、")),
                format!("Reference {reference} is used {} times (sheets: {})", members.len(), names.join(", ")),
            )
        } else {
            t!("参照記号 {reference} が{}回使われています", "Reference {reference} is used {} times"; members.len())
        };
        diags.push(Diagnostic {
            severity: Severity::Error,
            code: DUPLICATE_REFERENCE.into(),
            message,
            sheet_id: members[0].sheet_id,
            entity_ids: members.iter().map(|m| m.entity_id).collect(),
        });
    }
    diags
}

/// 整えバリアントと盤面を除く全シートの参照記号の重複。
fn project_duplicate_references(project: &crate::model::Project) -> Vec<Diagnostic> {
    let mut by_ref = BTreeMap::new();
    let sheets = || project.sheets.iter().filter(|s| !s.is_variant() && !s.is_panel());
    for sheet in sheets() {
        collect_references(sheet, &crate::symbol::sheet_symbol_defs(sheet), &mut by_ref);
    }
    let separate_plc = crate::plc::duplicate_module_refs_among(sheets());
    duplicate_reference_findings(&by_ref, &separate_plc, |id| project.sheet(id).map(|s| s.name.clone()).unwrap_or_default())
}

/// `5 (シート1, シート2)`: 番号と、その番号を書いた配線があるシートの名前。
fn with_sheets<'a>(
    sheet_of: &impl Fn(SheetId) -> Option<&'a Sheet>,
    wires: &[(SheetId, EntityId)],
    number: &str,
) -> String {
    let mut names: Vec<&str> = Vec::new();
    for (sheet_id, id) in wires {
        let Some(sheet) = sheet_of(*sheet_id) else { continue };
        let written = matches!(sheet.entities.get(id), Some(Entity::Wire(w)) if w.net.as_deref().map(str::trim) == Some(number));
        if written && !names.contains(&sheet.name.as_str()) {
            names.push(&sheet.name);
        }
    }
    format!("{number} ({})", names.join(", "))
}

/// 線番 ([`crate::model::Wire::net`]) の検査。`nets` はネットごとの配線。
/// (1) 同じ線番が別々のネットの配線にある、(2) 1つのネットに違う線番がある、を指摘する。
///
/// 接続側の変更で [`crate::netlist`] が線番の衝突を報告するようになったら、
/// ここで数え直さずにネットリストの衝突の一覧を読めばよい。
fn wire_number_findings<'a>(
    sheet_of: impl Fn(SheetId) -> Option<&'a Sheet>,
    nets: &[Vec<(SheetId, EntityId)>],
) -> Vec<Diagnostic> {
    // ポートのネットは接点ごとに分かれ、1本の配線を共有する。配線を共有するネットは同じネットとして数える
    let mut group: Vec<usize> = (0..nets.len()).collect();
    let mut first_by_wire: BTreeMap<EntityId, usize> = BTreeMap::new();
    for (ni, net) in nets.iter().enumerate() {
        for (_, id) in net {
            let other = *first_by_wire.entry(*id).or_insert(ni);
            let (from, to) = (group[ni], group[other]);
            if from != to {
                group.iter_mut().filter(|g| **g == from).for_each(|g| *g = to);
            }
        }
    }

    let mut diags = Vec::new();
    // 文字ごとの、(ネット, 指している線番) と配線。表を指さない線番は、ネットごとに別の番号として数える
    type Uses = (BTreeSet<(usize, Result<uuid::Uuid, usize>)>, Vec<(SheetId, EntityId)>);
    let mut by_number: BTreeMap<&str, Uses> = BTreeMap::new();
    let mut conflicts: BTreeSet<BTreeSet<EntityId>> = BTreeSet::new();
    for (ni, net) in nets.iter().enumerate() {
        let mut numbers = BTreeSet::new();
        let mut numbered = Vec::new();
        for &(sheet_id, id) in net {
            let Some(Entity::Wire(w)) = sheet_of(sheet_id).and_then(|s| s.entities.get(&id)) else { continue };
            let Some(number) = w.net.as_deref().map(str::trim).filter(|n| !n.is_empty()) else { continue };
            numbers.insert(number);
            numbered.push((sheet_id, id));
            let entry = by_number.entry(number).or_default();
            entry.0.insert((group[ni], w.number.map(|r| r.id).ok_or(group[ni])));
            if !entry.1.contains(&(sheet_id, id)) {
                entry.1.push((sheet_id, id));
            }
        }
        if numbers.len() >= 2 && conflicts.insert(numbered.iter().map(|(_, id)| *id).collect()) {
            let across = numbered.iter().any(|(sheet, _)| *sheet != numbered[0].0);
            diags.push(Diagnostic {
                severity: Severity::Warning,
                code: WIRE_NUMBER_CONFLICT.into(),
                message: t!("1つのネットに異なる線番があります: {}", "One net has different wire numbers: {}"; numbers.clone()
                        .into_iter()
                        .map(|number| if across { with_sheets(&sheet_of, &numbered, number) } else { number.to_string() })
                        .collect::<Vec<_>>()
                        .join(", ")),
                sheet_id: numbered[0].0,
                entity_ids: numbered.iter().map(|(_, id)| *id).collect(),
            });
        }
    }
    for (number, (uses, wires)) in by_number {
        let groups: BTreeSet<usize> = uses.iter().map(|(g, _)| *g).collect();
        if groups.len() < 2 {
            continue;
        }
        let mut nets_of: BTreeMap<Result<uuid::Uuid, usize>, usize> = BTreeMap::new();
        for (_, id) in &uses {
            *nets_of.entry(*id).or_default() += 1;
        }
        let mut push = |code: &str, message: Text| {
            diags.push(Diagnostic {
                severity: Severity::Error,
                code: code.into(),
                message,
                sheet_id: wires[0].0,
                entity_ids: wires.iter().map(|(_, id)| *id).collect(),
            });
        };
        // 1つの線番が切れて2つ以上のネットに分かれた
        if nets_of.values().any(|n| *n >= 2) {
            push(WIRE_NUMBER_SHARED, t!("線番 {number} を持つ配線が、別々の{}つのネットに分かれています", "Wires with wire number {number} are split into {} separate nets"; groups.len()));
        }
        // 同じ文字の線番が2つ以上ある
        if nets_of.len() >= 2 {
            push(WIRE_NUMBER_DUPLICATE, t!("線番 {number} が、別々の{}つのネットに使われています", "Wire number {number} is used on {} separate nets"; groups.len()));
        }
    }
    diags
}

/// 整えバリアントと盤面を除く全シートの線番の検査。同名のネットラベルでつながったシートは1つのネット。
/// ネットの数え方は線番を付けるときと同じ ([`crate::number_table::wire_groups`])。
fn project_wire_numbers(project: &crate::model::Project) -> Vec<Diagnostic> {
    if project.wire_numbering.scope == crate::numbering_rule::NumberingScope::Connection {
        return connection_wire_numbers(project);
    }
    let project = &*crate::connection_number::by_net(project);
    let sheets: Vec<&Sheet> = project.sheets.iter().filter(|s| !s.is_variant() && !s.is_panel()).collect();
    let mut diags = wire_number_findings(|id| project.sheet(id), &crate::number_table::wire_groups(&sheets, project.wire_numbering.through_terminal));
    // 重複の禁止がシートごとなら、同じ文字の線番はシートの中だけで数える
    if project.wire_numbering.unique_in == crate::numbering_rule::Scope::Sheet {
        diags.retain(|d| d.code != WIRE_NUMBER_DUPLICATE);
        for sheet in &sheets {
            let own = wire_number_findings(|id| project.sheet(id), &crate::number_table::wire_groups(&[*sheet], project.wire_numbering.through_terminal));
            diags.extend(own.into_iter().filter(|d| d.code == WIRE_NUMBER_DUPLICATE));
        }
    }
    diags
}

/// シート1枚の検証の線番の指摘を、線番の書式に合わせて作り直す。シートの図面だけからは、端子で番号を変える
/// 書式と接続ごとの番号がわからない。
fn recheck_wire_numbers(project: &crate::model::Project, sheet: &Sheet, diags: &mut Vec<Diagnostic>) {
    use crate::numbering_rule::{NumberingScope, ThroughTerminal};
    let rule = &project.wire_numbering;
    let plain = rule.scope == NumberingScope::Net && rule.through_terminal == ThroughTerminal::Keep;
    if sheet.is_panel() || plain && !crate::connection_number::has_numbers(project) {
        return;
    }
    diags.retain(|d| ![WIRE_NUMBER_DUPLICATE, WIRE_NUMBER_SHARED, WIRE_NUMBER_CONFLICT].contains(&d.code.as_str()));
    if sheet.is_variant() {
        let groups = crate::number_table::wire_groups(&[sheet], rule.through_terminal);
        diags.extend(wire_number_findings(|_| Some(sheet), &groups));
        return;
    }
    let here = |d: &Diagnostic| d.entity_ids.iter().any(|id| sheet.entities.contains_key(id));
    diags.extend(project_wire_numbers(project).into_iter().filter(here).map(|mut d| {
        d.sheet_id = sheet.id;
        d.entity_ids.retain(|id| sheet.entities.contains_key(id));
        d
    }));
}

/// 接続ごとの書式の線番の検査。同じ番号を持つ接続は1つのネットの中ならよい (書式を変える前の番号)。
fn connection_wire_numbers(project: &crate::model::Project) -> Vec<Diagnostic> {
    let holders = crate::connection_number::holders(project);
    let per_sheet = project.wire_numbering.unique_in == crate::numbering_rule::Scope::Sheet;
    let mut diags = Vec::new();
    let mut by_text: BTreeMap<(Option<SheetId>, &str), Vec<&crate::connection_number::Holder>> = BTreeMap::new();
    for holder in &holders {
        let written = |w: &(SheetId, EntityId)| match project.sheet(w.0)?.entities.get(&w.1)? {
            Entity::Wire(wire) => wire.net.as_deref().map(str::trim).filter(|n| !n.is_empty()),
            _ => None,
        };
        let own: BTreeSet<&str> = holder.own_wires.iter().filter_map(written).collect();
        let numbered: Vec<&(SheetId, EntityId)> = holder.own_wires.iter().filter(|w| written(w).is_some()).collect();
        if own.len() >= 2 {
            diags.push(Diagnostic {
                severity: Severity::Warning,
                code: WIRE_NUMBER_CONFLICT.into(),
                message: t!("1つの接続に異なる線番があります: {}", "One connection has different wire numbers: {}"; own.clone().into_iter().collect::<Vec<_>>().join(", ")),
                sheet_id: numbered[0].0,
                entity_ids: numbered.iter().map(|w| w.1).collect(),
            });
        }
        let Some(entry) = &holder.entry else { continue };
        if per_sheet {
            for sheet in &holder.sheets {
                by_text.entry((Some(*sheet), &entry.text)).or_default().push(holder);
            }
        } else {
            by_text.entry((None, &entry.text)).or_default().push(holder);
        }
    }
    for ((_, text), list) in by_text {
        let ids: BTreeSet<uuid::Uuid> = list.iter().filter_map(|h| h.entry.as_ref().map(|e| e.id)).collect();
        let nets: BTreeSet<usize> = list.iter().map(|h| h.net).collect();
        let wires: Vec<(SheetId, EntityId)> = list.iter().flat_map(|h| h.wires.iter().copied()).collect();
        let sheet_id = wires.first().map(|w| w.0).or_else(|| list[0].sheets.first().copied());
        let Some(sheet_id) = sheet_id else { continue };
        let mut push = |code: &str, message: Text| {
            diags.push(Diagnostic {
                severity: Severity::Error,
                code: code.into(),
                message,
                sheet_id,
                entity_ids: wires.iter().filter(|w| w.0 == sheet_id).map(|w| w.1).collect(),
            });
        };
        if ids.len() >= 2 {
            push(WIRE_NUMBER_DUPLICATE, t!("線番 {text} が、別々の{}つの接続に使われています", "Wire number {text} is used on {} separate connections"; list.len()));
        } else if nets.len() >= 2 {
            push(WIRE_NUMBER_SHARED, t!("線番 {text} を持つ接続が、別々の{}つのネットに分かれています", "The connections with wire number {text} are split into {} separate nets"; nets.len()));
        }
    }
    diags
}

/// 部分表示 ([`crate::block::is_view`]) のプロジェクト全体の検査。参照記号ごとに、シート順→シート内の並び順で
/// 部分表示を集め、(1) 同じピンの鍵を2つ以上の部分表示が出していれば `erc.view_pin_repeated` (エラー)、
/// (2) 空でない型番が食い違えば `erc.view_part_mismatch` (警告) を出す。参照記号が空の部分表示は部品として
/// まとめられないので対象にしない。整えバリアントの複製シートは元シートの写しなので数えない。
fn view_diagnostics(project: &crate::model::Project) -> Vec<Diagnostic> {
    // 参照記号 → 部分表示 (シートid, entity id, 型番, ピンの鍵)
    let mut views: BTreeMap<String, Vec<(SheetId, EntityId, String, Vec<String>)>> = BTreeMap::new();
    for sheet in &project.sheets {
        if sheet.is_variant() {
            continue;
        }
        for e in sheet.entities.values() {
            let Entity::Symbol(s) = e else { continue };
            let reference = s.reference.trim();
            if reference.is_empty() || !crate::block::is_view(s) {
                continue;
            }
            views.entry(reference.to_string()).or_default().push((
                sheet.id,
                s.id,
                s.value.trim().to_string(),
                crate::block::pin_keys(&s.attrs),
            ));
        }
    }
    let mut diags = Vec::new();
    for (reference, list) in &views {
        let mut by_pin: BTreeMap<&str, Vec<(SheetId, EntityId)>> = BTreeMap::new();
        for (sheet_id, id, _, keys) in list {
            for key in keys.iter().collect::<BTreeSet<_>>() {
                by_pin.entry(key.as_str()).or_default().push((*sheet_id, *id));
            }
        }
        for (pin, owners) in &by_pin {
            if owners.len() >= 2 {
                diags.push(Diagnostic {
                    severity: Severity::Error,
                    code: VIEW_PIN_REPEATED.into(),
                    message: t!("{reference} のピン {pin} を{}つの部分表示が出しています。1つのピンは1つの部分表示だけに置く", "{} partial views show pin {pin} of {reference}. Place each pin on only one partial view"; owners.len()),
                    sheet_id: owners[0].0,
                    entity_ids: owners.iter().map(|(_, id)| *id).collect(),
                });
            }
        }
        let with_part: Vec<_> = list.iter().filter(|(_, _, value, _)| !value.is_empty()).collect();
        let distinct: BTreeSet<&str> = with_part.iter().map(|(_, _, v, _)| v.as_str()).collect();
        if distinct.len() >= 2 {
            diags.push(Diagnostic {
                severity: Severity::Warning,
                code: VIEW_PART_MISMATCH.into(),
                message: t!("{reference} の部分表示で型番が食い違っています: {}", "The partial views of {reference} have different part numbers: {}"; distinct.clone().into_iter().collect::<Vec<_>>().join(", ")),
                sheet_id: with_part[0].0,
                entity_ids: with_part.iter().map(|(_, id, _, _)| *id).collect(),
            });
        }
    }
    diags
}

/// 参照記号の重複の診断コード。
const DUPLICATE_REFERENCE: &str = "device.tag_duplicate";
/// 1つの線番が別々のネットに分かれている、の診断コード。
const WIRE_NUMBER_SHARED: &str = "wireno.shared_by_nets";
/// 同じ文字の線番が2つ以上ある、の診断コード。
const WIRE_NUMBER_DUPLICATE: &str = "wireno.duplicate_text";
/// 1つのネットに違う線番がある、の診断コード。
const WIRE_NUMBER_CONFLICT: &str = "wireno.net_has_two";
/// 配線がピンの上を通り抜けて接続されている、の診断コード。
pub(crate) const PIN_ON_WIRE: &str = "erc.pin_on_wire";
/// ネットラベル競合の診断コード。シート単位・プロジェクト全体で共通。
const LABEL_CONFLICT: &str = "erc.label_conflict";
/// 参照記号の重複判定で、嵌合1極のプラグ/ソケットをまとめる分類名。
const MATE_HALF: &str = "mate_half";
/// 貫通のシンボル (コネクタの接点) の分類の印。参照記号の重複の検査で、同じ参照記号を分け合える種類を表す。
const THROUGH_KIND: &str = "through";
/// 部分表示のブロック ([`crate::block::is_view`]) の分類の印。同じ参照記号の部分表示どうしは重複にしない。
const VIEW_KIND: &str = "view";
/// 遮断器の分類の印 (補助接点と参照記号を分け合う)。
const BREAKER_KIND: &str = "breaker";
/// 押しボタンの分類の印 (接点ブロックのある部品は参照記号を分け合う)。
const BUTTON_KIND: &str = "push_button";
/// PLCモジュールの分類の印。配置したものと生成したものは、同じ参照記号を分け合える。
const PLC_KIND: &str = "plc_module";

/// 同じコネクタの同じ極の接点が別々のネットにある、の診断コード。
pub const CONTACT_POLE_REPEATED: &str = "erc.contact_pole_repeated";

/// 同じ参照記号の部分表示が同じピンを出している、の診断コード。
pub const VIEW_PIN_REPEATED: &str = "erc.view_pin_repeated";
/// 同じ参照記号の部分表示が違う型番を持っている、の診断コード。
pub const VIEW_PART_MISMATCH: &str = "erc.view_part_mismatch";

/// 浮きネットラベル (配線にもピンにも載っていない) の診断コード。
pub const DANGLING_LABEL: &str = "erc.dangling_label";

/// 別々のネットの配線が同じ直線の上で重なっている、の診断コード。
pub const WIRE_OVERLAP: &str = "erc.wire_overlap";

/// ngspiceによるDC動作点の解。
pub(crate) struct SimResult {
    /// ノード名(小文字)→電圧。枝電流("v1#branch")も含む。
    pub voltages: std::collections::BTreeMap<String, f64>,
    pub deck: crate::spice::SpiceDeck,
}

impl SimResult {
    fn volt(&self, node: &str) -> f64 {
        if node == "0" {
            0.0
        } else {
            // run_op が全節点の値を確かめているので、ここで欠けるのは不具合。0V とは読まない
            self.voltages.get(node).copied().unwrap_or_else(|| {
                debug_assert!(false, "解にない節点: {node}");
                f64::NAN
            })
        }
    }

    /// 素子を流れる電流 (A)。
    fn amps(&self, el: &crate::spice::SpiceElement) -> f64 {
        if el.ohms > 0.0 { (self.volt(&el.node_a) - self.volt(&el.node_b)).abs() / el.ohms } else { 0.0 }
    }
}

/// 回路計算の結果と、実行できたかどうか。
struct Solve {
    status: SolveStatus,
    result: Option<SimResult>,
    /// シートに電源がある (電流と電圧を評価する)。
    has_source: bool,
    /// 回路計算から外した部品・開路にした部品 (計算に失敗しても残す)。
    device_warnings: Vec<(EntityId, Text)>,
}

/// 導通部品として橋を張るシンボルか (役割があれば役割、無ければカテゴリ)。
pub(crate) fn is_bridging(def: &SymbolDef) -> bool {
    match &def.sim {
        Some(sim) => matches!(sim.role, SimRole::Fuse | SimRole::Conductor),
        None => is_conductor(def),
    }
}

/// 両側を計算する接点 (c接点・3位置の切替) がシートにあるか。
pub(crate) fn has_switching_contact(sheet: &Sheet, symbols: &[SymbolDef]) -> bool {
    let defs = crate::symbol::DefIndex::new(symbols);
    sheet.entities.values().any(|e| {
        matches!(e, Entity::Symbol(s) if defs.get(s).is_some_and(|d| is_bridging(&d)
            && matches!(crate::symbol::contact_kind(&d), ContactKind::Changeover | ContactKind::CentreOff)))
    })
}

/// 接点を閉じた状態の回路。c接点は `changeover` の側につなぎ、`open` の機器は開く。`left_out` の電源と変換器は計算しない。
fn all_closed_deck(
    sheet: &Sheet,
    symbols: &[SymbolDef],
    changeover: ContactPosition,
    open: &BTreeSet<String>,
    left_out: &BTreeSet<EntityId>,
) -> Result<SpiceDeck, SpiceError> {
    let opts = DeckOptions {
        contacts: ContactMode::AllClosed { changeover },
        open_switches: open.iter().cloned().collect(),
        left_out: left_out.clone(),
        ..Default::default()
    };
    crate::spice::build_deck_with(sheet, symbols, &opts)
}

/// c接点の側ごとに、計算する状態。
pub(crate) struct ContactPlan {
    /// 開く機器の組。分けないときは「何も開かない」の1つ。
    pub(crate) open_sets: Vec<BTreeSet<String>>,
    /// 同時に閉じないものとした機器の組と、その接点の部品。
    groups: Vec<Vec<String>>,
    contacts: BTreeSet<EntityId>,
    /// 状態の数の上限のため、閉じた状態を計算しない機器と、その接点の部品。
    unclosed: Vec<(String, Vec<EntityId>)>,
    /// 接点を閉じると短絡するのに、同時に閉じない組を決められなかった接点の部品。
    undecided: BTreeSet<EntityId>,
}

impl Default for ContactPlan {
    fn default() -> Self {
        Self {
            open_sets: vec![BTreeSet::new()],
            groups: Vec::new(),
            contacts: BTreeSet::new(),
            unclosed: Vec::new(),
            undecided: BTreeSet::new(),
        }
    }
}

/// コイルで動く接点か (リレーと電磁接触器の接点)。人が操作するスイッチと保護機器は含まない。
pub(crate) fn is_coil_contact(def: &SymbolDef) -> bool {
    use crate::relay_xref::{relay_role, RelayRole};
    let relay = match relay_role(&def.id) {
        Some(role) => role != RelayRole::Coil,
        None => def.category == "relay",
    };
    relay && is_bridging(def) && !is_fuse(def)
}

/// 回路のうち、負荷と電源を除いた導体の辺と、辺ごとの部品。コイルで動く接点の辺には参照記号を付ける。
fn conductor_edges<'a>(
    sheet: &'a Sheet,
    symbols: &[SymbolDef],
    deck: &'a SpiceDeck,
    changeover: ContactPosition,
) -> (Vec<Edge<'a>>, Vec<EntityId>) {
    use crate::spice::ElementKind;
    let defs = crate::symbol::DefIndex::new(symbols);
    let pins: BTreeMap<EntityId, &Vec<(String, String)>> = deck.pin_nodes.iter().map(|(id, pins)| (*id, pins)).collect();
    let contact_of = |el: &crate::spice::SpiceElement| -> Option<Contact<'a>> {
        let Some(Entity::Symbol(s)) = sheet.entities.get(&el.entity_id) else { return None };
        let def = defs.get(s).filter(|d| is_coil_contact(d))?;
        let kind = match crate::symbol::contact_kind(&def) {
            // 図面の両側のうち、計算している側だけがつながっている
            ContactKind::Changeover | ContactKind::CentreOff if changeover == ContactPosition::Rest => ContactKind::Break,
            ContactKind::Changeover | ContactKind::CentreOff => ContactKind::Make,
            kind => {
                let touches = |group: &[&str], node: &str| {
                    let nodes = pins.get(&s.id).into_iter().flat_map(|list| list.iter());
                    nodes.filter(|(_, n)| n == node).any(|(no, _)| group.iter().any(|g| g.trim() == no))
                };
                let groups = potential_groups(&def);
                let pole = groups.iter().find(|g| touches(g, &el.node_a) && touches(g, &el.node_b));
                pole.map_or(kind, |g| crate::symbol::pole_kind(&def, g))
            }
        };
        let closes = match kind {
            ContactKind::Make => Closes::WhenOperated,
            ContactKind::Break => Closes::AtRest,
            _ => Closes::Always,
        };
        Some(Contact { reference: s.reference.trim(), closes })
    };
    let elements = deck.wire_elements.iter().chain(&deck.cable_elements).chain(&deck.component_elements);
    elements
        .filter_map(|el| {
            let contact = match el.kind {
                ElementKind::Wire | ElementKind::CableCore(_) | ElementKind::Pin(_) | ElementKind::Jumper => None,
                ElementKind::Bridge => contact_of(el),
                _ => return None,
            };
            Some((Edge { a: &el.node_a, b: &el.node_b, contact }, el.entity_id))
        })
        .unzip()
}

/// 導体だけで + 側と − 側がつながる (短絡する) 電源。
fn shorted_supplies(deck: &SpiceDeck, edges: &[Edge]) -> BTreeSet<EntityId> {
    let ends: Vec<(&str, &str)> = deck.supplies.iter().map(|s| (s.plus.as_str(), s.minus.as_str())).collect();
    let shorted = connected(edges, &ends);
    deck.supplies.iter().zip(shorted).filter(|(_, short)| *short).map(|(s, _)| s.entity_id).collect()
}

/// 接点をすべて閉じると短絡する回路を、同時に閉じない組に分ける。
/// 図面の状態でも短絡している電源と、1つの機器が動くだけで短絡する電源は、図面の短絡なので分けない。
fn plan_contacts(sheet: &Sheet, symbols: &[SymbolDef], changeover: ContactPosition, left_out: &BTreeSet<EntityId>) -> ContactPlan {
    let plan = ContactPlan::default();
    let Ok(deck) = all_closed_deck(sheet, symbols, changeover, &BTreeSet::new(), left_out) else { return plan };
    let (edges, owners) = conductor_edges(sheet, symbols, &deck, changeover);
    let shorted = shorted_supplies(&deck, &edges);
    if shorted.is_empty() {
        return plan;
    }
    let as_drawn = DeckOptions { left_out: left_out.clone(), ..Default::default() };
    let Ok(rest) = crate::spice::build_deck_with(sheet, symbols, &as_drawn) else { return plan };
    let at_rest = shorted_supplies(&rest, &conductor_edges(sheet, symbols, &rest, changeover).0);
    let supplies: Vec<(&str, &str)> = deck
        .supplies
        .iter()
        .filter(|s| shorted.contains(&s.entity_id) && !at_rest.contains(&s.entity_id))
        .map(|s| (s.plus.as_str(), s.minus.as_str()))
        .collect();
    ContactPlan::new(&edges, &owners, &supplies)
}

impl ContactPlan {
    /// `supplies` の端子どうしの短絡を、同時に閉じない組に分ける。`owners` は辺ごとの部品。
    pub(crate) fn new<'a>(edges: &[Edge<'a>], owners: &[EntityId], supplies: &[(&'a str, &'a str)]) -> Self {
        let mut plan = Self::default();
        let split = split_shorts(edges, supplies);
        let contacts_of = |reference: &str| -> BTreeSet<EntityId> {
            let same = |e: &Edge| e.contact.is_some_and(|c| c.reference == reference);
            edges.iter().zip(owners).filter(|(e, _)| same(e)).map(|(_, id)| *id).collect()
        };
        plan.undecided = split.undecided.iter().map(|&i| owners[i]).collect();
        plan.contacts = split.groups.iter().flatten().flat_map(|r| contacts_of(r)).collect();
        plan.unclosed = split.unclosed.iter().map(|r| (r.clone(), contacts_of(r).into_iter().collect())).collect();
        plan.groups = split.groups;
        if !split.open_sets.is_empty() {
            plan.open_sets = split.open_sets;
        }
        plan
    }
}

/// 接点の扱いについての通知。
#[derive(Debug, Clone)]
pub(crate) struct ContactNote {
    pub(crate) severity: Severity,
    pub(crate) message: Text,
    pub(crate) contacts: Vec<EntityId>,
    /// 計算の前提にも載せる。
    assumed: bool,
}

/// 接点を分けて計算したこと、計算しきれなかったこと、分けられなかったことの通知。
pub(crate) fn contact_notes(plans: &[&ContactPlan]) -> Vec<ContactNote> {
    let mut groups: Vec<(String, String)> = Vec::new();
    let mut unclosed: Vec<&str> = Vec::new();
    let (mut split, mut left_out, mut stuck) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
    for plan in plans {
        for group in &plan.groups {
            let name = (group.join("・"), group.join("/"));
            if !groups.contains(&name) {
                groups.push(name);
            }
        }
        for (reference, ids) in &plan.unclosed {
            if !unclosed.contains(&reference.as_str()) {
                unclosed.push(reference);
            }
            left_out.extend(ids.iter().copied());
        }
        split.extend(plan.contacts.iter().copied());
        stuck.extend(plan.undecided.iter().copied());
    }
    let mut notes = Vec::new();
    let mut note = |severity, message: Text, contacts: BTreeSet<EntityId>, assumed| {
        notes.push(ContactNote { severity, message, contacts: contacts.into_iter().collect(), assumed });
    };
    if !groups.is_empty() {
        let message = Text::new(
            format!("接点をすべて閉じると電源が短絡するため、次の接点は同時に閉じないもの (インターロック) として、組み合わせに分けて計算しました: {}。同時に閉じる可能性がある場合は、電源が短絡します", groups.iter().map(|g| g.0.as_str()).collect::<Vec<_>>().join("、")),
            format!("Closing all contacts would short the supply, so the following contacts are treated as never closed at the same time (interlock) and calculated in separate combinations: {}. If they can close at the same time, the supply is shorted", groups.iter().map(|g| g.1.as_str()).collect::<Vec<_>>().join(", ")),
        );
        note(Severity::Info, message, split, true);
    }
    if !unclosed.is_empty() {
        let (ja, en) = (unclosed.join("、"), unclosed.join(", "));
        let message = t!("接点の組み合わせが多いため、一部の組み合わせを計算していません ({ja} を閉じた状態)。これらの接点を通る電流は判定していません", "There are too many contact combinations, so some are not calculated (with {en} closed). The current through these contacts is not judged");
        note(Severity::Warning, message, left_out, true);
    }
    if !stuck.is_empty() {
        let message = Text::new(
            "接点をすべて閉じると電源が短絡します。同時に閉じない組み合わせを決められなかったため、すべて閉じた状態で計算しています",
            "Closing all contacts shorts the supply. No combination of contacts that never close together could be determined, so the circuit is calculated with all contacts closed",
        );
        note(Severity::Warning, message, stuck, false);
    }
    notes
}

/// ngspiceで解く。解けないときは理由を状態に残す。
fn simulate(deck: Result<SpiceDeck, SpiceError>, exe: Option<&std::path::Path>) -> Solve {
    let not_run = |reason: Text, cause: NotRunCause, has_source: bool| Solve {
        status: SolveStatus::NotRun { reason, cause },
        result: None,
        has_source,
        device_warnings: Vec::new(),
    };
    let deck = match deck {
        Ok(deck) => deck,
        Err(e) => {
            let device_warnings = match e {
                SpiceError::NoSource | SpiceError::NoProjectSource | SpiceError::NotFed => Vec::new(),
                SpiceError::SourceExcluded { devices } => devices,
                SpiceError::UnreadableValue { devices } => {
                    // 部品ごとの理由は elec.unreadable_value で知らせる
                    let references: Vec<&str> = devices.iter().filter_map(|d| d.1.split(':').next()).collect();
                    return Solve {
                        status: SolveStatus::Failed {
                            reason: t!("電源か変換器の値を読み取れません ({})", "The value of a supply or converter cannot be read ({})"; references.join(", ")),
                            cause: FailCause::Deck,
                        },
                        result: None,
                        has_source: true,
                        device_warnings: Vec::new(),
                    };
                }
            };
            return Solve { device_warnings, ..not_run(crate::lang::Text::new("このシートに電源がありません", "This sheet has no power supply"), NotRunCause::NoSource, false) };
        }
    };
    let device_warnings = deck.device_warnings.clone();
    let Some(exe) = exe else {
        return Solve { device_warnings, ..not_run(crate::lang::Text::new("ngspiceが見つかりません", "ngspice was not found"), NotRunCause::NoSolver, true) };
    };
    match crate::ngspice::run_op(exe, &deck.deck, &deck.nodes) {
        Ok(voltages) => Solve {
            status: SolveStatus::Solved,
            result: Some(SimResult { voltages, deck }),
            has_source: true,
            device_warnings,
        },
        Err(e) => Solve {
            status: SolveStatus::Failed { reason: short_reason(&e), cause: FailCause::Solver },
            result: None,
            has_source: true,
            device_warnings,
        },
    }
}

/// 指摘に載せる失敗の原因。ngspiceのエラー終了は出力全体が入っているので、エラーの1行だけにする。
fn short_reason(error: &crate::ngspice::NgspiceError) -> Text {
    let crate::ngspice::NgspiceError::Failed(output) = error else {
        return error.text();
    };
    let mut lines = output.lines().map(str::trim).filter(|l| !l.is_empty());
    let find = |word: &str| lines.clone().find(|l| l.to_ascii_lowercase().contains(word));
    let line = find("fatal").or_else(|| find("error")).or_else(|| lines.next_back());
    match line {
        Some(line) => t!("ngspiceがエラー終了しました: {}", "ngspice exited with an error: {}"; line.chars().take(200).collect::<String>()),
        None => crate::lang::Text::new("ngspiceがエラー終了しました", "ngspice exited with an error"),
    }
}

/// 銅の抵抗率 (Ω·mm²/m)。
const COPPER_RESISTIVITY: f64 = 0.0175;
/// 電圧降下の許容率 (電源電圧比)。
const VOLTAGE_DROP: &str = "elec.voltage_drop";
const UNREADABLE_VALUE: &str = "elec.unreadable_value";
pub(crate) const NOT_JUDGED: &str = "elec.not_judged";
const VOLTAGE_DROP_UNEVALUATED: &str = "elec.voltage_drop_unevaluated";
/// 給電する電源を1つに決められず、電圧降下を判定していない負荷。
const VOLTAGE_DROP_NO_SUPPLY: &str = "elec.voltage_drop_unevaluated_load";
/// 回路計算で電流が流れなかった負荷。
const LOAD_NOT_ENERGIZED: &str = "elec.load_not_energized";
/// 接点を閉じると短絡する回路の計算のしかた。
pub(crate) const EXCLUSIVE_CONTACTS: &str = "elec.exclusive_contacts";
/// 電圧降下の指摘に載せる電線の数の上限。
const VOLTAGE_DROP_WIRES: usize = 5;

/// 導通部品 (スイッチ・接点・保護機器)。検証ではスイッチと接点を閉として扱う。
pub(crate) fn is_conductor(def: &SymbolDef) -> bool {
    def.category == "switch" || def.category == "protection" || def.id.contains("contact")
}

/// 6端子の三相電動機のシンボル。結線 (スター、デルタ) ごとの計算はしないので、負荷にしない。
pub(crate) const SIX_LEAD_MOTOR_ID: &str = "motor_3ph_6t";
/// [`SIX_LEAD_MOTOR_ID`]を判定しない理由。
pub(crate) fn six_lead_motor_reason() -> Text {
    Text::new("6端子の電動機は、結線 (スター、デルタ) ごとの計算に対応していないため、判定していません", "Calculation for each connection (star, delta) of a 6-terminal motor is not supported, so it is not judged")
}

/// 負荷 (電流を消費する部品)。
pub(crate) fn is_load(def: &SymbolDef) -> bool {
    let coil = crate::relay_xref::relay_role(&def.id) == Some(crate::relay_xref::RelayRole::Coil);
    def.id != SIX_LEAD_MOTOR_ID && (def.category == "output" || coil || def.id == "led")
}

/// 電流を消費する部品 (役割が負荷、または従来の扱いの負荷)。
pub(crate) fn draws_current(def: &SymbolDef) -> bool {
    match &def.sim {
        Some(sim) => sim.role == SimRole::Load || is_load(def),
        None => is_load(def),
    }
}

/// 電源 (電池・電源の役割の部品・変換器の出力)。
struct Supply {
    nets: Vec<usize>,
    volts: Option<f64>,
}

fn unevaluated_message(count: usize) -> Text {
    t!("長さが未入力の電線が {count} 本あります。これらの電線の電圧降下は計算していません。電線の長さを入力すると計算します", "Wires with no length: {count}. Voltage drop is not calculated for them. Enter the wire lengths to calculate it")
}

/// 給電する電源を1つに決められない負荷の指摘。
fn no_supply_finding(sheet_id: SheetId, label: &str, load: EntityId) -> Finding {
    Finding {
        diagnostic: Diagnostic {
            severity: Severity::Info,
            code: VOLTAGE_DROP_NO_SUPPLY.into(),
            message: t!("{label}: 給電する電源を1つに決められないため、電圧降下は判定していません", "{label}: the supply cannot be narrowed down to one, so voltage drop is not judged"),
            sheet_id,
            entity_ids: vec![load],
        },
        magnitude: 0.0,
        key: None,
    }
}

/// 電線ごとの電圧降下を大きい順に並べ、指摘に載せる数だけ残す。
fn largest_drops(wires: impl IntoIterator<Item = (EntityId, f64)>) -> Vec<(EntityId, f64)> {
    let mut wires: Vec<(EntityId, f64)> = wires.into_iter().filter(|w| w.1 > 1e-6).collect();
    wires.sort_by(|a, b| b.1.total_cmp(&a.1));
    wires.truncate(VOLTAGE_DROP_WIRES);
    wires
}

/// 電圧降下の指摘。`wires` は電線ごとの降下で、大きい順に [`VOLTAGE_DROP_WIRES`] 本まで載せる。
fn voltage_drop_finding(
    sheet_id: SheetId,
    label: &str,
    load: EntityId,
    drop: f64,
    supply_volts: f64,
    percent: f64,
    wires: impl IntoIterator<Item = (EntityId, f64)>,
) -> Option<Finding> {
    let limit = supply_volts * percent / 100.0;
    if supply_volts <= 0.0 || drop <= limit + 1e-9 {
        return None;
    }
    let mut entity_ids = vec![load];
    entity_ids.extend(largest_drops(wires).iter().map(|w| w.0));
    let volts = (supply_volts * 100.0).round() / 100.0;
    let diagnostic = Diagnostic {
        severity: Severity::Warning,
        code: VOLTAGE_DROP.into(),
        message: t!("{label}: 電源から負荷までの電圧降下 {drop:.2}V ({:.1}%) が、許容値 {limit:.2}V (電源電圧 {volts}V の {}%) を超えています (往復の合計)", "{label}: the voltage drop from the supply to the load, {drop:.2} V ({:.1}%), exceeds the limit of {limit:.2} V ({}% of the {volts} V supply voltage) (total of both directions)"; drop / supply_volts * 100.0,
            percent),
        sheet_id,
        entity_ids,
    };
    Some(Finding { diagnostic, magnitude: drop / supply_volts, key: None })
}

/// 回路計算で、負荷に電流が流れたとみなす割合 (属性 current_a に対する比)。
/// 開いた経路でも漏れ抵抗や、電流が未入力の負荷 (1 MΩ) を通ってわずかに流れるため、0 とは比べない。
pub(crate) const ENERGIZED_RATIO: f64 = 0.01;

/// 負荷の両端が、同じ電源の + 側と − 側につながる組 (電源、負荷の + 側と − 側の節点、電源の電圧)。
fn load_supply<'a>(
    sim: &'a SimResult,
    t: &'a crate::spice::LoadTerminals,
    same: &dyn Fn(&str, &str) -> bool,
) -> Option<(&'a crate::spice::SupplyTerminals, &'a String, &'a String, f64)> {
    sim.deck
        .supplies
        .iter()
        .filter_map(|supply| {
            [(&t.plus, &t.minus), (&t.minus, &t.plus)]
                .into_iter()
                .find(|(p, m)| same(p, &supply.plus) && same(m, &supply.minus))
                .map(|(p, m)| (supply, p, m, sim.volt(&supply.plus) - sim.volt(&supply.minus)))
        })
        .max_by(|a, b| a.3.total_cmp(&b.3))
}

/// 一覧に出す、直流の負荷1つの計算値。接点の状態ごとの計算のうち、電圧降下の一番大きいもの。
#[derive(Debug, Clone, Default)]
pub(crate) struct DcLoad {
    pub amps: f64,
    /// 電源の電圧と、負荷の両端の電圧。電源までたどれない負荷は None。
    pub supply_volts: Option<f64>,
    pub volts: Option<f64>,
    /// 電圧降下を決める電線に、長さか太さのないものがある理由。
    pub gap: Option<DropReason>,
}

impl DcLoad {
    pub(crate) fn drop_percent(&self) -> Option<f64> {
        self.supply_volts.zip(self.volts).filter(|(s, _)| *s > 1e-9).map(|(s, v)| (s - v) / s * 100.0)
    }
}

/// プロジェクトの直流の負荷の計算値。検証と同じく、回路図シートを1枚にまとめ、接点を閉じた状態で計算する。
pub(crate) fn dc_loads(project: &crate::model::Project, exe: &std::path::Path) -> Result<BTreeMap<EntityId, DcLoad>, Text> {
    let project = &*crate::device_view::distinct_view(project);
    let project = &*crate::connection_data::with_connection_lengths(project);
    let resolved: Vec<std::borrow::Cow<Sheet>> = project
        .real_sheets()
        .filter(|s| !s.is_panel())
        .map(|s| crate::electrical::resolved_sheet(project, s))
        .collect();
    let mut out: BTreeMap<EntityId, DcLoad> = BTreeMap::new();
    let Some(first) = resolved.first() else { return Ok(out) };
    let parts: Vec<(&Sheet, Vec<SymbolDef>)> = resolved.iter().map(|s| (&**s, crate::symbol::sheet_symbol_defs(s))).collect();
    let (mut sheet, symbols, _) = crate::project_sim::merged_sheet(parts.iter().map(|(s, d)| (*s, d.as_slice())));
    sheet.electrical = first.electrical.clone();
    let ac: BTreeSet<EntityId> = crate::rating::rating_issues(&sheet, &symbols, &DeckOptions::default())
        .into_iter()
        .filter(|i| i.error == crate::rating::RatingError::Alternating)
        .map(|i| i.entity_id)
        .collect();
    let without_ac = DeckOptions { left_out: ac.clone(), ..Default::default() };
    let left_out: BTreeSet<EntityId> =
        ac.into_iter().chain(crate::spice::unreadable_supplies(&sheet, &symbols, &without_ac).iter().map(|d| d.0)).collect();
    let mut sides = vec![ContactPosition::Rest];
    if has_switching_contact(&sheet, &symbols) {
        sides.push(ContactPosition::Operated);
    }
    for changeover in sides {
        for open in &plan_contacts(&sheet, &symbols, changeover, &left_out).open_sets {
            let solve = simulate(all_closed_deck(&sheet, &symbols, changeover, open, &left_out), Some(exe));
            // 計算できない接点の状態があれば、ほかの状態の値だけで「適合」としない
            if let SolveStatus::Failed { reason, .. } = &solve.status {
                return Err(reason.clone());
            }
            let Some(sim) = &solve.result else { continue };
            let component = sim.deck.conductor_groups();
            let same = |a: &str, b: &str| a == b || component.get(a).is_some_and(|c| component.get(b) == Some(c));
            let mut routes = crate::voltage_drop::Routes::new(&sheet, &sim.deck);
            for t in &sim.deck.load_terminals {
                let amps = sim
                    .deck
                    .component_elements
                    .iter()
                    .filter(|el| el.entity_id == t.entity_id && el.kind == crate::spice::ElementKind::Load)
                    .map(|el| sim.amps(el))
                    .fold(0.0f64, f64::max);
                let mut read = DcLoad { amps, ..Default::default() };
                if let Some((supply, plus, minus, volts)) = load_supply(sim, t, &same) {
                    read.supply_volts = Some(volts);
                    read.volts = Some(sim.volt(plus) - sim.volt(minus));
                    let trip = routes.round_trip((&supply.plus, &supply.minus), (plus, minus));
                    read.gap = routes.gap(&trip).filter(|_| amps > 1e-6);
                }
                let kept = out.entry(t.entity_id).or_insert_with(|| read.clone());
                // 電流の流れる状態を残し、その中で降下の一番大きいものを残す
                let rank = |r: &DcLoad| (r.amps > 1e-6, r.drop_percent().unwrap_or(f64::MIN));
                // 1つの状態でも判定できなければ、ほかの状態の値だけで「適合」としない
                let gap = kept.gap.or(read.gap);
                if rank(&read).partial_cmp(&rank(kept)) == Some(std::cmp::Ordering::Greater) {
                    *kept = read;
                }
                kept.gap = gap;
            }
        }
    }
    Ok(out)
}

/// 回路計算の解から、電源から負荷まで (往復) の電圧降下を負荷ごとに判定する。
fn solved_voltage_drops(
    sheet: &Sheet,
    symbols: &[SymbolDef],
    sim: &SimResult,
    load_amps: &BTreeMap<EntityId, f64>,
    drops: &mut Drops,
) -> Vec<Finding> {
    let defs = crate::symbol::DefIndex::new(symbols);
    let opts = DeckOptions::default();
    let mut routes = (!drops.unused).then(|| crate::voltage_drop::Routes::new(sheet, &sim.deck));
    let names = drops.detail.map(|_| crate::voltage_drop::pin_names(sheet, &sim.deck)).unwrap_or_default();

    // 電線・ピン・導通でつながる節点のまとまり (負荷と電源はまたがない)
    let component = sim.deck.conductor_groups();
    let same = |a: &str, b: &str| a == b || component.get(a).is_some_and(|c| component.get(b) == Some(c));

    // まとまりごとに、降下の大きい電線
    let mut wire_drops: BTreeMap<usize, BTreeMap<EntityId, f64>> = BTreeMap::new();
    let mut unevaluated: BTreeSet<EntityId> = BTreeSet::new();
    // 区間ケーブルの芯も、電線と同じに数える (`entity_id` はケーブル)
    for el in sim.deck.wire_elements.iter().chain(&sim.deck.cable_elements) {
        if let Some(index) = component.get(el.node_a.as_str()) {
            let drop = (sim.volt(&el.node_a) - sim.volt(&el.node_b)).abs();
            *wire_drops.entry(*index).or_default().entry(el.entity_id).or_insert(0.0) += drop;
        }
        let length = match sheet.entities.get(&el.entity_id) {
            Some(Entity::Wire(w)) => w.length_m,
            Some(Entity::Cable(c)) => c.length_m,
            _ => continue,
        };
        if length.is_none_or(|l| l <= 0.0) && sim.amps(el) > 1e-6 {
            unevaluated.insert(el.entity_id);
        }
    }
    let wire_drops: BTreeMap<usize, Vec<(EntityId, f64)>> =
        wire_drops.into_iter().map(|(index, wires)| (index, largest_drops(wires))).collect();
    let drops_at = |node: &str| component.get(node).and_then(|c| wire_drops.get(c)).into_iter().flatten().copied();

    let mut found = Vec::new();
    for t in &sim.deck.load_terminals {
        let Some(Entity::Symbol(s)) = sheet.entities.get(&t.entity_id) else { continue };
        let Some(def) = defs.get(s) else { continue };
        let label = if s.reference.is_empty() { def.id.as_str() } else { s.reference.as_str() };
        // 負荷の両端が、同じ電源の + 側と − 側につながる組を探す (直列の負荷や直列の電源では見つからない)
        let fed = load_supply(sim, t, &same);
        let supply_volts = fed.map(|f| f.3).filter(|v| *v > 0.0);
        let Some(rated) = load_current(s, &opts) else {
            if supply_volts.is_some() {
                drops.add(LoadDrop::unjudged(s.id, label, supply_volts, DropReason::NoCurrent));
            }
            continue;
        };
        let amps = load_amps.get(&s.id).copied().unwrap_or(0.0);
        if amps <= 1e-6 {
            if supply_volts.is_some() {
                drops.add(LoadDrop::unjudged(s.id, label, supply_volts, DropReason::NotEnergized));
            }
            continue;
        }
        let Some((supply, plus, minus, volts)) = fed else {
            if amps >= rated * ENERGIZED_RATIO {
                found.push(no_supply_finding(sheet.id, label, s.id));
                drops.add(LoadDrop::unjudged(s.id, label, None, DropReason::NoSupply));
            }
            continue;
        };
        let drop = volts - (sim.volt(plus) - sim.volt(minus));
        // + 側と − 側が同じまとまりのとき (電源の短絡など) は、同じ電線を2回載せない
        let far = drops_at(&supply.minus).filter(|_| !same(&supply.plus, &supply.minus));
        let finding = voltage_drop_finding(sheet.id, label, s.id, drop, volts, sheet.electrical.voltage_drop_percent, drops_at(&supply.plus).chain(far));
        if let Some(routes) = routes.as_mut().filter(|_| volts > 0.0) {
            // 表に出す値。指摘と同じ値に、経路の電線の長さと太さの不足と、区間の内訳を足す
            let trip = routes.round_trip((&supply.plus, &supply.minus), (plus, minus));
            let missing = routes.gap(&trip);
            let over = finding.is_some();
            let mut record = match missing {
                // 分かっている電線だけで超えていれば、超過
                Some(reason) if !over => LoadDrop::unjudged(s.id, label, Some(volts), reason),
                _ => LoadDrop::judged(s.id, label, volts, drop, over),
            };
            if drops.detail == Some(s.id) {
                for (nodes, elements) in &trip {
                    let pieces: Vec<crate::voltage_drop::Piece> = elements
                        .iter()
                        .enumerate()
                        .filter(|(_, el)| matches!(el.kind, crate::spice::ElementKind::Wire | crate::spice::ElementKind::CableCore(_)))
                        .map(|(i, el)| crate::voltage_drop::Piece {
                            wire: el.entity_id,
                            core: match &el.kind {
                                crate::spice::ElementKind::CableCore(core) => Some(core.as_str()),
                                _ => None,
                            },
                            drop: (sim.volt(nodes[i]) - sim.volt(nodes[i + 1])).abs(),
                            from: names.get(nodes[i]).map(String::as_str),
                            to: names.get(nodes[i + 1]).map(String::as_str),
                        })
                        .collect();
                    record.sections.extend(crate::voltage_drop::sections(sheet, &pieces));
                }
            }
            drops.add(record);
        }
        found.extend(finding);
    }
    if !unevaluated.is_empty() {
        found.push(Finding {
            diagnostic: Diagnostic {
                severity: Severity::Info,
                code: VOLTAGE_DROP_UNEVALUATED.into(),
                message: unevaluated_message(unevaluated.len()),
                sheet_id: sheet.id,
                entity_ids: unevaluated.into_iter().collect(),
            },
            magnitude: 0.0,
            key: None,
        });
    }
    found
}

/// 太さが未入力の電線の指摘。
pub(crate) fn no_size_message() -> Text {
    Text::new("電線の太さ (sq) が未入力のため、許容電流と電圧降下は判定していません", "The wire size (sq) is empty, so ampacity and voltage drop are not judged")
}

/// 電気検証。`nets` は `sheet` のネットリスト。
fn electrical(
    sheet: &Sheet,
    symbols: &[SymbolDef],
    nets: &[Net],
    sim: Option<&SimResult>,
    scope: Scope,
    drops: &mut Drops,
) -> Vec<Finding> {
    let defs = crate::symbol::DefIndex::new(symbols);
    let mut found: Vec<Finding> = Vec::new();
    let rated = |severity: Severity, code: &str, message: Text, ids: Vec<EntityId>, magnitude: f64| Finding {
        diagnostic: Diagnostic { severity, code: code.into(), message, sheet_id: sheet.id, entity_ids: ids },
        magnitude,
        key: None,
    };
    let diag = |severity: Severity, code: &str, message: Text, ids: Vec<EntityId>| rated(severity, code, message, ids, 0.0);

    // (シンボルid, ピン番号) → ネット番号 (ポートのピンは接点ごとに複数のネットに入る)
    let mut pin_net: BTreeMap<(EntityId, &str), Vec<usize>> = BTreeMap::new();
    for (ni, net) in nets.iter().enumerate() {
        for p in &net.pins {
            pin_net.entry((p.entity_id, p.pin.as_str())).or_default().push(ni);
        }
    }
    // シンボルの接続先ネット一覧 (重複除去)
    let nets_of = |s: &crate::model::SymbolInstance, def: &SymbolDef| -> Vec<usize> {
        let mut out = BTreeSet::new();
        for pin in &def.pins {
            if let Some(v) = pin_net.get(&(s.id, pin.number.as_str())) {
                out.extend(v.iter().copied());
            }
        }
        out.into_iter().collect()
    };

    // 定格として読み取れない文字 (計算では使わないので、入力した人に知らせる)
    let opts = DeckOptions::default();
    let mut unreadable_values: BTreeSet<EntityId> = BTreeSet::new();
    let mut unreadable_supplies: BTreeSet<EntityId> = BTreeSet::new();
    let mut alternating_ids: BTreeSet<EntityId> = BTreeSet::new();
    for issue in rating_issues(sheet, symbols, &opts) {
        if issue.error == crate::rating::RatingError::Alternating {
            unreadable_supplies.insert(issue.entity_id);
            alternating_ids.insert(issue.entity_id);
            found.push(diag(Severity::Warning, NOT_JUDGED, issue.message, vec![issue.entity_id]));
            continue;
        }
        if issue.field == "value" {
            unreadable_values.insert(issue.entity_id);
        }
        if issue.blocks_solve {
            unreadable_supplies.insert(issue.entity_id);
        }
        found.push(diag(Severity::Error, UNREADABLE_VALUE, issue.message, vec![issue.entity_id]));
    }

    // 電源。無ければ電流と電圧は評価しない
    let mut supplies: Vec<Supply> = Vec::new();
    for e in sheet.entities.values() {
        let Entity::Symbol(s) = e else { continue };
        // 交流の電源につながる回路は計算しない
        if alternating_ids.contains(&s.id) {
            continue;
        }
        let Some(def) = defs.get(s) else { continue };
        let nets_at = |numbers: &[String]| -> Vec<usize> {
            let found = numbers.iter().filter_map(|n| pin_net.get(&(s.id, n.trim())));
            found.flatten().copied().collect::<BTreeSet<_>>().into_iter().collect()
        };
        let has_pins = |numbers: &[String]| numbers.iter().all(|n| def.pins.iter().any(|p| p.number.trim() == n.trim()));
        let supply = match &def.sim {
            None if def.id == "battery" => Some((nets_of(s, &def), opts.source_volts_or(s, sheet.electrical.default_source_voltage))),
            Some(sim) if sim.role == SimRole::Source && sim.pins.len() >= 2 && has_pins(&sim.pins[..2]) => {
                Some((nets_at(&sim.pins[..2]), opts.source_volts_or(s, sheet.electrical.default_source_voltage)))
            }
            Some(sim) if sim.role == SimRole::Converter && sim.pins.len() == 4 && has_pins(&sim.pins) => {
                Some((nets_at(&sim.pins[2..]), opts.converter_volts(s)))
            }
            _ => None,
        };
        if let Some((nets, volts)) = supply {
            supplies.push(Supply { nets, volts });
        }
    }
    // 交流の電源があれば、交流の計算が判定しない理由を出す
    if alternating_ids.is_empty() {
        for e in sheet.entities.values() {
            let Entity::Symbol(s) = e else { continue };
            if s.symbol_id != SIX_LEAD_MOTOR_ID {
                continue;
            }
            let label = if s.reference.is_empty() { s.symbol_id.as_str() } else { s.reference.as_str() };
            found.push(diag(Severity::Warning, NOT_JUDGED, { let why = six_lead_motor_reason(); Text::new(format!("{label}: {why}"), format!("{label}: {}", why.get(Lang::En))) }, vec![s.id]));
        }
    }

    // ネットごとの負荷電流合計 + 電流不明の負荷をInfo
    let mut net_current = vec![0.0f64; nets.len()];
    for e in sheet.entities.values() {
        let Entity::Symbol(s) = e else { continue };
        let Some(def) = defs.get(s) else { continue };
        if !draws_current(&def) {
            continue;
        }
        let label = if s.reference.is_empty() { def.id.as_str() } else { s.reference.as_str() };
        match load_current(s, &opts) {
            Some(amps) => {
                for ni in nets_of(s, &def) {
                    net_current[ni] += amps;
                }
            }
            None if opts.attr(s, "current_a").is_none_or(|t| t.trim().is_empty()) && !unreadable_values.contains(&s.id) => {
                // コイルの値の電流は接点の定格とみなして読まない
                let coil = crate::relay_xref::relay_role(&def.id) == Some(crate::relay_xref::RelayRole::Coil);
                let (field, field_en) = if coil { ("コイル電流", "Coil current") } else { ("定格電流", "Rated current") };
                let (how, how_en) = if coil { ("値の電圧と電力 (例: DC24V 0.9W)", "as voltage and power in the value (e.g. DC24V 0.9W)") } else { ("値 (例: 24V 5W、0.5A)", "in the value (e.g. 24V 5W, 0.5A)") };
                found.push(diag(
                    Severity::Info,
                    "elec.no_current_attr",
                    t!("{label}: 電流が未入力のため、電流計算から除外しました。「電気特性」の「{field}」か、{how} に入力してください", "{label}: the current is empty, so it was left out of the current calculation. Enter it in \"{field_en}\" in \"Electrical ratings\" or {how_en}"),
                    vec![s.id],
                ));
            }
            // 書かれているが電流にならない (読み取れないものは elec.unreadable_value で知らせている)
            None => {}
        }
    }
    // 交流の電源だけなら、判定していない負荷を示すところまで行う
    let only_ac = supplies.is_empty() && !alternating_ids.is_empty();
    if supplies.is_empty() && !only_ac {
        return found;
    }

    // 定格や出力電圧が分からず、判定に入らないもの
    for e in sheet.entities.values().filter(|_| !only_ac) {
        let Entity::Symbol(s) = e else { continue };
        let Some(def) = defs.get(s) else { continue };
        let label = if s.reference.is_empty() { def.id.as_str() } else { s.reference.as_str() };
        let converter = def.sim.as_ref().is_some_and(|sim| sim.role == SimRole::Converter);
        let message = if is_fuse(&def) && opts.fuse_rating_missing(s) {
            crate::rating::no_fuse_rating_message(label)
        } else if !is_fuse(&def) && crate::protection::is_guard(&def) && opts.fuse_rating(s).is_none() {
            t!("{label}: 定格電流が未入力か読み取れないため、保護機器の定格は判定していません。「電気特性」の「定格電流」を入力してください", "{label}: the rated current is empty or cannot be read, so the rating of the protective device is not judged. Enter \"Rated current\" in \"Electrical ratings\"")
        } else if converter && unreadable_supplies.contains(&s.id) {
            t!("{label}: 変換器の値を読み取れないため、入力側の電線の許容電流と電圧降下は、この変換器の入力電流を含めずに判定しています", "{label}: the converter value cannot be read, so the ampacity and voltage drop of the input side wires are judged without the input current of this converter")
        } else {
            continue;
        };
        if !nets_of(s, &def).is_empty() {
            found.push(diag(Severity::Info, NOT_JUDGED, message, vec![s.id]));
        }
    }

    // コイルにかかる電圧が、動作電圧に届かない (回路計算の結果があるときだけ)
    if let Some(sim) = sim {
        for e in sheet.entities.values() {
            let Entity::Symbol(s) = e else { continue };
            if relay_role(&s.symbol_id) != Some(RelayRole::Coil) {
                continue;
            }
            let Some((_, pins)) = sim.deck.pin_nodes.iter().find(|(id, _)| *id == s.id) else { continue };
            let [(_, a), (_, b), ..] = pins.as_slice() else { continue };
            let volts = (sim.volt(a) - sim.volt(b)).abs();
            let label = if s.reference.is_empty() { s.symbol_id.as_str() } else { s.reference.as_str() };
            if crate::sim::alternating_coil(&opts, s) {
                if volts > 1.0 {
                    let message = t!("{label}: 交流のコイルのため、直流の回路では判定していません", "{label}: AC coil, so it is not judged in the DC circuit");
                    found.push(diag(Severity::Info, NOT_JUDGED, message, vec![s.id]));
                }
                continue;
            }
            let Some(rated_v) = crate::sim::rated_coil_voltage(&opts, s) else { continue };
            let ratio = crate::sim::pickup_ratio(&opts, s);
            let pickup = ratio * rated_v;
            // 定格の1割以下は電圧がかかっていないものとし、電源到達性などの指摘にまかせる
            if volts <= rated_v * 0.1 || volts >= pickup - 1e-6 {
                continue;
            }
            let message = t!("{label}: コイルの電圧 {volts:.1}V が、動作電圧 {pickup:.1}V (定格 {rated_v}V の{}%) に届きません", "{label}: the coil voltage {volts:.1} V does not reach the pick-up voltage {pickup:.1} V ({}% of the {rated_v} V rating)"; (ratio * 1000.0).round() / 10.0);
            found.push(rated(Severity::Warning, "elec.coil_voltage", message, vec![s.id], (pickup - volts) / rated_v));
        }
    }

    // 電源到達性: 電源のネットから導通部品を橋渡しにBFS
    let mut reachable = vec![false; nets.len()];
    let mut queue: Vec<usize> = Vec::new();
    for &ni in supplies.iter().flat_map(|s| &s.nets) {
        if !reachable[ni] {
            reachable[ni] = true;
            queue.push(ni);
        }
    }
    // 導通部品の (ネット, ネット) 橋。多極機器は極ごと(1-2 / 3-4 / …)に張る
    let mut bridges: Vec<Vec<usize>> = Vec::new();
    for e in sheet.entities.values() {
        let Entity::Symbol(s) = e else { continue };
        let Some(def) = defs.get(s) else { continue };
        if is_conductor(&def) || is_bridging(&def) {
            // いずれかの状態でつながり得る組 (導通ピンの指定があれば、それに従う)
            for group in potential_groups(&def) {
                let mut ns = BTreeSet::new();
                for no in group {
                    if let Some(v) = pin_net.get(&(s.id, no)) {
                        ns.extend(v.iter().copied());
                    }
                }
                if ns.len() >= 2 {
                    bridges.push(ns.into_iter().collect());
                }
            }
        }
    }
    // ネットごとの、橋でつながる相手のネット
    let mut across: Vec<Vec<usize>> = vec![Vec::new(); nets.len()];
    for bridge in &bridges {
        for &ni in bridge {
            across[ni].extend(bridge.iter().copied().filter(|other| *other != ni));
        }
    }
    let spread = |reached: &mut Vec<bool>, mut queue: Vec<usize>| {
        while let Some(ni) = queue.pop() {
            for &other in &across[ni] {
                if !std::mem::replace(&mut reached[other], true) {
                    queue.push(other);
                }
            }
        }
    };
    spread(&mut reachable, queue);
    // 計算しない交流電源につながるネット。変圧器と整流器の先も含める (保護接地のピンからはたどらない)
    let mut ac_nets: Vec<usize> = Vec::new();
    let mut passing: Vec<Vec<usize>> = Vec::new();
    for e in sheet.entities.values() {
        let Entity::Symbol(s) = e else { continue };
        let Some(def) = defs.get(s) else { continue };
        if matches!(def.id.as_str(), "ac_source" | "ac3_source") || alternating_ids.contains(&s.id) {
            for pin in def.pins.iter().filter(|p| p.number != "PE") {
                ac_nets.extend(pin_net.get(&(s.id, pin.number.as_str())).into_iter().flatten().copied());
            }
        } else if matches!(def.id.as_str(), "transformer" | "rectifier_bridge") {
            passing.push(nets_of(s, &def));
        }
    }
    let mut on_ac = vec![false; nets.len()];
    ac_nets.iter().for_each(|&ni| on_ac[ni] = true);
    let mut queue = ac_nets;
    while let Some(ni) = queue.pop() {
        let through = passing.iter().filter(|p| p.contains(&ni)).flatten();
        for &other in across[ni].iter().chain(through) {
            if !std::mem::replace(&mut on_ac[other], true) {
                queue.push(other);
            }
        }
    }
    // シート単体では、ネットラベルや電源の印につながる先は別のシートから給電されうるので指摘しない
    let fed_elsewhere = |start: usize| {
        let mut seen = BTreeSet::from([start]);
        let mut queue = vec![start];
        while let Some(ni) = queue.pop() {
            if nets[ni].label.is_some() {
                return true;
            }
            for &other in &across[ni] {
                if seen.insert(other) {
                    queue.push(other);
                }
            }
        }
        false
    };
    let left_to_project = |ni: usize| scope == Scope::Sheet && !reachable[ni] && fed_elsewhere(ni);
    // 負荷の2つの端子のネット
    let terminals_of = |s: &crate::model::SymbolInstance, def: &SymbolDef| -> Vec<usize> {
        match &def.sim {
            Some(sim) if sim.role == SimRole::Load => {
                sim.pins.iter().take(2).filter_map(|n| pin_net.get(&(s.id, n.trim()))?.first().copied()).collect()
            }
            _ => nets_of(s, def),
        }
    };
    // 電源から到達できないか、交流の電源につながると知らせた負荷 (計算していないことを重ねて知らせない)
    let mut unreachable: BTreeSet<EntityId> = BTreeSet::new();
    for e in sheet.entities.values() {
        let Entity::Symbol(s) = e else { continue };
        let Some(def) = defs.get(s) else { continue };
        if !is_load(&def) {
            continue;
        }
        let ns = nets_of(s, &def);
        // 全く配線されていない負荷はERC(未接続ピン)に任せる
        if ns.is_empty() {
            continue;
        }
        let label = if s.reference.is_empty() { def.id.as_str() } else { s.reference.as_str() };
        let mut pin_count = BTreeSet::new();
        for pin in &def.pins {
            pin_count.insert(pin.number.as_str());
        }
        let all_pins_wired = ns.len() >= pin_count.len().min(2);
        let dead = ns.iter().any(|&ni| !reachable[ni] && !left_to_project(ni));
        // 交流の電源から給電される負荷は、断線ではなく、判定していないことを知らせる
        if all_pins_wired && !ns.iter().all(|&ni| reachable[ni]) && ns.iter().all(|&ni| reachable[ni] || on_ac[ni]) {
            found.push(diag(
                Severity::Info,
                NOT_JUDGED,
                t!("{label}: 交流の電源につながるため、電流と電圧は判定していません", "{label}: connected to an AC supply, so current and voltage are not judged"),
                vec![s.id],
            ));
            unreachable.insert(s.id);
        } else if only_ac {
            // 電源装置として扱えない部品の先かもしれないので、断線とはしない
            found.push(diag(
                Severity::Info,
                NOT_JUDGED,
                t!("{label}: 計算できる電源につながっていないため、電流と電圧は判定していません", "{label}: not connected to a supply that can be calculated, so current and voltage are not judged"),
                vec![s.id],
            ));
        } else if !all_pins_wired || dead {
            found.push(diag(
                Severity::Warning,
                "elec.unreachable_load",
                t!("{label}: 電源から到達できません (断線または開路)", "{label}: cannot be reached from the supply (broken or open circuit)"),
                vec![s.id],
            ));
            unreachable.insert(s.id);
        }
    }
    if only_ac {
        return found;
    }
    // 電流が入力され、両端が配線され、このシートの電源で判定する負荷 (指摘済みのものを除く)
    let mut judged_loads: Vec<(&crate::model::SymbolInstance, String, f64, [usize; 2])> = Vec::new();
    for e in sheet.entities.values() {
        let Entity::Symbol(s) = e else { continue };
        let Some(def) = defs.get(s).filter(|d| draws_current(d)) else { continue };
        let Some(amps) = load_current(s, &opts) else { continue };
        let [a, b, ..] = terminals_of(s, &def)[..] else { continue };
        if unreachable.contains(&s.id) || left_to_project(a) || left_to_project(b) {
            continue;
        }
        let label = if s.reference.is_empty() { def.id.clone() } else { s.reference.clone() };
        judged_loads.push((s, label, amps, [a, b]));
    }

    // ngspiceのDC動作点が得られた場合: 実解の電流・電圧で判定する
    if let Some(sim) = sim {
        // ワイヤごとの電流 (分割素子の最大)
        let mut per_wire: BTreeMap<EntityId, f64> = BTreeMap::new();
        for el in &sim.deck.wire_elements {
            let amps = sim.amps(el);
            let e = per_wire.entry(el.entity_id).or_insert(0.0);
            *e = e.max(amps);
        }
        for (wid, amps) in &per_wire {
            let Some(Entity::Wire(w)) = sheet.entities.get(wid) else { continue };
            if *amps <= 1e-6 {
                continue;
            }
            if w.sq <= 0.0 {
                found.push(diag(Severity::Info, "elec.wire_unchecked", no_size_message(), vec![w.id]));
            } else {
                match ampacity(w.sq).map(|a| a * sheet.electrical.reduction_factor) {
                    Some(cap) if *amps > cap + 1e-9 => found.push(rated(
                        Severity::Error,
                        "elec.wire_ampacity",
                        t!("電線 {}sq の許容電流 {cap}A を、電流 {amps:.2}A が超えています ({AMPACITY_SHORT})", "The current {amps:.2} A exceeds the ampacity {cap} A of the {} sq wire ({AMPACITY_SHORT_EN})"; w.sq),
                        vec![w.id],
                        *amps,
                    )),
                    Some(_) => {}
                    None => found.push(rated(
                        Severity::Info,
                        "elec.wire_unchecked",
                        unchecked_message(w.sq, *amps),
                        vec![w.id],
                        *amps,
                    )),
                }
            }
        }
        // 区間ケーブルの芯の許容電流
        for el in &sim.deck.cable_elements {
            let Some(Entity::Cable(c)) = sheet.entities.get(&el.entity_id) else { continue };
            let crate::spice::ElementKind::CableCore(core) = &el.kind else { continue };
            let (amps, sq) = (sim.amps(el), c.core_sq(core));
            if amps <= 1e-6 {
                continue;
            }
            let head = format!("ケーブル {} の芯 {core}", c.reference);
            let head_en = format!("core {core} of cable {}", c.reference);
            let (severity, code, message) = if sq <= 0.0 {
                let message = t!("{head}: 太さ (sq) が未入力のため、許容電流と電圧降下は判定していません", "{head_en}: the size (sq) is empty, so ampacity and voltage drop are not judged");
                (Severity::Info, "elec.wire_unchecked", message)
            } else {
                match ampacity(sq).map(|a| a * sheet.electrical.reduction_factor) {
                    Some(cap) if amps > cap + 1e-9 => (
                        Severity::Error,
                        "elec.wire_ampacity",
                        t!("{head} ({}sq) の許容電流 {cap}A を、電流 {amps:.2}A が超えています ({AMPACITY_SHORT})", "The current {amps:.2} A exceeds the ampacity {cap} A of {head_en} ({} sq) ({AMPACITY_SHORT_EN})"; sq),
                    ),
                    Some(_) => continue,
                    None => (Severity::Info, "elec.wire_unchecked", { let why = unchecked_message(sq, amps); Text::new(format!("{head}: {why}"), format!("{head_en}: {}", why.get(Lang::En))) }),
                }
            };
            let mut finding = rated(severity, code, message, vec![c.id], amps);
            finding.key = Some(core.clone());
            found.push(finding);
        }
        // ヒューズの実電流
        let mut comp_amps: BTreeMap<EntityId, f64> = BTreeMap::new();
        let mut load_amps: BTreeMap<EntityId, f64> = BTreeMap::new();
        for el in &sim.deck.component_elements {
            let amps = sim.amps(el);
            if el.kind == crate::spice::ElementKind::Load {
                load_amps.insert(el.entity_id, amps);
            }
            let e = comp_amps.entry(el.entity_id).or_insert(0.0);
            *e = e.max(amps);
        }
        for e in sheet.entities.values() {
            let Entity::Symbol(s) = e else { continue };
            let Some(def) = defs.get(s) else { continue };
            // 定格は属性 rating_a、無ければ値の文字
            // 交流の電源につながる機器は、交流の計算が調べる
            let guard = crate::protection::is_guard(&def) && !nets_of(s, &def).iter().any(|&ni| on_ac[ni]);
            if !(is_fuse(&def) || guard) {
                continue;
            }
            let rating = opts.fuse_rating(s);
            let Some(rating) = rating else { continue };
            let (fallback, what, what_en) = if is_fuse(&def) { ("fuse", "ヒューズ", "fuse") } else { ("breaker", "保護機器の", "protective device") };
            let amps = comp_amps.get(&s.id).copied().unwrap_or(0.0);
            let label = if s.reference.is_empty() { fallback } else { s.reference.as_str() };
            if amps > rating + 1e-9 {
                found.push(rated(
                    Severity::Warning,
                    "elec.fuse_rating",
                    t!("{label}: 電流 {amps:.2}A が{what}定格 {rating}A を超えています (シミュレーション値)", "{label}: the current {amps:.2} A exceeds the {what_en} rating of {rating} A (simulated value)"),
                    vec![s.id],
                    amps,
                ));
            }
        }
        let dropped = solved_voltage_drops(sheet, symbols, sim, &load_amps, drops);
        let judged: BTreeSet<EntityId> = dropped
            .iter()
            .filter(|f| f.diagnostic.code == VOLTAGE_DROP)
            .filter_map(|f| f.diagnostic.entity_ids.first().copied())
            .collect();
        for (s, label, amps, _) in &judged_loads {
            let flowing = load_amps.get(&s.id).copied().unwrap_or(0.0);
            if flowing < amps * ENERGIZED_RATIO && !judged.contains(&s.id) {
                found.push(diag(
                    Severity::Info,
                    LOAD_NOT_ENERGIZED,
                    t!("{label}: この条件の計算では電流が流れていません。接点の組み合わせによって電流が流れない回路のため、電線の太さと電圧降下は判定していません", "{label}: no current flows in the calculation under these conditions. The contact combination keeps current from flowing in this circuit, so wire size and voltage drop are not judged"),
                    vec![s.id],
                ));
            }
        }
        found.extend(dropped);
        return found;
    }

    // 回路計算の結果がないときのフォールバック: グラフ近似で判定 (理由は report_with が指摘に出す)

    // 直列経路の近似: 導通部品(ヒューズ・スイッチ・接点)越しに電流を伝播する。
    // 橋の両側は同じ電流が流れるとみなしmaxを採る(並列分岐では過小評価になり得る第一版の割り切り)
    let mut changed = true;
    while changed {
        changed = false;
        for bridge in &bridges {
            let m = bridge.iter().map(|&ni| net_current[ni]).fold(0.0, f64::max);
            for &ni in bridge {
                if net_current[ni] + 1e-12 < m {
                    net_current[ni] = m;
                    changed = true;
                }
            }
        }
    }

    // ワイヤの許容電流
    for (ni, net) in nets.iter().enumerate() {
        let amps = net_current[ni];
        if amps <= 0.0 {
            continue;
        }
        for wid in &net.wire_ids {
            let Some(Entity::Wire(w)) = sheet.entities.get(wid) else { continue };
            if w.sq <= 0.0 {
                if amps > 1e-6 {
                    found.push(diag(Severity::Info, "elec.wire_unchecked", no_size_message(), vec![w.id]));
                }
            } else {
                match ampacity(w.sq).map(|a| a * sheet.electrical.reduction_factor) {
                    Some(cap) if amps > cap + 1e-9 => found.push(diag(
                        Severity::Error,
                        "elec.wire_ampacity",
                        t!("電線 {}sq (ネット {}) の許容電流 {cap}A を、負荷電流 {amps:.2}A が超えています ({AMPACITY_SHORT})", "The load current {amps:.2} A exceeds the ampacity {cap} A of the {} sq wire (net {}) ({AMPACITY_SHORT_EN})"; w.sq, net.name),
                        vec![w.id],
                    )),
                    Some(_) => {}
                    None if amps > 1e-6 => found.push(diag(
                        Severity::Info,
                        "elec.wire_unchecked",
                        unchecked_message(w.sq, amps),
                        vec![w.id],
                    )),
                    None => {}
                }
            }
        }
    }

    // 電源から負荷まで (往復) の電圧降下。負荷の両側のネットから、それぞれ一番近い電源のネットまで導通部品をたどる
    let supply_nets: BTreeSet<usize> = supplies.iter().flat_map(|s| s.nets.iter().copied()).collect();
    let path_to_supply = |start: usize| -> Option<(usize, Vec<usize>)> {
        let mut from: BTreeMap<usize, usize> = BTreeMap::from([(start, start)]);
        let mut queue = std::collections::VecDeque::from([start]);
        while let Some(ni) = queue.pop_front() {
            if supply_nets.contains(&ni) {
                let mut path = vec![ni];
                let mut at = ni;
                while at != start {
                    at = from[&at];
                    path.push(at);
                }
                return Some((ni, path));
            }
            for &other in &across[ni] {
                if let std::collections::btree_map::Entry::Vacant(slot) = from.entry(other) {
                    slot.insert(ni);
                    queue.push_back(other);
                }
            }
        }
        None
    };
    let wire_of = |id: &EntityId| match sheet.entities.get(id) {
        Some(Entity::Wire(w)) => Some(w),
        _ => None,
    };
    // ネットを通る区間ケーブルの芯 (ケーブル、長さ、太さ)
    let cores_of = |ni: usize| -> Vec<(EntityId, Option<f64>, f64)> {
        let cores = nets[ni].cable_cores.iter();
        cores
            .filter_map(|c| match sheet.entities.get(&c.cable_id) {
                Some(Entity::Cable(cable)) => Some((cable.id, cable.length_m, cable.core_sq(&c.core))),
                _ => None,
            })
            .collect()
    };
    // ネットごとの、電線の降下の合計と、降下の大きい電線
    let net_drops: Vec<(f64, Vec<(EntityId, f64)>)> = nets
        .iter()
        .enumerate()
        .map(|(ni, net)| {
            let wires: Vec<(EntityId, f64)> = net
                .wire_ids
                .iter()
                .filter_map(wire_of)
                .filter_map(|w| {
                    let len = w.length_m.filter(|l| *l > 0.0 && w.sq > 0.0)?;
                    Some((w.id, COPPER_RESISTIVITY * len / w.sq * net_current[ni]))
                })
                .chain(cores_of(ni).into_iter().filter_map(|(id, len, sq)| {
                    let len = len.filter(|l| *l > 0.0 && sq > 0.0)?;
                    Some((id, COPPER_RESISTIVITY * len / sq * net_current[ni]))
                }))
                .collect();
            (wires.iter().map(|w| w.1).sum(), largest_drops(wires))
        })
        .collect();
    for (s, label, _, [a, b]) in &judged_loads {
        let supply = path_to_supply(*a).zip(path_to_supply(*b)).and_then(|((end_a, path_a), (end_b, path_b))| {
            let feeding: Vec<&Supply> = supplies
                .iter()
                .filter(|s| end_a != end_b && s.nets.contains(&end_a) && s.nets.contains(&end_b))
                .collect();
            if feeding.is_empty() {
                return None;
            }
            // 給電する電源のどれかの電圧が分からなければ、高いほうを決められない
            let volts = feeding.iter().map(|s| s.volts).collect::<Option<Vec<f64>>>().and_then(|v| v.into_iter().reduce(f64::max));
            Some((volts, path_a.into_iter().chain(path_b).collect::<Vec<usize>>()))
        });
        let Some((volts, path)) = supply else {
            found.push(no_supply_finding(sheet.id, label, s.id));
            drops.add(LoadDrop::unjudged(s.id, label, None, DropReason::NoSupply));
            continue;
        };
        let Some(volts) = volts else {
            drops.add(LoadDrop::unjudged(s.id, label, None, DropReason::UnreadableSupply));
            found.push(diag(
                Severity::Info,
                NOT_JUDGED,
                t!("{label}: 電源の電圧を読み取れないため、電圧降下は判定していません", "{label}: the supply voltage cannot be read, so voltage drop is not judged"),
                vec![s.id],
            ));
            continue;
        };
        let drop: f64 = path.iter().map(|ni| net_drops[*ni].0).sum();
        let wires = path.iter().flat_map(|ni| net_drops[*ni].1.iter().copied());
        let finding = voltage_drop_finding(sheet.id, label, s.id, drop, volts, sheet.electrical.voltage_drop_percent, wires);
        let sizes: Vec<(Option<f64>, f64)> = path
            .iter()
            .flat_map(|&ni| {
                let wires = nets[ni].wire_ids.iter().filter_map(wire_of).map(|w| (w.length_m, w.sq));
                wires.chain(cores_of(ni).into_iter().map(|(_, length, sq)| (length, sq)))
            })
            .collect();
        let gap = if sizes.iter().any(|(length, _)| length.is_none_or(|l| l <= 0.0)) {
            Some(DropReason::NoLength)
        } else {
            sizes.iter().any(|(_, sq)| *sq <= 0.0).then_some(DropReason::NoSize)
        };
        drops.add(match gap {
            Some(reason) if finding.is_none() => LoadDrop::unjudged(s.id, label, Some(volts), reason),
            _ => LoadDrop { approximate: true, ..LoadDrop::judged(s.id, label, volts, drop, finding.is_some()) },
        });
        if let Some(mut finding) = finding {
            finding.diagnostic.message.push(" (近似計算)", " (approximate calculation)");
            found.push(finding);
        }
    }
    let unevaluated: BTreeSet<EntityId> = nets
        .iter()
        .enumerate()
        .filter(|(ni, _)| net_current[*ni] > 0.0)
        .flat_map(|(_, net)| net.wire_ids.iter().filter_map(wire_of))
        .filter(|w| w.length_m.is_none_or(|l| l <= 0.0))
        .map(|w| w.id)
        .collect();
    if !unevaluated.is_empty() {
        found.push(diag(
            Severity::Info,
            VOLTAGE_DROP_UNEVALUATED,
            unevaluated_message(unevaluated.len()),
            unevaluated.into_iter().collect(),
        ));
    }

    // ヒューズ定格の簡易チェック
    for e in sheet.entities.values() {
        let Entity::Symbol(s) = e else { continue };
        let Some(def) = defs.get(s) else { continue };
        let guard = crate::protection::is_guard(&def) && !nets_of(s, &def).iter().any(|&ni| on_ac[ni]);
        if !(is_fuse(&def) || guard) {
            continue;
        }
        let rating = opts.fuse_rating(s);
        let Some(rating) = rating else { continue };
        let (fallback, what, what_en) = if is_fuse(&def) { ("fuse", "ヒューズ", "fuse") } else { ("breaker", "保護機器の", "protective device") };
        let label = if s.reference.is_empty() { fallback } else { s.reference.as_str() };
        let max_amps = nets_of(s, &def)
            .into_iter()
            .map(|ni| net_current[ni])
            .fold(0.0f64, f64::max);
        if max_amps > rating + 1e-9 {
            found.push(diag(
                Severity::Warning,
                "elec.fuse_rating",
                t!("{label}: 負荷電流 {max_amps}A が{what}定格 {rating}A を超えています", "{label}: the load current {max_amps} A exceeds the {what_en} rating of {rating} A"),
                vec![s.id],
            ));
        }
    }

    found
}

/// ネットに属する (シンボルid, ピン番号) の集合。端子台は左右どちらかが繋がれば接続扱い。
fn connected_pins(nets: &[Net]) -> BTreeSet<(EntityId, &str)> {
    nets.iter().flat_map(|n| n.pins.iter().map(|p| (p.entity_id, p.pin.as_str()))).collect()
}

/// 別々のネットの配線が、同じ直線の上で重なっている組 (重なりでつながる配線を1組にまとめる)。
/// 交差と、端や角で触れているだけのものは数えない。
fn wire_overlaps(wires: &[&crate::model::Wire], nets: &[Net]) -> Vec<Vec<EntityId>> {
    let net_of: BTreeMap<EntityId, usize> =
        nets.iter().enumerate().flat_map(|(i, n)| n.wire_ids.iter().map(move |&w| (w, i))).collect();
    /// 区間を、向き (100万分の1ラジアン単位) と、原点からの距離と、直線に沿った範囲で表したもの。
    struct Seg {
        angle: i64,
        offset: f64,
        lo: f64,
        hi: f64,
        wire: usize,
    }
    let mut segs: Vec<Seg> = Vec::new();
    for (wire, w) in wires.iter().enumerate() {
        for s in w.points.windows(2) {
            let (mut dx, mut dy) = (s[1].x - s[0].x, s[1].y - s[0].y);
            let len = dx.hypot(dy);
            if len <= CONNECT_EPS {
                continue;
            }
            if dx < -1e-9 * len || (dx.abs() <= 1e-9 * len && dy < 0.0) {
                (dx, dy) = (-dx, -dy);
            }
            let (ux, uy) = (dx / len, dy / len);
            let along = |p: &Point| p.x * ux + p.y * uy;
            let (a, b) = (along(&s[0]), along(&s[1]));
            segs.push(Seg { angle: (uy.atan2(ux) * 1e6).round() as i64, offset: s[0].y * ux - s[0].x * uy, lo: a.min(b), hi: a.max(b), wire });
        }
    }
    segs.sort_by(|a, b| a.angle.cmp(&b.angle).then(a.offset.total_cmp(&b.offset)));
    let mut group: Vec<usize> = (0..wires.len()).collect();
    fn root(group: &[usize], mut i: usize) -> usize {
        while group[i] != i {
            i = group[i];
        }
        i
    }
    for (i, a) in segs.iter().enumerate() {
        for b in &segs[i + 1..] {
            if b.angle != a.angle || b.offset - a.offset > CONNECT_EPS {
                break;
            }
            let (m, n) = (wires[a.wire].id, wires[b.wire].id);
            if a.hi.min(b.hi) - a.lo.max(b.lo) > CONNECT_EPS && net_of.get(&m) != net_of.get(&n) {
                let (p, q) = (root(&group, a.wire), root(&group, b.wire));
                group[p.max(q)] = p.min(q);
            }
        }
    }
    let mut found: BTreeMap<usize, Vec<EntityId>> = BTreeMap::new();
    for i in 0..wires.len() {
        found.entry(root(&group, i)).or_default().push(wires[i].id);
    }
    found.into_values().filter(|ids| ids.len() > 1).collect()
}

/// 図面の規則の検査 (ERC)。`netlist` は `sheet` のネットリスト、`connected` は接続済みの端子
/// (プロジェクトの検証では、ラベルで別のシートとつながる端子も入る)。
fn erc(
    sheet: &Sheet,
    symbols: &[SymbolDef],
    netlist: &SheetNetlist,
    connected: &BTreeSet<(EntityId, &str)>,
) -> Vec<Diagnostic> {
    let nets = &netlist.nets;
    let defs = crate::symbol::DefIndex::new(symbols);
    let mut diags = Vec::new();
    let diag = |severity: Severity, code: &str, message: Text, ids: Vec<EntityId>| Diagnostic {
        severity,
        code: code.into(),
        message,
        sheet_id: sheet.id,
        entity_ids: ids,
    };

    // 同じコネクタ (参照記号) の同じ極の接点が別々のネットにある: ネットリストの J7:2 がどこを指すか決まらない。
    // 同じネットに同じ極を2回描くのは同じ接点を2回描いただけなので指摘しない。
    let mut pole_nets: BTreeMap<(&str, &str), BTreeMap<usize, Vec<EntityId>>> = BTreeMap::new();
    for (ni, net) in nets.iter().enumerate() {
        for p in &net.pins {
            if p.reference.trim().is_empty() {
                continue;
            }
            let Some(Entity::Symbol(s)) = sheet.entities.get(&p.entity_id) else { continue };
            if !defs.get(s).is_some_and(|d| d.through) {
                continue;
            }
            let ids = pole_nets.entry((p.reference.as_str(), p.pin.as_str())).or_default().entry(ni).or_default();
            if !ids.contains(&p.entity_id) {
                ids.push(p.entity_id);
            }
        }
    }
    for ((reference, pole), by_net) in &pole_nets {
        if by_net.len() >= 2 {
            diags.push(diag(
                Severity::Error,
                CONTACT_POLE_REPEATED,
                t!("コネクタ {reference} の極 {pole} の接点が、別々の{}つのネットにあります。極の番号を変えるか、同じネットにつなぐ", "The contacts of pole {pole} of connector {reference} are on {} separate nets. Change the pole number or connect them to the same net"; by_net.len()),
                by_net.values().flatten().copied().collect(),
            ));
        }
    }

    // 未接続ピン(シンボル単位に集約)+空参照
    for e in sheet.entities.values() {
        let Entity::Symbol(s) = e else { continue };
        let Some(def) = defs.get(s) else { continue };
        let mut seen = BTreeSet::new();
        let mut unconnected = Vec::new();
        for pin in &def.pins {
            if seen.insert(pin.number.as_str())
                && !connected.contains(&(s.id, pin.number.as_str()))
            {
                unconnected.push(pin.number.as_str());
            }
        }
        let label = if s.reference.is_empty() {
            s.symbol_id.as_str()
        } else {
            s.reference.as_str()
        };
        if !unconnected.is_empty() {
            diags.push(diag(
                Severity::Warning,
                "erc.unconnected_pin",
                t!("{label}: 未接続のピン: {}", "{label}: unconnected pins: {}"; unconnected.join(", ")),
                vec![s.id],
            ));
        }
        // 値からネット名を取る印 (電源の印) は、値が空だと名前が無くどこともつながらない
        if def.net_from_value && s.value.trim().is_empty() {
            diags.push(diag(
                Severity::Warning,
                "erc.empty_net_name",
                t!("電源の印に値 (ネット名) が入っていません ({})", "A power mark has no value (net name) ({})"; s.symbol_id),
                vec![s.id],
            ));
        }
        // ネット名を持つシンボル (接地の印など) は参照記号を持たないのが普通なので、未設定を指摘しない
        if s.reference.trim().is_empty() && !def.is_net_mark() {
            diags.push(diag(
                Severity::Warning,
                "erc.empty_reference",
                t!("参照記号が未設定のシンボル ({})", "Symbol with no reference ({})"; s.symbol_id),
                vec![s.id],
            ));
        }
        // ピングループ括弧 (G8): 読めない・重なる項目はその項目だけを報告する
        if let Some(spec) = s.attrs.get(crate::pin_groups::PIN_GROUPS_ATTR) {
            if crate::relay_xref::is_device_block(s) {
                // 実機ブロック表示 (G7) はシンボル本体の代わりに表を描くので、ピンに沿った
                // 括弧を描く場所が無い。黙って消えるのではなく理由を報告する
                diags.push(diag(
                    Severity::Error,
                    crate::pin_groups::PIN_GROUP_UNSUPPORTED,
                    t!("{label}: 実機ブロック表示のシンボルにはピングループ括弧を描けません", "{label}: pin group brackets cannot be drawn on a symbol shown as a physical device block"),
                    vec![s.id],
                ));
            }
            // 端子番号の上書き (spec §1.1) がある端子台では、範囲は表示ラベルで書かれている
            // (採番しても括弧が消えず「存在しないピン」の誤報も出ない)
            let labels = crate::terminal_chart::TerminalLabels::of(&def, &s.attrs);
            for issue in crate::pin_groups::pin_group_issues(&def, spec, labels.display_map()) {
                diags.push(diag(
                    Severity::Error,
                    &issue.code,
                    Text::new(format!("{label} のピングループ「{}」: {}", issue.text, issue.message), format!("Pin group \"{}\" of {label}: {}", issue.text, issue.message.get(Lang::En))),
                    vec![s.id],
                ));
            }
        }
    }

    // 引き出し線 (G20) の対象が後から消えている注記。コマンド時は実在を確かめるので、
    // これは「対象を先に消した」ときにだけ起きる。線は描かれないので図面には現れない
    for e in sheet.entities.values() {
        let Entity::Text(t) = e else { continue };
        let Some(target) = t.leader_to else { continue };
        if !sheet.entities.contains_key(&target) {
            diags.push(diag(
                Severity::Warning,
                "erc.leader_target_missing",
                t!("注記「{}」の引き出し先が見つかりません (対象が削除されています)", "The leader target of note \"{}\" was not found (the target has been deleted)"; t.text),
                vec![t.id],
            ));
        }
    }

    // 参照記号の重複 (このシートの中。シートを跨ぐ分はプロジェクトの検証が同じ規則で数える)
    let mut by_ref = BTreeMap::new();
    collect_references(sheet, symbols, &mut by_ref);
    let separate_plc = crate::plc::duplicate_module_refs_among([sheet]);
    diags.extend(duplicate_reference_findings(&by_ref, &separate_plc, |_| sheet.name.clone()));

    // 線番の重複と食い違い
    let wire_nets: Vec<Vec<(SheetId, EntityId)>> =
        nets.iter().map(|n| n.wire_ids.iter().map(|id| (sheet.id, *id)).collect()).collect();
    diags.extend(wire_number_findings(|_| Some(sheet), &wire_nets));

    // 宙ぶらりんワイヤ端点(ピン・ジャンクション・他ワイヤ端点・ネットラベルのどれにも一致しない)
    let mut pin_points = Vec::new();
    let mut junctions = Vec::new();
    let mut labels = Vec::new();
    let mut wires = Vec::new();
    for e in sheet.entities.values() {
        match e {
            Entity::Symbol(s) => {
                if let Some(def) = defs.get(s) {
                    pin_points.extend(pin_positions(s, &def).into_iter().map(|(_, p)| p));
                }
            }
            Entity::Junction(j) => junctions.push(j.at),
            Entity::NetLabel(l) => labels.push(l.at),
            Entity::Wire(w) => wires.push(w),
            // 注記・図形・ハーネス境界・盤レイアウトの要素は電気的な接続を持たない
            Entity::Text(_)
            | Entity::Shape(_)
            | Entity::Harness(_)
            | Entity::PanelOutline(_)
            | Entity::DinRail(_)
            | Entity::Duct(_)
            | Entity::Footprint(_)
            | Entity::PanelLegend(_)
            | Entity::WireLegend(_)
            | Entity::Cable(_) | Entity::Nameplate(_)
            | Entity::Dimension(_) => {}
        }
    }
    // 区間ケーブルの芯の配線の分岐側の端は、芯の割当てで繋がっている (位置で繋がる相手は無い)
    let breakouts = crate::cable::breakout_points(sheet);
    for w in &wires {
        let endpoints: Vec<Point> = match (w.points.first(), w.points.last()) {
            (Some(a), Some(b)) => vec![*a, *b],
            _ => continue,
        };
        let dangling = endpoints
            .iter()
            .filter(|ep| {
                let attached = pin_points.iter().any(|p| near(p, ep))
                    || junctions.iter().any(|p| near(p, ep))
                    || labels.iter().any(|p| near(p, ep))
                    || breakouts.iter().any(|p| near(p, ep))
                    || wires.iter().any(|other| {
                        other.id != w.id
                            && [other.points.first(), other.points.last()]
                                .into_iter()
                                .flatten()
                                .any(|p| near(p, ep))
                    });
                !attached
            })
            .count();
        if dangling > 0 {
            let ends = crate::lang::counted(dangling, "end", "ends");
            diags.push(diag(
                Severity::Warning,
                "erc.dangling_wire",
                t!("どこにも接続されていないワイヤ端点があります ({dangling}箇所)", "A wire has {ends} connected to nothing"),
                vec![w.id],
            ));
        }
    }

    // 別々のネットの配線が重なっている: つながってはいないが、図面では1本の線か、短絡に見える
    for ids in wire_overlaps(&wires, nets) {
        diags.push(diag(
            Severity::Warning,
            WIRE_OVERLAP,
            t!("別々のネットの配線が、同じ直線の上で重なっています ({}本)。つながっていませんが、図面では1本の線に見えます", "Wires of different nets overlap on the same straight line ({} wires). They are not connected, but the drawing shows them as one line"; ids.len()),
            ids,
        ));
    }

    // 配線がピンの上を通り抜けている: ネットリストは線の途中のピンもつなぐので、意図しない接続になりうる。
    // 接続点があれば意図した接続。貫通のシンボル (コネクタの接点) は配線の途中に置くものなので対象外
    for e in sheet.entities.values() {
        let Entity::Symbol(s) = e else { continue };
        let Some(def) = defs.get(s) else { continue };
        if def.through {
            continue;
        }
        let label = if s.reference.is_empty() { s.symbol_id.as_str() } else { s.reference.as_str() };
        let mut reported = BTreeSet::new();
        for (pin, at) in pin_positions(s, &def) {
            if reported.contains(&pin) || junctions.iter().any(|j| near(j, &at)) {
                continue;
            }
            let passing = wires.iter().find(|w| {
                on_wire(w, &at) && ![w.points.first(), w.points.last()].into_iter().flatten().any(|p| near(p, &at))
            });
            if let Some(w) = passing {
                diags.push(diag(
                    Severity::Warning,
                    PIN_ON_WIRE,
                    t!("{label} のピン {pin}: 配線の途中に重なって接続されています。接続する場合は接続点を置き、接続しない場合は配線を離してください", "{label} pin {pin}: connected in the middle of a wire. To connect it, place a junction. Otherwise move the wire away"),
                    vec![s.id, w.id],
                ));
                reported.insert(pin);
            }
        }
    }

    // 浮きネットラベル: 配線にもピンにも載っていないラベルは、名前が付いているように
    // 見えて実際にはどのネットにも参加していない (静かにネットが割れる G17)
    for e in sheet.entities.values() {
        let Entity::NetLabel(l) = e else { continue };
        if crate::netlist::label_is_attached(sheet, symbols, &l.at) {
            continue;
        }
        diags.push(diag(
            Severity::Warning,
            DANGLING_LABEL,
            t!("ネットラベル {} が配線にもピンにも載っていません (このラベルはどのネットにも繋がりません)", "Net label {} is on neither a wire nor a pin (this label is not connected to any net)"; l.name),
            vec![l.id],
        ));
    }

    // 1ネット上の異名ネットラベル(異電位ネットの直結の代表例)。ピンの上のラベルと、ネット名を持つシンボル
    // (接地の印など) も数え、ポートの接点のネットはシートを跨ぐときと同じ名前 (「L.接点」) で比べる
    for tag in &netlist.names {
        let names: Vec<&String> = tag.names.iter().filter(|n| !crate::netlist::is_tie(n)).collect();
        if names.len() >= 2 {
            diags.push(diag(
                Severity::Error,
                LABEL_CONFLICT,
                t!("1つのネットに異なるネットラベルが混在しています: {}", "One net has different net labels: {}"; names.iter().map(|n| n.as_str()).collect::<Vec<_>>().join(", ")),
                tag.label_ids.iter().copied().collect(),
            ));
        }
    }

    // 用紙の外に出たエンティティ (G15): set_sheet_paperは既存エンティティの座標を
    // 動かさないので、用紙を小さくすると新しい用紙の外に出るエンティティが生まれ得る。
    // 動かさない・消さない代わりにここで警告する
    let (paper_w, paper_h) = sheet.paper_in_sheet_mm();
    for e in sheet.entities.values() {
        let Some(rect) = crate::leader::entity_bounds(e, &defs) else {
            continue;
        };
        if rect.min.x < -OUTSIDE_PAPER_EPS
            || rect.min.y < -OUTSIDE_PAPER_EPS
            || rect.max.x > paper_w + OUTSIDE_PAPER_EPS
            || rect.max.y > paper_h + OUTSIDE_PAPER_EPS
        {
            diags.push(diag(
                Severity::Warning,
                OUTSIDE_PAPER,
                t!("用紙 ({paper_w}×{paper_h}mm) の外に出ています", "Outside the paper ({paper_w}×{paper_h} mm)"),
                vec![e.id()],
            ));
        }
    }

    diags
}

/// 用紙外エンティティ (G15) の判定に使う許容誤差 (mm)。丸め誤差で縁ぴったりの
/// エンティティを誤検出しないための小さな遊び。
const OUTSIDE_PAPER_EPS: f64 = 1e-6;
/// 用紙外エンティティの診断コード (G15)。
pub const OUTSIDE_PAPER: &str = "erc.outside_paper";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Point;
    use crate::model::*;
    use crate::netlist::extract_netlist;
    use crate::symbol::sheet_symbol_defs;
    use uuid::Uuid;

    fn wire(points: &[(f64, f64)]) -> Entity {
        Entity::Wire(Wire {
            id: Uuid::new_v4(),
            points: points.iter().map(|&(x, y)| Point::new(x, y)).collect(),
            color: "black".into(),
            sq: 0.75,
            length_m: None,
            length_source: Default::default(),
            part_no: None,
            net: None,
            dashed: false, weight_mm: None,
            net_fixed: false,
            number: None,
            net_name: None,
        })
    }

    fn symbol(sym: &str, reference: &str, x: f64, y: f64) -> Entity {
        Entity::Symbol(SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: sym.into(),
            at: Point::new(x, y),
            rotation: 0,
            mirror: false,
            reference: reference.into(),
            value: String::new(),
            attrs: Default::default(),
        })
    }

    fn sheet_with(entities: Vec<Entity>) -> Sheet {
        let mut sheet = Sheet::new("t", PaperSize::A3, Orientation::Landscape);
        for e in entities {
            sheet.entities.insert(e.id(), e);
        }
        sheet
    }

    fn run(sheet: &Sheet) -> Vec<Diagnostic> {
        verify_sheet(sheet, &sheet_symbol_defs(sheet))
    }

    /// A fully wired circuit produces no ERC findings.
    /// 完全に結線された回路ではERCの指摘は出ない。
    #[test]
    fn fully_wired_pair_has_no_erc_findings() {
        // R1-R2を両端とも配線: ERC指摘なし
        let sheet = sheet_with(vec![
            symbol("resistor", "R1", 100.0, 50.0),
            symbol("resistor", "R2", 150.0, 50.0),
            wire(&[(107.5, 50.0), (142.5, 50.0)]),
            wire(&[(92.5, 50.0), (80.0, 50.0), (80.0, 80.0), (180.0, 80.0), (157.5, 50.0)]),
        ]);
        // 2本目のワイヤは最後の点がピンに一致するよう折り返す
        let diags = run(&sheet);
        let erc: Vec<_> = diags.iter().filter(|d| d.code.starts_with("erc.")).collect();
        assert!(erc.is_empty(), "{erc:?}");
    }

    /// An entity that sits well inside the sheet's paper produces no `erc.outside_paper` warning.
    /// 用紙の内側に収まっているエンティティは`erc.outside_paper`警告を出さない。
    #[test]
    fn an_entity_inside_the_paper_has_no_outside_paper_warning() {
        let sheet = sheet_with(vec![symbol("resistor", "R1", 100.0, 50.0)]);
        let diags = run(&sheet);
        assert!(!diags.iter().any(|d| d.code == OUTSIDE_PAPER));
    }

    /// An entity whose bounds sit exactly on the paper edge is not flagged (only crossing the edge counts).
    /// 用紙の縁ちょうどに収まるエンティティは指摘されない (縁を越えたときだけ指摘する)。
    #[test]
    fn an_entity_exactly_on_the_paper_edge_has_no_warning() {
        // A3横 (420x297mm) の右下角ちょうどに置いたジャンクション
        let mut sheet = Sheet::new("t", PaperSize::A3, Orientation::Landscape);
        let j = Entity::Junction(Junction { id: Uuid::new_v4(), at: Point::new(420.0, 297.0) });
        sheet.entities.insert(j.id(), j);
        let diags = run(&sheet);
        assert!(!diags.iter().any(|d| d.code == OUTSIDE_PAPER));
    }

    /// An entity that falls outside the sheet's current paper bounds is reported as `erc.outside_paper`, without being moved or removed from the drawing.
    /// シートの用紙の外に出ているエンティティは、動かしたり消したりせずに`erc.outside_paper`として報告される。
    #[test]
    fn an_entity_outside_the_paper_is_reported() {
        // A3横 (420x297mm) の外、x=500 にワイヤを置く (set_sheet_paperで用紙を縮めた後を想定)
        let sheet = sheet_with(vec![wire(&[(500.0, 50.0), (520.0, 50.0)])]);
        let diags = run(&sheet);
        let hit: Vec<_> = diags.iter().filter(|d| d.code == OUTSIDE_PAPER).collect();
        assert_eq!(hit.len(), 1, "{diags:?}");
        assert_eq!(hit[0].severity, Severity::Warning);
    }

    /// Unconnected pins are reported as one warning per symbol, listing the affected pin numbers.
    /// 未接続ピンはシンボルごとに1件の警告として、該当ピン番号を列挙して報告される。
    #[test]
    fn unconnected_pins_are_reported_per_symbol() {
        // R1のピン2のみ配線 → ピン1が未接続。ワイヤの反対側は R2 ピン1 に接続
        let sheet = sheet_with(vec![
            symbol("resistor", "R1", 100.0, 50.0),
            symbol("resistor", "R2", 150.0, 50.0),
            wire(&[(107.5, 50.0), (142.5, 50.0)]),
        ]);
        let diags = run(&sheet);
        let unconn: Vec<_> = diags
            .iter()
            .filter(|d| d.code == "erc.unconnected_pin")
            .collect();
        // R1のピン1, R2のピン2 がそれぞれ1件ずつ(シンボル単位に集約)
        assert_eq!(unconn.len(), 2, "{unconn:?}");
        assert!(unconn.iter().all(|d| d.severity == Severity::Warning));
        assert!(unconn.iter().any(|d| d.message.contains("R1") && d.message.contains("1")));
    }

    /// Unconnected pins of a block are listed by their pin names, so a controller's dangling input is named, not numbered.
    /// ブロックの未接続ピンはピン名で列挙されるので、コントローラの未配線入力が番号ではなく名前で分かる。
    #[test]
    fn unconnected_block_pins_are_listed_by_pin_name() {
        // 幅20mmのブロック: 右ピンOUT1 (112.5, 50) だけ配線、左ピンIN1は未接続
        let sheet = sheet_with(vec![
            crate::block::test_block(
                "CTRL1",
                "MainController",
                100.0,
                50.0,
                r#"{"left":[{"no":"IN1","name":"入力1"}],"right":[{"no":"OUT1","name":"出力1"}]}"#,
            ),
            symbol("resistor", "R1", 150.0, 50.0),
            wire(&[(112.5, 50.0), (142.5, 50.0)]),
        ]);
        let unconn: Vec<_> = run(&sheet)
            .into_iter()
            .filter(|d| d.code == "erc.unconnected_pin" && d.message.contains("CTRL1"))
            .collect();
        assert_eq!(unconn.len(), 1, "{unconn:?}");
        assert!(unconn[0].message.contains("IN1"), "{}", unconn[0].message);
        assert!(!unconn[0].message.contains("OUT1"), "{}", unconn[0].message);
    }

    /// Regression test for Task 5 (already passes): a wired pin that gets a connector moves 2.5 mm outward and ERC says so: a straight wire still reaches the pin but leaves a dangling end, and a wire that left sideways leaves the pin named as unconnected.
    /// Task 5 の挙動の回帰テスト (最初から通る): 配線済みのピンにコネクタを付けると接続点が2.5mm外へ動き、ERC がそれを知らせる: まっすぐの配線はピンに届いたまま端が浮き、横へ出ていた配線ではピンが未接続として名前で挙がる。
    #[test]
    fn a_wired_pin_that_gets_a_connector_is_flagged_by_erc() {
        // 幅15mmのブロック: 右ピン OUT1 は普通なら (110, 50)、コネクタ付きなら (112.5, 50)
        let sheet_of = |pins: &str, points: &[(f64, f64)]| {
            sheet_with(vec![
                crate::block::test_block("U1", "", 100.0, 50.0, pins),
                symbol("resistor", "R1", 150.0, 50.0),
                wire(points),
            ])
        };
        let has = |sheet: &Sheet, code: &str, needle: &str| run(sheet).iter().any(|d| d.code == code && d.message.contains(needle));
        let plain = r#"{"right":[{"no":"OUT1"}]}"#;
        let usb = r#"{"right":[{"no":"OUT1","connector":"usb_a_f"}]}"#;
        let straight = [(110.0, 50.0), (142.5, 50.0)];
        let sideways = [(110.0, 50.0), (110.0, 80.0)];
        assert!(!has(&sheet_of(plain, &straight), "erc.dangling_wire", ""));
        assert!(!has(&sheet_of(plain, &sideways), "erc.unconnected_pin", "U1: "));
        assert!(has(&sheet_of(usb, &straight), "erc.dangling_wire", ""));
        assert!(!has(&sheet_of(usb, &straight), "erc.unconnected_pin", "U1: "), "まっすぐの配線はまだピンに届く");
        assert!(has(&sheet_of(usb, &sideways), "erc.unconnected_pin", "U1: 未接続のピン: OUT1"));
    }

    /// A terminal-block terminal counts as connected if either its left or right side is wired.
    /// 端子台の端子は左右どちらか一方が結線されていれば接続済みとみなす。
    #[test]
    fn terminal_block_terminal_counts_connected_if_either_side_wired() {
        // 端子台2極: 端子1は左側のみ配線(接続扱い)、端子2は未配線(未接続)
        let sheet = sheet_with(vec![
            symbol("terminal_block_2p", "TB1", 100.0, 50.0),
            // 端子1(上段, y=47.5)の左ピン(97.5, 47.5)へ、電源側はR1
            symbol("resistor", "R1", 60.0, 47.5),
            wire(&[(67.5, 47.5), (97.5, 47.5)]),
            // R1の反対側も適当に配線してR1側の指摘を消す
            symbol("resistor", "R2", 20.0, 47.5),
            wire(&[(27.5, 47.5), (52.5, 47.5)]),
            wire(&[(12.5, 47.5), (5.0, 47.5)]),
        ]);
        let diags = run(&sheet);
        let unconn: Vec<_> = diags
            .iter()
            .filter(|d| d.code == "erc.unconnected_pin" && d.message.contains("TB1"))
            .collect();
        assert_eq!(unconn.len(), 1, "{unconn:?}");
        assert!(unconn[0].message.contains("2"), "端子2のみ未接続: {}", unconn[0].message);
        assert!(!unconn[0].message.contains("端子番号 1"), "{}", unconn[0].message);
    }

    /// Missing and duplicate reference designators are flagged, but relay coil + contacts legitimately share one designator.
    /// 参照記号の未設定・重複は指摘されるが、リレーのコイル+接点が同じ記号を共有するのは正当として許容される。
    #[test]
    fn empty_and_duplicate_references_are_flagged_but_relays_allowed() {
        let sheet = sheet_with(vec![
            symbol("resistor", "", 100.0, 50.0),   // 空参照
            symbol("resistor", "R1", 150.0, 50.0), // 重複
            symbol("resistor", "R1", 200.0, 50.0), // 重複
            symbol("relay_coil", "K1", 100.0, 100.0), // リレーはコイル+接点で同参照OK
            symbol("relay_contact_no", "K1", 150.0, 100.0),
            symbol("relay_contact_no", "K1", 200.0, 100.0),
        ]);
        let diags = run(&sheet);
        assert_eq!(
            diags.iter().filter(|d| d.code == "erc.empty_reference").count(),
            1
        );
        let dups: Vec<_> = diags
            .iter()
            .filter(|d| d.code == "device.tag_duplicate")
            .collect();
        assert_eq!(dups.len(), 1, "{dups:?}");
        assert_eq!(dups[0].severity, Severity::Error);
        assert!(dups[0].message.contains("R1"));
        assert_eq!(dups[0].entity_ids.len(), 2);
        assert!(!diags.iter().any(|d| d.code == "device.tag_duplicate" && d.message.contains("K1")));
    }

    /// A plug and a socket that share one designator are one mated connector, so they raise no duplicate error, while a plug sharing a designator with an unrelated part still does.
    /// 同じ参照記号を持つプラグとソケットは1つの嵌合コネクタなので重複エラーにならないが、無関係な部品と同じ記号のプラグは指摘される。
    #[test]
    fn a_plug_and_socket_may_share_a_designator() {
        let sheet = sheet_with(vec![
            symbol("connector_plug", "J5", 100.0, 50.0),
            symbol("connector_socket", "J5", 103.5, 50.0),
            symbol("connector_plug", "J6", 100.0, 80.0),
            symbol("resistor", "J6", 150.0, 80.0),
        ]);
        let dups: Vec<_> = run(&sheet)
            .into_iter()
            .filter(|d| d.code == "device.tag_duplicate")
            .collect();
        assert_eq!(dups.len(), 1, "{dups:?}");
        assert!(dups[0].message.contains("J6"));
    }

    /// A pin_groups attribute that overlaps another group, or names a pin the terminal block does not have, is reported as an ERC error naming the terminal block and the bad item, instead of being silently ignored.
    /// 他のグループと重なる・端子台に無いピンを指すpin_groups属性は、黙って無視されるのではなく端子台とその項目名を添えたERCエラーとして報告される。
    #[test]
    fn a_bad_pin_groups_item_is_reported_as_an_erc_error() {
        let mut tb = SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: "terminal_block_8p".into(),
            at: Point::new(100.0, 50.0),
            rotation: 0,
            mirror: false,
            reference: "TB1".into(),
            value: String::new(),
            attrs: Default::default(),
        };
        tb.attrs.insert(
            crate::pin_groups::PIN_GROUPS_ATTR.into(),
            "1-4:電源,3-6:重複,9-10:存在しない".into(),
        );
        let sheet = sheet_with(vec![Entity::Symbol(tb)]);
        let diags = run(&sheet);
        let pg: Vec<_> = diags.iter().filter(|d| d.code.starts_with("erc.pin_group_")).collect();
        assert_eq!(pg.len(), 3, "{pg:?}"); // 1-4と3-6の重なり2件+存在しないピン1件
        assert!(pg.iter().all(|d| d.severity == Severity::Error));
        assert!(pg.iter().all(|d| d.message.contains("TB1")));
        assert!(pg.iter().any(|d| d.code == crate::pin_groups::PIN_GROUP_OVERLAP));
        assert!(pg.iter().any(|d| d.code == crate::pin_groups::PIN_GROUP_UNKNOWN_PIN));
    }

    /// A coil drawn as a device block cannot carry pin group brackets, and says so as an ERC error instead of dropping them without a word.
    /// 実機ブロック表示のコイルにはピングループ括弧を描けないので、黙って消えるのではなくERCエラーとして理由が報告される。
    #[test]
    fn pin_groups_on_a_device_block_coil_are_reported_instead_of_silently_dropped() {
        let Entity::Symbol(mut coil) = symbol("relay_coil", "K1", 100.0, 50.0) else {
            panic!("シンボルであること")
        };
        coil.attrs.insert(crate::relay_xref::DEVICE_BLOCK_ATTR.into(), "true".into());
        coil.attrs.insert(crate::pin_groups::PIN_GROUPS_ATTR.into(), "A1-A2:コイル".into());
        let sheet = sheet_with(vec![Entity::Symbol(coil)]);
        let diags = run(&sheet);
        let unsupported: Vec<_> = diags
            .iter()
            .filter(|d| d.code == crate::pin_groups::PIN_GROUP_UNSUPPORTED)
            .collect();
        assert_eq!(unsupported.len(), 1, "{diags:?}");
        assert_eq!(unsupported[0].severity, Severity::Error);
        assert!(unsupported[0].message.contains("K1"));
    }

    /// A note whose leader target was deleted afterwards is reported, so the drawing never keeps a leader pointing at nothing without saying so.
    /// 引き出し先を後から削除された注記は指摘される。行き先の無い引き出し先を黙って抱えたままにしない。
    #[test]
    fn a_note_whose_leader_target_was_deleted_is_reported() {
        let mut note = TextEntity {
            id: Uuid::new_v4(),
            at: Point::new(100.0, 50.0),
            text: "配線注意".into(),
            height: 2.5,
            rotation: 0,
            anchor: crate::model::TextAnchor::Start,
            color: None,
            bold: false,
            leader_to: None,
            spacing: None,
            stretch: None,
        };
        note.leader_to = Some(Uuid::new_v4()); // 既に消えたエンティティのid
        let sheet = sheet_with(vec![Entity::Text(note)]);
        let diags = run(&sheet);
        let dangling: Vec<_> = diags
            .iter()
            .filter(|d| d.code == "erc.leader_target_missing")
            .collect();
        assert_eq!(dangling.len(), 1, "{diags:?}");
        assert!(dangling[0].message.contains("配線注意"));
    }

    /// Wire ends attached to nothing are flagged, including an endpoint resting mid-wire without a junction dot.
    /// どこにも接続されていないワイヤ端点は指摘される(ジャンクション無しで他ワイヤの途中に乗る端点も含む)。
    #[test]
    fn dangling_wire_end_is_flagged_including_missing_junction() {
        // w1は左端がR1ピンに接続、右端が空中 → 宙ぶらりん
        // w2は端点がw3の途中に乗るがジャンクション無し → 宙ぶらりん
        let sheet = sheet_with(vec![
            symbol("resistor", "R1", 100.0, 50.0),
            wire(&[(107.5, 50.0), (130.0, 50.0)]),
            wire(&[(200.0, 40.0), (200.0, 60.0)]),
            wire(&[(180.0, 50.0), (200.0, 50.0)]),
        ]);
        let diags = run(&sheet);
        let dangling: Vec<_> = diags
            .iter()
            .filter(|d| d.code == "erc.dangling_wire")
            .collect();
        // w1右端 / w2両端(40,60側は完全に浮き) / w3左端 + w3右端(ジャンクション無しでw2の途中) 相当
        assert!(dangling.len() >= 3, "{dangling:?}");
    }

    fn overlapping(sheet: &Sheet) -> Vec<usize> {
        run(sheet).iter().filter(|d| d.code == WIRE_OVERLAP).map(|d| d.entity_ids.len()).collect()
    }

    /// Wires of different nets lying on the same line are reported as one warning that marks all of them.
    /// 別々のネットの配線が同じ直線の上で重なっていると、重なっている配線をまとめて1件の警告になる。
    #[test]
    fn wires_of_different_nets_on_one_line_are_flagged_together() {
        // 3本の縦線が、同じ高さ (y=70) で横へ曲がっている
        let phase = |x: f64| wire(&[(x, 50.0), (x, 70.0), (x + 22.5, 70.0), (x + 22.5, 90.0)]);
        let sheet = sheet_with(vec![phase(100.0), phase(105.0), phase(110.0)]);
        assert_eq!(overlapping(&sheet), [3]);
        let found = run(&sheet).into_iter().find(|d| d.code == WIRE_OVERLAP).expect("警告");
        assert_eq!(found.severity, Severity::Warning);
        assert!(found.message.contains("3本"), "{}", found.message);
        // 線を引いた向きは関係ない
        let reversed = sheet_with(vec![wire(&[(100.0, 70.0), (130.0, 70.0)]), wire(&[(140.0, 70.0), (110.0, 70.0)])]);
        assert_eq!(overlapping(&reversed), [2]);
        // 斜めの線どうしの重なりも同じ
        let slanted = sheet_with(vec![wire(&[(50.0, 50.0), (80.0, 80.0)]), wire(&[(70.0, 70.0), (100.0, 100.0)])]);
        assert_eq!(overlapping(&slanted), [2]);
    }

    /// Wires that only cross, meet at an end, run side by side or belong to the same net are not reported as overlapping.
    /// 交差しているだけの配線、端が突き合っているだけの配線、並んでいる配線、同じネットの配線は、重なりとして指摘しない。
    #[test]
    fn crossing_and_parallel_wires_are_not_overlaps() {
        let sheet = sheet_with(vec![
            wire(&[(100.0, 50.0), (100.0, 90.0)]),
            wire(&[(80.0, 70.0), (120.0, 70.0)]),
            wire(&[(102.5, 50.0), (102.5, 90.0)]),
            // 同じネット: 同じ端から出て途中まで重なる
            wire(&[(200.0, 50.0), (230.0, 50.0)]),
            wire(&[(200.0, 50.0), (220.0, 50.0), (220.0, 80.0)]),
            // 同じ直線の上で、離れている
            wire(&[(100.0, 100.0), (100.0, 120.0)]),
        ]);
        assert!(overlapping(&sheet).is_empty(), "{:?}", run(&sheet));
    }

    /// Overlapping wires that are one net through a net label or a jumper, and the lines of cables and harness frames, are not reported.
    /// ネットラベルや端子台のジャンパで同じネットになっている配線の重なりと、ケーブルの線やハーネスの枠との重なりは指摘しない。
    #[test]
    fn overlaps_within_one_net_and_with_cables_or_harnesses_are_not_reported() {
        let label = |x: f64, y: f64, name: &str| {
            Entity::NetLabel(NetLabel { id: Uuid::new_v4(), at: Point::new(x, y), name: name.into(), rotation: 0, attrs: Default::default() })
        };
        let labelled = |second: &str| {
            sheet_with(vec![
                wire(&[(50.0, 50.0), (90.0, 50.0)]),
                wire(&[(70.0, 50.0), (110.0, 50.0)]),
                label(50.0, 50.0, "P24"),
                label(110.0, 50.0, second),
            ])
        };
        assert!(overlapping(&labelled("P24")).is_empty());
        assert_eq!(overlapping(&labelled("N24")), [2]);

        // 端子台の1番と2番から出て、同じ直線へ寄る2本
        let strip = |jumpers: &str| {
            let mut e = symbol("terminal_block_2p", "X1", 100.0, 100.0);
            let Entity::Symbol(tb) = &mut e else { unreachable!() };
            if !jumpers.is_empty() {
                tb.attrs.insert("jumpers".into(), jumpers.into());
            }
            let def = crate::symbol::resolve_symbol("terminal_block_2p").unwrap();
            let left = |no: &str| {
                pin_positions(tb, &def).into_iter().filter(|p| p.0 == no).map(|p| p.1).min_by(|a, b| a.x.total_cmp(&b.x)).unwrap()
            };
            let (a, b) = (left("1"), left("2"));
            let to_line = |p: Point, end: f64| wire(&[(p.x, p.y), (p.x - end / 5.0, p.y), (p.x - end / 5.0, 150.0), (p.x - end, 150.0)]);
            sheet_with(vec![to_line(a, 50.0), to_line(b, 60.0), e])
        };
        assert_eq!(overlapping(&strip("")), [2]);
        assert!(overlapping(&strip("1-2")).is_empty());

        // 配線に重ねて描いたケーブルの1本線の区間、定義線、ハーネスの枠
        let line = vec![Point::new(50.0, 200.0), Point::new(90.0, 200.0)];
        let frame = [(50.0, 200.0), (90.0, 200.0), (90.0, 220.0), (50.0, 220.0)];
        let sheet = sheet_with(vec![
            wire(&[(50.0, 200.0), (90.0, 200.0)]),
            Entity::Cable(crate::model::Cable {
                id: Uuid::new_v4(),
                reference: "W1".into(),
                part_no: String::new(),
                core_count: 2,
                sq: 0.0,
                points: line.clone(),
                cores: Vec::new(),
                shield: None,
                length_m: None,
                run: line,
                device: None,
            }),
            Entity::Harness(crate::model::Harness {
                id: Uuid::new_v4(),
                points: frame.iter().map(|&(x, y)| Point::new(x, y)).collect(),
                name: "W2".into(),
                note: String::new(),
            }),
        ]);
        assert!(overlapping(&sheet).is_empty());
    }

    /// battery→fuse→switch→lamp→(戻り)battery の直列回路。
    /// lamp_attrs/fuse_value/wire_sq/戻り以外のワイヤを差し替えて各検証を試す。
    fn series_circuit(
        lamp_current: Option<&str>,
        fuse_value: &str,
        sq: f64,
        length_m: Option<f64>,
        skip_fuse_to_switch: bool,
    ) -> Sheet {
        let mut lamp = SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: "lamp".into(),
            at: Point::new(190.0, 100.0),
            rotation: 0,
            mirror: false,
            reference: "L1".into(),
            value: String::new(),
            attrs: Default::default(),
        };
        if let Some(c) = lamp_current {
            lamp.attrs.insert("current_a".into(), c.into());
        }
        let mut fuse = SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: "fuse".into(),
            at: Point::new(100.0, 100.0),
            rotation: 0,
            mirror: false,
            reference: "F1".into(),
            value: fuse_value.into(),
            attrs: Default::default(),
        };
        fuse.value = fuse_value.into();
        let mut entities = vec![
            Entity::Symbol(SymbolInstance {
                device: None,
                function: None,
                id: Uuid::new_v4(),
                symbol_id: "battery".into(),
                at: Point::new(60.0, 100.0),
                rotation: 0,
                mirror: false,
                reference: "BT1".into(),
                value: "DC24V".into(),
                attrs: Default::default(),
            }),
            Entity::Symbol(fuse),
            Entity::Symbol(SymbolInstance {
                device: None,
                function: None,
                id: Uuid::new_v4(),
                symbol_id: "switch_spst".into(),
                at: Point::new(140.0, 100.0),
                rotation: 0,
                mirror: false,
                reference: "SW1".into(),
                value: String::new(),
                attrs: Default::default(),
            }),
            Entity::Symbol(lamp),
        ];
        let mk_wire = |pts: &[(f64, f64)]| {
            Entity::Wire(Wire {
                id: Uuid::new_v4(),
                points: pts.iter().map(|&(x, y)| Point::new(x, y)).collect(),
                color: "red".into(),
                sq,
                length_m,
                length_source: Default::default(),
                part_no: None,
                net: None,
                dashed: false, weight_mm: None,
                net_fixed: false,
                number: None,
                net_name: None,
            })
        };
        entities.push(mk_wire(&[(67.5, 100.0), (92.5, 100.0)]));
        if !skip_fuse_to_switch {
            entities.push(mk_wire(&[(107.5, 100.0), (132.5, 100.0)]));
        }
        entities.push(mk_wire(&[(147.5, 100.0), (182.5, 100.0)]));
        entities.push(mk_wire(&[
            (197.5, 100.0),
            (220.0, 100.0),
            (220.0, 140.0),
            (40.0, 140.0),
            (40.0, 100.0),
            (52.5, 100.0),
        ]));
        sheet_with(entities)
    }

    /// A healthy series circuit (source, fuse, switch, lamp) raises no electrical findings.
    /// 健全な直列回路(電源・ヒューズ・スイッチ・ランプ)では電気検証の指摘は出ない。
    #[test]
    fn healthy_series_circuit_has_no_elec_findings() {
        let diags = run(&series_circuit(Some("1.0"), "5A", 0.75, Some(0.5), false));
        // 近似モードのInfo(ngspice未導入環境)は「問題」ではないので除外して判定
        let elec: Vec<_> = diags
            .iter()
            .filter(|d| d.code.starts_with("elec.") && d.code != "elec.approximate_mode" && d.code != "elec.assumptions")
            .collect();
        // 上流に保護機器のない電線は、問題ではなく「判定していません」として示す (protection_tests)
        let (uncompared, elec): (Vec<&Diagnostic>, Vec<_>) = elec.into_iter().partition(|d| uncompared_wires(d));
        assert!(uncompared.iter().all(|d| d.severity == Severity::Info), "{uncompared:?}");
        assert!(elec.is_empty(), "{elec:?}");
    }

    /// 電線を保護機器の定格と比べていないことの「判定していません」。
    fn uncompared_wires(d: &Diagnostic) -> bool {
        d.code == "elec.not_judged" && d.message.ends_with("は、上流に保護機器がないため、保護機器の定格との比較を判定していません")
            || d.code == "elec.not_judged" && d.message.starts_with("保護機器を通らずに電源の端子につながる電線")
    }

    /// A load cut off from the power source (broken wire or open path) is reported as unreachable.
    /// 電源から切り離された負荷(断線・開路)は「到達不能」として報告される。
    #[test]
    fn load_cut_off_from_source_is_unreachable() {
        // fuse→switch間のワイヤを外す: lampの両ピンは配線済みだが電源から届かない
        let diags = run(&series_circuit(Some("1.0"), "5A", 0.75, None, true));
        let unreachable: Vec<_> = diags
            .iter()
            .filter(|d| d.code == "elec.unreachable_load")
            .collect();
        assert_eq!(unreachable.len(), 1, "{unreachable:?}");
        assert!(unreachable[0].message.contains("L1"));
    }

    /// A load current exceeding the wire's ampacity is an error, and exceeding the fuse rating is a warning.
    /// 負荷電流がワイヤの許容電流を超えるとエラー、ヒューズ定格を超えると警告になる。
    #[test]
    fn overloaded_wire_and_fuse_are_flagged() {
        // 10A負荷: 0.3sq(許容3A)超過 + ヒューズ5A定格超過
        let diags = run(&series_circuit(Some("10"), "5A", 0.3, None, false));
        assert!(
            diags.iter().filter(|d| d.code == "elec.wire_ampacity").count() >= 1,
            "{diags:?}"
        );
        assert!(
            diags
                .iter()
                .any(|d| d.code == "elec.fuse_rating" && d.message.contains("F1")),
            "{diags:?}"
        );
    }

    /// With ngspice, a user symbol with the fuse role is checked like the built-in fuse: a simulated current above its rating_a is a fuse warning.
    /// ngspice があれば、ヒューズの役割を付けたユーザーシンボルも同梱のヒューズと同じに確かめる: シミュレーションの電流が属性 rating_a を超えると警告になる。
    #[test]
    fn a_user_fuse_is_checked_in_the_simulation() {
        if crate::ngspice::find_ngspice().is_none() {
            eprintln!("ngspice未検出のためスキップ");
            return;
        }
        let def = |id: &str, role: &str, p2: (f64, f64), sim_pins: &[&str]| -> SymbolDef {
            serde_json::from_value(serde_json::json!({
                "id": id, "name": id, "name_ja": id, "category": "user", "ref_prefix": "X",
                "primitives": [], "free_pins": true,
                "pins": [{"number": "1", "at": {"x": 0.0, "y": 0.0}}, {"number": "2", "at": {"x": p2.0, "y": p2.1}}],
                "sim": {"role": role, "pins": sim_pins}
            }))
            .unwrap()
        };
        let defs = vec![
            def("u_src", "source", (0.0, 10.0), &["1", "2"]),
            def("u_fuse", "fuse", (10.0, 0.0), &[]),
            def("u_load", "load", (0.0, 10.0), &["1", "2"]),
        ];
        let mut sheet = Sheet::new("t", PaperSize::A3, Orientation::Landscape);
        let mut put = |sid: &str, r: &str, x: f64, attrs: &[(&str, &str)]| {
            let e = Entity::Symbol(SymbolInstance {
                device: None,
                function: None,
                id: Uuid::new_v4(),
                symbol_id: sid.into(),
                at: Point::new(x, 100.0),
                rotation: 0,
                mirror: false,
                reference: r.into(),
                value: String::new(),
                attrs: attrs.iter().map(|(k, v)| ((*k).into(), (*v).into())).collect(),
            });
            sheet.entities.insert(e.id(), e);
        };
        put("u_src", "BT1", 0.0, &[("voltage", "24")]);
        put("u_fuse", "F7", 20.0, &[("rating_a", "3")]);
        put("u_load", "LD1", 50.0, &[("current_a", "4")]);
        for pts in [[(0.0, 100.0), (20.0, 100.0)], [(30.0, 100.0), (50.0, 100.0)], [(50.0, 110.0), (0.0, 110.0)]] {
            let e = Entity::Wire(Wire {
                id: Uuid::new_v4(),
                points: pts.iter().map(|(x, y)| Point::new(*x, *y)).collect(),
                color: String::new(),
                sq: 0.75,
                length_m: None,
                length_source: Default::default(),
                part_no: None,
                net: None,
                dashed: false,
                weight_mm: None,
                net_fixed: false,
                number: None,
                net_name: None,
            });
            sheet.entities.insert(e.id(), e);
        }
        let diags = verify_sheet(&sheet, &defs);
        assert!(diags.iter().any(|d| d.code == "elec.fuse_rating" && d.message.contains("F7")), "{diags:?}");
    }

    /// A total voltage drop from the source to the load and back above 3 % of the supply voltage is flagged; short wires pass.
    /// 電源から負荷まで往復の電圧降下が電源電圧の3%を超えると指摘し、短い電線では指摘しません。
    #[test]
    fn excessive_voltage_drop_is_flagged() {
        // 15m x 0.75sq の電線4本と 3A の負荷: 往復の合計は 24V の 3% (0.72V) を超える
        let diags = run(&series_circuit(Some("3"), "10A", 0.75, Some(15.0), false));
        assert!(
            diags.iter().any(|d| d.code == "elec.voltage_drop"),
            "{diags:?}"
        );
        // 0.5mなら降下0.07Vで問題なし
        let ok = run(&series_circuit(Some("3"), "10A", 0.75, Some(0.5), false));
        assert!(!ok.iter().any(|d| d.code == "elec.voltage_drop"), "{ok:?}");
    }

    /// A load without a current_a attribute is excluded from current checks and reported as an Info note.
    /// current_a属性が無い負荷は電流計算から除外され、Infoとして通知される。
    #[test]
    fn load_without_current_attr_gets_info_and_no_current_checks() {
        let diags = run(&series_circuit(None, "5A", 0.3, Some(10.0), false));
        assert!(
            diags
                .iter()
                .any(|d| d.code == "elec.no_current_attr" && d.severity == Severity::Info),
            "{diags:?}"
        );
        assert!(!diags.iter().any(|d| d.code == "elec.wire_ampacity"));
        assert!(!diags.iter().any(|d| d.code == "elec.voltage_drop"));
    }

    /// With ngspice installed, electrical findings carry solver-measured values and no approximate-mode note appears.
    /// ngspiceがあれば電気検証はソルバの実測値で報告され、近似モードの通知は出ない。
    #[test]
    fn simulation_mode_reports_measured_values_when_ngspice_installed() {
        if crate::ngspice::find_ngspice().is_none() {
            eprintln!("ngspice未検出のためスキップ");
            return;
        }
        let diags = run(&series_circuit(Some("3"), "10A", 0.75, Some(15.0), false));
        assert!(
            diags
                .iter()
                .any(|d| d.code == "elec.voltage_drop" && d.message.ends_with("(往復の合計)")),
            "{diags:?}"
        );
        assert!(!diags.iter().any(|d| d.code == "elec.approximate_mode"));
    }

    /// Without a solver result, checks fall back to a graph approximation and say so with an Info note.
    /// ソルバ結果が無い場合はグラフ近似にフォールバックし、その旨をInfoで明示する。
    #[test]
    fn fallback_mode_emits_approximate_info() {
        let sheet = series_circuit(Some("1.0"), "5A", 0.75, None, false);
        let diags = report_with(&sheet, &sheet_symbol_defs(&sheet), None).diagnostics;
        assert!(
            diags
                .iter()
                .any(|d| d.code == "elec.approximate_mode" && d.severity == Severity::Info),
            "{diags:?}"
        );
    }

    /// Two different net labels on one net (a short between potentials) is an error.
    /// 1つのネットに異なるネットラベルが混在する状態(異電位の短絡)はエラーになる。
    #[test]
    fn conflicting_net_labels_on_one_net_are_an_error() {
        let l1 = Entity::NetLabel(NetLabel {
            id: Uuid::new_v4(),
            at: Point::new(0.0, 10.0),
            name: "N-P1".into(),
            rotation: 0,
            attrs: Default::default(),
        });
        let l2 = Entity::NetLabel(NetLabel {
            id: Uuid::new_v4(),
            at: Point::new(20.0, 10.0),
            name: "0V".into(),
            rotation: 0,
            attrs: Default::default(),
        });
        let sheet = sheet_with(vec![wire(&[(0.0, 10.0), (20.0, 10.0)]), l1, l2]);
        let diags = run(&sheet);
        let conflicts: Vec<_> = diags
            .iter()
            .filter(|d| d.code == "erc.label_conflict")
            .collect();
        assert_eq!(conflicts.len(), 1, "{conflicts:?}");
        assert_eq!(conflicts[0].severity, Severity::Error);
        assert!(conflicts[0].message.contains("N-P1") && conflicts[0].message.contains("0V"));
    }

    /// 1本の配線 (0,10)-(20,10) の両端に `a` と `b` を置き、接地の印 (GND) と保護接地の印 (PE) の定義を足して検証した、ラベル衝突の指摘。
    fn mark_conflicts(a: Entity, b: Entity) -> Vec<Diagnostic> {
        let sheet = sheet_with(vec![wire(&[(0.0, 10.0), (20.0, 10.0)]), a, b]);
        let mut symbols = sheet_symbol_defs(&sheet);
        symbols.push(crate::symbol::test_net_mark("test_gnd_mark", "GND"));
        symbols.push(crate::symbol::test_net_mark("test_pe_mark", "PE"));
        verify_sheet(&sheet, &symbols).into_iter().filter(|d| d.code == LABEL_CONFLICT).collect()
    }

    /// A ground mark (a symbol whose definition carries a net name) without a reference designator is not flagged, while an ordinary symbol without one still is.
    /// 接地の印 (定義にネット名を持つシンボル) に参照記号が無くても指摘しない。普通のシンボルに無ければ、これまでどおり指摘する。
    #[test]
    fn a_ground_mark_needs_no_reference_designator() {
        let sheet = sheet_with(vec![
            wire(&[(0.0, 10.0), (20.0, 10.0)]),
            mark("test_gnd_mark", 0.0, 10.0),
            mark("test_gnd_mark", 20.0, 10.0),
            symbol("resistor", "", 100.0, 50.0),
        ]);
        let mut symbols = sheet_symbol_defs(&sheet);
        symbols.push(crate::symbol::test_net_mark("test_gnd_mark", "GND"));
        let empty: Vec<_> = verify_sheet(&sheet, &symbols).into_iter().filter(|d| d.code == "erc.empty_reference").collect();
        assert_eq!(empty.len(), 1, "{empty:?}");
        assert!(empty[0].message.contains("resistor"), "{empty:?}");
    }

    /// Ground marks that happen to share a reference designator are not reported as duplicates, because a mark is not a part.
    /// 同じ参照記号を持つ接地の印どうしは重複として指摘しない (印は部品ではない)。
    #[test]
    fn ground_marks_sharing_a_reference_are_not_duplicates() {
        let mut a = mark("test_gnd_mark", 0.0, 10.0);
        let mut b = mark("test_gnd_mark", 20.0, 10.0);
        for e in [&mut a, &mut b] {
            if let Entity::Symbol(s) = e {
                s.reference = "GND".into();
            }
        }
        let sheet = sheet_with(vec![wire(&[(0.0, 10.0), (20.0, 10.0)]), a, b]);
        let mut symbols = sheet_symbol_defs(&sheet);
        symbols.push(crate::symbol::test_net_mark("test_gnd_mark", "GND"));
        let dups: Vec<_> = verify_sheet(&sheet, &symbols).into_iter().filter(|d| d.code == "device.tag_duplicate").collect();
        assert!(dups.is_empty(), "{dups:?}");
    }

    /// A symbol whose net name is only blanks is an ordinary symbol, so a missing reference designator is still reported.
    /// ネット名が空白だけのシンボルは普通のシンボルなので、参照記号が無ければ指摘する。
    #[test]
    fn a_blank_net_name_still_needs_a_reference_designator() {
        let sheet = sheet_with(vec![mark("test_blank_mark", 0.0, 10.0)]);
        let mut symbols = sheet_symbol_defs(&sheet);
        symbols.push(crate::symbol::test_net_mark("test_blank_mark", "  "));
        let empty = verify_sheet(&sheet, &symbols).into_iter().filter(|d| d.code == "erc.empty_reference").count();
        assert_eq!(empty, 1);
    }

    fn with_ref_value(mut e: Entity, reference: &str, value: &str) -> Entity {
        if let Entity::Symbol(s) = &mut e {
            s.reference = reference.into();
            s.value = value.into();
        }
        e
    }

    /// A power rail with a blank value (or only spaces) gets one erc.empty_net_name warning; with a value it gets none.
    /// 値が空 (空白だけも同じ) の電源の印には erc.empty_net_name の警告が1件付く。値があれば付かない。
    #[test]
    fn a_power_rail_without_a_value_is_warned() {
        for (value, expected) in [("", 1), ("  ", 1), ("V24", 0)] {
            let sheet = sheet_with(vec![wire(&[(0.0, 10.0), (20.0, 10.0)]), with_ref_value(mark("power_rail", 20.0, 10.0), "", value)]);
            let found: Vec<_> = verify_sheet(&sheet, &sheet_symbol_defs(&sheet)).into_iter().filter(|d| d.code == "erc.empty_net_name").collect();
            assert_eq!(found.len(), expected, "value {value:?}: {found:?}");
            if expected == 1 {
                assert_eq!(found[0].severity, Severity::Warning);
            }
        }
    }

    /// Power rails need no reference designator and may share one: they are marks, not parts.
    /// 電源の印は参照記号が無くてよく、同じ参照記号を持っても重複とは指摘しない (印は部品ではない)。
    #[test]
    fn power_rails_need_no_reference_and_may_share_one() {
        let sheet = sheet_with(vec![
            wire(&[(0.0, 10.0), (20.0, 10.0)]),
            with_ref_value(mark("power_rail", 0.0, 10.0), "", "V24"),
            with_ref_value(mark("power_rail", 20.0, 10.0), "", "V24"),
            with_ref_value(mark("power_rail", 40.0, 10.0), "PWR", "V5"),
            with_ref_value(mark("power_rail", 60.0, 10.0), "PWR", "V5"),
        ]);
        let diags = verify_sheet(&sheet, &sheet_symbol_defs(&sheet));
        assert!(!diags.iter().any(|d| d.code == "erc.empty_reference" || d.code == "device.tag_duplicate"), "{diags:?}");
    }

    /// Several connector contacts of one designator are not duplicates, a contact with no designator is still reported, and a contact sharing a designator with an ordinary part is a duplicate.
    /// 同じ参照記号 (コネクタ名) のコネクタ接点を何個置いても重複とは指摘しない。参照記号が無い接点は指摘し、普通の部品と参照記号を分け合えば重複になる。
    #[test]
    fn connector_contacts_share_one_designator() {
        let contacts = |refs: &[&str], extra: Vec<Entity>| {
            let mut v: Vec<Entity> = refs
                .iter()
                .enumerate()
                .map(|(i, r)| with_ref_value(mark("connector_contact", 100.0 + 20.0 * i as f64, 10.0), r, &(i + 1).to_string()))
                .collect();
            v.extend(extra);
            let sheet = sheet_with(v);
            verify_sheet(&sheet, &sheet_symbol_defs(&sheet))
        };
        let dups = |d: &[Diagnostic]| d.iter().filter(|x| x.code == "device.tag_duplicate").count();
        let empties = |d: &[Diagnostic]| d.iter().filter(|x| x.code == "erc.empty_reference").count();
        let d = contacts(&["J7", "J7", "J7"], vec![]);
        assert_eq!((dups(&d), empties(&d)), (0, 0), "{d:?}");
        let d = contacts(&["J7", ""], vec![]);
        assert_eq!(empties(&d), 1, "{d:?}");
        let d = contacts(&["J7"], vec![symbol("resistor", "J7", 50.0, 50.0)]);
        assert_eq!(dups(&d), 1, "{d:?}");
    }

    /// Two contacts of one connector with the same pole on different nets are an error that names both contacts, because J7:2 would then mean two different places.
    /// 同じコネクタの同じ極の接点が別々のネットにあると、J7:2 がどこを指すか決まらないので、両方の接点を挙げてエラーにする。
    #[test]
    fn the_same_pole_on_two_nets_is_reported() {
        let a = with_ref_value(mark("connector_contact", 20.0, 10.0), "J7", "2");
        let b = with_ref_value(mark("connector_contact", 20.0, 60.0), "J7", "2");
        let (ida, idb) = (a.id(), b.id());
        let sheet = sheet_with(vec![
            wire(&[(0.0, 10.0), (17.5, 10.0)]),
            wire(&[(22.5, 10.0), (40.0, 10.0)]),
            a,
            wire(&[(0.0, 60.0), (17.5, 60.0)]),
            wire(&[(22.5, 60.0), (40.0, 60.0)]),
            b,
        ]);
        let hits: Vec<_> = run(&sheet).into_iter().filter(|d| d.code == "erc.contact_pole_repeated").collect();
        assert_eq!(hits.len(), 1, "{hits:?}");
        assert_eq!(hits[0].severity, Severity::Error);
        assert!(hits[0].entity_ids.contains(&ida) && hits[0].entity_ids.contains(&idb), "{hits:?}");
    }

    /// The same pole drawn twice on one net is the same contact shown twice, so it is not reported.
    /// 同じ極を同じネットの上に2回描いても、同じ接点を2回描いただけなので指摘しない。
    #[test]
    fn the_same_pole_twice_on_one_net_is_allowed() {
        let sheet = sheet_with(vec![
            wire(&[(0.0, 10.0), (17.5, 10.0)]),
            with_ref_value(mark("connector_contact", 20.0, 10.0), "J7", "2"),
            wire(&[(22.5, 10.0), (57.5, 10.0)]),
            with_ref_value(mark("connector_contact", 60.0, 10.0), "J7", "2"),
            wire(&[(62.5, 10.0), (80.0, 10.0)]),
        ]);
        assert!(!run(&sheet).iter().any(|d| d.code == "erc.contact_pole_repeated"));
    }

    /// Contacts of one connector with different poles on different nets are fine, and so is the same pole of two different connectors.
    /// 同じコネクタでも極が違う接点が別々のネットにあるのは正しく、別のコネクタの同じ極も指摘しない。
    #[test]
    fn different_poles_or_different_connectors_are_not_reported() {
        let sheet = sheet_with(vec![
            wire(&[(0.0, 10.0), (17.5, 10.0)]),
            with_ref_value(mark("connector_contact", 20.0, 10.0), "J7", "2"),
            wire(&[(22.5, 10.0), (40.0, 10.0)]),
            wire(&[(0.0, 60.0), (17.5, 60.0)]),
            with_ref_value(mark("connector_contact", 20.0, 60.0), "J7", "5"),
            wire(&[(22.5, 60.0), (40.0, 60.0)]),
            wire(&[(0.0, 110.0), (17.5, 110.0)]),
            with_ref_value(mark("connector_contact", 20.0, 110.0), "J8", "2"),
            wire(&[(22.5, 110.0), (40.0, 110.0)]),
        ]);
        assert!(!run(&sheet).iter().any(|d| d.code == "erc.contact_pole_repeated"));
    }

    fn mark(symbol_id: &str, x: f64, y: f64) -> Entity {
        Entity::Symbol(SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: symbol_id.into(),
            at: Point::new(x, y),
            rotation: 0,
            mirror: false,
            reference: String::new(),
            value: String::new(),
            attrs: Default::default(),
        })
    }

    /// A wire joining a ground mark (net name GND) to a net label with a different name is reported as a label conflict.
    /// 接地の印 (ネット名 GND) と別の名前のネットラベルを配線でつなぐと、ラベルの衝突として指摘される。
    #[test]
    fn a_ground_mark_and_a_different_label_on_one_net_conflict() {
        let conflicts = mark_conflicts(mark("test_gnd_mark", 0.0, 10.0), net_label("0V", 20.0, 10.0));
        assert_eq!(conflicts.len(), 1, "{conflicts:?}");
        assert!(conflicts[0].message.contains("GND") && conflicts[0].message.contains("0V"), "{conflicts:?}");
    }

    /// A wire joining two marks with different net names (GND and PE) is reported as a label conflict.
    /// ネット名の違う2つの印 (GND と PE) を配線でつなぐと、ラベルの衝突として指摘される。
    #[test]
    fn two_marks_with_different_net_names_on_one_net_conflict() {
        let conflicts = mark_conflicts(mark("test_gnd_mark", 0.0, 10.0), mark("test_pe_mark", 20.0, 10.0));
        assert_eq!(conflicts.len(), 1, "{conflicts:?}");
        assert!(conflicts[0].message.contains("GND") && conflicts[0].message.contains("PE"), "{conflicts:?}");
    }

    /// A ground mark and a net label of the same name on one net are not a conflict.
    /// 接地の印と同じ名前のネットラベルが1つのネットにあっても、衝突にはならない。
    #[test]
    fn a_ground_mark_and_a_same_named_label_do_not_conflict() {
        let conflicts = mark_conflicts(mark("test_gnd_mark", 0.0, 10.0), net_label("GND", 20.0, 10.0));
        assert!(conflicts.is_empty(), "{conflicts:?}");
    }

    fn net_label(name: &str, x: f64, y: f64) -> Entity {
        Entity::NetLabel(NetLabel {
            id: Uuid::new_v4(),
            at: Point::new(x, y),
            name: name.into(),
            rotation: 0,
            attrs: Default::default(),
        })
    }

    /// 浮きネットラベルの指摘だけを取り出す。
    fn dangling_labels(sheet: &Sheet) -> Vec<Diagnostic> {
        run(sheet)
            .into_iter()
            .filter(|d| d.code == DANGLING_LABEL)
            .collect()
    }

    /// A net label that sits on a wire vertex, in the middle of a wire, or on a symbol pin is properly attached and is not reported.
    /// 配線の頂点上・配線の途中・シンボルのピン上にあるネットラベルはきちんと載っているので、指摘されない。
    #[test]
    fn a_net_label_on_a_wire_or_a_pin_is_not_reported() {
        for (x, y, where_) in [
            (0.0, 10.0, "頂点上"),
            (10.0, 10.0, "線分の途中"),
            (107.5, 50.0, "ピン上"),
        ] {
            let sheet = sheet_with(vec![
                symbol("resistor", "R1", 100.0, 50.0),
                wire(&[(0.0, 10.0), (20.0, 10.0)]),
                net_label("24V", x, y),
            ]);
            assert!(dangling_labels(&sheet).is_empty(), "{where_}のラベルは指摘しない");
        }
    }

    /// A net label placed even half a millimetre off a wire is reported as a warning naming the label, because it silently fails to join the net.
    /// 配線から0.5mmでもずれたネットラベルは、黙ってネットから外れてしまうので、ラベル名を挙げた警告として報告される。
    #[test]
    fn a_net_label_that_floats_off_the_wire_is_reported() {
        let sheet = sheet_with(vec![
            wire(&[(0.0, 10.0), (20.0, 10.0)]),
            net_label("N-P1", 10.0, 10.5),
        ]);
        let diags = dangling_labels(&sheet);
        assert_eq!(diags.len(), 1, "{diags:?}");
        assert_eq!(diags[0].severity, Severity::Warning);
        assert!(diags[0].message.contains("N-P1"), "{}", diags[0].message);
        assert_eq!(diags[0].entity_ids.len(), 1, "指摘はそのラベルを選択できる");
    }

    /// A net label within the 0.01 mm connection tolerance still counts as attached, so ordinary rounding never triggers the warning.
    /// 接続の許容誤差 (0.01mm) の内側にあるネットラベルは載っている扱いなので、ふつうの丸め誤差で警告が出ることはない。
    #[test]
    fn a_net_label_within_the_connection_tolerance_is_still_attached() {
        let sheet = sheet_with(vec![
            wire(&[(0.0, 10.0), (20.0, 10.0)]),
            net_label("N-P1", 10.0, 10.005),
        ]);
        assert!(dangling_labels(&sheet).is_empty());
    }

    /// A single-sheet label conflict is reported exactly once when the whole project is verified.
    /// シート1枚の中のラベル競合は、プロジェクト全体を検証しても1件だけ報告される。
    #[test]
    fn project_verification_reports_a_single_sheet_label_conflict_once() {
        let mut project = crate::model::Project::new("t");
        let sid = project.sheets[0].id;
        for e in [
            wire(&[(20.0, 20.0), (60.0, 20.0)]),
            net_label("24V", 20.0, 20.0),
            net_label("0V", 60.0, 20.0),
        ] {
            project.sheet_mut(sid).unwrap().entities.insert(e.id(), e);
        }
        let conflicts: Vec<_> = verify_project(&project)
            .into_iter()
            .filter(|d| d.code == LABEL_CONFLICT)
            .collect();
        assert_eq!(conflicts.len(), 1, "{conflicts:?}");
        assert!(conflicts[0].message.contains("0V") && conflicts[0].message.contains("24V"));
    }

    /// Nets joined across sheets by a shared label name are checked as one net, so a conflict spanning two sheets is reported once with all offending labels.
    /// 同名ラベルでシートを跨いで繋がったネットは1ネットとして検査されるので、2枚に跨る競合も全ラベルを挙げた1件として報告される。
    #[test]
    fn project_verification_merges_label_conflicts_across_sheets() {
        let mut project = crate::model::Project::new("t");
        project
            .sheets
            .push(Sheet::new("Sheet2", PaperSize::A3, Orientation::Landscape));
        let (s1, s2) = (project.sheets[0].id, project.sheets[1].id);
        // シート1: 24V と BRIDGE が同じネットに乗る
        for e in [
            wire(&[(20.0, 20.0), (60.0, 20.0)]),
            net_label("24V", 20.0, 20.0),
            net_label("BRIDGE", 60.0, 20.0),
        ] {
            project.sheet_mut(s1).unwrap().entities.insert(e.id(), e);
        }
        // シート2: BRIDGE と 0V が同じネットに乗る → 全体では 24V/BRIDGE/0V が1ネット
        for e in [
            wire(&[(20.0, 20.0), (60.0, 20.0)]),
            net_label("BRIDGE", 20.0, 20.0),
            net_label("0V", 60.0, 20.0),
        ] {
            project.sheet_mut(s2).unwrap().entities.insert(e.id(), e);
        }
        let conflicts: Vec<_> = verify_project(&project)
            .into_iter()
            .filter(|d| d.code == LABEL_CONFLICT)
            .collect();
        assert_eq!(conflicts.len(), 1, "跨ぎネットは1件にまとまる: {conflicts:?}");
        for name in ["0V", "24V", "BRIDGE"] {
            assert!(conflicts[0].message.contains(name), "{:?}", conflicts[0]);
        }
        assert_eq!(conflicts[0].entity_ids.len(), 4, "両シートのラベルを指す");
    }

    /// A net continued onto another sheet with the same label name is not a conflict.
    /// 同じラベル名でシートを跨いで続くネットは、競合ではない。
    #[test]
    fn project_verification_accepts_a_net_continued_onto_another_sheet() {
        let mut project = crate::model::Project::new("t");
        project
            .sheets
            .push(Sheet::new("Sheet2", PaperSize::A3, Orientation::Landscape));
        let (s1, s2) = (project.sheets[0].id, project.sheets[1].id);
        for sid in [s1, s2] {
            for e in [wire(&[(20.0, 20.0), (60.0, 20.0)]), net_label("24V_1", 20.0, 20.0)] {
                project.sheet_mut(sid).unwrap().entities.insert(e.id(), e);
            }
        }
        assert!(
            !verify_project(&project).iter().any(|d| d.code == LABEL_CONFLICT),
            "{:?}",
            verify_project(&project)
        );
        // 帳票・検証では1ネットとして数える
        assert_eq!(crate::xref::extract_netlist_project(&project).nets.len(), 1);
    }

    /// A multi-pole breaker conducts pole by pole, so a load fed from an unwired pole is still reported as unreachable from the source.
    /// 多極の遮断器は極ごとに導通するため、結線されていない極につながる負荷は電源から到達できないと報告される。
    #[test]
    fn multipole_breaker_does_not_connect_its_poles_to_each_other() {
        // 極1 (端子1-2) だけを電源とL1の回路に入れる。L2は極2 (端子3-4) の下側にぶら下げる
        let sheet = sheet_with(vec![
            symbol("battery", "BT1", 60.0, 42.5),
            symbol("breaker_3p", "CB1", 100.0, 50.0),
            symbol("lamp", "L1", 120.0, 57.5),
            symbol("lamp", "L2", 120.0, 80.0),
            wire(&[(67.5, 42.5), (95.0, 42.5)]),
            wire(&[(95.0, 57.5), (112.5, 57.5)]),
            wire(&[(127.5, 57.5), (140.0, 57.5), (140.0, 30.0), (52.5, 30.0), (52.5, 42.5)]),
            wire(&[(100.0, 57.5), (100.0, 80.0), (112.5, 80.0)]),
            wire(&[(127.5, 80.0), (145.0, 80.0)]),
        ]);
        let unreachable: Vec<_> = run(&sheet)
            .into_iter()
            .filter(|d| d.code == "elec.unreachable_load")
            .collect();
        assert_eq!(unreachable.len(), 1, "{unreachable:?}");
        assert!(unreachable[0].message.contains("L2"), "{}", unreachable[0].message);
    }
    /// 盤レイアウトシート (盤外形・ダクト・DINレール・フットプリント)。
    fn panel_sheet(entities: Vec<Entity>) -> Sheet {
        let mut sheet =
            Sheet::new_kind("盤", PaperSize::A3, Orientation::Landscape, SheetKind::Panel);
        for e in entities {
            sheet.entities.insert(e.id(), e);
        }
        sheet
    }

    fn footprint(reference: &str, x: f64, y: f64) -> Entity {
        Entity::Footprint(Footprint {
            device: None,
            id: Uuid::new_v4(),
            at: Point::new(x, y),
            w: 25.0,
            h: 65.0,
            rotation: 0,
            reference: reference.into(),
            part_no: "MDK-RLY-24V".into(),
            item_no: None,
        })
    }

    /// A panel-layout sheet is not checked against the schematic rules: it carries no wiring, so nothing there counts as an unconnected pin or a dangling wire.
    /// 盤レイアウトシートは回路図の規則で検査しない。配線を持たないシートなので、未接続ピンや宙ぶらりんの配線として指摘されるものは無い。
    #[test]
    fn a_panel_sheet_is_not_checked_against_the_schematic_rules() {
        let panel = panel_sheet(vec![
            Entity::PanelOutline(PanelOutline {
                id: Uuid::new_v4(),
                at: Point::new(40.0, 40.0),
                w: 200.0,
                h: 150.0,
                name: "制御盤".into(),
            }),
            Entity::Duct(Duct {
                id: Uuid::new_v4(),
                at: Point::new(60.0, 60.0),
                w: 160.0,
                h: 20.0,
            }),
            Entity::DinRail(DinRail {
                id: Uuid::new_v4(),
                y: 120.0,
                x1: 60.0,
                x2: 220.0,
            }),
            footprint("K1", 80.0, 100.0),
        ]);
        assert!(run(&panel).is_empty(), "{:?}", run(&panel));
    }

    /// A part placed on the panel whose reference designator is nowhere on the schematic is reported as a warning, and the whole-project check reports it together with the schematic findings.
    /// 回路図のどこにも無い参照記号のフットプリントが盤に置かれていると注意として報告され、プロジェクト全体の検証では回路図の指摘と一緒に出る。
    #[test]
    fn an_orphan_footprint_is_reported_by_the_project_check() {
        let mut project = Project::new("panel");
        let coil = symbol("relay_coil", "K1", 100.0, 50.0);
        project.sheets[0].entities.insert(coil.id(), coil);
        project
            .sheets
            .push(panel_sheet(vec![footprint("K1", 80.0, 100.0), footprint("K9", 120.0, 100.0)]));
        let diags = verify_project(&project);
        let orphans: Vec<_> = diags
            .iter()
            .filter(|d| d.code == "panel.orphan_footprint")
            .collect();
        assert_eq!(orphans.len(), 1, "{orphans:?}");
        assert_eq!(orphans[0].severity, Severity::Warning);
        assert!(orphans[0].message.contains("K9"));
    }

    /// Two USB ports joined by one wire have no unconnected pin and no other ERC finding.
    /// 配線1本で結んだ2つの USB ポートには、未接続ピンもほかの ERC の指摘も出ない。
    #[test]
    fn a_wired_usb_link_has_no_erc_findings() {
        use crate::block::port_fixtures::{pin_at, port_block, USB};
        let hub = Entity::Symbol(port_block("39", 100.0, 100.0, "right", "U3", &USB));
        let dongle = Entity::Symbol(port_block("LTE1", 200.0, 100.0, "left", "P1", &USB));
        let (h, d) = (hub.id(), dongle.id());
        let mut sheet = sheet_with(vec![hub, dongle]);
        let (a, b) = (pin_at(&sheet, h, "U3"), pin_at(&sheet, d, "P1"));
        let w = wire(&[(a.x, a.y), (b.x, b.y)]);
        sheet.entities.insert(w.id(), w);
        let erc: Vec<_> = run(&sheet).into_iter().filter(|d| d.code.starts_with("erc.")).collect();
        assert!(erc.is_empty(), "{erc:?}");
    }

    /// On a port net the label USB_MIC and a dotted label USB_MIC.VBUS on a tapped wire are one name, not a label conflict.
    /// ポートのネットでは、ラベル USB_MIC と、取り出した配線の点付きラベル USB_MIC.VBUS は同じ名前で、ラベルの競合にならない。
    #[test]
    fn a_dotted_label_is_not_a_label_conflict() {
        use crate::block::port_fixtures::{pin_at, port_block, USB};
        let hub = Entity::Symbol(port_block("39", 100.0, 100.0, "right", "U3", &USB));
        let h = hub.id();
        let mut sheet = sheet_with(vec![hub, symbol("resistor", "R1", 150.0, 150.0)]);
        let p = pin_at(&sheet, h, "U3");
        for e in [
            wire(&[(p.x, p.y), (p.x + 20.0, p.y)]),
            net_label("USB_MIC", p.x + 20.0, p.y),
            wire(&[(157.5, 150.0), (170.0, 150.0)]),
            net_label("USB_MIC.VBUS", 170.0, 150.0),
        ] {
            sheet.entities.insert(e.id(), e);
        }
        assert!(!run(&sheet).iter().any(|d| d.code == "erc.label_conflict"), "{:?}", run(&sheet));
    }

    fn net_label_named(name: &str, x: f64, y: f64) -> Entity {
        Entity::NetLabel(NetLabel {
            id: Uuid::new_v4(),
            at: Point::new(x, y),
            name: name.into(),
            rotation: 0,
            attrs: Default::default(),
        })
    }

    /// A project with `n` sheets, each holding the given entities (index = sheet).
    fn project_with(per_sheet: Vec<Vec<Entity>>) -> crate::model::Project {
        let mut project = crate::model::Project::new("t");
        while project.sheets.len() < per_sheet.len() {
            project.sheets.push(Sheet::new("Sheet", PaperSize::A3, Orientation::Landscape));
        }
        for (i, entities) in per_sheet.into_iter().enumerate() {
            for e in entities {
                project.sheets[i].entities.insert(e.id(), e);
            }
        }
        project
    }

    /// One wired contact of J7 on the horizontal line at `y`, with a label on its left wire.
    fn labelled_contact(pole: &str, y: f64, label: &str) -> Vec<Entity> {
        vec![
            wire(&[(0.0, y), (17.5, y)]),
            with_ref_value(mark("connector_contact", 20.0, y), "J7", pole),
            wire(&[(22.5, y), (40.0, y)]),
            net_label_named(label, 0.0, y),
        ]
    }

    fn of_code(diags: &[Diagnostic], code: &str) -> Vec<Diagnostic> {
        diags.iter().filter(|d| d.code == code).cloned().collect()
    }

    /// The same pole of one connector drawn on two sheets on two different nets is reported once by the project check, and it names both contacts.
    /// 同じコネクタの同じ極の接点を2枚のシートに描き、それぞれ別のネットにあると、プロジェクトの検証が1件だけ指摘し、両方の接点を挙げる。
    #[test]
    fn the_same_pole_on_two_sheets_on_different_nets_is_reported() {
        let (a, b) = (labelled_contact("2", 10.0, "NET_A"), labelled_contact("2", 10.0, "NET_B"));
        let (ida, idb) = (a[1].id(), b[1].id());
        let project = project_with(vec![a, b]);
        let hits = of_code(&verify_project(&project), CONTACT_POLE_REPEATED);
        assert_eq!(hits.len(), 1, "{hits:?}");
        assert_eq!(hits[0].severity, Severity::Error);
        assert!(hits[0].entity_ids.contains(&ida) && hits[0].entity_ids.contains(&idb), "{hits:?}");
    }

    /// The same pole on two sheets is fine when a net label joins the two wires into one net, because it is one contact drawn twice.
    /// 同じ極が2枚のシートにあっても、ネットラベルで同じネットにつながっていれば、同じ接点を2回描いただけなので指摘しない。
    #[test]
    fn the_same_pole_on_two_sheets_on_one_net_is_allowed() {
        let project = project_with(vec![labelled_contact("2", 10.0, "NET_A"), labelled_contact("2", 10.0, "NET_A")]);
        assert!(of_code(&verify_project(&project), CONTACT_POLE_REPEATED).is_empty());
    }

    /// A repeated pole on one sheet is reported once by the project check, not once by the sheet check and again by the project check.
    /// 1枚のシートの中で極が重なっているときも、プロジェクトの検証では1件だけで、シートの検証と合わせて二重に出ない。
    #[test]
    fn a_repeated_pole_on_one_sheet_is_reported_once_by_the_project_check() {
        let mut entities = labelled_contact("2", 10.0, "NET_A");
        entities.extend(labelled_contact("2", 60.0, "NET_B"));
        let project = project_with(vec![entities]);
        assert_eq!(of_code(&verify_project(&project), CONTACT_POLE_REPEATED).len(), 1);
    }

    const PINS_AB: &str = r#"{"left":[{"no":"1","name":"A"},{"no":"2","name":"B"}]}"#;
    const PINS_CD: &str = r#"{"left":[{"no":"3","name":"C"},{"no":"4","name":"D"}]}"#;
    const PINS_B_E: &str = r#"{"left":[{"no":"2","name":"B"},{"no":"5","name":"E"}]}"#;

    /// Views of one reference on one sheet are one part, so the duplicate reference check stays quiet.
    /// 同じ参照記号の部分表示を1枚のシートに何個置いても、1つの部品なので参照記号の重複とは指摘しない。
    #[test]
    fn views_of_one_reference_on_one_sheet_are_not_duplicates() {
        let sheet = sheet_with(vec![
            crate::block::test_view("U7", "P24X", 40.0, 40.0, PINS_AB),
            crate::block::test_view("U7", "P24X", 140.0, 40.0, PINS_CD),
        ]);
        assert!(of_code(&run(&sheet), "device.tag_duplicate").is_empty(), "{:?}", run(&sheet));
    }

    /// A view that shares its reference with an ordinary symbol is still a duplicate.
    /// 部分表示が普通のシンボルと参照記号を分け合っているときは、今までどおり重複として指摘する。
    #[test]
    fn a_view_and_a_plain_symbol_of_one_reference_are_duplicates() {
        let sheet = sheet_with(vec![
            crate::block::test_view("U7", "P24X", 40.0, 40.0, PINS_AB),
            symbol("resistor", "U7", 140.0, 40.0),
        ]);
        assert_eq!(of_code(&run(&sheet), "device.tag_duplicate").len(), 1);
    }

    /// A view on one sheet and an ordinary symbol of the same reference on another sheet are one duplicate, reported once by the project check with both entities.
    /// 部分表示と、同じ参照記号の普通のシンボルが別々のシートにあると、プロジェクトの検証が重複として1件だけ指摘し、両方を挙げる。
    #[test]
    fn a_view_and_a_plain_symbol_on_two_sheets_are_one_duplicate() {
        let (v, r) = (crate::block::test_view("U7", "P24X", 40.0, 40.0, PINS_AB), symbol("resistor", "U7", 40.0, 40.0));
        let (idv, idr) = (v.id(), r.id());
        let project = project_with(vec![vec![v], vec![r]]);
        let hits = of_code(&verify_project(&project), "device.tag_duplicate");
        assert_eq!(hits.len(), 1, "{hits:?}");
        assert_eq!(hits[0].severity, Severity::Error);
        assert!(hits[0].entity_ids.contains(&idv) && hits[0].entity_ids.contains(&idr), "{hits:?}");
        assert!(hits[0].message.contains("U7"));
    }

    /// A PLC module placed on a drawing and the same module on its generated I/O drawing share one reference without a duplicate report.
    /// 図面に配置したPLCモジュールと、生成したI/O図面の同じモジュールは、同じ参照記号を使っても重複とは指摘しない。
    #[test]
    fn a_placed_plc_module_and_its_io_drawing_are_not_duplicates() {
        let mut engine = crate::command::Engine::new(project_with(vec![vec![symbol("plc_di_4p", "PLC1", 200.0, 100.0)]]));
        let spec = crate::plc::PlcModuleSpec {
            points: 4,
            kind: crate::plc::PlcIoKind::Di,
            address_prefix: "X".into(),
            address_style: crate::plc::PlcAddressStyle::Mitsubishi,
        };
        crate::plc::generate_plc_sheet(&mut engine, "PLC1", &spec, &Default::default(), crate::command::EditOrigin::User).unwrap();
        let hits = of_code(&verify_project(engine.project()), "device.tag_duplicate");
        assert!(hits.is_empty(), "{hits:?}");
    }

    /// An input module and an output module that use one reference are a duplicate.
    /// 入力モジュールと出力モジュールが同じ参照記号を使うと、重複として指摘する。
    #[test]
    fn an_input_and_an_output_plc_module_of_one_reference_are_a_duplicate() {
        let project = project_with(vec![vec![symbol("plc_di_4p", "PLC1", 100.0, 100.0)], vec![symbol("plc_do_4p", "PLC1", 100.0, 100.0)]]);
        assert_eq!(of_code(&verify_project(&project), "device.tag_duplicate").len(), 1);
    }

    /// A PLC module and an ordinary symbol that use one reference are a duplicate.
    /// PLCモジュールと普通のシンボルが同じ参照記号を使うと、重複として指摘する。
    #[test]
    fn a_plc_module_and_a_plain_symbol_of_one_reference_are_a_duplicate() {
        let project = project_with(vec![vec![symbol("plc_di_4p", "PLC1", 100.0, 100.0), symbol("resistor", "PLC1", 40.0, 40.0)]]);
        assert_eq!(of_code(&verify_project(&project), "device.tag_duplicate").len(), 1);
    }

    /// When one sheet already holds a view and an ordinary symbol of one reference, a further view on another sheet does not add a second report.
    /// 1枚のシートに部分表示と普通のシンボルが既に同居していれば、別のシートにもう1つ部分表示があっても、指摘は1件のまま。
    #[test]
    fn a_mixed_reference_is_reported_once_even_across_sheets() {
        let project = project_with(vec![
            vec![crate::block::test_view("U7", "P24X", 40.0, 40.0, PINS_AB), symbol("resistor", "U7", 140.0, 40.0)],
            vec![crate::block::test_view("U7", "P24X", 40.0, 40.0, PINS_CD)],
        ]);
        assert_eq!(of_code(&verify_project(&project), "device.tag_duplicate").len(), 1);
    }

    /// Views of one reference spread over several sheets, with no ordinary symbol of that reference, are not a duplicate.
    /// 同じ参照記号の部分表示を何枚かのシートに分けて置き、普通のシンボルが無ければ、重複とは指摘しない。
    #[test]
    fn views_on_several_sheets_are_not_duplicates() {
        let project = project_with(vec![
            vec![crate::block::test_view("U7", "P24X", 40.0, 40.0, PINS_AB)],
            vec![crate::block::test_view("U7", "P24X", 40.0, 40.0, PINS_CD)],
        ]);
        assert!(of_code(&verify_project(&project), "device.tag_duplicate").is_empty());
    }

    /// Two plain blocks of one reference (not views) are still duplicates.
    /// 部分表示の印が無い普通のブロックを同じ参照記号で2個置いたときは、今までどおり重複として指摘する。
    #[test]
    fn two_plain_blocks_of_one_reference_are_still_duplicates() {
        let sheet = sheet_with(vec![
            crate::block::test_block("U7", "P24X", 40.0, 40.0, PINS_AB),
            crate::block::test_block("U7", "P24X", 140.0, 40.0, PINS_CD),
        ]);
        assert_eq!(of_code(&run(&sheet), "device.tag_duplicate").len(), 1);
    }

    /// The same pin shown by two views on one sheet is an error that names both views.
    /// 同じピンを1枚のシートの2つの部分表示が両方とも出していると、両方の部分表示を挙げてエラーにする。
    #[test]
    fn a_pin_shown_by_two_views_on_one_sheet_is_reported() {
        let (a, b) = (
            crate::block::test_view("U7", "P24X", 40.0, 40.0, PINS_AB),
            crate::block::test_view("U7", "P24X", 140.0, 40.0, PINS_B_E),
        );
        let (ida, idb) = (a.id(), b.id());
        let project = project_with(vec![vec![a, b]]);
        let hits = of_code(&verify_project(&project), "erc.view_pin_repeated");
        assert_eq!(hits.len(), 1, "{hits:?}");
        assert_eq!(hits[0].severity, Severity::Error);
        assert!(hits[0].entity_ids.contains(&ida) && hits[0].entity_ids.contains(&idb), "{hits:?}");
    }

    /// The same pin shown by views on two different sheets is an error too.
    /// 同じピンを別々のシートの部分表示が出している場合も、同じようにエラーにする。
    #[test]
    fn a_pin_shown_by_two_views_on_two_sheets_is_reported() {
        let project = project_with(vec![
            vec![crate::block::test_view("U7", "P24X", 40.0, 40.0, PINS_AB)],
            vec![crate::block::test_view("U7", "P24X", 40.0, 40.0, PINS_B_E)],
        ]);
        let hits = of_code(&verify_project(&project), "erc.view_pin_repeated");
        assert_eq!(hits.len(), 1, "{hits:?}");
        assert_eq!(hits[0].entity_ids.len(), 2);
    }

    /// Views that show different pins of one reference, or the same pin key under two different references, are not reported.
    /// 同じ参照記号の部分表示が別々のピンを出している場合や、別々の参照記号が同じピンを持つ場合は指摘しない。
    #[test]
    fn views_with_different_pins_or_different_references_are_not_reported() {
        let project = project_with(vec![
            vec![crate::block::test_view("U7", "P24X", 40.0, 40.0, PINS_AB)],
            vec![
                crate::block::test_view("U7", "P24X", 40.0, 40.0, PINS_CD),
                crate::block::test_view("U8", "P24X", 140.0, 40.0, PINS_AB),
            ],
        ]);
        assert!(of_code(&verify_project(&project), "erc.view_pin_repeated").is_empty());
    }

    /// Views of one reference that carry two different part numbers are reported as a warning that names both views.
    /// 同じ参照記号の部分表示が違う型番を持っていると、両方の部分表示を挙げて警告にする。
    #[test]
    fn views_that_disagree_on_the_part_number_are_reported() {
        let (a, b) = (
            crate::block::test_view("U7", "P24X", 40.0, 40.0, PINS_AB),
            crate::block::test_view("U7", "P24Y", 40.0, 40.0, PINS_CD),
        );
        let (ida, idb) = (a.id(), b.id());
        let project = project_with(vec![vec![a], vec![b]]);
        let hits = of_code(&verify_project(&project), "erc.view_part_mismatch");
        assert_eq!(hits.len(), 1, "{hits:?}");
        assert_eq!(hits[0].severity, Severity::Warning);
        assert!(hits[0].entity_ids.contains(&ida) && hits[0].entity_ids.contains(&idb), "{hits:?}");
    }

    /// A view with a blank part number does not disagree with one that has it, and equal part numbers agree.
    /// 型番が空の部分表示は、型番を持つ部分表示と食い違いとは見なさない。型番が同じなら食い違わない。
    #[test]
    fn a_blank_part_number_does_not_disagree() {
        let project = project_with(vec![
            vec![crate::block::test_view("U7", "", 40.0, 40.0, PINS_AB)],
            vec![crate::block::test_view("U7", "P24X", 40.0, 40.0, PINS_CD)],
            vec![crate::block::test_view("U7", " P24X ", 40.0, 40.0, r#"{"left":[{"no":"6"}]}"#)],
        ]);
        assert!(of_code(&verify_project(&project), "erc.view_part_mismatch").is_empty());
    }

    fn report(sheet: &Sheet, exe: Option<&std::path::Path>) -> VerifyReport {
        report_with(sheet, &sheet_symbol_defs(sheet), exe)
    }

    fn with_code<'a>(r: &'a VerifyReport, code: &str) -> Vec<&'a Diagnostic> {
        r.diagnostics.iter().filter(|d| d.code == code).collect()
    }

    #[cfg(unix)]
    fn assert_solve_failed(r: &VerifyReport) {
        let found = with_code(r, "elec.solve_failed");
        assert_eq!(found.len(), 1, "{:?}", r.diagnostics);
        assert_eq!(found[0].severity, Severity::Warning);
        assert!(found[0].entity_ids.is_empty());
        let SolveStatus::Failed { reason, .. } = &r.solve else { panic!("{:?}", r.solve) };
        assert!(!reason.is_empty() && found[0].message.contains(reason.as_str()), "{found:?}");
        assert!(with_code(r, "elec.approximate_mode").is_empty());
        assert!(
            r.diagnostics.iter().all(|d| !d.message.contains("見つから") && !d.message.contains("未検出")),
            "{:?}",
            r.diagnostics
        );
    }

    /// When ngspice ends normally but returns only part of the result, a warning says the calculation failed.
    /// ngspiceが一部の結果しか返さないときは、回路計算の失敗を警告する。
    #[test]
    #[cfg(unix)]
    fn a_partial_solution_is_reported_as_a_failed_calculation() {
        let ng = crate::ngspice::fake::exe("echo 'v(n1) = 2.400000e+01'\nexit 0");
        let r = report(&series_circuit(Some("1.0"), "5A", 0.75, None, false), Some(&ng.path));
        assert_solve_failed(&r);
    }

    /// When ngspice stops with an error, a warning says the calculation failed and gives the reason.
    /// ngspiceがエラーで終了したときは、回路計算の失敗を原因とともに警告する。
    #[test]
    #[cfg(unix)]
    fn a_solver_error_is_reported_with_its_reason() {
        let ng = crate::ngspice::fake::exe("echo 'Error: singular matrix'\nexit 1");
        let r = report(&series_circuit(Some("1.0"), "5A", 0.75, None, false), Some(&ng.path));
        assert_solve_failed(&r);
        assert!(with_code(&r, "elec.solve_failed")[0].message.contains("singular matrix"));
    }

    /// When the calculation fails, currents are still checked by the approximate method.
    /// 回路計算に失敗しても、電流は近似計算で確認される。
    #[test]
    #[cfg(unix)]
    fn a_failed_calculation_still_checks_by_approximation() {
        let ng = crate::ngspice::fake::exe("exit 1");
        let r = report(&series_circuit(Some("10"), "5A", 0.3, None, false), Some(&ng.path));
        assert!(!with_code(&r, "elec.wire_ampacity").is_empty(), "{:?}", r.diagnostics);
    }

    /// Without ngspice the check says that it used the approximate method, and reports that no calculation ran.
    /// ngspiceがないときは近似計算で判定したことを知らせ、回路計算は実行していないと示す。
    #[test]
    fn without_a_solver_the_report_says_it_did_not_run() {
        let r = report(&series_circuit(Some("1.0"), "5A", 0.75, None, false), None);
        let found = with_code(&r, "elec.approximate_mode");
        assert_eq!(found.len(), 1, "{:?}", r.diagnostics);
        assert_eq!(found[0].severity, Severity::Info);
        assert!(matches!(&r.solve, SolveStatus::NotRun { reason, .. } if !reason.is_empty()), "{:?}", r.solve);
        assert!(found[0].message.contains("ngspiceが見つからない"), "{found:?}");
    }

    /// A solved circuit is marked as solved and states the assumptions of the calculation.
    /// 回路計算ができた図面では、計算できたことと計算の前提が示される。
    #[test]
    fn a_solved_circuit_states_the_assumptions() {
        let Some(exe) = crate::ngspice::find_ngspice() else {
            eprintln!("ngspice未検出のためスキップ");
            return;
        };
        let r = report(&series_circuit(Some("1.0"), "5A", 0.75, None, false), Some(&exe));
        assert_eq!(r.solve, SolveStatus::Solved, "{:?}", r.diagnostics);
        let expected = crate::sim::assumptions(ContactMode::AllClosed { changeover: ContactPosition::Rest });
        assert_eq!(r.assumptions, expected);
        let found = with_code(&r, "elec.assumptions");
        assert_eq!(found.len(), 1, "{:?}", r.diagnostics);
        assert_eq!(found[0].severity, Severity::Info);
        assert_eq!(found[0].message, format!("計算の前提: {}", expected.iter().map(|a| a.as_str()).collect::<Vec<_>>().join(" ")));
    }

    /// A sheet with a load but no power source says that current and voltage were not calculated.
    /// 負荷があって電源がないシートでは、電流と電圧を計算していないことを知らせる。
    #[test]
    fn a_load_without_a_source_is_not_evaluated() {
        let r = report(&sheet_with(vec![symbol("lamp", "L1", 100.0, 50.0)]), None);
        let found = with_code(&r, "elec.not_evaluated");
        assert_eq!(found.len(), 1, "{:?}", r.diagnostics);
        assert_eq!(found[0].severity, Severity::Info);
        assert!(matches!(r.solve, SolveStatus::NotRun { .. }));
        assert!(r.assumptions.is_empty());
        assert!(with_code(&r, "elec.assumptions").is_empty());
    }

    /// A sheet with neither a load nor a power source gets no note about the calculation.
    /// 負荷も電源もないシートには、回路計算についての通知を出さない。
    #[test]
    fn a_sheet_without_load_and_source_has_no_calculation_note() {
        let r = report(&sheet_with(vec![symbol("resistor", "R1", 100.0, 50.0)]), None);
        for code in ["elec.not_evaluated", "elec.assumptions", "elec.approximate_mode", "elec.solve_failed"] {
            assert!(with_code(&r, code).is_empty(), "{code}: {:?}", r.diagnostics);
        }
        assert!(r.assumptions.is_empty());
    }

    /// A power source that is placed but not wired yet is calculated without a failure warning.
    /// 電源を置いただけで配線していない図面でも、回路計算の失敗にはならない。
    #[test]
    fn an_unwired_source_is_not_a_failed_calculation() {
        let Some(exe) = crate::ngspice::find_ngspice() else {
            eprintln!("ngspice未検出のためスキップ");
            return;
        };
        let sheet = sheet_with(vec![symbol("battery", "BT1", 100.0, 50.0), symbol("battery", "BT2", 200.0, 50.0)]);
        let r = report(&sheet, Some(&exe));
        assert_eq!(r.solve, SolveStatus::Solved, "{:?}", r.diagnostics);
    }

    /// The reason of a failed calculation is the fatal error line of ngspice, not a follow-on message.
    /// 回路計算の失敗の原因には、後に続くメッセージではなくngspiceの致命的エラーの行を示す。
    #[test]
    #[cfg(unix)]
    fn the_fatal_error_line_is_the_reason() {
        let ng = crate::ngspice::fake::exe("echo 'Error: incomplete netlist'\necho 'Fatal error: shorted VSRC' >&2\nexit 1");
        let r = report(&series_circuit(Some("1.0"), "5A", 0.75, None, false), Some(&ng.path));
        let SolveStatus::Failed { reason, .. } = &r.solve else { panic!("{:?}", r.solve) };
        assert!(reason.contains("shorted VSRC"), "{reason}");
    }

    /// 近似計算と、ngspiceがあれば回路計算の両方の検証結果。
    fn both_paths(sheet: &Sheet) -> Vec<VerifyReport> {
        let mut out = vec![report(sheet, None)];
        match crate::ngspice::find_ngspice() {
            Some(exe) => out.push(report(sheet, Some(&exe))),
            None => eprintln!("ngspice未検出のためスキップ"),
        }
        out
    }

    fn set_symbol(sheet: &mut Sheet, reference: &str, f: impl Fn(&mut SymbolInstance)) -> Uuid {
        for e in sheet.entities.values_mut() {
            if let Entity::Symbol(s) = e {
                if s.reference == reference {
                    f(s);
                    return s.id;
                }
            }
        }
        panic!("{reference}")
    }

    /// A 14 sq wire carrying about 60 A is within its allowable current.
    /// 14sq の電線に約60Aが流れても、許容電流の指摘は出ません。
    #[test]
    fn a_14_sq_wire_at_60_a_is_not_an_error() {
        for r in both_paths(&series_circuit(Some("60"), "100A", 14.0, None, false)) {
            assert!(with_code(&r, "elec.wire_ampacity").is_empty(), "{:?}", r.diagnostics);
        }
    }

    /// A 14 sq wire carrying about 90 A is an error that states the conditions of the allowable current.
    /// 14sq の電線に約90Aが流れるとエラーになり、許容電流の条件も示されます。
    #[test]
    fn a_14_sq_wire_at_90_a_is_an_error_with_the_conditions() {
        for r in both_paths(&series_circuit(Some("90"), "100A", 14.0, None, false)) {
            let found = with_code(&r, "elec.wire_ampacity");
            assert!(!found.is_empty(), "{:?}", r.diagnostics);
            assert_eq!(found[0].severity, Severity::Error);
            assert!(found[0].message.starts_with("電線 14sq"), "{found:?}");
            assert!(found[0].message.ends_with(
                "(ビニル絶縁電線、周囲温度30℃、気中1条布設の値。絶縁体の種類、周囲温度、束ね配線による低減は考慮していません)"
            ), "{found:?}");
        }
    }

    /// A wire outside the allowable current table is only noted as not judged.
    /// 許容電流の表の範囲外の電線は、判定していないことだけを知らせます。
    #[test]
    fn a_wire_outside_the_table_is_noted_as_unchecked() {
        for r in both_paths(&series_circuit(Some("12"), "100A", 400.0, None, false)) {
            let found = with_code(&r, "elec.wire_unchecked");
            assert!(!found.is_empty(), "{:?}", r.diagnostics);
            assert_eq!(found[0].severity, Severity::Info);
            assert!(found[0].message.contains("許容電流の表 (0.3〜325sq) の範囲外"), "{found:?}");
            assert!(with_code(&r, "elec.wire_ampacity").is_empty());
        }
    }

    /// The assumptions of the calculation include the conditions of the allowable current.
    /// 計算の前提には、許容電流の条件も含まれます。
    #[test]
    fn the_assumptions_include_the_allowable_current_conditions() {
        for r in both_paths(&series_circuit(Some("1"), "5A", 0.75, None, false)) {
            assert!(r.assumptions.iter().any(|a| a == crate::rating::AMPACITY_NOTE), "{:?}", r.assumptions);
        }
    }

    /// A load entered as 500mA draws 0.5 A.
    /// 電流を 500mA と入力した負荷は、0.5A として計算します。
    #[test]
    fn a_load_in_milliamperes_draws_half_an_ampere() {
        for r in both_paths(&series_circuit(Some("500mA"), "5A", 0.75, None, false)) {
            assert!(with_code(&r, "elec.wire_ampacity").is_empty(), "{:?}", r.diagnostics);
            assert!(with_code(&r, "elec.fuse_rating").is_empty(), "{:?}", r.diagnostics);
        }
    }

    /// A fuse valued "3P 20A" is judged against 20 A.
    /// 値が「3P 20A」のヒューズは、定格 20A で判定します。
    #[test]
    fn a_fuse_with_a_pole_count_is_judged_against_its_current() {
        for r in both_paths(&series_circuit(Some("10"), "3P 20A", 2.0, None, false)) {
            assert!(with_code(&r, "elec.fuse_rating").is_empty(), "{:?}", r.diagnostics);
        }
        for r in both_paths(&series_circuit(Some("30"), "3P 20A", 5.5, None, false)) {
            let found = with_code(&r, "elec.fuse_rating");
            assert!(found.len() == 1 && found[0].message.contains("定格 20A"), "{:?}", r.diagnostics);
        }
    }

    /// A fuse whose value is a part number is reported by name and is not judged.
    /// 値が型番のヒューズは、定格を読み取れないことを機器名つきで知らせ、定格の判定はしません。
    #[test]
    fn a_fuse_with_a_part_number_is_reported_as_unreadable() {
        for r in both_paths(&series_circuit(Some("10"), "FA-2015", 2.0, None, false)) {
            let found = with_code(&r, "elec.unreadable_value");
            assert_eq!(found.len(), 1, "{:?}", r.diagnostics);
            assert_eq!(found[0].severity, Severity::Error);
            assert_eq!(found[0].entity_ids.len(), 1);
            assert_eq!(found[0].message, "F1: 値「FA-2015」から定格電流を読み取れません。「電気特性」の「定格電流」を入力してください");
            assert!(with_code(&r, "elec.fuse_rating").is_empty());
        }
    }

    /// A load current that is not a number is reported with the device name.
    /// 数値でない電流の入力は、機器名つきで知らせます。
    #[test]
    fn an_unreadable_load_current_is_reported() {
        for r in both_paths(&series_circuit(Some("abc"), "5A", 0.75, None, false)) {
            let found = with_code(&r, "elec.unreadable_value");
            assert_eq!(found.len(), 1, "{:?}", r.diagnostics);
            assert_eq!(
                found[0].message,
                "L1: 「電気特性」の「定格電流」の値「abc」を定格として読み取れません。数値と単位 (例: 5A、500mA) で入力してください"
            );
            assert!(with_code(&r, "elec.no_current_attr").is_empty());
        }
    }

    /// A battery whose value is a part number is an error, and the circuit is not calculated with a guessed voltage.
    /// 値が型番の電源はエラーにし、電圧を推定して回路計算することはしません。
    #[test]
    fn an_unreadable_source_voltage_is_not_guessed() {
        let mut sheet = series_circuit(Some("1"), "5A", 0.75, Some(100.0), false);
        let id = set_symbol(&mut sheet, "BT1", |s| s.value = "FA-2015".into());
        for r in both_paths(&sheet) {
            let found = with_code(&r, "elec.unreadable_value");
            assert_eq!(found.len(), 1, "{:?}", r.diagnostics);
            assert_eq!((found[0].severity, &found[0].entity_ids), (Severity::Error, &vec![id]));
            assert_eq!(
                found[0].message,
                "BT1: 値「FA-2015」から電源電圧を読み取れないため、この部品がある回路を計算していません。「電気特性」の「電圧」を入力してください"
            );
            assert!(matches!(r.solve, SolveStatus::Failed { cause: FailCause::Deck, .. }), "{:?}", r.solve);
            assert_eq!(with_code(&r, "elec.solve_failed").len(), 1);
            assert!(with_code(&r, "elec.voltage_drop").is_empty(), "{:?}", r.diagnostics);
            let mut skipped = with_code(&r, "elec.not_judged");
            skipped.retain(|d| !uncompared_wires(d));
            assert_eq!(skipped.len(), 1, "{:?}", r.diagnostics);
            assert_eq!(skipped[0].message, "L1: 電源の電圧を読み取れないため、電圧降下は判定していません");
        }
    }

    /// Without a readable source voltage the allowable current is still judged from the entered load currents.
    /// 電源電圧を読み取れなくても、入力された負荷の電流で許容電流は判定します。
    #[test]
    fn the_allowable_current_is_judged_without_a_source_voltage() {
        let mut sheet = series_circuit(Some("30"), "50A", 0.75, None, false);
        set_symbol(&mut sheet, "BT1", |s| s.value = "FA-2015".into());
        for r in both_paths(&sheet) {
            assert!(!with_code(&r, "elec.wire_ampacity").is_empty(), "{:?}", r.diagnostics);
        }
    }

    /// A load whose value holds two currents is an error and is not also reported as having no current.
    /// 値の欄に電流が2つある負荷はエラーにし、電流の未入力としては重ねて指摘しません。
    #[test]
    fn a_load_with_two_currents_in_its_value_is_an_error() {
        let mut sheet = series_circuit(None, "5A", 0.75, None, false);
        set_symbol(&mut sheet, "L1", |s| s.value = "0.5A 5A".into());
        for r in both_paths(&sheet) {
            let found = with_code(&r, "elec.unreadable_value");
            assert!(found.len() == 1 && found[0].severity == Severity::Error, "{:?}", r.diagnostics);
            assert!(with_code(&r, "elec.no_current_attr").is_empty(), "{:?}", r.diagnostics);
        }
    }

    /// A failure of the solver is told apart from a circuit that could not be built.
    /// 計算プログラムの失敗は、回路を組み立てられなかった場合と区別します。
    #[test]
    #[cfg(unix)]
    fn a_solver_failure_has_its_own_cause() {
        let ng = crate::ngspice::fake::exe("echo 'Error: singular matrix'\nexit 1");
        let r = report(&series_circuit(Some("1.0"), "5A", 0.75, None, false), Some(&ng.path));
        assert!(matches!(r.solve, SolveStatus::Failed { cause: FailCause::Solver, .. }), "{:?}", r.solve);
    }

    /// 電源 BT1 と c接点 K1 の共通端子、b接点側にランプ LA、a接点側にランプ LB をつないだ図面。
    /// `lamps` は (LA の電流, LB の電流)、`sq` は共通端子・LA・LB の電線の太さ。
    fn changeover_sheet(lamps: (Option<&str>, Option<&str>), sq: (f64, f64, f64)) -> (Sheet, EntityId, EntityId) {
        let lamp = |reference: &str, y: f64, current: Option<&str>| {
            let mut e = symbol("lamp", reference, 150.0, y);
            if let Entity::Symbol(s) = &mut e {
                if let Some(c) = current {
                    s.attrs.insert("current_a".into(), c.into());
                }
            }
            e
        };
        let sized = |points: &[(f64, f64)], sq: f64| {
            let mut e = wire(points);
            if let Entity::Wire(w) = &mut e {
                w.sq = sq;
            }
            e
        };
        // リレー接点(c接点)のピン: COM (92.5,100)、NO (107.5,97.5)、NC (107.5,102.5)
        let common = sized(&[(27.5, 100.0), (92.5, 100.0)], sq.0);
        let to_a = sized(&[(107.5, 102.5), (120.0, 102.5), (120.0, 130.0), (142.5, 130.0)], sq.1);
        let to_b = sized(&[(107.5, 97.5), (120.0, 97.5), (120.0, 70.0), (142.5, 70.0)], sq.2);
        let (common_id, b_id) = (common.id(), to_b.id());
        let mut battery = symbol("battery", "BT1", 20.0, 100.0);
        if let Entity::Symbol(s) = &mut battery {
            s.value = "DC24V".into();
        }
        let sheet = sheet_with(vec![
            battery,
            symbol("relay_contact_co", "K1", 100.0, 100.0),
            lamp("LA", 130.0, lamps.0),
            lamp("LB", 70.0, lamps.1),
            common,
            to_a,
            to_b,
            sized(&[(157.5, 130.0), (170.0, 130.0), (170.0, 160.0), (12.5, 160.0), (12.5, 100.0)], 14.0),
            sized(&[(157.5, 70.0), (180.0, 70.0), (180.0, 130.0), (157.5, 130.0)], 14.0),
        ]);
        (sheet, common_id, b_id)
    }

    /// Loads on either side of a changeover contact count as reachable from the source.
    /// c接点のb接点側とa接点側の負荷は、どちらも電源から到達できる扱いです。
    #[test]
    fn loads_on_both_sides_of_a_changeover_are_reachable() {
        let (sheet, _, _) = changeover_sheet((Some("1"), Some("1")), (0.75, 0.75, 0.75));
        for r in both_paths(&sheet) {
            assert!(with_code(&r, "elec.unreachable_load").is_empty(), "{:?}", r.diagnostics);
        }
    }

    /// A wire that is overloaded only when the changeover contact is operated is reported once, and the common wire is not charged with both sides at once.
    /// c接点を切り替えたときだけ過電流になる電線は1回だけ指摘し、共通端子の電線には両側の電流を足しません。
    #[test]
    fn each_side_of_a_changeover_is_checked_separately() {
        // 0.75sq は 12A まで。LA 8A と LB 13A は同時には流れない
        let (sheet, common, to_b) = changeover_sheet((Some("8"), Some("13")), (1.25, 0.75, 0.75));
        let Some(exe) = crate::ngspice::find_ngspice() else {
            eprintln!("ngspice未検出のためスキップ");
            return;
        };
        let r = report(&sheet, Some(&exe));
        assert_eq!(r.solve, SolveStatus::Solved, "{:?}", r.diagnostics);
        let found = with_code(&r, "elec.wire_ampacity");
        assert_eq!(found.len(), 1, "{:?}", r.diagnostics);
        assert_eq!(found[0].entity_ids, vec![to_b]);
        assert_ne!(found[0].entity_ids, vec![common]);
    }

    /// A finding that does not depend on the changeover position is listed only once.
    /// c接点の位置に関係しない指摘は、1回だけ示されます。
    #[test]
    fn a_finding_common_to_both_sides_is_listed_once() {
        let (sheet, _, _) = changeover_sheet((None, Some("1")), (0.75, 0.75, 0.75));
        for r in both_paths(&sheet) {
            assert_eq!(with_code(&r, "elec.no_current_attr").len(), 1, "{:?}", r.diagnostics);
            assert_eq!(with_code(&r, "elec.assumptions").len(), 1, "{:?}", r.diagnostics);
        }
    }

    /// When only the second calculation of a changeover contact fails, the sheet is still reported as a failed calculation.
    /// c接点の切り替え後の計算だけが失敗しても、回路計算の失敗として示します。
    #[test]
    #[cfg(unix)]
    fn a_failure_on_either_side_of_a_changeover_is_a_failed_calculation() {
        let Some(real) = crate::ngspice::find_ngspice() else {
            eprintln!("ngspice未検出のためスキップ");
            return;
        };
        let ng = crate::ngspice::fake::exe(&format!(
            "[ $# -eq 0 ] && exit 0\nif [ -e \"$0.used\" ]; then exit 1; fi\n: > \"$0.used\"\nexec '{}' \"$@\"",
            real.display()
        ));
        let (sheet, _, _) = changeover_sheet((Some("1"), Some("1")), (0.75, 0.75, 0.75));
        assert_solve_failed(&report(&sheet, Some(&ng.path)));
    }

    /// A changeover contact that selects between the two source terminals does not short the source.
    /// 電源の両極を切り替えるc接点があっても、電源が短絡した扱いにはなりません。
    #[test]
    fn a_changeover_between_the_source_terminals_is_not_a_short() {
        let mut lamp = symbol("lamp", "LA", 60.0, 100.0);
        if let Entity::Symbol(s) = &mut lamp {
            s.attrs.insert("current_a".into(), "1".into());
        }
        let sheet = sheet_with(vec![
            symbol("battery", "BT1", 20.0, 40.0),
            symbol("relay_contact_co", "K1", 100.0, 100.0),
            lamp,
            // COM → ランプ
            wire(&[(92.5, 100.0), (67.5, 100.0)]),
            // NO → 電源の +
            wire(&[(107.5, 97.5), (120.0, 97.5), (120.0, 20.0), (12.5, 20.0), (12.5, 40.0)]),
            // NC → 電源の −、ランプの戻りも電源の −
            wire(&[(107.5, 102.5), (130.0, 102.5), (130.0, 40.0), (27.5, 40.0)]),
            wire(&[(52.5, 100.0), (40.0, 100.0), (40.0, 40.0), (27.5, 40.0)]),
        ]);
        for r in both_paths(&sheet) {
            assert!(with_code(&r, "elec.wire_ampacity").is_empty(), "{:?}", r.diagnostics);
        }
    }

    /// A switch whose conducting pins are set in the symbol passes power to the load behind it.
    /// シンボルで導通ピンを指定したスイッチの先の負荷は、電源から到達できる扱いです。
    #[test]
    fn a_switch_with_explicit_pins_reaches_its_load() {
        let mut sheet = series_circuit(Some("1"), "5A", 0.75, None, false);
        set_symbol(&mut sheet, "SW1", |s| s.symbol_id = "u_switch".into());
        let mut defs = sheet_symbol_defs(&sheet);
        defs.push(
            serde_json::from_value(serde_json::json!({
                "id": "u_switch", "name": "u", "name_ja": "u", "category": "switch", "ref_prefix": "SW",
                "primitives": [], "free_pins": true, "sim": {"role": "conductor", "pins": ["X", "Y"]},
                "pins": [
                    {"number": "X", "at": {"x": -7.5, "y": 0.0}},
                    {"number": "Y", "at": {"x": 7.5, "y": 0.0}},
                    {"number": "Z", "at": {"x": 0.0, "y": 5.0}}
                ]
            }))
            .unwrap(),
        );
        let r = report_with(&sheet, &defs, None);
        assert!(with_code(&r, "elec.unreachable_load").is_empty(), "{:?}", r.diagnostics);
    }

    /// Verification takes a make pushbutton as closed, so a thin wire to the load behind it is still reported.
    /// 検証ではa接点の押しボタンを閉じた状態で計算するため、その先の負荷への細い電線も指摘します。
    #[test]
    fn a_load_behind_a_make_pushbutton_is_still_checked() {
        let mut sheet = series_circuit(Some("13"), "100A", 0.75, None, false);
        set_symbol(&mut sheet, "SW1", |s| s.symbol_id = "pushbutton_no".into());
        for r in both_paths(&sheet) {
            assert!(!with_code(&r, "elec.wire_ampacity").is_empty(), "{:?}", r.diagnostics);
        }
    }

    /// The assumptions of a verification say that switches and contacts are calculated closed and changeover contacts on both sides.
    /// 検証の計算の前提には、スイッチと接点を閉じた状態で、c接点は両側を計算したことが示されます。
    #[test]
    fn the_verification_assumptions_state_closed_contacts() {
        let sentence = "スイッチと接点は閉じた状態で計算しています。c接点は、b接点側とa接点側の両方を計算しています。";
        for r in both_paths(&series_circuit(Some("1"), "5A", 0.75, None, false)) {
            assert!(r.assumptions.iter().any(|a| a == sentence), "{:?}", r.assumptions);
        }
    }

    // ---- プロジェクト全体の電気検証と、負荷ごとの電圧降下 ----

    fn label_at(name: &str, x: f64, y: f64) -> Entity {
        Entity::NetLabel(NetLabel { id: Uuid::new_v4(), at: Point::new(x, y), name: name.into(), rotation: 0, attrs: Default::default() })
    }

    fn sized(points: &[(f64, f64)], sq: f64, length_m: Option<f64>) -> Entity {
        let mut e = wire(points);
        if let Entity::Wire(w) = &mut e {
            w.sq = sq;
            w.length_m = length_m;
        }
        e
    }

    fn part(sym: &str, reference: &str, x: f64, y: f64, attrs: &[(&str, &str)]) -> Entity {
        let mut e = symbol(sym, reference, x, y);
        if let Entity::Symbol(s) = &mut e {
            for (k, v) in attrs {
                s.attrs.insert((*k).into(), (*v).into());
            }
        }
        e
    }

    fn project_of(sheets: Vec<Sheet>) -> Project {
        let mut project = Project::new("p");
        project.sheets = sheets;
        project
    }

    /// 1枚目に電源とヒューズ、2枚目にランプ。ネットラベル P24 / N24 でつながる。2枚目の電線は 0.3sq。
    fn labelled_project(current: &str) -> Project {
        let power = sheet_with(vec![
            symbol("battery", "BT1", 60.0, 100.0),
            symbol("fuse", "F1", 100.0, 100.0),
            sized(&[(52.5, 100.0), (40.0, 100.0), (40.0, 80.0), (92.5, 80.0), (92.5, 100.0)], 2.0, None),
            sized(&[(107.5, 100.0), (130.0, 100.0)], 2.0, None),
            label_at("P24", 130.0, 100.0),
            sized(&[(67.5, 100.0), (67.5, 130.0)], 2.0, None),
            label_at("N24", 67.5, 130.0),
        ]);
        let load = sheet_with(vec![
            part("lamp", "L1", 100.0, 50.0, &[("current_a", current)]),
            sized(&[(60.0, 50.0), (92.5, 50.0)], 0.3, None),
            label_at("P24", 60.0, 50.0),
            sized(&[(107.5, 50.0), (140.0, 50.0)], 0.3, None),
            label_at("N24", 140.0, 50.0),
        ]);
        project_of(vec![power, load])
    }

    /// A load fed from another sheet through net labels is checked as part of one circuit.
    /// 別のシートからネットラベルで給電する負荷は、1つの回路として確認します。
    #[test]
    fn a_load_fed_from_another_sheet_is_reachable_in_the_project_check() {
        let project = labelled_project("1");
        let diags = verify_project(&project);
        assert!(of_code(&diags, "elec.unreachable_load").is_empty(), "{diags:?}");
    }

    /// A thin wire on a sheet fed from another sheet is reported on the sheet that holds the wire.
    /// 別のシートから給電する細い電線の過電流は、その電線があるシートの指摘になります。
    #[test]
    fn a_finding_of_the_project_check_belongs_to_the_sheet_of_the_wire() {
        if crate::ngspice::find_ngspice().is_none() {
            eprintln!("ngspice未検出のためスキップ");
            return;
        }
        let project = labelled_project("5");
        let diags = verify_project(&project);
        let found = of_code(&diags, "elec.wire_ampacity");
        assert!(!found.is_empty(), "{diags:?}");
        assert!(found.iter().all(|d| d.sheet_id == project.sheets[1].id && d.severity == Severity::Error), "{found:?}");
    }

    /// Checking a sheet without a source on its own calculates nothing and says so.
    /// 電源のないシートを1枚だけ検証すると、電流と電圧は計算せず、そのことを知らせます。
    #[test]
    fn a_sheet_without_a_source_is_not_judged_on_its_own() {
        let project = labelled_project("5");
        for r in both_paths(&project.sheets[1]) {
            assert_eq!(with_code(&r, "elec.not_evaluated").len(), 1, "{:?}", r.diagnostics);
            assert!(with_code(&r, "elec.not_evaluated")[0].message.contains("プロジェクト全体の検証"));
            for code in ["elec.unreachable_load", "elec.wire_ampacity", "elec.voltage_drop", "elec.voltage_drop_unevaluated"] {
                assert!(with_code(&r, code).is_empty(), "{code}: {:?}", r.diagnostics);
            }
        }
    }

    /// On one sheet, a load between net labels that are not fed there is not reported, but a load on unlabelled dead-end wires is.
    /// シート単体の検証では、ネットラベルの先の負荷は指摘せず、ラベルのない行き止まりの負荷は指摘します。
    #[test]
    fn a_labelled_load_is_left_to_the_project_check() {
        let lamp = |r: &str, x: f64, y: f64| part("lamp", r, x, y, &[("current_a", "1")]);
        let sheet = sheet_with(vec![
            symbol("battery", "BT1", 20.0, 40.0),
            lamp("L1", 80.0, 40.0),
            sized(&[(27.5, 40.0), (72.5, 40.0)], 0.75, None),
            sized(&[(87.5, 40.0), (100.0, 40.0), (100.0, 60.0), (12.5, 60.0), (12.5, 40.0)], 0.75, None),
            lamp("L2", 100.0, 100.0),
            sized(&[(60.0, 100.0), (92.5, 100.0)], 0.75, None),
            label_at("P99", 60.0, 100.0),
            sized(&[(107.5, 100.0), (140.0, 100.0)], 0.75, None),
            label_at("N99", 140.0, 100.0),
            lamp("L3", 100.0, 150.0),
            sized(&[(60.0, 150.0), (92.5, 150.0)], 0.75, None),
            sized(&[(107.5, 150.0), (140.0, 150.0)], 0.75, None),
        ]);
        for r in both_paths(&sheet) {
            let found = with_code(&r, "elec.unreachable_load");
            assert_eq!(found.len(), 1, "{:?}", r.diagnostics);
            assert!(found[0].message.contains("L3"), "{found:?}");
        }
    }

    /// A user power supply symbol with the source role feeds its load, so the load is not reported as unreachable.
    /// 電源の役割を持つユーザーシンボルから給電する負荷は、到達できる扱いです。
    #[test]
    fn a_role_source_feeds_its_load() {
        let supply: SymbolDef = serde_json::from_value(serde_json::json!({
            "id": "u_src", "name": "u", "name_ja": "u", "category": "user", "ref_prefix": "PS",
            "primitives": [], "free_pins": true, "sim": {"role": "source", "pins": ["1", "2"]},
            "pins": [{"number": "1", "at": {"x": 0.0, "y": 0.0}}, {"number": "2", "at": {"x": 0.0, "y": 10.0}}]
        }))
        .unwrap();
        let sheet = sheet_with(vec![
            symbol("u_src", "PS1", 20.0, 40.0),
            part("lamp", "L1", 80.0, 40.0, &[("current_a", "1")]),
            sized(&[(20.0, 40.0), (72.5, 40.0)], 0.75, None),
            sized(&[(87.5, 40.0), (100.0, 40.0), (100.0, 50.0), (20.0, 50.0)], 0.75, None),
        ]);
        let mut defs = sheet_symbol_defs(&sheet);
        defs.push(supply);
        for exe in [None, crate::ngspice::find_ngspice()] {
            let r = report_with(&sheet, &defs, exe.as_deref());
            assert!(with_code(&r, "elec.unreachable_load").is_empty(), "{:?}", r.diagnostics);
            assert!(with_code(&r, "elec.not_evaluated").is_empty(), "{:?}", r.diagnostics);
        }
    }

    /// A project with one schematic sheet has the same electrical findings as that sheet checked on its own.
    /// シートが1枚のプロジェクトの電気検証は、そのシート単体の検証と同じ結果になります。
    #[test]
    fn a_one_sheet_project_matches_the_sheet_check() {
        let sheet = series_circuit(Some("10"), "5A", 0.3, Some(10.0), false);
        let key = |d: &Diagnostic| (d.code.clone(), d.entity_ids.clone(), d.message.clone(), d.sheet_id);
        let electrical = |list: Vec<Diagnostic>| {
            let mut v: Vec<_> = list.iter().filter(|d| d.code.starts_with("elec.")).map(key).collect();
            v.sort();
            v
        };
        let single = electrical(run(&sheet));
        assert!(!single.is_empty());
        assert_eq!(electrical(verify_project(&project_of(vec![sheet]))), single);
    }

    /// A tidy-up variant copy of a sheet is not added to the circuit of the project check.
    /// 整えバリアントの複製シートは、プロジェクト全体の回路には足しません。
    #[test]
    fn a_variant_copy_does_not_double_the_load() {
        let sheet = series_circuit(Some("8"), "100A", 0.75, Some(0.1), false);
        let mut copy = sheet.clone();
        copy.id = Uuid::new_v4();
        copy.variant_of = Some(sheet.id);
        copy.entities = sheet
            .entities
            .values()
            .map(|e| {
                let mut e = e.clone();
                match &mut e {
                    Entity::Symbol(s) => s.id = Uuid::new_v4(),
                    Entity::Wire(w) => w.id = Uuid::new_v4(),
                    _ => {}
                }
                (e.id(), e)
            })
            .collect();
        let r = verify_project_report(&project_of(vec![sheet, copy]));
        assert!(r.diagnostics.iter().all(|d| d.code != "elec.wire_ampacity"), "{:?}", r.diagnostics);
    }

    /// The project report tells whether the circuit was solved and which assumptions were used.
    /// プロジェクト全体の検証結果では、回路計算の状態と計算の前提が分かります。
    #[test]
    fn the_project_report_has_the_solve_status_and_assumptions() {
        let r = verify_project_report(&labelled_project("1"));
        match crate::ngspice::find_ngspice() {
            Some(_) => assert_eq!(r.solve, SolveStatus::Solved, "{:?}", r.diagnostics),
            None => assert!(matches!(r.solve, SolveStatus::NotRun { .. })),
        }
        assert!(!r.assumptions.is_empty());
        assert_eq!(r.diagnostics.iter().filter(|d| d.code == "elec.assumptions").count(), 1);
    }

    /// 電源 BT1 (24V) → 電線3本 → ランプ L1 (2A) → 電線2本 → BT1。`lengths` は5本の長さ (0.75sq)。
    fn five_wire_circuit(lengths: [Option<f64>; 5]) -> (Sheet, EntityId, Vec<EntityId>) {
        let routes: [&[(f64, f64)]; 5] = [
            &[(27.5, 100.0), (70.0, 100.0)],
            &[(70.0, 100.0), (130.0, 100.0)],
            &[(130.0, 100.0), (192.5, 100.0)],
            &[(207.5, 100.0), (207.5, 140.0), (100.0, 140.0)],
            &[(100.0, 140.0), (12.5, 140.0), (12.5, 100.0)],
        ];
        let wires: Vec<Entity> = routes.iter().zip(lengths).map(|(p, l)| sized(p, 0.75, l)).collect();
        let ids: Vec<EntityId> = wires.iter().map(Entity::id).collect();
        let lamp = part("lamp", "L1", 200.0, 100.0, &[("current_a", "2")]);
        let lamp_id = lamp.id();
        let mut entities = vec![symbol("battery", "BT1", 20.0, 100.0), lamp];
        entities.extend(wires);
        (sheet_with(entities), lamp_id, ids)
    }

    /// ランプの電流 2A で、1本あたり 0.6V (2.5%) 下がる長さ。
    const QUARTER_DROP_M: f64 = 12.857;

    fn drop_volts(message: &str) -> f64 {
        let rest = message.split("電圧降下 ").nth(1).expect(message);
        rest.split('V').next().unwrap().parse().unwrap()
    }

    /// Five series wires that each stay under 3 % are reported once for the load, with the total of the whole way there and back.
    /// 1本ずつは3%以下でも、往復の合計が3%を超えると、負荷ごとに1回指摘します。
    #[test]
    fn the_voltage_drop_is_summed_from_source_to_load_and_back() {
        let (sheet, lamp, wires) = five_wire_circuit([Some(QUARTER_DROP_M); 5]);
        for r in both_paths(&sheet) {
            let found = with_code(&r, "elec.voltage_drop");
            assert_eq!(found.len(), 1, "{:?}", r.diagnostics);
            assert!(found[0].message.starts_with("L1: 電源から負荷までの電圧降下 3.00V (12.5%)"), "{found:?}");
            assert!(found[0].message.contains("許容値 0.72V (電源電圧 24V の 3%)"), "{found:?}");
            assert_eq!(found[0].entity_ids[0], lamp);
            assert_eq!(found[0].entity_ids.len(), 6);
            assert!(wires.iter().all(|w| found[0].entity_ids.contains(w)));
        }
    }

    /// Without a circuit calculation the voltage drop is the same and is marked as approximate.
    /// 回路計算ができないときも電圧降下は同じ値になり、近似計算と示します。
    #[test]
    fn the_approximate_voltage_drop_matches_the_solved_one() {
        let (sheet, _, _) = five_wire_circuit([Some(QUARTER_DROP_M); 5]);
        let approx = report(&sheet, None);
        let message = &with_code(&approx, "elec.voltage_drop")[0].message;
        assert!(message.ends_with("(往復の合計) (近似計算)"), "{message}");
        assert!((drop_volts(message) - 3.0).abs() < 0.03, "{message}");
    }

    /// A total voltage drop under 3 % is not reported.
    /// 往復の合計が3%以内なら、電圧降下は指摘しません。
    #[test]
    fn a_small_total_drop_is_not_reported() {
        let (sheet, _, _) = five_wire_circuit([Some(1.0); 5]);
        for r in both_paths(&sheet) {
            assert!(with_code(&r, "elec.voltage_drop").is_empty(), "{:?}", r.diagnostics);
        }
    }

    /// The wire back to the source counts as much as the wire to the load.
    /// 電圧降下は、行きの電線と帰りの電線の両方を足して判定します。
    #[test]
    fn the_return_wire_counts_in_the_voltage_drop() {
        // 行き 1% (0.24V) と帰り 2.5% (0.6V)。電流 2A
        let sheet = sheet_with(vec![
            symbol("battery", "BT1", 20.0, 100.0),
            part("lamp", "L1", 200.0, 100.0, &[("current_a", "2")]),
            sized(&[(27.5, 100.0), (192.5, 100.0)], 0.75, Some(5.143)),
            sized(&[(207.5, 100.0), (207.5, 140.0), (12.5, 140.0), (12.5, 100.0)], 0.75, Some(12.857)),
        ]);
        for r in both_paths(&sheet) {
            let found = with_code(&r, "elec.voltage_drop");
            assert_eq!(found.len(), 1, "{:?}", r.diagnostics);
            assert!((drop_volts(&found[0].message) - 0.84).abs() < 0.011, "{found:?}");
        }
    }

    /// Current-carrying wires with no length are listed, because their voltage drop cannot be calculated.
    /// 電流が流れる電線の長さが未入力なら、電圧降下を計算していない電線として知らせます。
    #[test]
    fn wires_without_a_length_are_listed() {
        let (sheet, _, wires) = five_wire_circuit([Some(1.0), None, Some(1.0), None, Some(1.0)]);
        for r in both_paths(&sheet) {
            let found = with_code(&r, "elec.voltage_drop_unevaluated");
            assert_eq!(found.len(), 1, "{:?}", r.diagnostics);
            assert_eq!(found[0].severity, Severity::Info);
            let mut ids = found[0].entity_ids.clone();
            ids.sort();
            let mut expected = vec![wires[1], wires[3]];
            expected.sort();
            assert_eq!(ids, expected);
            assert_eq!(
                found[0].message,
                "長さが未入力の電線が 2 本あります。これらの電線の電圧降下は計算していません。電線の長さを入力すると計算します"
            );
        }
        let (full, _, _) = five_wire_circuit([Some(1.0); 5]);
        for r in both_paths(&full) {
            assert!(with_code(&r, "elec.voltage_drop_unevaluated").is_empty(), "{:?}", r.diagnostics);
        }
    }

    /// A load that no current reaches because the way back is broken gets no voltage drop finding.
    /// 帰りの電線が切れて電流が流れない負荷には、電圧降下を指摘しません。
    #[test]
    fn a_load_without_current_has_no_voltage_drop() {
        let sheet = sheet_with(vec![
            symbol("battery", "BT1", 20.0, 100.0),
            part("lamp", "L1", 200.0, 100.0, &[("current_a", "2")]),
            sized(&[(27.5, 100.0), (192.5, 100.0)], 0.75, Some(100.0)),
            sized(&[(207.5, 100.0), (207.5, 140.0), (100.0, 140.0)], 0.75, Some(100.0)),
        ]);
        for r in both_paths(&sheet) {
            assert!(with_code(&r, "elec.voltage_drop").is_empty(), "{:?}", r.diagnostics);
        }
    }

    /// A switch whose conducting pins cannot be decided is reported as left out of the calculation.
    /// 導通するピンの組を決められないスイッチは、開路として計算することを機器名つきで知らせます。
    #[test]
    fn a_device_left_out_of_the_calculation_is_reported() {
        let mut sheet = series_circuit(Some("1"), "5A", 0.75, None, false);
        let id = set_symbol(&mut sheet, "SW1", |s| s.symbol_id = "u_three".into());
        let mut defs = sheet_symbol_defs(&sheet);
        defs.push(
            serde_json::from_value(serde_json::json!({
                "id": "u_three", "name": "u", "name_ja": "u", "category": "switch", "ref_prefix": "SW",
                "primitives": [], "free_pins": true,
                "pins": [
                    {"number": "X", "at": {"x": -7.5, "y": 0.0}},
                    {"number": "Y", "at": {"x": 7.5, "y": 0.0}},
                    {"number": "Z", "at": {"x": 0.0, "y": 5.0}}
                ]
            }))
            .unwrap(),
        );
        for exe in [None, crate::ngspice::find_ngspice()] {
            let r = report_with(&sheet, &defs, exe.as_deref());
            let found = with_code(&r, "elec.device_excluded");
            assert_eq!(found.len(), 1, "{:?}", r.diagnostics);
            assert_eq!(found[0].severity, Severity::Warning);
            assert_eq!(found[0].entity_ids, vec![id]);
            assert!(found[0].message.starts_with("SW1: 導通するピンの組を決められない"), "{found:?}");
        }
    }

    /// Separate circuits with their own batteries on different sheets are calculated together without a failure.
    /// 別々の電源を持つ回路が別のシートにあっても、まとめて回路計算できます。
    #[test]
    fn separate_circuits_on_two_sheets_are_solved_together() {
        if crate::ngspice::find_ngspice().is_none() {
            eprintln!("ngspice未検出のためスキップ");
            return;
        }
        let first = series_circuit(Some("1"), "5A", 0.75, Some(0.5), false);
        let (second, _, _) = five_wire_circuit([Some(QUARTER_DROP_M); 5]);
        let r = verify_project_report(&project_of(vec![first, second.clone()]));
        assert_eq!(r.solve, SolveStatus::Solved, "{:?}", r.diagnostics);
        let drops: Vec<_> = r.diagnostics.iter().filter(|d| d.code == "elec.voltage_drop").collect();
        assert_eq!(drops.len(), 1, "{drops:?}");
        assert_eq!(drops[0].sheet_id, second.id);
        assert!((drop_volts(&drops[0].message) - 3.0).abs() < 0.02, "{drops:?}");
    }

    /// A sheet whose only supply is a converter fed from another sheet is calculated from the converter output.
    /// 電源が変換器だけのシートは、変換器の出力を電源にして回路計算します。
    #[test]
    fn a_sheet_fed_only_by_a_converter_is_calculated() {
        let converter: SymbolDef = serde_json::from_value(serde_json::json!({
            "id": "u_conv", "name": "u", "name_ja": "u", "category": "user", "ref_prefix": "U",
            "primitives": [], "free_pins": true, "sim": {"role": "converter", "pins": ["a", "b", "c", "d"]},
            "pins": [
                {"number": "a", "at": {"x": 0.0, "y": 0.0}}, {"number": "b", "at": {"x": 0.0, "y": 10.0}},
                {"number": "c", "at": {"x": 10.0, "y": 0.0}}, {"number": "d", "at": {"x": 10.0, "y": 10.0}}
            ]
        }))
        .unwrap();
        let sheet = sheet_with(vec![
            part("u_conv", "U1", 40.0, 40.0, &[("v_out", "12")]),
            sized(&[(40.0, 40.0), (20.0, 40.0)], 0.75, Some(1.0)),
            label_at("P24", 20.0, 40.0),
            sized(&[(40.0, 50.0), (20.0, 50.0)], 0.75, Some(1.0)),
            label_at("N24", 20.0, 50.0),
            part("lamp", "L1", 100.0, 40.0, &[("current_a", "1")]),
            sized(&[(50.0, 40.0), (92.5, 40.0)], 0.75, Some(1.0)),
            sized(&[(107.5, 40.0), (120.0, 40.0), (120.0, 50.0), (50.0, 50.0)], 0.75, Some(1.0)),
        ]);
        let mut defs = sheet_symbol_defs(&sheet);
        defs.push(converter);
        for exe in [None, crate::ngspice::find_ngspice()] {
            let r = report_with(&sheet, &defs, exe.as_deref());
            assert!(!matches!(r.solve, SolveStatus::Failed { .. }), "{:?}", r.diagnostics);
            for code in ["elec.unreachable_load", "elec.not_evaluated", "elec.voltage_drop"] {
                assert!(with_code(&r, code).is_empty(), "{code}: {:?}", r.diagnostics);
            }
        }
    }

    const DUP_REF: &str = "device.tag_duplicate";

    fn numbered(no: &str, points: &[(f64, f64)]) -> Entity {
        let mut e = wire(points);
        if let Entity::Wire(w) = &mut e {
            w.net = Some(no.into());
        }
        e
    }

    /// The same reference designator used once on each of two sheets is an error that names both sheets.
    /// 同じ参照記号を2枚のシートで1回ずつ使うと、両方のシート名を挙げてエラーになります。
    #[test]
    fn a_reference_used_on_two_sheets_is_a_duplicate() {
        let (a, b) = (symbol("resistor", "R1", 100.0, 50.0), symbol("resistor", "R1", 100.0, 50.0));
        let (ida, idb) = (a.id(), b.id());
        let mut project = project_with(vec![vec![a], vec![b]]);
        project.sheets[0].name = "主回路".into();
        project.sheets[1].name = "制御回路".into();
        let hits = of_code(&verify_project(&project), DUP_REF);
        assert_eq!(hits.len(), 1, "{hits:?}");
        assert_eq!(hits[0].severity, Severity::Error);
        assert_eq!(hits[0].message, "参照記号 R1 が2回使われています (シート: 主回路、制御回路)");
        assert_eq!(hits[0].sheet_id, project.sheets[0].id);
        assert_eq!(hits[0].entity_ids, vec![ida, idb]);
    }

    /// A reference repeated on one sheet and used again on another is reported once by the project check.
    /// 1枚のシート内の重複と別のシートの同じ参照記号は、プロジェクトの検証でまとめて1件になります。
    #[test]
    fn a_duplicate_is_reported_once_by_the_project_check() {
        let project = project_with(vec![
            vec![symbol("resistor", "R1", 100.0, 50.0), symbol("resistor", "R1", 150.0, 50.0)],
            vec![symbol("resistor", "R1", 100.0, 50.0)],
        ]);
        let hits = of_code(&verify_project(&project), DUP_REF);
        assert_eq!(hits.len(), 1, "{hits:?}");
        assert_eq!(hits[0].entity_ids.len(), 3);
    }

    /// Two relay coils with one reference on one sheet are an error.
    /// 同じシートに同じ参照記号のリレーコイルを2個置くとエラーになります。
    #[test]
    fn two_coils_of_one_reference_are_a_duplicate() {
        let sheet = sheet_with(vec![symbol("relay_coil", "K1", 100.0, 50.0), symbol("relay_coil", "K1", 150.0, 50.0)]);
        let hits = of_code(&run(&sheet), DUP_REF);
        assert_eq!(hits.len(), 1, "{hits:?}");
        assert_eq!(hits[0].severity, Severity::Error);
        assert_eq!(hits[0].message, "リレー K1 のコイルが2個あります。コイルは1つの参照記号に1個だけ置けます");
    }

    /// Two relay coils with one reference on different sheets are an error too.
    /// 別々のシートに置いた場合も、同じ参照記号のリレーコイル2個はエラーになります。
    #[test]
    fn two_coils_on_two_sheets_are_a_duplicate() {
        let project = project_with(vec![
            vec![symbol("relay_coil", "K1", 100.0, 50.0)],
            vec![symbol("relay_coil", "K1", 100.0, 50.0)],
        ]);
        let hits = of_code(&verify_project(&project), DUP_REF);
        assert_eq!(hits.len(), 1, "{hits:?}");
        assert!(hits[0].message.starts_with("リレー K1 のコイルが2個あります"), "{hits:?}");
    }

    /// One coil and two contacts of one reference spread over sheets are one relay, so nothing is reported.
    /// コイル1個と接点2個を別々のシートに置いても、1つのリレーなので指摘しません。
    #[test]
    fn a_coil_and_its_contacts_on_other_sheets_are_allowed() {
        let project = project_with(vec![
            vec![symbol("relay_coil", "K1", 100.0, 50.0)],
            vec![symbol("relay_contact_no", "K1", 100.0, 50.0), symbol("relay_contact_nc", "K1", 150.0, 50.0)],
        ]);
        assert!(of_code(&verify_project(&project), DUP_REF).is_empty());
    }

    /// Contacts of one reference on two sheets without a coil are not a duplicate.
    /// 同じ参照記号の接点だけを2枚のシートに置いても、重複とは指摘しません。
    #[test]
    fn contacts_without_a_coil_are_not_duplicates() {
        let project = project_with(vec![
            vec![symbol("relay_contact_no", "K1", 100.0, 50.0)],
            vec![symbol("relay_contact_no", "K1", 100.0, 50.0)],
        ]);
        assert!(of_code(&verify_project(&project), DUP_REF).is_empty());
    }

    /// A resistor that shares its reference with a relay contact on another sheet is a duplicate.
    /// 抵抗とリレー接点が同じ参照記号を使うと、別のシートでも重複になります。
    #[test]
    fn a_resistor_sharing_a_relay_reference_is_a_duplicate() {
        let project = project_with(vec![
            vec![symbol("resistor", "K1", 100.0, 50.0)],
            vec![symbol("relay_contact_no", "K1", 100.0, 50.0)],
        ]);
        assert_eq!(of_code(&verify_project(&project), DUP_REF).len(), 1);
    }

    /// A tidy-up variant sheet is a copy of its source sheet, so its references are not counted again.
    /// 整えバリアントの複製シートは元のシートの写しなので、参照記号を重ねて数えません。
    #[test]
    fn a_variant_copy_does_not_count_as_a_duplicate() {
        let mut project = project_with(vec![
            vec![symbol("resistor", "R1", 100.0, 50.0), numbered("101", &[(0.0, 100.0), (20.0, 100.0)])],
            vec![symbol("resistor", "R1", 100.0, 50.0), numbered("101", &[(0.0, 100.0), (20.0, 100.0)])],
        ]);
        project.sheets[1].variant_of = Some(project.sheets[0].id);
        let diags = verify_project(&project);
        assert!(of_code(&diags, DUP_REF).is_empty(), "{diags:?}");
        assert!(of_code(&diags, "wireno.duplicate_text").is_empty(), "{diags:?}");
    }

    /// A plug and socket, or connector contacts, may share one reference across sheets.
    /// プラグとソケット、コネクタの接点は、シートが分かれても同じ参照記号を使えます。
    #[test]
    fn mate_halves_and_contacts_may_share_a_reference_across_sheets() {
        let project = project_with(vec![
            vec![symbol("connector_plug", "J5", 100.0, 50.0), with_ref_value(mark("connector_contact", 100.0, 100.0), "J7", "1")],
            vec![symbol("connector_socket", "J5", 100.0, 50.0), with_ref_value(mark("connector_contact", 100.0, 100.0), "J7", "2")],
        ]);
        assert!(of_code(&verify_project(&project), DUP_REF).is_empty());
    }

    /// One wire number on two unconnected wires is an error that names both wires.
    /// つながっていない2本の配線に同じ線番を付けると、両方の配線を挙げてエラーになります。
    #[test]
    fn one_wire_number_on_two_nets_is_an_error() {
        let (a, b) = (numbered("101", &[(0.0, 10.0), (20.0, 10.0)]), numbered(" 101 ", &[(0.0, 30.0), (20.0, 30.0)]));
        let (ida, idb) = (a.id(), b.id());
        let hits = of_code(&run(&sheet_with(vec![a, b])), "wireno.duplicate_text");
        assert_eq!(hits.len(), 1, "{hits:?}");
        assert_eq!(hits[0].severity, Severity::Error);
        assert_eq!(hits[0].message, "線番 101 が、別々の2つのネットに使われています");
        assert!(hits[0].entity_ids.len() == 2 && hits[0].entity_ids.contains(&ida) && hits[0].entity_ids.contains(&idb));
    }

    /// The same number on two wires of one net is normal and is not reported.
    /// つながった2本の配線が同じ線番を持つのは正しいので指摘しません。
    #[test]
    fn one_wire_number_on_one_net_is_allowed() {
        let sheet = sheet_with(vec![
            numbered("101", &[(0.0, 10.0), (20.0, 10.0)]),
            numbered("101", &[(20.0, 10.0), (40.0, 10.0)]),
        ]);
        let diags = run(&sheet);
        assert!(!diags.iter().any(|d| d.code.starts_with("wireno.")), "{diags:?}");
    }

    /// Wires on two sheets joined by the same net label may carry the same number.
    /// 同じネットラベルでつながる2枚のシートの配線は、同じ線番を付けられます。
    #[test]
    fn one_number_on_a_labelled_net_across_sheets_is_allowed() {
        let sheet = || vec![numbered("101", &[(0.0, 10.0), (20.0, 10.0)]), net_label_named("P24", 0.0, 10.0)];
        let project = project_with(vec![sheet(), sheet()]);
        let diags = verify_project(&project);
        assert!(!diags.iter().any(|d| d.code.starts_with("wireno.")), "{diags:?}");
    }

    /// The same number on unconnected wires of two sheets is one error in the project check.
    /// 別々のシートのつながっていない配線に同じ線番を付けると、プロジェクトの検証でエラーになります。
    #[test]
    fn one_number_on_unconnected_nets_of_two_sheets_is_an_error() {
        let sheet = || vec![numbered("101", &[(0.0, 10.0), (20.0, 10.0)])];
        let project = project_with(vec![sheet(), sheet()]);
        let hits = of_code(&verify_project(&project), "wireno.duplicate_text");
        assert_eq!(hits.len(), 1, "{hits:?}");
        assert_eq!(hits[0].entity_ids.len(), 2);
    }

    /// One net whose wires carry two different numbers is a warning that lists them.
    /// 1つのネットの配線に違う線番が付いていると、線番を並べて警告します。
    #[test]
    fn two_numbers_on_one_net_are_a_warning() {
        let sheet = sheet_with(vec![
            numbered("102", &[(0.0, 10.0), (20.0, 10.0)]),
            numbered("101", &[(20.0, 10.0), (40.0, 10.0)]),
            wire(&[(40.0, 10.0), (60.0, 10.0)]),
        ]);
        let hits = of_code(&run(&sheet), "wireno.net_has_two");
        assert_eq!(hits.len(), 1, "{hits:?}");
        assert_eq!(hits[0].severity, Severity::Warning);
        assert_eq!(hits[0].message, "1つのネットに異なる線番があります: 101, 102");
        assert_eq!(hits[0].entity_ids.len(), 2);
    }

    /// Different numbers on two sheets of one labelled net are one warning in the project check.
    /// ネットラベルでつながる2枚のシートで線番が違うと、プロジェクトの検証で1件の警告になります。
    #[test]
    fn two_numbers_on_a_net_across_sheets_are_a_warning() {
        let sheet = |no: &str| vec![numbered(no, &[(0.0, 10.0), (20.0, 10.0)]), net_label_named("P24", 0.0, 10.0)];
        let project = project_with(vec![sheet("101"), sheet("102")]);
        assert_eq!(of_code(&verify_project(&project), "wireno.net_has_two").len(), 1);
    }

    /// Wires without a number (empty or blank) give no wire number findings.
    /// 線番のない配線 (空や空白だけを含む) は、線番の指摘を出しません。
    #[test]
    fn unnumbered_wires_give_no_wire_number_findings() {
        let sheet = sheet_with(vec![
            numbered("", &[(0.0, 10.0), (20.0, 10.0)]),
            numbered("  ", &[(0.0, 30.0), (20.0, 30.0)]),
            wire(&[(0.0, 50.0), (20.0, 50.0)]),
        ]);
        let diags = run(&sheet);
        assert!(!diags.iter().any(|d| d.code.starts_with("wireno.")), "{diags:?}");
    }

    /// Wire number problems inside one sheet are reported once by the project check.
    /// 1枚のシート内の線番の問題は、プロジェクトの検証でも1件だけ指摘します。
    #[test]
    fn wire_number_findings_are_reported_once_by_the_project_check() {
        let project = project_with(vec![vec![
            numbered("101", &[(0.0, 10.0), (20.0, 10.0)]),
            numbered("101", &[(0.0, 30.0), (20.0, 30.0)]),
            numbered("102", &[(0.0, 50.0), (20.0, 50.0)]),
            numbered("103", &[(20.0, 50.0), (40.0, 50.0)]),
        ]]);
        let diags = verify_project(&project);
        assert_eq!(of_code(&diags, "wireno.duplicate_text").len(), 1, "{diags:?}");
        assert_eq!(of_code(&diags, "wireno.net_has_two").len(), 1, "{diags:?}");
    }

    const PIN_ON_WIRE: &str = "erc.pin_on_wire";

    /// A wire drawn straight across a resistor pin is warned, naming the reference and the pin.
    /// 抵抗のピンの上を配線が通り抜けていると、参照記号とピン番号を挙げて警告します。
    #[test]
    fn a_wire_passing_over_a_pin_is_warned() {
        let (r, w) = (symbol("resistor", "R1", 100.0, 50.0), wire(&[(92.5, 30.0), (92.5, 70.0)]));
        let (idr, idw) = (r.id(), w.id());
        let hits = of_code(&run(&sheet_with(vec![r, w])), PIN_ON_WIRE);
        assert_eq!(hits.len(), 1, "{hits:?}");
        assert_eq!(hits[0].severity, Severity::Warning);
        assert_eq!(hits[0].message, "R1 のピン 1: 配線の途中に重なって接続されています。接続する場合は接続点を置き、接続しない場合は配線を離してください");
        assert_eq!(hits[0].entity_ids, vec![idr, idw]);
    }

    /// A junction on the pin shows that the connection is intended, so nothing is warned.
    /// ピンの上に接続点があれば意図した接続なので、警告しません。
    #[test]
    fn a_junction_on_the_pin_allows_the_wire() {
        let junction = Entity::Junction(Junction { id: Uuid::new_v4(), at: Point::new(92.5, 50.0) });
        let sheet = sheet_with(vec![symbol("resistor", "R1", 100.0, 50.0), wire(&[(92.5, 30.0), (92.5, 70.0)]), junction]);
        assert!(of_code(&run(&sheet), PIN_ON_WIRE).is_empty());
    }

    /// A wire that ends on a pin is a normal connection and is not warned.
    /// ピンで終わる配線は普通の接続なので、警告しません。
    #[test]
    fn a_wire_ending_on_a_pin_is_not_warned() {
        let sheet = sheet_with(vec![symbol("resistor", "R1", 100.0, 50.0), wire(&[(70.0, 50.0), (92.5, 50.0)])]);
        assert!(of_code(&run(&sheet), PIN_ON_WIRE).is_empty());
    }

    /// A wire that turns a corner exactly on a pin is warned.
    /// 配線の曲がり角がピンに重なっていると、警告します。
    #[test]
    fn a_wire_corner_on_a_pin_is_warned() {
        let sheet = sheet_with(vec![symbol("resistor", "R1", 100.0, 50.0), wire(&[(92.5, 30.0), (92.5, 50.0), (70.0, 50.0)])]);
        assert_eq!(of_code(&run(&sheet), PIN_ON_WIRE).len(), 1);
    }

    /// A connector contact is meant to sit on a wire, so it is not warned.
    /// コネクタの接点は配線の途中に置くものなので、警告しません。
    #[test]
    fn a_connector_contact_on_a_wire_is_not_warned() {
        let sheet = sheet_with(vec![
            with_ref_value(mark("connector_contact", 20.0, 10.0), "J7", "1"),
            wire(&[(0.0, 10.0), (40.0, 10.0)]),
        ]);
        assert!(of_code(&run(&sheet), PIN_ON_WIRE).is_empty());
    }

    // ---- 計算の対象にならなかった負荷・電線と、部品の設定の誤り ----

    /// ランプ L1 の手前に、同時にはつながらない2つのc接点がある図面 (K1 のb接点側の先に、K2 のa接点側)。
    fn never_energized_sheet() -> (Sheet, EntityId) {
        let lamp = part("lamp", "L1", 300.0, 100.0, &[("current_a", "1")]);
        let id = lamp.id();
        let sheet = sheet_with(vec![
            symbol("battery", "BT1", 20.0, 100.0),
            symbol("relay_contact_co", "K1", 100.0, 100.0),
            symbol("relay_contact_co", "K2", 200.0, 102.5),
            lamp,
            wire(&[(27.5, 100.0), (92.5, 100.0)]),
            wire(&[(107.5, 102.5), (192.5, 102.5)]),
            wire(&[(207.5, 100.0), (292.5, 100.0)]),
            wire(&[(307.5, 100.0), (307.5, 200.0), (12.5, 200.0), (12.5, 100.0)]),
        ]);
        (sheet, id)
    }

    /// A load that draws no current in any calculated contact position is listed as not judged.
    /// 計算したどの接点の状態でも電流が流れない負荷は、判定していないことを知らせます。
    #[test]
    fn a_load_that_is_never_energized_is_listed() {
        let Some(exe) = crate::ngspice::find_ngspice() else {
            eprintln!("ngspice未検出のためスキップ");
            return;
        };
        let (sheet, id) = never_energized_sheet();
        let r = report(&sheet, Some(&exe));
        assert_eq!(r.solve, SolveStatus::Solved, "{:?}", r.diagnostics);
        assert!(with_code(&r, "elec.unreachable_load").is_empty(), "{:?}", r.diagnostics);
        let found = with_code(&r, "elec.load_not_energized");
        assert_eq!(found.len(), 1, "{:?}", r.diagnostics);
        assert_eq!((found[0].severity, &found[0].entity_ids), (Severity::Info, &vec![id]));
        assert_eq!(
            found[0].message,
            "L1: この条件の計算では電流が流れていません。接点の組み合わせによって電流が流れない回路のため、電線の太さと電圧降下は判定していません"
        );
    }

    /// A load that is energized on one side of a changeover contact only is not listed as carrying no current.
    /// c接点の片側でだけ電流が流れる負荷は、電流が流れない負荷として知らせません。
    #[test]
    fn a_load_energized_on_one_side_is_not_listed() {
        let (sheet, _, _) = changeover_sheet((Some("1"), Some("1")), (0.75, 0.75, 0.75));
        for r in both_paths(&sheet) {
            assert!(with_code(&r, "elec.load_not_energized").is_empty(), "{:?}", r.diagnostics);
        }
    }

    /// A load that is already reported as unreachable is not listed again as carrying no current.
    /// 電源から到達できないと指摘した負荷は、電流が流れない負荷として重ねて知らせません。
    #[test]
    fn an_unreachable_load_is_reported_only_once() {
        for r in both_paths(&series_circuit(Some("1.0"), "5A", 0.75, None, true)) {
            assert_eq!(with_code(&r, "elec.unreachable_load").len(), 1, "{:?}", r.diagnostics);
            assert!(with_code(&r, "elec.load_not_energized").is_empty(), "{:?}", r.diagnostics);
        }
    }

    /// On one sheet, a load between net labels that are fed elsewhere is not listed as carrying no current.
    /// シート単体の検証では、別のシートから給電されうる負荷を、電流が流れない負荷として知らせません。
    #[test]
    fn a_load_fed_from_elsewhere_is_not_listed_on_one_sheet() {
        let sheet = sheet_with(vec![
            symbol("battery", "BT1", 20.0, 40.0),
            part("lamp", "L2", 100.0, 100.0, &[("current_a", "1")]),
            wire(&[(60.0, 100.0), (92.5, 100.0)]),
            label_at("P99", 60.0, 100.0),
            wire(&[(107.5, 100.0), (140.0, 100.0)]),
            label_at("N99", 140.0, 100.0),
        ]);
        for r in both_paths(&sheet) {
            assert!(with_code(&r, "elec.load_not_energized").is_empty(), "{:?}", r.diagnostics);
        }
    }

    /// A load fed by two batteries in series has no single supply to compare with, and the check says so.
    /// 直列の2つの電池から給電する負荷は、電圧降下を判定していないことを知らせます。
    #[test]
    fn a_load_on_two_batteries_in_series_is_listed() {
        let lamp = part("lamp", "L1", 60.0, 150.0, &[("current_a", "1")]);
        let id = lamp.id();
        let sheet = sheet_with(vec![
            symbol("battery", "BT1", 20.0, 100.0),
            symbol("battery", "BT2", 60.0, 100.0),
            lamp,
            wire(&[(27.5, 100.0), (52.5, 100.0)]),
            wire(&[(12.5, 100.0), (12.5, 150.0), (52.5, 150.0)]),
            wire(&[(67.5, 100.0), (67.5, 150.0)]),
        ]);
        for r in both_paths(&sheet) {
            let found = with_code(&r, VOLTAGE_DROP_NO_SUPPLY);
            assert_eq!(found.len(), 1, "{:?}", r.diagnostics);
            assert_eq!((found[0].severity, &found[0].entity_ids), (Severity::Info, &vec![id]));
            assert_eq!(found[0].message, "L1: 給電する電源を1つに決められないため、電圧降下は判定していません");
        }
    }

    /// Forty labelled loads on one supply get no voltage drop finding, because net labels add no resistance.
    /// ネットラベルでつないだ負荷が40個あっても、ラベルだけで電圧降下を指摘することはありません。
    #[test]
    fn labels_alone_cause_no_voltage_drop_finding() {
        let mut entities = vec![
            symbol("battery", "BT1", 20.0, 0.0),
            label_at("P24", 12.5, 0.0),
            label_at("N24", 27.5, 0.0),
        ];
        for i in 1..=40 {
            let y = 20.0 * i as f64;
            entities.extend([
                part("lamp", &format!("L{i}"), 20.0, y, &[("current_a", "1")]),
                sized(&[(12.5, y), (0.0, y)], 0.75, Some(0.1)),
                label_at("P24", 0.0, y),
                sized(&[(27.5, y), (40.0, y)], 0.75, Some(0.1)),
                label_at("N24", 40.0, y),
            ]);
        }
        let Some(exe) = crate::ngspice::find_ngspice() else {
            eprintln!("ngspice未検出のためスキップ");
            return;
        };
        let r = report(&sheet_with(entities), Some(&exe));
        assert_eq!(r.solve, SolveStatus::Solved, "{:?}", r.diagnostics);
        assert!(with_code(&r, "elec.voltage_drop").is_empty(), "{:?}", r.diagnostics);
    }

    /// A 24 V sheet and a 12 V sheet checked together each use their own lamp current.
    /// 24V のシートと 12V のシートをまとめて検証しても、それぞれのランプの電流で判定します。
    #[test]
    fn sheets_with_different_voltages_use_their_own_load_current() {
        if crate::ngspice::find_ngspice().is_none() {
            eprintln!("ngspice未検出のためスキップ");
            return;
        }
        let sheets = ["24V", "12V"].map(|volts| {
            let mut sheet = series_circuit(Some("10"), "20A", 0.5, None, false);
            set_symbol(&mut sheet, "BT1", |s| s.value = volts.into());
            sheet
        });
        let ids = [sheets[0].id, sheets[1].id];
        let r = verify_project_report(&project_of(sheets.into()));
        for id in ids {
            let found: Vec<_> =
                r.diagnostics.iter().filter(|d| d.code == "elec.wire_ampacity" && d.sheet_id == id).collect();
            assert_eq!(found.len(), 4, "{:?}", r.diagnostics);
            assert!(found.iter().all(|d| d.message.contains("電流 10.00A")), "{found:?}");
        }
    }

    fn user_symbol(id: &str, category: &str, sim: serde_json::Value, pins: &[(&str, f64, f64)]) -> SymbolDef {
        let pins: Vec<serde_json::Value> =
            pins.iter().map(|(n, x, y)| serde_json::json!({"number": n, "at": {"x": x, "y": y}})).collect();
        serde_json::from_value(serde_json::json!({
            "id": id, "name": id, "name_ja": id, "category": category, "ref_prefix": "X",
            "primitives": [], "free_pins": true, "sim": sim, "pins": pins
        }))
        .unwrap()
    }

    /// A user symbol with the fuse role passes power to the load behind it and is judged against its rating, also without a circuit calculation.
    /// ヒューズの役割を持つユーザーシンボルは、回路計算ができないときも、先の負荷へ電流を通し、定格を超えると指摘します。
    #[test]
    fn a_user_fuse_is_checked_on_both_paths() {
        let mut sheet = series_circuit(Some("8"), "5A", 0.75, None, false);
        let id = set_symbol(&mut sheet, "F1", |s| s.symbol_id = "u_fuse".into());
        let mut defs = sheet_symbol_defs(&sheet);
        defs.push(user_symbol("u_fuse", "user", serde_json::json!({"role": "fuse"}), &[("1", -7.5, 0.0), ("2", 7.5, 0.0)]));
        for exe in [None, crate::ngspice::find_ngspice()] {
            let r = report_with(&sheet, &defs, exe.as_deref());
            let found = with_code(&r, "elec.fuse_rating");
            assert_eq!(found.len(), 1, "{:?}", r.diagnostics);
            assert_eq!(found[0].entity_ids, vec![id]);
            assert!(with_code(&r, "elec.unreachable_load").is_empty(), "{:?}", r.diagnostics);
        }
    }

    /// A changeover contact with all three pins named does not pass power from the break side to the make side.
    /// 3端子すべてを指定したc接点でも、b接点側からa接点側へは給電しません。
    #[test]
    fn a_named_changeover_does_not_feed_across_its_fixed_contacts() {
        let mut sheet = sheet_with(vec![
            symbol("battery", "BT1", 200.0, 102.5),
            symbol("relay_contact_co", "K1", 100.0, 100.0),
            part("lamp", "L1", 200.0, 60.0, &[("current_a", "1")]),
            // 電源 → b接点側、a接点側 → ランプ。共通端子は未配線
            wire(&[(107.5, 102.5), (192.5, 102.5)]),
            wire(&[(107.5, 97.5), (107.5, 60.0), (192.5, 60.0)]),
            wire(&[(207.5, 60.0), (207.5, 102.5)]),
        ]);
        set_symbol(&mut sheet, "K1", |s| s.symbol_id = "u_co".into());
        let mut defs = sheet_symbol_defs(&sheet);
        defs.push(user_symbol(
            "u_co",
            "switch",
            serde_json::json!({"role": "conductor", "pins": ["11", "12", "14"]}),
            &[("11", -7.5, 0.0), ("12", 7.5, 2.5), ("14", 7.5, -2.5)],
        ));
        for exe in [None, crate::ngspice::find_ngspice()] {
            let r = report_with(&sheet, &defs, exe.as_deref());
            assert_eq!(with_code(&r, "elec.unreachable_load").len(), 1, "{:?}", r.diagnostics);
        }
    }

    /// Current-carrying wires whose size is not entered are listed as not judged.
    /// 太さが未入力の電線に電流が流れるときは、判定していないことを電線ごとに知らせます。
    #[test]
    fn wires_without_a_size_are_listed() {
        let sheet = series_circuit(Some("1"), "5A", 0.0, Some(1.0), false);
        for r in both_paths(&sheet) {
            let found = with_code(&r, "elec.wire_unchecked");
            assert_eq!(found.len(), 4, "{:?}", r.diagnostics);
            for d in found {
                assert_eq!((d.severity, d.entity_ids.len()), (Severity::Info, 1));
                assert_eq!(d.message, "電線の太さ (sq) が未入力のため、許容電流と電圧降下は判定していません");
            }
        }
    }

    /// When a wire is overloaded in both positions of a changeover contact, the larger current is shown.
    /// c接点のどちらの状態でも電線が過電流になるときは、大きいほうの電流を示します。
    #[test]
    fn the_larger_overload_of_the_two_positions_is_shown() {
        let Some(exe) = crate::ngspice::find_ngspice() else {
            eprintln!("ngspice未検出のためスキップ");
            return;
        };
        for lamps in [("14", "40"), ("40", "14")] {
            let (sheet, common, _) = changeover_sheet((Some(lamps.0), Some(lamps.1)), (0.75, 14.0, 14.0));
            let r = report(&sheet, Some(&exe));
            let found = with_code(&r, "elec.wire_ampacity");
            assert_eq!(found.len(), 1, "{:?}", r.diagnostics);
            assert_eq!(found[0].entity_ids, vec![common]);
            assert!(found[0].message.contains("電流 40.00A"), "{found:?}");
        }
    }

    /// When the only source has a wrong pin in its simulation setting, the check names the device instead of only saying that there is no source.
    /// 1つしかない電源のシミュレーションの設定に存在しないピンがあるときは、機器名とピン番号を挙げて知らせます。
    #[test]
    fn a_source_with_a_missing_pin_is_reported() {
        let mut sheet = series_circuit(Some("1"), "5A", 0.75, None, false);
        let id = set_symbol(&mut sheet, "BT1", |s| s.symbol_id = "u_src".into());
        let mut defs = sheet_symbol_defs(&sheet);
        defs.push(user_symbol(
            "u_src",
            "user",
            serde_json::json!({"role": "source", "pins": ["1", "9"]}),
            &[("1", -7.5, 0.0), ("2", 7.5, 0.0)],
        ));
        for exe in [None, crate::ngspice::find_ngspice()] {
            let r = report_with(&sheet, &defs, exe.as_deref());
            let found = with_code(&r, "elec.device_excluded");
            assert_eq!(found.len(), 1, "{:?}", r.diagnostics);
            assert_eq!(found[0].entity_ids, vec![id]);
            assert!(found[0].message.contains("BT1") && found[0].message.contains("ピン9"), "{found:?}");
        }
    }

    /// Tidy-up variant sheets add no notes about the calculation to the project check, but their real findings stay.
    /// 整えバリアントのシートは、計算についての通知をプロジェクト全体の検証に足しません。指摘は残ります。
    #[test]
    fn variant_sheets_add_no_calculation_notes() {
        let sheet = series_circuit(Some("8"), "5A", 0.75, Some(0.1), false);
        let copy = |sheet: &Sheet| {
            let mut copy = sheet.clone();
            copy.id = Uuid::new_v4();
            copy.variant_of = Some(sheet.id);
            copy
        };
        let sourceless = sheet_with(vec![symbol("lamp", "L9", 100.0, 50.0)]);
        let (first, second) = (copy(&sheet), copy(&sourceless));
        let first_id = first.id;
        let project = project_of(vec![sheet, sourceless, first, second]);
        for exe in [None, crate::ngspice::find_ngspice()] {
            let diags = project_report_with(&project, exe.as_deref()).diagnostics;
            assert_eq!(of_code(&diags, "elec.assumptions").len(), 1, "{diags:?}");
            assert_eq!(of_code(&diags, "elec.not_evaluated").len(), 0, "{diags:?}");
            assert_eq!(of_code(&diags, "elec.approximate_mode").len(), usize::from(exe.is_none()), "{diags:?}");
            assert!(of_code(&diags, "elec.fuse_rating").iter().any(|d| d.sheet_id == first_id), "{diags:?}");
        }
    }

    /// A load without a current is described as not entered, the same word the assumptions use.
    /// 電流のない負荷の通知は、計算の前提と同じ「未入力」という言葉で示します。
    #[test]
    fn a_missing_current_is_called_not_entered() {
        for r in both_paths(&series_circuit(None, "5A", 0.75, None, false)) {
            let found = with_code(&r, "elec.no_current_attr");
            assert!(found[0].message.starts_with("L1: 電流が未入力のため、"), "{found:?}");
        }
    }

    // ---- シートごとのネットの結合 ----

    /// プロジェクトのシートを、2枚目から下へずらして1枚に描いた図面。
    fn on_one_sheet(project: &Project) -> Sheet {
        let mut one = sheet_with(Vec::new());
        for (index, sheet) in project.sheets.iter().enumerate() {
            for (id, entity) in &sheet.entities {
                let mut entity = entity.clone();
                entity.translate(0.0, 500.0 * index as f64);
                one.entities.insert(*id, entity);
            }
        }
        one
    }

    fn electrical_findings(project: &Project, exe: Option<&std::path::Path>) -> Vec<(String, Vec<EntityId>)> {
        let mut found: Vec<_> = project_report_with(project, exe)
            .diagnostics
            .into_iter()
            .filter(|d| d.code.starts_with("elec."))
            .map(|d| (d.code, d.entity_ids))
            .collect();
        found.sort();
        found
    }

    /// A circuit drawn on two sheets that are joined by net labels gets the same electrical findings as the circuit drawn on one sheet.
    /// ネットラベルでつないで2枚のシートに分けた回路の電気検証は、1枚に描いた回路と同じ結果になります。
    #[test]
    fn two_joined_sheets_give_the_findings_of_one_sheet() {
        let mut project = labelled_project("8");
        set_symbol(&mut project.sheets[0], "F1", |s| s.value = "5A".into());
        let one = project_of(vec![on_one_sheet(&project)]);
        for exe in [None, crate::ngspice::find_ngspice()] {
            let found = electrical_findings(&project, exe.as_deref());
            for code in ["elec.wire_ampacity", "elec.fuse_rating"] {
                assert!(found.iter().any(|f| f.0 == code), "{found:?}");
            }
            assert_eq!(found, electrical_findings(&one, exe.as_deref()));
        }
    }

    /// 値がネット名になる電源の印。
    fn rail(name: &str, x: f64, y: f64) -> Entity {
        let mut e = symbol("power_rail", "", x, y);
        if let Entity::Symbol(s) = &mut e {
            s.value = name.into();
        }
        e
    }

    /// 端子に直接置いたネットラベルと電源の印だけで、別のシートへ給電する電源のシート。
    fn supply_without_wires() -> Sheet {
        sheet_with(vec![
            symbol("battery", "BT1", 20.0, 40.0),
            label_at("P24", 12.5, 40.0),
            rail("N24", 27.5, 40.0),
        ])
    }

    fn load_on_marks() -> Sheet {
        sheet_with(vec![
            part("lamp", "L1", 100.0, 40.0, &[("current_a", "1")]),
            sized(&[(60.0, 40.0), (92.5, 40.0)], 0.75, None),
            label_at("P24", 60.0, 40.0),
            sized(&[(107.5, 40.0), (140.0, 40.0)], 0.75, None),
            rail("N24", 140.0, 40.0),
        ])
    }

    /// A supply with net labels and power marks placed directly on its terminals feeds a load on another sheet.
    /// 端子に直接ネットラベルや電源の印を置いた電源からも、別のシートの負荷へ給電できます。
    #[test]
    fn a_supply_labelled_on_its_terminals_feeds_another_sheet() {
        let project = project_of(vec![supply_without_wires(), load_on_marks()]);
        for exe in [None, crate::ngspice::find_ngspice()] {
            let diags = project_report_with(&project, exe.as_deref()).diagnostics;
            assert!(of_code(&diags, "elec.unreachable_load").is_empty(), "{diags:?}");
            assert!(of_code(&diags, "elec.load_not_energized").is_empty(), "{diags:?}");
        }
    }

    /// Joining the nets of each sheet by name gives the same nets as one drawing that holds all sheets, also for ports and for terminals without wires.
    /// シートごとのネットを名前でつないだ結果は、全シートを1枚に描いた図面のネットと同じです。ポートや、配線のない端子も同じです。
    #[test]
    fn joined_nets_match_the_nets_of_one_drawing() {
        use crate::block::port_fixtures::{port_block, USB};
        let port_sheet = |reference: &str, wired: bool| {
            let port = port_block(reference, 100.0, 100.0, "right", "U3", &USB);
            let id = port.id;
            let mut sheet = sheet_with(vec![Entity::Symbol(port)]);
            let at = crate::block::port_fixtures::pin_at(&sheet, id, "U3");
            let mut add = |e: Entity| sheet.entities.insert(e.id(), e);
            add(label_at("USB", at.x, at.y));
            if wired {
                add(wire(&[(at.x, at.y), (at.x + 40.0, at.y)]));
            }
            sheet
        };
        // 1つの接点だけを取り出すシート
        let contact = sheet_with(vec![
            symbol("lamp", "L9", 100.0, 40.0),
            sized(&[(60.0, 40.0), (92.5, 40.0)], 0.75, None),
            label_at("USB.VBUS", 60.0, 40.0),
        ]);
        // 2つの名前を1本の電線でつなぐシートと、配線のない端子どうしをつなぐシート
        let bridge = sheet_with(vec![
            wire(&[(0.0, 0.0), (50.0, 0.0)]),
            label_at("A", 0.0, 0.0),
            label_at("B", 50.0, 0.0),
            symbol("lamp", "L8", 20.0, 40.0),
            label_at("B", 12.5, 40.0),
            label_at("ALONE", 27.5, 40.0),
        ]);
        let project = project_of(vec![
            supply_without_wires(),
            load_on_marks(),
            labelled_project("1").sheets.remove(1),
            port_sheet("U1", true),
            port_sheet("U2", true),
            port_sheet("U3", false),
            contact,
            bridge,
            series_circuit(Some("1"), "5A", 0.75, None, false),
        ]);
        let one = on_one_sheet(&project);
        let shape = |nets: Vec<Net>| {
            nets.into_iter()
                .map(|n| {
                    let pins: BTreeSet<_> = n.pins.into_iter().map(|p| (p.entity_id, p.pin, p.contact)).collect();
                    (n.wire_ids, pins, n.label, n.contact)
                })
                .collect::<Vec<_>>()
        };
        let per_sheet: Vec<SheetNets> = project.sheets.iter().map(SheetNets::new).collect();
        assert_eq!(shape(joined_nets(&per_sheet)), shape(extract_netlist(&one, &sheet_symbol_defs(&one))));
    }

    /// 30シート × (配線300本・2端子シンボル150個) のプロジェクト。電源は1枚目だけで、ほかはネットラベルで給電する。
    /// 1枚目にc接点を1個置き、電気検証が両側の2回になるようにする。
    fn large_project() -> Project {
        let mut next = 0u128;
        let mut id = move || {
            next += 1;
            Uuid::from_u128(next)
        };
        let sheets = (0..30)
            .map(|index| {
                let mut entities = Vec::new();
                for (row, col) in (0..10).flat_map(|r| (0..15).map(move |c| (r, c))) {
                    let (x, y) = (20.0 + 25.0 * col as f64, 20.0 + 25.0 * row as f64);
                    let mut device = if (index, row, col) == (0, 0, 0) {
                        symbol("battery", "BT1", x, y)
                    } else {
                        part("lamp", &format!("L{index}-{row}-{col}"), x, y, &[("current_a", "0.01")])
                    };
                    if let Entity::Symbol(s) = &mut device {
                        s.id = id();
                    }
                    entities.push(device);
                    // 上側 (左の端子) と下側 (右の端子) の渡り配線
                    for (px, dy, name) in [(x - 7.5, -5.0, "P24"), (x + 7.5, 5.0, "N24")] {
                        let mut points = vec![(px, y), (px, y + dy), (px + 25.0, y + dy)];
                        if col < 14 {
                            points.push((px + 25.0, y));
                        } else {
                            let mut label = label_at(name, px + 25.0, y + dy);
                            if let Entity::NetLabel(l) = &mut label {
                                l.id = id();
                            }
                            entities.push(label);
                        }
                        let mut w = sized(&points, 2.0, Some(0.1));
                        if let Entity::Wire(w) = &mut w {
                            w.id = id();
                        }
                        entities.push(w);
                    }
                }
                if index == 0 {
                    let mut contact = symbol("relay_contact_co", "K1", 390.0, 285.0);
                    if let Entity::Symbol(s) = &mut contact {
                        s.id = id();
                    }
                    entities.push(contact);
                }
                sheet_with(entities)
            })
            .collect();
        project_of(sheets)
    }

    /// The time to check a project of 30 sheets with 300 wires each is printed (run by hand, not part of the normal tests).
    /// 配線300本のシートが30枚あるプロジェクトの検証にかかる時間を表示します (手動で実行する計測用です)。
    #[test]
    #[ignore = "計測用"]
    fn the_time_to_check_a_large_project_is_printed() {
        let project = large_project();
        assert!(project.sheets.iter().all(|s| s.entities.values().filter(|e| matches!(e, Entity::Wire(_))).count() == 300));
        let exes = if std::env::var_os("MADAKE_PERF_SOLVE").is_some() { vec![None, crate::ngspice::find_ngspice()] } else { vec![None] };
        for exe in exes {
            let start = std::time::Instant::now();
            let sheets: Vec<SheetNets> = project.sheets.iter().map(SheetNets::new).collect();
            let electrical = project_electrical(&sheets, exe.as_deref(), &mut Drops::unused());
            let part = start.elapsed();
            let r = project_report_with(&project, exe.as_deref());
            println!("回路計算 {:?}: 電気検証 {part:?}、検証全体 {:?}", electrical.solve, start.elapsed() - part);
            assert!(!r.diagnostics.is_empty());
        }
        let start = std::time::Instant::now();
        let sheets: Vec<SheetNets> = project.sheets.iter().map(SheetNets::new).collect();
        println!("シートごとのネットリスト: {:?}", start.elapsed());
        let start = std::time::Instant::now();
        let nets = joined_nets(&sheets);
        println!("ネットの結合 ({} ネット): {:?}", nets.len(), start.elapsed());
        let (sheet, defs, _) = crate::project_sim::merged_sheet(sheets.iter().map(|s| (s.sheet, s.defs.as_slice())));
        let start = std::time::Instant::now();
        electrical(&sheet, &defs, &nets, None, Scope::Project, &mut Drops::unused());
        println!("近似計算の判定: {:?}", start.elapsed());
        let start = std::time::Instant::now();
        crate::spice::build_deck_with(&sheet, &defs, &DeckOptions::default()).unwrap();
        println!("デッキの作成: {:?}", start.elapsed());
    }

    // ---- 正転・逆転など、同時に閉じない接点 ----

    /// 部品と、各ピンから下へ出して名前を付けた配線 (同じ名前はつながる)。`nets` はピンの順で、空は配線しない。
    fn tagged(symbol_id: &str, reference: &str, value: &str, at: (f64, f64), nets: &[&str], sq: f64) -> Vec<Entity> {
        let mut part = symbol(symbol_id, reference, at.0, at.1);
        let Entity::Symbol(s) = &mut part else { unreachable!() };
        s.value = value.into();
        let def = crate::symbol::resolve_symbol(symbol_id).unwrap();
        let pins = pin_positions(s, &def);
        let mut out = vec![part];
        for ((_, p), name) in pins.iter().zip(nets) {
            if name.is_empty() {
                continue;
            }
            let mut w = wire(&[(p.x, p.y), (p.x, p.y + 5.0)]);
            if let Entity::Wire(w) = &mut w {
                w.sq = sq;
            }
            out.push(w);
            out.push(net_label_named(name, p.x, p.y + 5.0));
        }
        out
    }

    fn contact(reference: &str, y: f64, a: &str, b: &str) -> Vec<Entity> {
        tagged("relay_contact_no", reference, "", (100.0, y), &[a, b], 0.75)
    }

    fn load(reference: &str, y: f64, a: &str, b: &str) -> Vec<Entity> {
        load_of(reference, y, a, b, "2")
    }

    fn load_of(reference: &str, y: f64, a: &str, b: &str, amps: &str) -> Vec<Entity> {
        let mut out = tagged("lamp", reference, "", (200.0, y), &[a, b], 0.75);
        if let Entity::Symbol(s) = &mut out[0] {
            s.attrs.insert("current_a".into(), amps.into());
        }
        out
    }

    fn supply() -> Vec<Entity> {
        let mut out = tagged("battery", "BT1", "DC24V", (40.0, 40.0), &["PS", "N"], 0.75);
        out.extend(tagged("fuse", "F1", "5A", (40.0, 80.0), &["PS", "P"], 0.75));
        out
    }

    /// MC1 が正転、MC2 が逆転の向きでモータ M1 に電源をつなぐ回路。L2 は正転のときだけ点く。
    fn reversing(first: &str, second: &str) -> [Vec<Entity>; 2] {
        let mut one = supply();
        one.extend(contact(first, 40.0, "P", "A"));
        one.extend(contact(first, 70.0, "N", "B"));
        let mut two = contact(second, 100.0, "P", "B");
        two.extend(contact(second, 130.0, "N", "A"));
        two.extend(load("M1", 40.0, "A", "B"));
        two.extend(load("L2", 70.0, "A", "N"));
        [one, two]
    }

    fn solver() -> Option<std::path::PathBuf> {
        let exe = crate::ngspice::find_ngspice();
        if exe.is_none() {
            eprintln!("ngspice未検出のためスキップ");
        }
        exe
    }

    fn assert_no_overcurrent(diags: &[Diagnostic]) {
        for code in ["elec.wire_ampacity", "elec.fuse_rating", "elec.voltage_drop", LOAD_NOT_ENERGIZED] {
            assert!(of_code(diags, code).is_empty(), "{code}: {diags:?}");
        }
    }

    /// A forward and reverse circuit is calculated one contactor at a time, so no false overcurrent is reported.
    /// 正転と逆転の回路は接触器を片方ずつに分けて計算するので、誤った過電流は指摘されません。
    #[test]
    fn a_reversing_circuit_reports_no_false_overcurrent() {
        let Some(exe) = solver() else { return };
        let r = report(&sheet_with(reversing("MC1", "MC2").concat()), Some(&exe));
        assert_eq!(r.solve, SolveStatus::Solved, "{:?}", r.diagnostics);
        assert_no_overcurrent(&r.diagnostics);
    }

    /// A note says that the contacts that never close together were calculated separately, and the assumptions say the same.
    /// 同時に閉じない接点を分けて計算したことを通知し、計算の前提にも同じ内容を載せます。
    #[test]
    fn a_reversing_circuit_says_it_was_calculated_separately() {
        let Some(exe) = solver() else { return };
        let r = report(&sheet_with(reversing("MC1", "MC2").concat()), Some(&exe));
        let found = with_code(&r, "elec.exclusive_contacts");
        assert_eq!(found.len(), 1, "{:?}", r.diagnostics);
        assert_eq!(found[0].severity, Severity::Info);
        let message = "接点をすべて閉じると電源が短絡するため、次の接点は同時に閉じないもの (インターロック) として、組み合わせに分けて計算しました: MC1・MC2。同時に閉じる可能性がある場合は、電源が短絡します";
        assert_eq!(found[0].message, message);
        assert!(!found[0].entity_ids.is_empty());
        assert!(r.assumptions.iter().any(|a| a.starts_with(message)), "{:?}", r.assumptions);
    }

    /// A short circuit that exists with nothing operated is still reported as an overcurrent.
    /// 何も操作していない状態でも短絡している回路は、これまでどおり過電流を指摘します。
    #[test]
    fn a_short_at_rest_is_still_an_overcurrent() {
        let Some(exe) = solver() else { return };
        let mut entities = reversing("MC1", "MC2").concat();
        entities.extend(tagged("relay_contact_nc", "K9", "", (100.0, 200.0), &["P", "N"], 0.75));
        let r = report(&sheet_with(entities), Some(&exe));
        assert!(!with_code(&r, "elec.wire_ampacity").is_empty(), "{:?}", r.diagnostics);
        assert!(!with_code(&r, "elec.fuse_rating").is_empty(), "{:?}", r.diagnostics);
    }

    /// Three contactors of which only one may close at a time are calculated without a false overcurrent.
    /// 1つだけしか閉じてはいけない3つの接触器も、誤った過電流を出さずに計算します。
    #[test]
    fn three_exclusive_contactors_are_calculated_separately() {
        let Some(exe) = solver() else { return };
        let mut entities = supply();
        for (i, (reference, plus, minus)) in [("K1", "U", "V"), ("K2", "V", "W"), ("K3", "W", "U")].into_iter().enumerate() {
            let y = 40.0 + 60.0 * i as f64;
            entities.extend(contact(reference, y, "P", plus));
            entities.extend(contact(reference, y + 30.0, "N", minus));
            entities.extend(load(&format!("L{}", i + 1), y, plus, minus));
        }
        let r = report(&sheet_with(entities), Some(&exe));
        assert_no_overcurrent(&r.diagnostics);
        let found = with_code(&r, "elec.exclusive_contacts");
        assert_eq!(found.len(), 1, "{:?}", r.diagnostics);
        for pair in ["K1・K2", "K1・K3", "K2・K3"] {
            assert!(found[0].message.contains(pair), "{}", found[0].message);
        }
    }

    /// 電源の + 側 P から − 側 N までを、`parts` (シンボル, 参照記号) を直列につないで短絡した回路。
    fn shorted_through(parts: &[(&str, &str)]) -> Sheet {
        let mut entities = supply();
        entities.extend(load("L1", 40.0, "P", "N"));
        for (i, (symbol_id, reference)) in parts.iter().enumerate() {
            let from = if i == 0 { "P".to_string() } else { format!("X{i}") };
            let to = if i + 1 == parts.len() { "N".to_string() } else { format!("X{}", i + 1) };
            entities.extend(tagged(symbol_id, reference, "", (100.0, 40.0 + 30.0 * i as f64), &[&from, &to], 0.75));
        }
        sheet_with(entities)
    }

    fn assert_dead_short(r: &VerifyReport) {
        assert!(!with_code(r, "elec.wire_ampacity").is_empty(), "{:?}", r.diagnostics);
        assert!(!with_code(r, "elec.fuse_rating").is_empty(), "{:?}", r.diagnostics);
        assert!(with_code(r, EXCLUSIVE_CONTACTS).is_empty(), "{:?}", r.diagnostics);
    }

    /// A wire joined to the wrong side behind a main switch is a real short, so the overcurrent is reported.
    /// 主スイッチの先で配線を − 側につなぎ間違えた回路は本当の短絡なので、過電流を指摘します。
    #[test]
    fn a_short_behind_a_main_switch_is_an_overcurrent() {
        let Some(exe) = solver() else { return };
        assert_dead_short(&report(&shorted_through(&[("switch_spst", "SW1")]), Some(&exe)));
    }

    /// A single make contact of a relay across the supply shorts it when the relay acts, so the overcurrent is reported.
    /// 1つのリレーのa接点が電源の両端をつなぐ回路は、リレーが動くと短絡するので、過電流を指摘します。
    #[test]
    fn a_single_relay_contact_across_the_supply_is_an_overcurrent() {
        let Some(exe) = solver() else { return };
        assert_dead_short(&report(&shorted_through(&[("relay_contact_no", "K1")]), Some(&exe)));
    }

    /// Two make contacts of the same relay in series close together, so they are a short too.
    /// 同じリレーの2つのa接点を直列にした回路は、両方が同時に閉じるので、これも短絡です。
    #[test]
    fn two_contacts_of_one_relay_across_the_supply_are_an_overcurrent() {
        let Some(exe) = solver() else { return };
        let sheet = shorted_through(&[("relay_contact_no", "K1"), ("relay_contact_no", "K1")]);
        assert_dead_short(&report(&sheet, Some(&exe)));
    }

    /// A switch and a push button are worked by hand and may close together, so a short through both is reported.
    /// スイッチと押しボタンは人が操作し、同時に閉じることがあるので、両方を通る短絡は過電流を指摘します。
    #[test]
    fn a_switch_and_a_push_button_across_the_supply_are_an_overcurrent() {
        let Some(exe) = solver() else { return };
        let sheet = shorted_through(&[("switch_spst", "SW1"), ("pushbutton_no", "PB1")]);
        assert_dead_short(&report(&sheet, Some(&exe)));
    }

    /// Two break contacts of different relays behind a switch are both closed at rest, so the switch shorts the supply.
    /// スイッチの先に別々のリレーのb接点が直列にある回路は、何も動いていないとき両方が閉じているので、短絡として指摘します。
    #[test]
    fn break_contacts_behind_a_switch_are_an_overcurrent() {
        let Some(exe) = solver() else { return };
        let sheet = shorted_through(&[("switch_spst", "SW1"), ("relay_contact_nc", "K1"), ("relay_contact_nc", "K2")]);
        assert_dead_short(&report(&sheet, Some(&exe)));
    }

    /// A make and a break contact of one relay in series never close together, so no overcurrent is reported.
    /// 1つのリレーのa接点とb接点を直列にした回路は、両方が同時に閉じることがないので、過電流を指摘しません。
    #[test]
    fn a_make_and_a_break_contact_of_one_relay_are_not_a_short() {
        let Some(exe) = solver() else { return };
        let r = report(&shorted_through(&[("relay_contact_no", "K1"), ("relay_contact_nc", "K1")]), Some(&exe));
        assert_no_overcurrent(&r.diagnostics);
        let found = with_code(&r, EXCLUSIVE_CONTACTS);
        assert!(found.len() == 1 && found[0].severity == Severity::Info, "{:?}", r.diagnostics);
    }

    /// A real short next to a forward and reverse circuit is still reported as an overcurrent.
    /// 正転と逆転の回路と並んで本当の短絡があるときも、過電流を指摘します。
    #[test]
    fn a_real_short_beside_a_reversing_circuit_is_an_overcurrent() {
        let Some(exe) = solver() else { return };
        let mut entities = reversing("MC1", "MC2").concat();
        entities.extend(contact("K9", 200.0, "P", "N"));
        assert_dead_short(&report(&sheet_with(entities), Some(&exe)));
    }

    /// An H-bridge behind a main switch and a fuse is split by its relays, and the main switch stays closed throughout.
    /// 主スイッチとヒューズの先にあるHブリッジは、リレーだけを分けて計算し、主スイッチは常に閉じたままです。
    #[test]
    fn an_h_bridge_behind_a_main_switch_keeps_the_switch_closed() {
        let Some(exe) = solver() else { return };
        let mut entities = supply();
        // 4A は 0.3sq の許容電流 3A を超える
        entities.extend(tagged("switch_spst", "SW1", "", (40.0, 120.0), &["P", "Q"], 0.3));
        for (i, (reference, a, b)) in [("K1", "Q", "A"), ("K2", "A", "N"), ("K3", "Q", "B"), ("K4", "B", "N")].into_iter().enumerate() {
            entities.extend(contact(reference, 40.0 + 30.0 * i as f64, a, b));
        }
        entities.extend(load_of("M1", 40.0, "A", "B", "4"));
        let r = report(&sheet_with(entities), Some(&exe));
        let found = with_code(&r, EXCLUSIVE_CONTACTS);
        assert_eq!(found.len(), 1, "{:?}", r.diagnostics);
        assert!(found[0].message.contains(": K1・K2、K3・K4。"), "{}", found[0].message);
        assert!(with_code(&r, "elec.fuse_rating").is_empty(), "{:?}", r.diagnostics);
        let thin = with_code(&r, "elec.wire_ampacity");
        assert_eq!(thin.len(), 2, "{:?}", r.diagnostics);
        assert!(thin.iter().all(|d| d.message.contains("0.3sq") && d.message.contains("4.00A")), "{thin:?}");
    }

    /// 部品と配線の id を、`seed` で決まる順に付け直す (図面に置いた順が違う場合にあたる)。
    fn with_ids(mut entities: Vec<Entity>, seed: u128) -> Vec<Entity> {
        for (i, e) in entities.iter_mut().enumerate() {
            let id = Uuid::from_u128((i as u128 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15_F39C_C060_5CED_C835 ^ (seed << 64)));
            match e {
                Entity::Symbol(s) => s.id = id,
                Entity::Wire(w) => w.id = id,
                Entity::NetLabel(l) => l.id = id,
                _ => unreachable!(),
            }
        }
        entities
    }

    /// Three or five reversing motors behind two switches always report a thin forward feed, whatever order the parts were placed in.
    /// 2つのスイッチの先に正転・逆転のモータが3台または5台ある回路では、部品を置いた順によらず、細い正転側の電線を必ず指摘します。
    #[test]
    fn a_thin_forward_feed_of_reversing_motors_is_always_reported() {
        let Some(exe) = solver() else { return };
        for (motors, seed) in [(3, 0), (3, 1), (3, 2), (5, 0), (5, 1)] {
            let r = report(&sheet_with(with_ids(reversing_motors(motors), seed)), Some(&exe));
            let thin = with_code(&r, "elec.wire_ampacity");
            // 正転の接点ごとに、両側の2本
            assert_eq!(thin.len(), 2 * motors, "{seed}: {:?}", r.diagnostics);
            assert!(with_code(&r, EXCLUSIVE_CONTACTS).iter().all(|d| d.severity == Severity::Info), "{:?}", r.diagnostics);
        }
    }

    /// 2つのスイッチの先の、正転・逆転のモータ (5A)。正転の + 側だけが 0.3sq。
    fn reversing_motors(motors: usize) -> Vec<Entity> {
        let mut entities = tagged("battery", "BT1", "DC24V", (40.0, 40.0), &["PS", "N"], 14.0);
        entities.extend(tagged("switch_spst", "SW1", "", (40.0, 80.0), &["PS", "Q"], 14.0));
        entities.extend(tagged("switch_spst", "SW2", "", (40.0, 120.0), &["Q", "P"], 14.0));
        for i in 0..motors {
            let (y, a, b) = (40.0 + 200.0 * i as f64, format!("A{i}"), format!("B{i}"));
            let (forward, reverse) = (format!("F{i}"), format!("R{i}"));
            entities.extend(tagged("relay_contact_no", &forward, "", (100.0, y), &["P", &a], 0.3));
            entities.extend(contact(&forward, y + 30.0, "N", &b));
            entities.extend(contact(&reverse, y + 60.0, "P", &b));
            entities.extend(contact(&reverse, y + 90.0, "N", &a));
            entities.extend(load_of(&format!("M{i}"), y, &a, &b, "5"));
        }
        entities
    }

    /// With more reversing motors than can be calculated, a warning and the assumptions name the contactors that were left out.
    /// 計算しきれない数の正転・逆転のモータがあると、計算していない接触器の名前を警告と計算の前提に示します。
    #[test]
    fn contactors_left_out_of_the_calculation_are_named() {
        let Some(exe) = solver() else { return };
        let mut entities = supply();
        for i in 1..=16 {
            let (y, a) = (40.0 + 60.0 * i as f64, format!("A{i}"));
            entities.extend(contact(&format!("F{i}"), y, "P", &a));
            entities.extend(contact(&format!("R{i}"), y + 30.0, &a, "N"));
        }
        let r = report(&sheet_with(entities), Some(&exe));
        let warning: Vec<_> =
            with_code(&r, EXCLUSIVE_CONTACTS).into_iter().filter(|d| d.severity == Severity::Warning).collect();
        let message = "接点の組み合わせが多いため、一部の組み合わせを計算していません (F16 を閉じた状態)。これらの接点を通る電流は判定していません";
        assert!(warning.len() == 1 && warning[0].message == message, "{:?}", r.diagnostics);
        assert!(!warning[0].entity_ids.is_empty());
        assert!(r.assumptions.iter().any(|a| a.starts_with(message)), "{:?}", r.assumptions);
    }

    /// When several contactors are left out, the Japanese message separates their names with 「、」 and the English message with a comma.
    /// 計算していない接触器が複数あるとき、日本語の文章は名前を「、」で、英語の文章はコンマで区切ります。
    #[test]
    fn several_left_out_contactors_are_listed_in_each_language() {
        let Some(exe) = solver() else { return };
        let mut entities = supply();
        for i in 1..=17 {
            let (y, a) = (40.0 + 60.0 * i as f64, format!("A{i}"));
            entities.extend(contact(&format!("F{i}"), y, "P", &a));
            entities.extend(contact(&format!("R{i}"), y + 30.0, &a, "N"));
        }
        let r = report(&sheet_with(entities), Some(&exe));
        let warning = with_code(&r, EXCLUSIVE_CONTACTS).into_iter().find(|d| d.severity == Severity::Warning).unwrap();
        assert!(warning.message.contains("(F16、F17 を閉じた状態)"), "{:?}", warning.message);
        assert!(warning.message.get(crate::lang::Lang::En).contains("(with F16, F17 closed)"), "{:?}", warning.message);
    }

    /// When the contacts that short the supply cannot be told apart, a warning says everything was calculated closed.
    /// 短絡させる接点を区別できないときは、すべて閉じた状態で計算していることを警告します。
    #[test]
    fn contacts_without_a_reference_are_reported_as_undecided() {
        let Some(exe) = solver() else { return };
        let r = report(&sheet_with(reversing("", "").concat()), Some(&exe));
        let found = with_code(&r, "elec.exclusive_contacts");
        assert_eq!(found.len(), 1, "{:?}", r.diagnostics);
        assert_eq!(found[0].severity, Severity::Warning);
        assert_eq!(
            found[0].message,
            "接点をすべて閉じると電源が短絡します。同時に閉じない組み合わせを決められなかったため、すべて閉じた状態で計算しています"
        );
        assert!(!with_code(&r, "elec.wire_ampacity").is_empty(), "{:?}", r.diagnostics);
    }

    /// A sheet whose contacts never short the supply gets no note and is checked as before.
    /// 接点を閉じても電源が短絡しないシートには通知を出さず、これまでどおり判定します。
    #[test]
    fn a_sheet_without_a_contact_short_has_no_note() {
        let Some(exe) = solver() else { return };
        let r = report(&series_circuit(Some("10"), "5A", 0.3, None, false), Some(&exe));
        assert!(with_code(&r, "elec.exclusive_contacts").is_empty(), "{:?}", r.diagnostics);
        assert!(!with_code(&r, "elec.wire_ampacity").is_empty(), "{:?}", r.diagnostics);
        assert_eq!(r.assumptions, crate::sim::assumptions(ContactMode::AllClosed { changeover: ContactPosition::Rest }));
    }

    /// The project check also separates a forward and reverse circuit drawn on two sheets joined by net labels.
    /// ネットラベルでつないだ2枚のシートに描いた正転と逆転の回路も、プロジェクトの検証で分けて計算します。
    #[test]
    fn a_reversing_circuit_on_two_sheets_is_calculated_separately() {
        let Some(exe) = solver() else { return };
        let [one, two] = reversing("MC1", "MC2");
        let project = project_of(vec![sheet_with(one), sheet_with(two)]);
        let diags = project_report_with(&project, Some(&exe)).diagnostics;
        assert_no_overcurrent(&diags);
        assert_eq!(of_code(&diags, "elec.exclusive_contacts").len(), 1, "{diags:?}");
    }

    // ---- 値の欄の電流、渡り、区間ケーブル ----

    fn lamp_only(value: &str, sq: f64) -> Sheet {
        let mut entities = tagged("battery", "BT1", "DC24V", (40.0, 40.0), &["P", "N"], sq);
        entities.extend(tagged("lamp", "L1", value, (200.0, 40.0), &["P", "N"], sq));
        sheet_with(entities)
    }

    /// A lamp that gives its power and voltage only in the value is included in the current calculation.
    /// 値の欄に電力と電圧だけを書いたランプも、電流の計算に含めます。
    #[test]
    fn a_load_current_is_read_from_the_value() {
        for r in both_paths(&lamp_only("24V 5W", 500.0)) {
            assert!(with_code(&r, "elec.no_current_attr").is_empty(), "{:?}", r.diagnostics);
            assert!(with_code(&r, "elec.wire_unchecked").iter().any(|d| d.message.contains("0.21A")), "{:?}", r.diagnostics);
        }
    }

    /// A power written without a voltage gives no current: the load is reported as not entered and no wire is blamed.
    /// 電圧のない電力の値からは電流を計算せず、電流が未入力の負荷として知らせます。電線の超過は指摘しません。
    #[test]
    fn a_power_without_a_voltage_is_not_a_current() {
        for value in ["3.7kW", "480W"] {
            for r in both_paths(&lamp_only(value, 0.3)) {
                assert!(with_code(&r, "elec.wire_ampacity").is_empty(), "{value}: {:?}", r.diagnostics);
                assert_eq!(with_code(&r, "elec.no_current_attr").len(), 1, "{value}: {:?}", r.diagnostics);
            }
        }
    }

    /// A relay coil without a known current is told to enter its power and voltage, because amperes in its value are contact ratings.
    /// 電流が分からないリレーコイルには、電力と電圧の入力を案内します。値の欄の電流は接点の定格とみなすためです。
    #[test]
    fn a_coil_without_a_current_is_told_to_enter_its_power() {
        let mut entities = tagged("battery", "BT1", "DC24V", (40.0, 40.0), &["P", "N"], 0.3);
        entities.extend(tagged("relay_coil", "K1", "MY2N DC24V 5A", (200.0, 40.0), &["P", "N"], 0.3));
        for r in both_paths(&sheet_with(entities)) {
            assert!(with_code(&r, "elec.wire_ampacity").is_empty(), "{:?}", r.diagnostics);
            assert_eq!(
                with_code(&r, "elec.no_current_attr")[0].message,
                "K1: 電流が未入力のため、電流計算から除外しました。「電気特性」の「コイル電流」か、値の電圧と電力 (例: DC24V 0.9W) に入力してください"
            );
        }
    }

    /// A load with neither a current attribute nor a current in the value is told how to enter one.
    /// 属性にも値にも電流がない負荷には、入力のしかたを知らせます。
    #[test]
    fn a_load_without_any_current_is_told_how_to_enter_it() {
        for r in both_paths(&lamp_only("", 0.75)) {
            let found = with_code(&r, "elec.no_current_attr");
            assert_eq!(
                found[0].message,
                "L1: 電流が未入力のため、電流計算から除外しました。「電気特性」の「定格電流」か、値 (例: 24V 5W、0.5A) に入力してください"
            );
        }
    }

    /// A lamp fed through a terminal jumper is connected to the supply and carries current.
    /// 端子台の渡りを通して給電するランプは、電源につながっていて電流が流れます。
    #[test]
    fn a_lamp_behind_a_terminal_jumper_is_fed() {
        let mut entities = tagged("battery", "BT1", "DC24V", (40.0, 40.0), &["P", "N"], 0.75);
        let mut tb = tagged("terminal_block_3p", "TB1", "", (100.0, 100.0), &[], 0.75);
        let def = crate::symbol::resolve_symbol("terminal_block_3p").unwrap();
        let Entity::Symbol(inst) = &mut tb[0] else { unreachable!() };
        inst.attrs.insert("jumpers".into(), "1-2".into());
        for (no, at) in pin_positions(inst, &def) {
            let name = match no.as_str() {
                "1" => "P",
                "2" => "A",
                _ => continue,
            };
            tb.push(net_label_named(name, at.x, at.y));
        }
        entities.extend(tb);
        entities.extend(load("L1", 40.0, "A", "N"));
        for r in both_paths(&sheet_with(entities)) {
            assert!(with_code(&r, "elec.unreachable_load").is_empty(), "{:?}", r.diagnostics);
            assert!(with_code(&r, LOAD_NOT_ENERGIZED).is_empty(), "{:?}", r.diagnostics);
            assert!(with_code(&r, VOLTAGE_DROP_NO_SUPPLY).is_empty(), "{:?}", r.diagnostics);
        }
    }

    /// 電源 P → TB1.1 =区間ケーブル W1 の芯= TB2.1 → ランプ L1 (`current` A)。
    fn cabled(sq: f64, length_m: Option<f64>, current: &str) -> (Sheet, EntityId) {
        use crate::cable::test_support::{core, pin_end, run_cable};
        let mut entities = tagged("battery", "BT1", "DC24V", (40.0, 40.0), &["P", "N"], 14.0);
        let a = tagged("terminal_block_3p", "TB1", "", (100.0, 100.0), &[], 14.0);
        let b = tagged("terminal_block_3p", "TB2", "", (150.0, 100.0), &[], 14.0);
        let mut cable = run_cable("W1", sq, vec![core("1", "red", pin_end(a[0].id(), "1"), pin_end(b[0].id(), "1"))]);
        if let Entity::Cable(c) = &mut cable {
            c.length_m = length_m;
        }
        let id = cable.id();
        let def = crate::symbol::resolve_symbol("terminal_block_3p").unwrap();
        for (tb, name) in [(a, "P"), (b, "A")] {
            let Entity::Symbol(inst) = &tb[0] else { unreachable!() };
            let at = pin_positions(inst, &def).into_iter().find(|(n, _)| n == "1").unwrap().1;
            entities.push(net_label_named(name, at.x, at.y));
            entities.extend(tb);
        }
        entities.push(cable);
        let mut lamp = tagged("lamp", "L1", "", (200.0, 40.0), &["A", "N"], 14.0);
        if let Entity::Symbol(s) = &mut lamp[0] {
            s.attrs.insert("current_a".into(), current.into());
        }
        entities.extend(lamp);
        (sheet_with(entities), id)
    }

    /// A lamp fed only through a run cable is connected to the supply and carries current.
    /// 区間ケーブルだけで給電するランプは、電源につながっていて電流が流れます。
    #[test]
    fn a_lamp_behind_a_run_cable_is_fed() {
        for r in both_paths(&cabled(0.75, None, "2").0) {
            assert!(with_code(&r, "elec.unreachable_load").is_empty(), "{:?}", r.diagnostics);
            assert!(with_code(&r, LOAD_NOT_ENERGIZED).is_empty(), "{:?}", r.diagnostics);
            assert!(with_code(&r, VOLTAGE_DROP_NO_SUPPLY).is_empty(), "{:?}", r.diagnostics);
        }
    }

    /// A core with its own size is checked against that size, not against the size of the cable.
    /// 太さを個別に指定した芯の許容電流は、ケーブルの線径ではなく、その芯の太さで判定します。
    #[test]
    fn a_thin_core_is_checked_by_its_own_size() {
        let Some(exe) = solver() else { return };
        let amps = ampacity(0.3).unwrap() + 0.5;
        assert!(amps < ampacity(0.75).unwrap(), "ケーブルの線径なら合格する電流");
        let (mut sheet, id) = cabled(0.75, None, &amps.to_string());
        let Some(Entity::Cable(c)) = sheet.entities.get_mut(&id) else { unreachable!() };
        c.cores[0].sq = Some(0.3);
        let r = report(&sheet, Some(&exe));
        let found = with_code(&r, "elec.wire_ampacity");
        assert_eq!(found.len(), 1, "{:?}", r.diagnostics);
        assert!(found[0].message.contains("0.3sq"), "{}", found[0].message);
    }

    /// A cable core above the allowable current of its size is an error that names the cable and the core.
    /// 許容電流を超える電流が流れるケーブルの芯は、ケーブルと芯の名前を示してエラーにします。
    #[test]
    fn an_overloaded_cable_core_is_an_error() {
        let Some(exe) = solver() else { return };
        let (sheet, id) = cabled(0.3, None, "10");
        let r = report(&sheet, Some(&exe));
        let found = with_code(&r, "elec.wire_ampacity");
        assert_eq!(found.len(), 1, "{:?}", r.diagnostics);
        assert_eq!(found[0].severity, Severity::Error);
        assert_eq!(found[0].entity_ids, vec![id]);
        assert!(found[0].message.starts_with("ケーブル W1 の芯 1"), "{}", found[0].message);
    }

    /// A cable core outside the allowable current table, or without a size, is reported as not judged.
    /// 許容電流の表にない太さや太さが未入力のケーブルの芯は、判定していないことを知らせます。
    #[test]
    fn a_cable_core_without_a_usable_size_is_unchecked() {
        let Some(exe) = solver() else { return };
        for sq in [500.0, 0.0] {
            let (sheet, id) = cabled(sq, None, "5");
            let r = report(&sheet, Some(&exe));
            let found = with_code(&r, "elec.wire_unchecked");
            assert!(
                found.iter().any(|d| d.entity_ids == vec![id] && d.message.starts_with("ケーブル W1 の芯 1")),
                "{sq}: {:?}",
                r.diagnostics
            );
        }
    }

    /// The voltage drop includes the resistance of a run cable that has a length.
    /// 長さを入力した区間ケーブルは、その抵抗の分も電圧降下に含めます。
    #[test]
    fn a_long_run_cable_causes_a_voltage_drop() {
        let Some(exe) = solver() else { return };
        let (sheet, id) = cabled(0.75, Some(100.0), "2");
        let r = report(&sheet, Some(&exe));
        let found = with_code(&r, VOLTAGE_DROP);
        assert_eq!(found.len(), 1, "{:?}", r.diagnostics);
        assert!(found[0].entity_ids.contains(&id), "{found:?}");
    }

    // ---- 端子台の渡りと線番 ----

    /// 端子台 TB1 の端子1と2を渡りでつなぎ、それぞれの端子の配線に線番 `a` と `b` を付けたシート。
    fn jumper_numbered(a: &str, b: &str) -> Sheet {
        let mut tb = symbol("terminal_block_3p", "TB1", 100.0, 50.0);
        let Entity::Symbol(inst) = &mut tb else { unreachable!() };
        inst.attrs.insert("jumpers".into(), "1-2".into());
        let def = crate::symbol::resolve_symbol("terminal_block_3p").unwrap();
        let pins = pin_positions(inst, &def);
        let mut entities = Vec::new();
        for (no, number) in [("1", a), ("2", b)] {
            let at = pins.iter().filter(|(n, _)| n == no).map(|(_, p)| *p).min_by(|p, q| p.x.total_cmp(&q.x)).unwrap();
            entities.push(numbered(number, &[(at.x - 20.0, at.y), (at.x, at.y)]));
        }
        entities.push(tb);
        sheet_with(entities)
    }

    /// Wires joined by a terminal jumper may carry the same wire number, on one sheet and in the project check.
    /// 端子台の渡りでつながる配線には同じ線番を付けられます。シート単体でもプロジェクト全体でも指摘しません。
    #[test]
    fn jumpered_wires_may_share_a_number() {
        let sheet = jumper_numbered("12", "12");
        for diags in [run(&sheet), verify_project(&project_of(vec![sheet.clone()]))] {
            assert!(!diags.iter().any(|d| d.code.starts_with("wireno.")), "{diags:?}");
        }
    }

    /// Different numbers on wires joined by a terminal jumper are a warning, because they are one net.
    /// 端子台の渡りでつながる配線の線番が違うと、同じネットなので警告します。
    #[test]
    fn jumpered_wires_with_two_numbers_are_a_warning() {
        let sheet = jumper_numbered("12", "13");
        for diags in [run(&sheet), verify_project(&project_of(vec![sheet.clone()]))] {
            assert_eq!(of_code(&diags, "wireno.net_has_two").len(), 1, "{diags:?}");
            assert!(of_code(&diags, "wireno.duplicate_text").is_empty(), "{diags:?}");
        }
    }

    // ---- 回路計算を実行しない理由 ----

    fn cause_of(r: &VerifyReport) -> NotRunCause {
        let SolveStatus::NotRun { cause, .. } = &r.solve else { panic!("{:?}", r.solve) };
        *cause
    }

    /// When ngspice is missing, the reason for not calculating is that there is no solver.
    /// ngspiceがないときの計算しない理由は、計算プログラムがないことです。
    #[test]
    fn a_missing_solver_is_its_own_cause() {
        let sheet = series_circuit(Some("1.0"), "5A", 0.75, None, false);
        assert_eq!(cause_of(&report(&sheet, None)), NotRunCause::NoSolver);
        assert_eq!(cause_of(&project_report_with(&project_of(vec![sheet]), None)), NotRunCause::NoSolver);
    }

    /// Without a power source the reason is that there is no source, even when ngspice is also missing.
    /// 電源がないときの理由は、ngspiceがない場合でも電源がないことです。
    #[test]
    fn a_missing_source_is_its_own_cause() {
        let sheet = sheet_with(vec![symbol("lamp", "L1", 100.0, 50.0)]);
        assert_eq!(cause_of(&report(&sheet, None)), NotRunCause::NoSource);
        assert_eq!(cause_of(&project_report_with(&project_of(vec![sheet]), None)), NotRunCause::NoSource);
    }

    /// A panel layout sheet, or a project without schematic sheets, is outside the calculation.
    /// 盤レイアウトのシートや回路図シートのないプロジェクトは、計算の対象外です。
    #[test]
    fn a_panel_is_not_applicable_to_the_calculation() {
        let panel = panel_sheet(Vec::new());
        assert_eq!(cause_of(&report(&panel, None)), NotRunCause::NotApplicable);
        assert_eq!(cause_of(&project_report_with(&project_of(vec![panel]), None)), NotRunCause::NotApplicable);
    }

    /// The calculation state is written for the screen with its cause in words a program can read.
    /// 計算の状態は、理由の分類をプログラムで読める言葉にして画面へ渡します。
    #[test]
    fn the_state_is_written_with_its_cause() {
        let state = SolveStatus::NotRun { reason: "r".into(), cause: NotRunCause::NoSolver };
        assert_eq!(serde_json::to_value(&state).unwrap(), serde_json::json!({"state": "not_run", "reason": "r", "cause": "no_solver"}));
        assert_eq!(serde_json::to_value(SolveStatus::Solved).unwrap(), serde_json::json!({"state": "solved"}));
    }

    /// A panel sheet at 1:5 carries a board larger than the paper without an outside-paper warning.
    /// 尺度1:5の盤レイアウトシートでは、用紙より大きい盤を描いても用紙の外の警告は出ない。
    #[test]
    fn a_scaled_panel_sheet_is_not_reported_outside_the_paper() {
        let mut sheet = Sheet::new_kind("P", PaperSize::A3, Orientation::Landscape, SheetKind::Panel);
        sheet.scale = 5;
        let board = crate::shape::new_shape(crate::model::ShapeKind::Rect, vec![Point::new(100.0, 100.0), Point::new(1500.0, 1400.0)]);
        sheet.entities.insert(board.id, Entity::Shape(board));
        assert!(of_code(&erc(&sheet, &[], &SheetNetlist::default(), &BTreeSet::new()), OUTSIDE_PAPER).is_empty());
        let mut project = Project::new("t");
        project.sheets = vec![sheet];
        assert!(verify_project(&project).iter().all(|d| d.code != OUTSIDE_PAPER));
    }

    /// The outside-paper check of a panel sheet at 1:5 starts at five times the paper size, and the message gives that size.
    /// 尺度1:5の盤レイアウトシートの用紙の外の判定は、用紙の5倍の範囲を超えたところから始まり、文にもその大きさを書く。
    #[test]
    fn a_scaled_panel_sheet_reports_only_what_leaves_the_scaled_paper() {
        let mut sheet = Sheet::new_kind("P", PaperSize::A3, Orientation::Landscape, SheetKind::Panel);
        sheet.scale = 5;
        let board = crate::shape::new_shape(crate::model::ShapeKind::Rect, vec![Point::new(100.0, 100.0), Point::new(2200.0, 1400.0)]);
        sheet.entities.insert(board.id, Entity::Shape(board));
        let diags = erc(&sheet, &[], &SheetNetlist::default(), &BTreeSet::new());
        let found = of_code(&diags, OUTSIDE_PAPER);
        assert_eq!(found.len(), 1, "{diags:?}");
        assert!(found[0].message.contains("2100×1485mm"), "{}", found[0].message);
    }

    /// 電源・ランプ・太さ `sq` の電線の回路。`plus` と `minus` はネットの名前。
    fn fed_lamp(source: (&str, &str), lamp: &str, amps: &str, x: f64, nets: [&str; 2], sq: f64) -> Vec<Entity> {
        let mut out = tagged("battery", source.0, source.1, (x, 40.0), &nets, sq);
        let mut load = tagged("lamp", lamp, "", (x, 80.0), &nets, sq);
        if let Entity::Symbol(s) = &mut load[0] {
            s.attrs.insert("current_a".into(), amps.into());
        }
        out.extend(load);
        out
    }

    /// 指摘のうち、部品か電線がこのシートにあるもの (コード、対象、文)。長さが未入力の電線は全シートで1件なので除く。
    fn findings_on(sheet: &Sheet, diags: &[Diagnostic]) -> Vec<(String, Vec<EntityId>, String)> {
        let own = |d: &&Diagnostic| d.code.starts_with("elec.") && d.code != VOLTAGE_DROP_UNEVALUATED && d.entity_ids.first().is_some_and(|id| sheet.entities.contains_key(id));
        let mut out: Vec<_> = diags.iter().filter(own).map(|d| (d.code.clone(), d.entity_ids.clone(), d.message.to_string())).collect();
        out.sort();
        out
    }

    /// A sheet that is not connected to the unreadable supply is calculated as usual, and the result says which circuit was not.
    /// 値を読み取れない電源につながらないシートは通常どおり計算し、計算していない回路を知らせます。
    #[test]
    fn a_sheet_without_the_unreadable_supply_is_still_calculated() {
        let Some(exe) = solver() else { return };
        let bad = sheet_with(fed_lamp(("BT1", "FA-2015"), "L1", "1", 40.0, ["P1", "N1"], 0.75));
        let good = sheet_with(fed_lamp(("BT2", "DC24V"), "L2", "5", 40.0, ["P2", "N2"], 0.3));
        let alone = findings_on(&good, &report(&good, Some(&exe)).diagnostics);
        assert!(alone.iter().any(|f| f.0 == "elec.wire_ampacity"), "{alone:?}");

        let r = project_report_with(&project_of(vec![bad.clone(), good.clone()]), Some(&exe));
        assert_eq!(findings_on(&good, &r.diagnostics), alone);
        let SolveStatus::Failed { reason, cause: FailCause::Deck } = &r.solve else { panic!("{:?}", r.solve) };
        assert_eq!(
            reason,
            "電源か変換器の値を読み取れないため、BT1 につながる回路は近似計算で判定しています。ほかの回路は回路計算の結果で判定しています"
        );
        let told: Vec<_> = with_code(&r, "elec.not_judged").into_iter().filter(|d| &d.message == reason).collect();
        assert_eq!(told.len(), 1, "{:?}", r.diagnostics);
        assert_eq!(told[0].sheet_id, bad.id);
        let unreadable = with_code(&r, "elec.unreadable_value");
        assert_eq!((unreadable.len(), unreadable[0].sheet_id), (1, bad.id));
        assert!(with_code(&r, "elec.load_not_energized").is_empty(), "{:?}", r.diagnostics);
    }

    /// On one sheet, a circuit apart from the unreadable supply is calculated too.
    /// 同じシートの中でも、値を読み取れない電源とつながらない回路は計算します。
    #[test]
    fn a_separate_circuit_on_the_same_sheet_is_still_calculated() {
        let Some(exe) = solver() else { return };
        let mut all = fed_lamp(("BT1", "FA-2015"), "L1", "1", 40.0, ["P1", "N1"], 0.75);
        all.extend(fed_lamp(("BT2", "DC24V"), "L2", "5", 120.0, ["P2", "N2"], 0.3));
        let r = report(&sheet_with(all), Some(&exe));
        let found = with_code(&r, "elec.wire_ampacity");
        assert!(!found.is_empty() && found.iter().all(|d| d.message.contains("を、電流 5.00A")), "{:?}", r.diagnostics);
    }

    /// A 0 V wire shared with the circuit of the unreadable supply is judged with the currents of both circuits.
    /// 値を読み取れない電源の回路と共用する 0V の電線は、両方の回路の電流で判定します。
    #[test]
    fn a_shared_return_wire_counts_the_uncalculated_current() {
        let Some(exe) = solver() else { return };
        // 12A まで流せる 0.75sq に、BT1 の回路の 10A と BT2 の回路の 5A が流れる
        let bad = sheet_with(fed_lamp(("BT1", "FA-2015"), "L1", "10", 40.0, ["P1", "0V"], 0.75));
        let good = sheet_with(fed_lamp(("BT2", "DC24V"), "L2", "5", 40.0, ["P2", "0V"], 0.75));
        let r = project_report_with(&project_of(vec![bad, good]), Some(&exe));
        let found = with_code(&r, "elec.wire_ampacity");
        assert!(!found.is_empty() && found.iter().all(|d| d.message.contains("ネット 0V")), "{:?}", r.diagnostics);
    }

    /// A supply valued AC100V/DC24V or AC100-240V/DC24V 5A is calculated at 24 V, and one with only a part number is not calculated.
    /// 電源の値が「AC100V/DC24V」や「AC100-240V/DC24V 5A」なら 24V で計算し、型番だけなら計算しません。
    #[test]
    fn a_supply_with_an_ac_input_and_a_dc_output_is_calculated() {
        let Some(exe) = solver() else { return };
        for (text, solved) in [("AC100V/DC24V", true), ("AC100-240V/DC24V 5A", true), ("DC24V 5A", true), ("RLY-24V", false)] {
            let sheet = sheet_with(fed_lamp(("PS1", text), "L1", "1", 40.0, ["P", "N"], 0.75));
            let r = report(&sheet, Some(&exe));
            assert_eq!(r.solve == SolveStatus::Solved, solved, "{text}: {:?}", r.diagnostics);
            assert_eq!(with_code(&r, "elec.unreadable_value").is_empty(), solved, "{text}: {:?}", r.diagnostics);
        }
    }

    /// A fuse without any rating is listed as not judged instead of being passed over.
    /// 定格が未入力のヒューズは、判定していないことを知らせます。
    #[test]
    fn a_fuse_without_a_rating_is_not_judged() {
        for r in both_paths(&series_circuit(Some("1"), "", 0.75, None, false)) {
            let mut found = with_code(&r, "elec.not_judged");
            found.retain(|d| !uncompared_wires(d));
            assert_eq!(found.len(), 1, "{:?}", r.diagnostics);
            assert_eq!(
                (found[0].severity, found[0].message.as_str()),
                (Severity::Info, "F1: 定格電流が未入力のため、ヒューズの定格は判定していません。「電気特性」の「定格電流」を入力してください")
            );
        }
    }

    /// A converter without an output voltage does not stop the calculation of the rest, and its missing input current is told.
    /// 出力電圧が未入力の変換器があっても、ほかの回路は計算し、変換器の入力電流を含めていないことを知らせます。
    #[test]
    fn a_converter_without_an_output_voltage_is_told_with_its_input_current() {
        let converter = user_symbol(
            "u_conv",
            "user",
            serde_json::json!({"role": "converter", "pins": ["a", "b", "c", "d"]}),
            &[("a", 0.0, 0.0), ("b", 0.0, 10.0), ("c", 10.0, 0.0), ("d", 10.0, 10.0)],
        );
        let mut all = fed_lamp(("BT1", "DC24V"), "L1", "1", 200.0, ["P", "N"], 0.75);
        all.push(part("u_conv", "U1", 40.0, 40.0, &[]));
        for (at, name) in [((40.0, 40.0), "P"), ((40.0, 50.0), "N"), ((50.0, 40.0), "P5"), ((50.0, 50.0), "N5")] {
            all.push(label_at(name, at.0, at.1));
            all.push(sized(&[at, (at.0, at.1 + 2.5)], 0.75, None));
        }
        let sheet = sheet_with(all);
        let mut defs = sheet_symbol_defs(&sheet);
        defs.push(converter);
        for exe in [None, crate::ngspice::find_ngspice()] {
            let r = report_with(&sheet, &defs, exe.as_deref());
            let errors = with_code(&r, "elec.unreadable_value");
            assert!(errors.len() == 1 && errors[0].message.starts_with("U1: 出力電圧が未入力"), "{:?}", r.diagnostics);
            assert!(with_code(&r, "elec.not_judged").iter().any(|d| d.message.contains("入力電流を含めずに")), "{:?}", r.diagnostics);
            assert!(matches!(r.solve, SolveStatus::Failed { cause: FailCause::Deck, .. }), "{:?}", r.solve);
        }
    }

    /// 電源 `source` → 入力の下限の電圧がある変換器 PS1 → 細い電線 (0.3sq) のランプ L1 (5A)。
    fn fed_converter(source: (&str, &str, &str)) -> (Sheet, Vec<SymbolDef>) {
        let converter = user_symbol(
            "u_psu",
            "user",
            serde_json::json!({"role": "converter", "pins": ["a", "b", "c", "d"]}),
            &[("a", 0.0, 0.0), ("b", 0.0, 10.0), ("c", 10.0, 0.0), ("d", 10.0, 10.0)],
        );
        let mut all = tagged(source.0, source.1, source.2, (200.0, 40.0), &["U", "V"], 0.75);
        all.push(part("u_psu", "PS1", 40.0, 40.0, &[("v_out", "24"), ("v_in_min", "85")]));
        for (at, name) in [((40.0, 40.0), "U"), ((40.0, 50.0), "V"), ((50.0, 40.0), "P5"), ((50.0, 50.0), "N5")] {
            all.push(label_at(name, at.0, at.1));
            all.push(sized(&[at, (at.0, at.1 + 2.5)], 0.75, None));
        }
        let mut lamp = tagged("lamp", "L1", "", (120.0, 80.0), &["P5", "N5"], 0.3);
        let Entity::Symbol(s) = &mut lamp[0] else { unreachable!() };
        s.attrs.insert("current_a".into(), "5".into());
        all.extend(lamp);
        let sheet = sheet_with(all);
        let mut defs = sheet_symbol_defs(&sheet);
        defs.push(converter);
        (sheet, defs)
    }

    /// The circuit behind a power supply is judged at its output voltage when its input comes from an AC supply or a supply whose value cannot be read.
    /// 入力が交流の電源や値を読み取れない電源につながる電源装置の先の回路は、出力の電圧がある状態で判定します。
    #[test]
    fn a_circuit_behind_a_power_supply_on_an_uncalculated_supply_is_judged() {
        let Some(exe) = solver() else { return };
        for source in [("ac_source", "G1", "AC100V"), ("battery", "G1", "AC100V"), ("battery", "BT1", "FA-2015")] {
            let (sheet, defs) = fed_converter(source);
            let r = report_with(&sheet, &defs, Some(&exe));
            assert!(with_code(&r, LOAD_NOT_ENERGIZED).is_empty(), "{source:?} {:?}", r.diagnostics);
            assert!(!with_code(&r, "elec.wire_ampacity").is_empty(), "{source:?} {:?}", r.diagnostics);
        }
    }

    /// 電源 `source` (U、V) につながるランプ L2 と、どこにもつながらないランプ L3。電線は 5A に足りない太さ。
    fn ac_lamps(source: (&str, &str)) -> Vec<Entity> {
        let mut all = tagged(source.0, "G1", source.1, (120.0, 40.0), &["U", "V"], 0.3);
        for (reference, y, nets) in [("L2", 80.0, ["U", "V"]), ("L3", 180.0, ["X", "Y"])] {
            let mut lamp = tagged("lamp", reference, "", (120.0, y), &nets, 0.3);
            let Entity::Symbol(s) = &mut lamp[0] else { unreachable!() };
            s.attrs.insert("current_a".into(), "5".into());
            all.extend(lamp);
        }
        all
    }

    /// When every supply is AC, the sheet calculation alone names the supply and each load, the project calculates by formula, and neither passes, with and without the solver.
    /// 電源が交流だけのとき、シートの回路計算は電源と負荷を示し、プロジェクトは式で計算します。どちらも合格にはせず、ngspiceがなくても同じです。
    #[test]
    fn only_ac_supplies_is_never_a_pass() {
        for source in [("ac_source", "AC100V"), ("ac3_source", "AC200V"), ("battery", "AC100V")] {
            let sheet = sheet_with(ac_lamps(source));
            for exe in [None, solver()] {
                // プロジェクト全体では式で計算するが、判定できないものが残るので合格にはならない
                let all = project_report_with(&project_of(vec![sheet.clone()]), exe.as_deref());
                if source.0 == "ac3_source" {
                    // 三相のこの図は、L1とL2が短絡しているので、計算できた負荷がない
                    assert!(matches!(all.solve, SolveStatus::NotRun { cause: NotRunCause::NoSource, .. }), "{:?}", all.solve);
                } else {
                    assert_eq!(all.solve, SolveStatus::Solved, "{source:?}");
                }
                for name in ["L2", "L3"] {
                    assert!(with_code(&all, NOT_JUDGED).iter().any(|d| d.message.contains(name)), "{source:?} {name}: {:?}", all.diagnostics);
                }
                assert_eq!(with_code(&all, "elec.wire_ampacity").is_empty(), source.0 == "ac3_source", "{:?}", all.diagnostics);
                assert!(all.assumptions.iter().any(|a| a.contains("交流")), "{:?}", all.assumptions);
                for r in [report(&sheet, exe.as_deref())] {
                    let SolveStatus::NotRun { reason, cause } = &r.solve else { panic!("{source:?} {:?}", r.solve) };
                    assert_eq!(*cause, NotRunCause::NoSource);
                    assert!(reason.contains("交流") && reason.contains("G1"), "{reason}");
                    for name in ["G1", "L2", "L3"] {
                        assert!(with_code(&r, NOT_JUDGED).iter().any(|d| d.message.contains(name)), "{source:?} {name}: {:?}", r.diagnostics);
                    }
                    assert!(with_code(&r, "elec.wire_ampacity").is_empty() && r.assumptions.is_empty(), "{:?}", r.diagnostics);
                }
            }
        }
    }

    /// A load on an AC battery beside a DC circuit is told as not judged because of the AC supply, not because of its contacts.
    /// 直流の回路の隣で交流の電池につながる負荷は、接点の組み合わせではなく、交流のため判定していないことを知らせます。
    #[test]
    fn a_load_on_an_ac_battery_is_named_with_the_reason() {
        let mut all = fed_lamp(("BT1", "DC24V"), "L1", "1", 40.0, ["P", "N"], 0.75);
        all.extend(ac_lamps(("battery", "AC100V")).into_iter().take_while(|e| !matches!(e, Entity::Symbol(s) if s.reference == "L3")));
        let sheet = sheet_with(all);
        for exe in [None, solver()] {
            for r in [report(&sheet, exe.as_deref()), project_report_with(&project_of(vec![sheet.clone()]), exe.as_deref())] {
                assert!(!matches!(r.solve, SolveStatus::Failed { .. }), "{:?}", r.solve);
                assert!(with_code(&r, LOAD_NOT_ENERGIZED).is_empty(), "{:?}", r.diagnostics);
                let told = with_code(&r, NOT_JUDGED);
                // シートの回路計算は交流の電源を、プロジェクトの式の計算は足りないデータを理由にする
                let reasons = ["L2: 交流の電源につながるため", "L2: 長さが未入力の電線があるため"];
                assert!(told.iter().any(|d| reasons.iter().any(|reason| d.message.starts_with(reason))), "{told:?}");
            }
        }
    }

    /// An AC battery is told as not judged, and the DC circuit beside it is judged as usual, not as partly calculated.
    /// 交流の電池は判定していないことを知らせ、隣の直流の回路は一部だけの計算とせず通常どおり判定します。
    #[test]
    fn an_ac_battery_is_not_reported_as_unreadable() {
        let Some(exe) = solver() else { return };
        let mut all = fed_lamp(("BT1", "DC24V"), "L1", "1", 40.0, ["P", "N"], 0.75);
        all.extend(tagged("battery", "BT2", "AC100V", (120.0, 40.0), &["U", "V"], 0.75));
        let r = project_report_with(&project_of(vec![sheet_with(all)]), Some(&exe));
        assert!(!r.partial && with_code(&r, "elec.solve_failed").is_empty(), "{:?}", r.diagnostics);
        assert!(with_code(&r, NOT_JUDGED).iter().all(|d| !d.message.contains("読み取れない")), "{:?}", r.diagnostics);
    }

    /// An AC coil with a DC voltage across it is told as not judged instead of being judged by its pickup voltage.
    /// 直流の電圧がかかる交流のコイルは、動作電圧で判定せず、判定していないことを知らせます。
    #[test]
    fn an_ac_coil_on_direct_current_is_not_judged() {
        let Some(exe) = solver() else { return };
        let mut all = tagged("battery", "BT1", "DC24V", (40.0, 40.0), &["P", "N"], 0.75);
        all.extend(tagged("relay_coil", "K1", "AC200V", (120.0, 40.0), &["P", "N"], 0.75));
        let r = report(&sheet_with(all), Some(&exe));
        assert!(with_code(&r, "elec.coil_voltage").is_empty(), "{:?}", r.diagnostics);
        assert!(with_code(&r, NOT_JUDGED).iter().any(|d| d.message.starts_with("K1: 交流のコイル")), "{:?}", r.diagnostics);
    }

    /// A load on an AC supply is calculated by formula and is never told as a load that no contact state energizes.
    /// 交流の電源につながる負荷は式で計算し、電流が流れない回路とは示しません。
    #[test]
    fn a_load_on_an_ac_supply_is_not_called_unenergized() {
        let Some(exe) = solver() else { return };
        let mut all = fed_lamp(("BT1", "DC24V"), "L1", "1", 40.0, ["P", "N"], 0.75);
        all.extend(tagged("ac_source", "G1", "AC100V", (120.0, 40.0), &["U", "V"], 0.75));
        let mut lamp = tagged("lamp", "L2", "", (120.0, 80.0), &["U", "V"], 0.75);
        let Entity::Symbol(s) = &mut lamp[0] else { unreachable!() };
        s.attrs.insert("current_a".into(), "1".into());
        let id = lamp[0].id();
        all.extend(lamp);
        let r = project_report_with(&project_of(vec![sheet_with(all)]), Some(&exe));
        for code in [LOAD_NOT_ENERGIZED, "elec.unreachable_load"] {
            assert!(with_code(&r, code).is_empty(), "{:?}", r.diagnostics);
        }
        let told = with_code(&r, NOT_JUDGED);
        assert!(told.iter().any(|d| d.entity_ids == [id] && d.message.contains("長さが未入力の電線")), "{told:?}");
    }

    /// Every drawing and electrical check code is counted once, so the number shown in the result matches the checks.
    /// 図面の検査と電気の検査の指摘コードは、どれも件数に1回ずつ数えます。
    #[test]
    fn every_check_code_is_counted_once() {
        let listed: Vec<&str> = SHEET_CHECKS.iter().chain(PROJECT_CHECKS).chain(PANEL_CHECKS).chain(ELECTRICAL_CHECKS).copied().collect();
        let unique: std::collections::BTreeSet<&str> = listed.iter().copied().collect();
        assert_eq!(listed.len(), unique.len());
        // 検査ではない知らせと、判定できなかったことの知らせ
        let notices = [
            "erc.pin_group_",
            "elec.approximate_mode", "elec.assumptions", "elec.device_excluded", "elec.exclusive_contacts",
            "elec.no_current_attr", "elec.not_evaluated", "elec.not_judged", "elec.solve_failed",
            "elec.voltage_drop_unevaluated", "elec.voltage_drop_unevaluated_load", "elec.wire_unchecked",
            "terminal.unconnected",
        ];
        let sources = [
            include_str!("verify.rs"), include_str!("cable.rs"), include_str!("port.rs"), include_str!("mate.rs"),
            include_str!("pin_groups.rs"), include_str!("relay_xref.rs"), include_str!("terminal_chart.rs"), include_str!("panel.rs"),
            include_str!("connection.rs"),
        ];
        for source in sources {
            let code_only = source.split("#[cfg(test)]\nmod tests").next().unwrap_or(source);
            for (i, part) in code_only.split('"').enumerate() {
                let is_code = i % 2 == 1
                    && ["conn.", "erc.", "elec.", "terminal.", "panel.", "wireno."].iter().any(|p| part.starts_with(p))
                    && part.chars().all(|c| c.is_ascii_lowercase() || c == '.' || c == '_');
                assert!(!is_code || unique.contains(part) || notices.contains(&part), "{part}");
            }
        }
    }

    /// The report tells how many kinds of checks were made, with more drawing checks for the whole project than for one sheet.
    /// 検証結果は検査の項目数を返し、図面の検査はシート1枚よりプロジェクト全体のほうが多くなります。
    #[test]
    fn the_report_counts_the_checks() {
        let sheet = Sheet::new("t", PaperSize::A3, Orientation::Landscape);
        let one = report(&sheet, None);
        let all = project_report_with(&project_of(vec![sheet]), None);
        assert!(one.checks.drawing > 0 && one.checks.electrical > 0);
        assert!(all.checks.drawing > one.checks.drawing);
        assert_eq!(all.checks.electrical, one.checks.electrical);
        assert!(!one.partial && !all.partial);
    }

    /// A project with panel sheets only counts the panel checks, and one panel sheet alone counts none.
    /// 盤レイアウトだけの図面では盤の検査だけを数え、盤レイアウト1枚の検証は検査をしないので0になります。
    #[test]
    fn a_panel_only_project_counts_the_panel_checks() {
        let mut sheet = Sheet::new("p", PaperSize::A3, Orientation::Landscape);
        sheet.kind = SheetKind::Panel;
        assert_eq!(report(&sheet, None).checks, CheckCounts::default());
        let checks = project_report_with(&project_of(vec![sheet]), None).checks;
        assert_eq!((checks.drawing, checks.electrical), (4, 0));
        assert_eq!(project_report_with(&project_of(vec![]), None).checks, CheckCounts::default());
    }
}

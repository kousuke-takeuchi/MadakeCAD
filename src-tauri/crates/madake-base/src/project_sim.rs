//! プロジェクト全体の直流の計算 (設計 `2026-12-25-electrical-model-design.md` 段階3)。
//!
//! 回路図シートを全部1枚にまとめ ([`merged_sheet`])、回路 (デッキ) を1回だけ作って解く。同じ名前の
//! ネットラベルと電源の印、端子台の渡り、ケーブルの芯がつながる。シートの指定は、結果の絞り込みだけに使う。
//! 整えバリアントと盤レイアウトのシートは、そのシートだけで解く。

use crate::lang::{Lang, Text};
use crate::t;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use crate::ac_calc;
use crate::model::{Entity, Orientation, PaperSize, Project, Sheet, SheetId};
use crate::netlist::{extract_netlist, extract_wire_nets, Net};
use crate::not_calculated::{NotCalculated, SkipReason};
use crate::rating::{rating_issues, RatingError, RatingIssue};
use crate::relay_xref::{relay_role, RelayRole};
use crate::sim::{self, SimError, SimFinding, SimOpResult, SimOptions, Unjudged};
use crate::spice::{effective_role, label_of, ContactMode, DeckOptions, ElementKind, SpiceDeck, SpiceError};
use crate::symbol::{sheet_symbol_defs, ContactPosition, DefIndex, SimRole, SymbolDef};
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
    let mut base = base;
    crate::device_view::expand_options(project, &mut base);
    let project = &*crate::device_view::distinct_view(project);
    match view.and_then(|id| project.sheet(id)) {
        Some(sheet) if !solved_together(sheet) => sim::options_for_case(project, view, case_id, base),
        _ => options_for_project_case(project, case_id, base),
    }
}

/// プロジェクトの直流の動作点。`view` はそのシートの分だけを返す指定 (None はプロジェクト全体)。
pub fn simulate_project(project: &Project, view: Option<SheetId>, opts: &SimOptions) -> Result<SimOpResult, SimError> {
    match crate::ngspice::find_ngspice() {
        Some(exe) => simulate_project_with(&exe, project, view, opts),
        // 交流だけの図面は式で計算するので、ngspiceがなくても結果を返す
        None => match simulate_project_with(std::path::Path::new(""), project, view, opts) {
            Ok(result) if result.ac.as_ref().is_some_and(|ac| !ac.with_dc) => Ok(result),
            _ => Err(SimError::NgspiceNotFound),
        },
    }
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
    simulate_with_defs(exe, project, view, opts, &sheet_symbol_defs)
}

/// [`simulate_project_with`] の本体。シートごとのシンボル定義を `defs_for` で引く (テストで定義を足すため)。
pub(crate) fn simulate_with_defs(
    exe: &std::path::Path,
    project: &Project,
    view: Option<SheetId>,
    opts: &SimOptions,
    defs_for: &dyn Fn(&Sheet) -> Vec<SymbolDef>,
) -> Result<SimOpResult, SimError> {
    let project = &*crate::device_view::distinct_view(project);
    let project = &*crate::connection_data::with_connection_lengths(project);
    if let Some(sheet) = view.and_then(|id| project.sheet(id)).filter(|s| !solved_together(s)) {
        let sheet = calculated(project, sheet);
        return solve_alone(exe, &sheet, &defs_for(&sheet), opts).map_err(|e| name_sheets(e, |_| Some(sheet.name.as_str())));
    }
    let sheets: Vec<Sheet> = crate::derived::shared(project, || {
        project.sheets.iter().filter(|s| solved_together(s)).map(|s| calculated(project, s)).collect()
    });
    let own: Vec<Vec<SymbolDef>> = sheets.iter().map(defs_for).collect();
    let (mut merged, defs, owner) = merged_sheet(sheets.iter().zip(&own).map(|(s, d)| (s, d.as_slice())));
    merged.electrical = project.electrical.clone();
    let shown = view.and_then(|id| sheets.iter().position(|s| s.id == id));
    if view.is_some() && shown.is_none() {
        return Err(SimError::Deck(SpiceError::NoSource));
    }
    let sheet_name = |id: &EntityId| owner.get(id).and_then(|o| sheets.iter().find(|s| s.id == *o)).map(|s| s.name.as_str());

    // 交流の電源と、値を読み取れない電源は外して、残りの直流の回路を計算する (外したことは知らせる)
    let out = left_out_supplies(&merged, &defs, opts);
    let LeftOut { alternating, unreadable, ids: left_out } = &out;
    let unreadable_error = || name_sheets(out.error(), sheet_name);

    let ranks = sheets.iter().enumerate().flat_map(|(i, s)| s.entities.keys().map(move |id| (*id, i))).collect();
    // 短絡のネット名は、表示するシートの名前を先に探す
    let mut order: Vec<usize> = (0..sheets.len()).collect();
    order.sort_by_key(|&i| Some(i) != shown);
    let nets = match shown {
        Some(i) => extract_wire_nets(&sheets[i], &own[i]),
        None => project_wire_nets(&sheets, &own),
    };
    let mut notes: Vec<Text> = Vec::new();
    if view.is_none() {
        notes.extend(opts.shorts.iter().filter_map(|name| repeated_short_note(name, &nets, &sheets, &own)));
    }
    // 結果に表示する名前 (同じ名前が2つあるネットはシート名付き) でも指定できる
    let short_nets = (!opts.shorts.is_empty()).then(|| {
        let project_nets = nets.iter().filter(|_| view.is_none()).cloned();
        let mut list: Vec<Net> = project_nets.chain(order.iter().flat_map(|&i| extract_netlist(&sheets[i], &own[i]))).collect();
        // 接続ごとの線番は配線に書いていないので、番号を描く配線のネットを足す
        for name in &opts.shorts {
            let drawn = order.iter().flat_map(|&i| &sheets[i].connection_numbers).filter(|p| p.text == *name);
            let found: Vec<Net> = drawn.filter_map(|p| list.iter().find(|n| n.wire_ids.contains(&p.wire_id))).cloned().collect();
            list.extend(found.into_iter().map(|n| Net { wire_no: Some(name.clone()), ..n }));
        }
        list
    });
    let listed = shown.map(|i| {
        let symbols = sheets[i].entities.values().filter_map(|e| match e {
            Entity::Symbol(s) => Some(s),
            _ => None,
        });
        let index = DefIndex::new(&own[i]);
        symbols.filter_map(|s| index.get(s).map(|def| label_of(s, &def).to_string())).collect()
    });
    let extras = sim::Project { source_rank: ranks, left_out: left_out.clone(), short_nets, nets: Some(nets), listed };

    // 交流の回路は式で計算する。直流の回路で動作したコイルの接点も反映する
    let alternate = |coils: &DeckOptions| {
        ac_calc::calculate(
            project,
            &DeckOptions {
                operated: opts.operated.clone(),
                energized: coils.energized.clone(),
                instant_by_coil: coils.instant_by_coil.clone(),
                open_switches: opts.open_switches.clone(),
                overrides: opts.overrides.clone(),
                faults: opts.faults.clone(),
                ..Default::default()
            },
        )
    };
    let in_view = |ac: &ac_calc::AcReport| {
        let parts = ac.handled.iter().chain(ac.wires.iter().map(|w| &w.entity_id));
        view.is_none() || parts.filter_map(|id| owner.get(id)).any(|sheet| Some(*sheet) == view)
    };
    let solved = sim::solve(exe, &merged, &defs, opts, &extras);
    // 直流の電源がなく交流の電源があれば、交流の計算の結果だけを返す
    if let Err(SimError::Deck(SpiceError::NoSource | SpiceError::UnreadableValue { .. })) = &solved {
        let ac = alternate(&DeckOptions::default());
        if ac.active && unreadable.is_empty() && in_view(&ac) {
            let mut result = ac_calc::simulation_of(&ac);
            list_parts(&mut result, &merged, &defs, None, unreadable, &ac);
            return Ok(shown_on(result, view, &owner));
        }
    }
    // 画面は、計算できる電源がないときも、計算していない部品と理由を示す
    let without_source = || {
        let ac = alternate(&DeckOptions::default());
        // 交流の計算ができていれば、その値は残す
        let mut result = if ac.active && in_view(&ac) { ac_calc::simulation_of(&ac) } else { no_source_result() };
        note_unreadable(&mut result, unreadable, sheet_name);
        list_parts(&mut result, &merged, &defs, None, unreadable, &ac);
        shown_on(result, view, &owner)
    };
    if opts.list_without_source
        && matches!(&solved, Err(SimError::Deck(SpiceError::NoSource | SpiceError::UnreadableValue { .. })))
    {
        return Ok(without_source());
    }
    let solved = solved.map_err(|e| match (view, e) {
        (_, SimError::Deck(SpiceError::NoSource | SpiceError::UnreadableValue { .. })) if !left_out.is_empty() => unreadable_error(),
        (None, SimError::Deck(SpiceError::NoSource)) => SimError::Deck(SpiceError::NoProjectSource),
        (_, e) => name_sheets(e, sheet_name),
    })?;
    let sim::Solved { mut result, deck, deck_opts } = solved;
    result.warnings.extend(notes);
    let ac = alternate(&deck_opts);
    if !ac.active {
        result.warnings.extend(alternating.iter().map(|i| i.message.clone()));
    }
    let reach = Reach::new(&merged, &defs, &deck, &deck_opts, unreadable);
    // 読み取れる電源がほかの回路に1つも届かないときは、エラーにする
    if !unreadable.is_empty() && reach.fed.iter().all(|id| reach.unknown.contains(id)) {
        return if opts.list_without_source { Ok(without_source()) } else { Err(unreadable_error()) };
    }
    note_unreadable(&mut result, unreadable, sheet_name);
    note_unfed(&mut result, &sheets, &own, &deck, &reach);
    if sheets.len() > 1 {
        result.assumptions.push(Text::new("回路図の全シートを、配線、ジャンパ、ケーブルの芯、ネットラベルでつないで計算しています。", "All schematic sheets are calculated as joined by wires, jumpers, cable cores and net labels."));
    }
    if !project.net_sequences.is_empty() {
        let note = crate::net_sequence::calculation_note(&crate::connection::connection_table(project));
        result.assumptions.extend(note);
    }

    if ac.active {
        ac_calc::apply_to_simulation(&ac, &mut result, true);
    }
    list_parts(&mut result, &merged, &defs, Some(&reach), unreadable, &ac);
    let Some(view) = view else { return Ok(result) };
    let ids: BTreeSet<EntityId> = owner.iter().filter(|(_, sheet)| **sheet == view).map(|(id, _)| *id).collect();
    if !reach.feeds(&ids) {
        if ac.active && in_view(&ac) {
            return Ok(shown_on(result, Some(view), &owner));
        }
        let mut devices: Vec<_> = unreadable.iter().filter(|(id, _)| ids.contains(id)).cloned().collect();
        if devices.is_empty() && !reach.unknown.is_disjoint(&ids) {
            // 別のシートの、値を読み取れない電源につながる
            devices = unreadable.clone();
        }
        if !devices.is_empty() {
            return Err(name_sheets(SimError::Deck(SpiceError::UnreadableValue { devices }), sheet_name));
        }
        // 交流の電源につながるシートは、そのことを示す
        if !reach.ac.is_disjoint(&ids) || alternating.iter().any(|i| ids.contains(&i.entity_id)) {
            let devices = alternating.iter().map(|i| (i.entity_id, i.message.clone())).collect();
            return Err(name_sheets(SimError::Deck(SpiceError::UnreadableValue { devices }), sheet_name));
        }
        return Err(SimError::Deck(SpiceError::NotFed));
    }
    result.voltage = view_voltage(&deck, &ids, &reach).unwrap_or(result.voltage);
    Ok(shown_on(result, Some(view), &owner))
}

/// 表示するシートの分だけにした結果。
fn shown_on(mut result: SimOpResult, view: Option<SheetId>, owner: &BTreeMap<EntityId, SheetId>) -> SimOpResult {
    let Some(view) = view else { return result };
    let ids: BTreeSet<EntityId> = owner.iter().filter(|(_, sheet)| **sheet == view).map(|(id, _)| *id).collect();
    result.components.retain(|c| ids.contains(&c.entity_id));
    result.loads.retain(|l| ids.contains(&l.entity_id));
    result.devices.retain(|d| ids.contains(&d.entity_id));
    result.not_calculated.retain(|p| ids.contains(&p.entity_id));
    if let Some(ac) = &mut result.ac {
        ac.parts.retain(|p| ids.contains(&p.entity_id));
    }
    result.findings.retain(|f| {
        // 状態が定まらないことは、どのシートの結果にも出す
        f.code == "sim.contacts_unstable" || f.entity_ids.is_empty() || f.entity_ids.iter().any(|id| ids.contains(id))
    });
    result
}

/// 交流のため計算しない電源と、その理由。
fn alternating_supplies(sheet: &Sheet, defs: &[SymbolDef], opts: &SimOptions) -> Vec<RatingIssue> {
    rating_issues(sheet, defs, &DeckOptions { overrides: opts.overrides.clone(), ..Default::default() })
        .into_iter()
        .filter(|i| i.error == RatingError::Alternating)
        .collect()
}

/// 計算から外す電源。
struct LeftOut {
    /// 交流の電源と、その理由。
    alternating: Vec<RatingIssue>,
    /// 値を読み取れない電源と変換器、その理由。
    unreadable: Vec<(EntityId, Text)>,
    ids: BTreeSet<EntityId>,
}

impl LeftOut {
    /// 計算できる電源がないことを、外した電源ごとの理由で示すエラー。
    fn error(&self) -> SimError {
        let alternating = self.alternating.iter().map(|i| (i.entity_id, i.message.clone()));
        SimError::Deck(SpiceError::UnreadableValue { devices: self.unreadable.iter().cloned().chain(alternating).collect() })
    }
}

fn left_out_supplies(sheet: &Sheet, defs: &[SymbolDef], opts: &SimOptions) -> LeftOut {
    let alternating = alternating_supplies(sheet, defs, opts);
    let mut ids: BTreeSet<EntityId> = alternating.iter().map(|i| i.entity_id).collect();
    let deck = DeckOptions { overrides: opts.overrides.clone(), left_out: ids.clone(), ..Default::default() };
    let unreadable = crate::spice::unreadable_supplies(sheet, defs, &deck);
    ids.extend(unreadable.iter().map(|(id, _)| *id));
    LeftOut { alternating, unreadable, ids }
}

/// 整えバリアントのように、1枚だけで解くシートの結果。電源につながらない所は、全体の計算と同じく値を示さない。
fn solve_alone(exe: &std::path::Path, sheet: &Sheet, defs: &[SymbolDef], opts: &SimOptions) -> Result<SimOpResult, SimError> {
    let out = left_out_supplies(sheet, defs, opts);
    let LeftOut { alternating, unreadable, ids } = &out;
    let extras = sim::Project { left_out: ids.clone(), ..Default::default() };
    let solved = sim::solve(exe, sheet, defs, opts, &extras);
    // 画面は、計算できる電源がないときも、計算していない部品と理由を示す
    let without_source = || {
        let mut result = no_source_result();
        result.warnings.extend(alternating.iter().map(|i| i.message.clone()));
        note_unreadable(&mut result, unreadable, |_| Some(sheet.name.as_str()));
        list_parts(&mut result, sheet, defs, None, unreadable, &ac_calc::AcReport::default());
        // 1枚だけのシートでは、交流の計算はしない
        if !alternating.is_empty() {
            for part in result.not_calculated.iter_mut().filter(|p| p.reason == SkipReason::NotFed) {
                part.reason = SkipReason::Alternating;
            }
        }
        result
    };
    if opts.list_without_source && matches!(&solved, Err(SimError::Deck(SpiceError::NoSource | SpiceError::UnreadableValue { .. }))) {
        return Ok(without_source());
    }
    let solved = solved.map_err(|e| match e {
        SimError::Deck(SpiceError::NoSource | SpiceError::UnreadableValue { .. }) if !ids.is_empty() => out.error(),
        e => e,
    })?;
    let sim::Solved { mut result, deck, deck_opts } = solved;
    result.warnings.extend(alternating.iter().map(|i| i.message.clone()));
    let reach = Reach::new(sheet, defs, &deck, &deck_opts, unreadable);
    if !unreadable.is_empty() && reach.fed.iter().all(|id| reach.unknown.contains(id)) {
        return if opts.list_without_source { Ok(without_source()) } else { Err(out.error()) };
    }
    result.warnings.extend(unreadable.iter().map(|(_, m)| Text::new(format!("{m}。この電源につながる回路は計算していません"), format!("{}. The circuits connected to this supply are not calculated", m.get(Lang::En)))));
    note_unfed(&mut result, std::slice::from_ref(sheet), &[defs.to_vec()], &deck, &reach);
    list_parts(&mut result, sheet, defs, Some(&reach), unreadable, &ac_calc::AcReport::default());
    Ok(result)
}

/// 値を読み取れない電源を、シートの名前とともに注意に示す。
fn note_unreadable<'a>(result: &mut SimOpResult, unreadable: &[(EntityId, Text)], sheet_name: impl Fn(&EntityId) -> Option<&'a str>) {
    for (id, message) in unreadable {
        let sheet = sheet_name(id).unwrap_or_default();
        result.warnings.push(Text::new(format!("シート「{sheet}」の{message}。この電源につながる回路は計算していません"), format!("Sheet \"{sheet}\": {}. The circuits connected to this supply are not calculated", message.get(Lang::En))));
    }
}

/// 計算できる電源がないときの、値を持たない結果。
fn no_source_result() -> SimOpResult {
    let mut result = ac_calc::simulation_of(&ac_calc::AcReport::default());
    result.status = crate::verify::SolveStatus::NotRun {
        reason: Text::new("計算できる電源がありません", "There is no power supply that can be calculated"),
        cause: crate::verify::NotRunCause::NoSource,
    };
    result.ac = None;
    // 定格の表は空にする (値がないので、判定する部品はない)
    result.devices.clear();
    result
}

/// 計算していない負荷と変換器の一覧を作る。`reach` は直流の回路をたどった結果 (解けなかったときは None)。
fn list_parts(
    result: &mut SimOpResult,
    sheet: &Sheet,
    defs: &[SymbolDef],
    reach: Option<&Reach>,
    unreadable: &[(EntityId, Text)],
    ac: &ac_calc::AcReport,
) {
    let index = DefIndex::new(defs);
    // 読み取れない電源が1つなら、その参照記号を示す
    let supply = match unreadable {
        [(id, _)] => match sheet.entities.get(id) {
            Some(Entity::Symbol(s)) => Some(s.reference.clone()).filter(|r| !r.is_empty()),
            _ => None,
        },
        _ => None,
    };
    let devices: BTreeMap<EntityId, Option<Unjudged>> = result.devices.iter().map(|d| (d.entity_id, d.unjudged)).collect();
    // 電流を計算できた部品は、交流で判定できなくても一覧に入れない
    let calculated: BTreeSet<EntityId> =
        result.devices.iter().filter(|d| d.amps.is_some_and(|a| a.abs() > 1e-6)).map(|d| d.entity_id).collect();
    let by_ac: BTreeMap<EntityId, bool> = ac.sinks.iter().map(|s| (s.entity_id, s.amps.is_some())).collect();
    let mut list = Vec::new();
    for e in sheet.entities.values() {
        let Entity::Symbol(s) = e else { continue };
        let Some(def) = index.get(s) else { continue };
        let role = effective_role(&def);
        let dead = reach.is_some_and(|r| r.dead.contains(&s.id));
        let six_lead = def.id == crate::verify::SIX_LEAD_MOTOR_ID;
        if !(six_lead || role == Some(SimRole::Load) || (role == Some(SimRole::Converter) && dead)) {
            continue;
        }
        let entry = |reason, supply: Option<String>, message: Option<Text>| NotCalculated {
            entity_id: s.id,
            reference: label_of(s, &def).to_string(),
            symbol_id: s.symbol_id.clone(),
            reason,
            supply,
            message,
        };
        if calculated.contains(&s.id) {
            continue;
        }
        if let Some(&known) = by_ac.get(&s.id) {
            if !known {
                let (reason, supply, message) =
                    ac.skipped.get(&s.id).cloned().unwrap_or((SkipReason::Other, None, Text::default()));
                list.push(entry(reason, supply, Some(message).filter(|m| !m.is_empty())));
            }
            continue;
        }
        if ac.handled.contains(&s.id) {
            continue;
        }
        // 6端子の電動機は、つなぎ方に関係なく計算の対象外
        if six_lead {
            list.push(entry(SkipReason::Other, None, Some(crate::verify::six_lead_motor_reason())));
            continue;
        }
        let reason = match reach {
            Some(reach) if reach.unknown.contains(&s.id) => SkipReason::UnreadableSupply,
            Some(reach) if dead || !reach.fed_ends.contains(&s.id) => {
                if reach.ac_ends.contains(&s.id) {
                    SkipReason::Alternating
                } else {
                    SkipReason::NotFed
                }
            }
            Some(_) => match devices.get(&s.id) {
                Some(Some(Unjudged::NotInCircuit)) => SkipReason::NotFed,
                Some(Some(Unjudged::NoCurrent)) => SkipReason::NoCurrent,
                _ => continue,
            },
            None if !unreadable.is_empty() => SkipReason::UnreadableSupply,
            None => SkipReason::NotFed,
        };
        let supply = supply.clone().filter(|_| reason == SkipReason::UnreadableSupply);
        list.push(entry(reason, supply, None));
    }
    crate::not_calculated::sort(&mut list);
    result.not_calculated = list;
}

/// 値を読み取れない部品の理由に、その部品があるシートの名前を添える。
fn name_sheets<'a>(error: SimError, sheet_name: impl Fn(&EntityId) -> Option<&'a str>) -> SimError {
    let SimError::Deck(SpiceError::UnreadableValue { mut devices }) = error else { return error };
    for (id, message) in &mut devices {
        if let Some(name) = sheet_name(id) {
            *message = Text::new(format!("シート「{name}」の{message}"), format!("Sheet \"{name}\": {}", message.get(Lang::En)));
        }
    }
    SimError::Deck(SpiceError::UnreadableValue { devices })
}

/// シートをまたいで同じ名前のラベルをつないだ、配線のネット。同じ名前が残るネットにはシート名を添える。
fn project_wire_nets(sheets: &[Sheet], defs: &[Vec<SymbolDef>]) -> Vec<Net> {
    let cross = crate::cable_cross::CrossCores::collect(sheets);
    let lists: Vec<_> = sheets
        .iter()
        .zip(defs)
        .map(|(s, d)| {
            let mut list = crate::netlist::sheet_netlist(s, d, false);
            cross.link(s, d, &mut list);
            list
        })
        .collect();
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

/// 2か所以上にある名前の短絡指定で、どのシートのネットを短絡したかの注意。
fn repeated_short_note(name: &str, nets: &[Net], sheets: &[Sheet], defs: &[Vec<SymbolDef>]) -> Option<Text> {
    if nets.iter().any(|n| n.name == name) {
        return None;
    }
    let named = |net: &Net| net.name == name || net.wire_no.as_deref() == Some(name);
    let mut places = sheets.iter().zip(defs).filter(|(s, d)| extract_wire_nets(s, d).iter().any(named)).map(|(s, _)| s);
    let first = places.next()?;
    places.next()?;
    Some(t!(
        "短絡指定のネット {name} は、つながっていない複数のシートにあります。シート「{}」のネットを短絡して計算しています",
        "Net {name} of the short-circuit fault is on several unconnected sheets. The net on sheet \"{}\" is short-circuited";
        first.name
    ))
}

/// 回路の素子のうち、`ids` の部品・電線が持つ節点。
fn nodes_of<'a>(deck: &'a SpiceDeck, ids: &'a BTreeSet<EntityId>) -> impl Iterator<Item = &'a str> {
    let elements = deck.wire_elements.iter().chain(&deck.cable_elements).chain(&deck.component_elements);
    elements
        .filter(|el| ids.contains(&el.entity_id) && !matches!(el.kind, ElementKind::Short(_) | ElementKind::Tie))
        .flat_map(|el| [el.node_a.as_str(), el.node_b.as_str()])
}

/// `ids` のシートの電源の電圧。そのシートの導体に + 側がつながる最初の電源。
fn view_voltage(deck: &SpiceDeck, ids: &BTreeSet<EntityId>, reach: &Reach) -> Option<f64> {
    let groups = deck.conductor_groups();
    // 同じ節点は、間に素子が無くてもつながっている (ラベル・ピンの直結)
    let nodes: BTreeSet<&str> = nodes_of(deck, ids).collect();
    let here: BTreeSet<usize> = nodes.iter().filter_map(|n| groups.get(n).copied()).collect();
    let feeds = deck.supplies.iter().filter(|s| !reach.dead.contains(&s.entity_id)).find(|s| {
        nodes.contains(s.plus.as_str()) || groups.get(s.plus.as_str()).is_some_and(|g| here.contains(g))
    });
    feeds.map(|s| s.volts)
}

/// 導体でつながった節点の1まとまり。導体の素子が無い節点は、それだけで1つ。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Place<'a> {
    Group(usize),
    Node(&'a str),
}

/// `starts` から `links` をたどって届く場所。0V 側の導体 (`zero`) は、ほかの回路と共通のことが多いので、
/// そこから先へはたどらない。
fn walk<'a>(starts: BTreeSet<Place<'a>>, links: &BTreeMap<Place<'a>, Vec<Place<'a>>>, zero: &BTreeSet<Place<'a>>) -> BTreeSet<Place<'a>> {
    let mut queue: Vec<Place> = starts.iter().copied().collect();
    let mut reached = starts;
    while let Some(at) = queue.pop() {
        for next in links.get(&at).into_iter().flatten() {
            if !zero.contains(next) && reached.insert(*next) {
                queue.push(*next);
            }
        }
    }
    reached
}

/// 電源につながるもの。開いている接点は、閉じればつながるものも含める。
#[derive(Default)]
struct Reach {
    /// 計算した直流の電源から届く、電線・ケーブル・部品。共通の 0V だけでつながるものは含めない。
    fed: BTreeSet<EntityId>,
    /// 計算しない交流の電源から届く、電線・ケーブル・部品。
    ac: BTreeSet<EntityId>,
    /// 直流の電源の 0V 側の導体に触れるもの。
    zero: BTreeSet<EntityId>,
    /// 0V 側の導体ではない導体に触れるもの。
    beyond_zero: BTreeSet<EntityId>,
    /// 端子に、ほかの部品か電線、または 0V 側の導体がつながる負荷。
    joined: BTreeSet<EntityId>,
    /// 端子が直流の電源から届く負荷と、入力が届く変換器。
    fed_ends: BTreeSet<EntityId>,
    /// 端子が交流の電源から届く負荷と、入力が届く変換器。
    ac_ends: BTreeSet<EntityId>,
    /// 計算した直流の電源か、その 0V 側の導体につながる、部品のピン。
    pins: BTreeSet<(EntityId, String)>,
    /// 値を読み取れない電源の回路にあり、値を示せないもの。
    unknown: BTreeSet<EntityId>,
    /// 入力が電源につながらず、出力を計算しない変換器。
    dead: BTreeSet<EntityId>,
}

impl Reach {
    fn new(sheet: &Sheet, defs: &[SymbolDef], deck: &SpiceDeck, opts: &DeckOptions, unreadable: &[(EntityId, Text)]) -> Self {
        let closed: Vec<SpiceDeck> = [ContactPosition::Rest, ContactPosition::Operated]
            .into_iter()
            .filter_map(|changeover| {
                let closed = DeckOptions {
                    contacts: ContactMode::AllClosed { changeover },
                    overrides: opts.overrides.clone(),
                    left_out: opts.left_out.clone(),
                    source_rank: opts.source_rank.clone(),
                    ..Default::default()
                };
                crate::spice::build_deck_with(sheet, defs, &closed).ok()
            })
            .collect();
        let parts = Parts::of(sheet, defs, opts, unreadable);
        let mut dead = BTreeSet::new();
        loop {
            let mut out = Self { dead: dead.clone(), ..Default::default() };
            for deck in std::iter::once(deck).chain(&closed) {
                out.add(deck, &parts);
            }
            // 入力がどの電源にも届かない変換器の出力は、電源とみなさずにたどり直す
            let found: BTreeSet<EntityId> =
                parts.needs_input.iter().filter(|id| !out.fed_ends.contains(id) && !out.ac_ends.contains(id)).copied().collect();
            if found.is_subset(&dead) {
                return out;
            }
            dead.extend(found);
        }
    }

    fn add(&mut self, deck: &SpiceDeck, parts: &Parts) {
        let groups = deck.conductor_groups();
        let place = |node| groups.get(node).map_or(Place::Node(node), |g| Place::Group(*g));
        let ends = || deck.load_terminals.iter().chain(&deck.converter_inputs);

        // 負荷と変換器の入力は、両端をつなぐものとしてたどる
        let mut links: BTreeMap<Place, Vec<Place>> = BTreeMap::new();
        for t in ends() {
            let (p, m) = (place(&t.plus), place(&t.minus));
            links.entry(p).or_default().push(m);
            links.entry(m).or_default().push(p);
        }
        let supplies = || deck.supplies.iter().filter(|s| !self.dead.contains(&s.entity_id));
        let zero: BTreeSet<Place> = supplies().map(|s| place(&s.minus)).collect();
        let fed = walk(supplies().map(|s| place(&s.plus)).collect(), &links, &zero);
        let pins_of = |id: &EntityId| deck.pin_nodes.iter().find(|(owner, _)| owner == id).map(|(_, pins)| pins);

        // 交流は、変圧器と整流器の先へも届く
        let mut ac_links = links.clone();
        for id in &parts.passes_ac {
            let places: Vec<Place> = pins_of(id).into_iter().flatten().map(|(_, node)| place(node)).collect();
            for a in &places {
                ac_links.entry(*a).or_default().extend(places.iter().copied());
            }
        }
        let ac_pins = parts.alternating.iter().filter_map(pins_of).flatten().filter(|(no, _)| no != "PE");
        let ac = walk(ac_pins.map(|(_, node)| place(node)).filter(|p| !zero.contains(p)).collect(), &ac_links, &zero);

        // 値を読み取れない電源の回路。変換器の入力がそこにあれば、出力の回路も含める
        let mut bad_links = links.clone();
        for t in &deck.converter_inputs {
            let outputs: Vec<Place> = parts.outputs.get(&t.entity_id).into_iter().flatten()
                .filter_map(|no| pins_of(&t.entity_id)?.iter().find(|(n, _)| n == no).map(|(_, node)| place(node)))
                .collect();
            for end in [place(&t.plus), place(&t.minus)] {
                bad_links.entry(end).or_default().extend(outputs.iter().copied());
            }
        }
        let bad_pins: Vec<Place> = parts
            .unreadable
            .iter()
            .flat_map(|(id, only)| {
                let pins = pins_of(id).into_iter().flatten();
                pins.filter(move |(no, _)| only.as_ref().is_none_or(|only| only.contains(no))).map(|(_, node)| place(node))
            })
            .collect();
        let shared_zero: BTreeSet<Place> = bad_pins.iter().copied().filter(|p| zero.contains(p)).collect();
        let bad = walk(bad_pins.into_iter().filter(|p| !zero.contains(p)).collect(), &bad_links, &zero);

        let mut touched: BTreeMap<EntityId, BTreeSet<Place>> = BTreeMap::new();
        for el in deck.wire_elements.iter().chain(&deck.cable_elements) {
            let places = [place(&el.node_a), place(&el.node_b)];
            // 読み取れない電源の 0V と共通の電線は、流れる電流が分からない
            if places.iter().any(|p| shared_zero.contains(p)) {
                self.unknown.insert(el.entity_id);
            }
            touched.entry(el.entity_id).or_default().extend(places);
        }
        for (id, pins) in &deck.pin_nodes {
            touched.entry(*id).or_default().extend(pins.iter().map(|(_, node)| place(node)));
            let known = pins.iter().filter(|(_, node)| {
                let at = place(node);
                !bad.contains(&at) && (fed.contains(&at) || zero.contains(&at))
            });
            self.pins.extend(known.map(|(no, _)| (*id, no.clone())));
        }
        let mut users: BTreeMap<Place, usize> = BTreeMap::new();
        for (id, places) in &touched {
            for p in places {
                *users.entry(*p).or_default() += 1;
                for (set, holds) in [
                    (&mut self.fed, fed.contains(p)),
                    (&mut self.ac, ac.contains(p)),
                    (&mut self.zero, zero.contains(p)),
                    (&mut self.beyond_zero, !zero.contains(p)),
                    (&mut self.unknown, bad.contains(p)),
                ] {
                    if holds {
                        set.insert(*id);
                    }
                }
            }
        }
        for t in ends() {
            let both = [place(&t.plus), place(&t.minus)];
            for (set, holds) in [
                (&mut self.fed_ends, both.iter().any(|p| fed.contains(p))),
                (&mut self.ac_ends, both.iter().any(|p| ac.contains(p))),
                (&mut self.joined, both.iter().any(|p| zero.contains(p) || users.get(p).is_some_and(|n| *n > 1))),
            ] {
                if holds {
                    set.insert(t.entity_id);
                }
            }
        }
    }

    /// 計算した電圧がある電線・ケーブル・部品か。電源につながらない所の解は 0V だが、計算した値ではない。
    fn calculated(&self, id: &EntityId) -> bool {
        !self.unknown.contains(id) && (self.fed.contains(id) || self.zero.contains(id))
    }

    /// `ids` のシートの回路が、直流の電源につながるか。0V 側の導体だけのシートも、つながるとみなす。
    fn feeds(&self, ids: &BTreeSet<EntityId>) -> bool {
        !self.fed.is_disjoint(ids) || (!self.zero.is_disjoint(ids) && self.beyond_zero.is_disjoint(ids))
    }
}

/// 回路のたどり方に使う、部品ごとの性質。
#[derive(Default)]
struct Parts {
    /// 外した交流の電源。
    alternating: Vec<EntityId>,
    /// 外した、値を読み取れない電源 (None はすべてのピン) と変換器 (出力のピン)。
    unreadable: Vec<(EntityId, Option<Vec<String>>)>,
    /// 交流を先へ伝える部品 (変圧器と整流器)。
    passes_ac: Vec<EntityId>,
    /// 入力の下限の電圧がある変換器。
    needs_input: Vec<EntityId>,
    /// 変換器の出力のピン。
    outputs: BTreeMap<EntityId, Vec<String>>,
}

impl Parts {
    fn of(sheet: &Sheet, defs: &[SymbolDef], opts: &DeckOptions, unreadable: &[(EntityId, Text)]) -> Self {
        let index = DefIndex::new(defs);
        let mut out = Self::default();
        for e in sheet.entities.values() {
            let Entity::Symbol(s) = e else { continue };
            let Some(def) = index.get(s) else { continue };
            let converter = def.sim.as_ref().filter(|sim| sim.role == SimRole::Converter);
            let outputs: Option<Vec<String>> = converter.map(|sim| sim.pins.iter().skip(2).map(|n| n.trim().to_string()).collect());
            if unreadable.iter().any(|(id, _)| *id == s.id) {
                out.unreadable.push((s.id, outputs));
                continue;
            }
            if opts.left_out.contains(&s.id) {
                out.alternating.push(s.id);
                continue;
            }
            if matches!(s.symbol_id.as_str(), "transformer" | "rectifier_bridge") {
                out.passes_ac.push(s.id);
            }
            if let Some(outputs) = outputs {
                out.outputs.insert(s.id, outputs);
                if opts.number(s, "v_in_min").is_some_and(|v| v > 0.0) {
                    out.needs_input.push(s.id);
                }
            }
        }
        out
    }
}

/// 電源につながらない負荷と変換器を、0V の結果にせず、計算していないと知らせる。
fn note_unfed(
    result: &mut SimOpResult,
    sheets: &[Sheet],
    defs: &[Vec<SymbolDef>],
    deck: &SpiceDeck,
    reach: &Reach,
) {
    /// 参照記号を示す数の上限。
    const LISTED: usize = 20;
    let loads: BTreeSet<EntityId> = deck.load_terminals.iter().map(|t| t.entity_id).filter(|id| !reach.fed_ends.contains(id)).collect();
    let inputs: BTreeSet<EntityId> = deck.converter_inputs.iter().map(|t| t.entity_id).collect();
    let mut found = Vec::new();
    for (sheet, defs) in sheets.iter().zip(defs) {
        let index = DefIndex::new(defs);
        let (mut unknown, mut on_ac, mut alone) = (Vec::new(), Vec::new(), Vec::new());
        for e in sheet.entities.values() {
            let Entity::Symbol(s) = e else { continue };
            let Some(def) = index.get(s) else { continue };
            let label = label_of(s, &def).to_string();
            let coil = relay_role(&s.symbol_id) == Some(RelayRole::Coil);
            let load = deck.load_terminals.iter().any(|t| t.entity_id == s.id);
            if load && reach.unknown.contains(&s.id) {
                unknown.push((label, s.id, coil));
            } else if loads.contains(&s.id) && reach.ac_ends.contains(&s.id) {
                on_ac.push((label, s.id, coil));
            } else if loads.contains(&s.id) && reach.joined.contains(&s.id) {
                alone.push((label, s.id, coil));
            } else if inputs.contains(&s.id) && reach.dead.contains(&s.id) {
                let message = t!("{label}: 入力が計算できる電源につながっていないため、出力を計算していません", "{label}: the input is not connected to a supply that can be calculated, so the output is not calculated");
                found.push(not_judged(s.reference.clone(), vec![s.id], message));
            }
        }
        for (mut parts, reason) in [
            (unknown, Text::new("値を読み取れない電源につながるため", "Connected to a supply whose value cannot be read")),
            (on_ac, Text::new("交流の電源につながるため", "Connected to an AC supply")),
            (alone, Text::new("計算できる電源につながっていないため", "Not connected to a supply that can be calculated")),
        ] {
            if parts.is_empty() {
                continue;
            }
            parts.sort_by(|a, b| crate::natural::natural_cmp(&a.0, &b.0).then(a.1.cmp(&b.1)));
            let names: Vec<&str> = parts.iter().take(LISTED).map(|p| p.0.as_str()).collect();
            let (rest, rest_en) = match parts.len().saturating_sub(LISTED) {
                0 => (String::new(), String::new()),
                n => (format!(" ほか{n}個"), format!(" and {n} more")),
            };
            let (contacts, contacts_en) = if parts.iter().any(|p| p.2) {
                ("。リレーの接点は、操作指定がなければ図面の状態で計算しています", ". Relay contacts are calculated as drawn unless operated")
            } else {
                ("", "")
            };
            let message = Text::new(format!("{reason}、計算していない部品があります: {}{rest}{contacts}", names.join(", ")), format!("{}, so some parts are not calculated: {}{rest_en}{contacts_en}", reason.get(Lang::En), names.join(", ")));
            found.push(not_judged(String::new(), parts.iter().map(|p| p.1).collect(), message));
        }
    }
    let without_value = |id: &EntityId| loads.contains(id) || !reach.calculated(id);
    result.findings.retain(|f| f.entity_ids.is_empty() || !f.entity_ids.iter().all(|id| reach.unknown.contains(id)));
    for d in result.devices.iter_mut().filter(|d| without_value(&d.entity_id)) {
        (d.volts, d.amps, d.unjudged) = (None, None, Some(Unjudged::NotInCircuit));
    }
    for n in result.nets.iter_mut().filter(|n| !n.wire_ids.iter().any(|id| reach.calculated(id))) {
        (n.volts_min, n.volts_max) = (None, None);
    }
    for c in result.components.iter_mut().filter(|c| without_value(&c.entity_id)) {
        (c.amps, c.watts) = (None, None);
    }
    let pins: BTreeMap<EntityId, &Vec<(String, String)>> = deck.pin_nodes.iter().map(|(id, pins)| (*id, pins)).collect();
    for l in &mut result.loads {
        if without_value(&l.entity_id) {
            (l.amps, l.ratio) = (None, None);
        }
        match pins.get(&l.entity_id) {
            // 部品は、電源につながるピンの電圧だけを示す
            Some(pins) => {
                for (volts, (no, _)) in l.volts.iter_mut().zip(pins.iter()) {
                    if !reach.pins.contains(&(l.entity_id, no.clone())) {
                        *volts = None;
                    }
                }
            }
            None if !reach.calculated(&l.entity_id) => l.volts.fill(None),
            None => {}
        }
    }
    // 計算していない負荷の 0V は、電圧の不足ではない
    result.findings.retain(|f| f.code != "sim.load_voltage" || !f.entity_ids.iter().any(|id| loads.contains(id)));
    // 並び順はエラー → 警告 → 情報
    let at = result.findings.iter().take_while(|f| f.severity != Severity::Info).count();
    result.findings.splice(at..at, found);
}

fn not_judged(reference: String, entity_ids: Vec<EntityId>, message: Text) -> SimFinding {
    let (code, severity) = ("sim.not_judged".into(), Severity::Warning);
    SimFinding { code, severity, reference, entity_ids, value: 0.0, limit: 0.0, message }
}

#[cfg(test)]
#[path = "project_sim_tests.rs"]
mod tests;

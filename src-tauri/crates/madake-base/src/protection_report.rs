//! 保護の確認の帳票 (設計 `2026-12-25-electrical-model-design.md` 段階6): 負荷・電圧降下一覧と、保護機器一覧。
//!
//! 判定は検証と同じ計算から出す。値が足りず判定できないものは「未判定」と理由を載せ、「適合」にしない。

use crate::lang::Lang;
use std::collections::BTreeMap;
use std::path::Path;

use crate::ac_calc::{AcCode, AcSink};
use crate::model::{Entity, Project, SymbolInstance};
use crate::natural::natural_cmp;
use crate::protection::{analyze, Verdict};
use crate::relay_xref::{relay_role, RelayRole};
use crate::reports::csv_row;
use crate::spice::DeckOptions;
use crate::symbol::{sheet_symbol_defs, DefIndex, SymbolDef};
use crate::verify::DcLoad;
use crate::voltage_drop::DropReason;
use crate::EntityId;

pub const PROTECTION_TABLE_COLUMNS: [&str; 12] = [
    "シート", "保護機器", "種類", "定格電流(A)", "遮断容量(kA)", "短絡電流(kA)", "保護する電線", "最小の太さ(sq)",
    "最小の許容電流(A)", "電線の判定", "遮断容量の判定", "理由",
];

/// [`PROTECTION_TABLE_COLUMNS`] の英語。
const PROTECTION_TABLE_COLUMNS_EN: [&str; 12] = ["Sheet", "Protective device", "Type", "Rated current (A)", "Breaking capacity (kA)", "Short-circuit current (kA)", "Protected wires", "Smallest size (sq)", "Smallest ampacity (A)", "Wire judgement", "Breaking capacity judgement", "Reason"];

/// `lang` の列見出し ([`PROTECTION_TABLE_COLUMNS`] と同じ並び)。
pub fn protection_table_columns(lang: Lang) -> &'static [&'static str; 12] {
    match lang {
        Lang::Ja => &PROTECTION_TABLE_COLUMNS,
        Lang::En => &PROTECTION_TABLE_COLUMNS_EN,
    }
}

pub const LOAD_TABLE_COLUMNS: [&str; 11] = [
    "シート", "機器", "名称", "電源方式", "定格電圧", "定格電流(A)", "計算電流(A)", "負荷の電圧(V)", "電圧降下(%)", "電圧降下の判定", "理由",
];

/// [`LOAD_TABLE_COLUMNS`] の英語。
const LOAD_TABLE_COLUMNS_EN: [&str; 11] = ["Sheet", "Device", "Name", "Supply type", "Rated voltage", "Rated current (A)", "Calculated current (A)", "Load voltage (V)", "Voltage drop (%)", "Voltage drop judgement", "Reason"];

/// `lang` の列見出し ([`LOAD_TABLE_COLUMNS`] と同じ並び)。
pub fn load_table_columns(lang: Lang) -> &'static [&'static str; 11] {
    match lang {
        Lang::Ja => &LOAD_TABLE_COLUMNS,
        Lang::En => &LOAD_TABLE_COLUMNS_EN,
    }
}

const PASS: &str = "適合";
const EXCESS: &str = "超過";
const NOT_JUDGED: &str = "未判定";
const NOT_APPLICABLE: &str = "対象外";

fn verdict_label(verdict: Verdict, lang: Lang) -> &'static str {
    match (verdict, lang) {
        (Verdict::Pass, Lang::Ja) => PASS,
        (Verdict::Pass, Lang::En) => "Pass",
        (Verdict::NotJudged, Lang::Ja) => NOT_JUDGED,
        (Verdict::NotJudged, Lang::En) => "Not judged",
        (Verdict::Excess, Lang::Ja) => EXCESS,
        (Verdict::Excess, Lang::En) => "Exceeded",
    }
}

/// 小数2桁までの数値。
fn number(v: f64) -> String {
    let text = format!("{v:.2}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn optional(v: Option<f64>) -> String {
    v.map(number).unwrap_or_default()
}

fn kind_label(kind: Option<&str>, lang: Lang) -> &str {
    match kind {
        Some("fuse") => lang.pick("ヒューズ", "Fuse"),
        Some("mccb") => lang.pick("配線用遮断器", "Molded case circuit breaker"),
        Some("mcb") => lang.pick("小形遮断器", "Miniature circuit breaker"),
        Some("elcb") => lang.pick("漏電遮断器", "Earth leakage breaker"),
        Some("thermal") => lang.pick("サーマルリレー", "Thermal relay"),
        Some(other) => other,
        None => "",
    }
}

fn sheet_names(project: &Project) -> BTreeMap<EntityId, String> {
    project.real_sheets().flat_map(|s| s.entities.keys().map(|id| (*id, s.name.clone()))).collect()
}

/// 保護機器ごとの1行。
pub fn protection_table_rows(project: &Project) -> Vec<Vec<String>> {
    let lang = project.lang;
    let analysis = analyze(project, true);
    let sheets = sheet_names(project);
    let mut rows: Vec<Vec<String>> = analysis
        .guards
        .iter()
        .enumerate()
        .map(|(i, g)| {
            let mut notes: Vec<String> = g.notes.iter().map(|n| n.get(lang).to_string()).collect();
            if g.rating.is_none() && !g.notes.iter().any(|n| n.contains("定格電流")) {
                notes.push(lang.pick("定格電流が未入力か読み取れません", "Rated current is empty or cannot be read").into());
            }
            if g.wires == 0 {
                notes.push(lang.pick("下流の電線をたどれません", "The downstream wires cannot be traced").into());
            }
            if g.breaking_verdict == Some(Verdict::NotJudged) {
                notes.push(analysis.breaking_note(i).get(lang).to_string());
            }
            vec![
                sheets.get(&g.id).cloned().unwrap_or_default(),
                g.reference.clone(),
                kind_label(g.kind.as_deref(), lang).to_string(),
                optional(g.rating),
                optional(g.breaking_ka),
                optional(g.short_circuit_ka),
                match lang {
                    Lang::Ja => format!("{}本", g.wires),
                    Lang::En => g.wires.to_string(),
                },
                optional(g.thinnest.map(|t| t.0)),
                optional(g.thinnest.and_then(|t| t.1)),
                verdict_label(g.wire_verdict, lang).to_string(),
                g.breaking_verdict.map_or(lang.pick(NOT_APPLICABLE, "Not applicable"), |v| verdict_label(v, lang)).to_string(),
                notes.join(lang.pick("。", ". ")),
            ]
        })
        .collect();
    rows.sort_by(|a, b| natural_cmp(&a[1], &b[1]).then_with(|| a.cmp(b)));
    rows
}

fn written(s: &SymbolInstance, key: &str) -> String {
    s.attrs.get(key).map(|t| t.trim().to_string()).unwrap_or_default()
}

/// 負荷ごとの1行。`exe` は直流の回路計算に使う ngspice。
pub fn load_table_rows_with(project: &Project, exe: Option<&Path>) -> Vec<Vec<String>> {
    let opts = DeckOptions::default();
    let ac = crate::ac_calc::calculate(
        project,
        &DeckOptions { contacts: crate::spice::ContactMode::AllClosed { changeover: crate::symbol::ContactPosition::Operated }, ..Default::default() },
    );
    let sinks: BTreeMap<EntityId, &AcSink> = ac.sinks.iter().map(|sink| (sink.entity_id, sink)).collect();
    let mut reasons: BTreeMap<EntityId, Vec<&str>> = BTreeMap::new();
    let lang = project.lang;
    for f in ac.findings.iter().filter(|f| f.code == AcCode::NotJudged) {
        reasons.entry(f.entity_id).or_default().push(f.message.get(lang));
    }
    let dc = exe.map(|exe| crate::verify::dc_loads(project, exe));
    let mut rows = Vec::new();
    for sheet in project.real_sheets().filter(|s| !s.is_panel()) {
        let resolved = crate::electrical::resolved_sheet(project, sheet);
        let symbols = sheet_symbol_defs(sheet);
        let defs = DefIndex::new(&symbols);
        let limit = resolved.electrical.voltage_drop_percent;
        for e in resolved.entities.values() {
            let Entity::Symbol(s) = e else { continue };
            let Some(def) = defs.get(s) else { continue };
            let coil = relay_role(&def.id) == Some(RelayRole::Coil);
            let load = coil || crate::verify::draws_current(&def) || def.id.starts_with("motor");
            let sink = sinks.get(&s.id).copied();
            if !load && sink.is_none() {
                continue;
            }
            rows.push(load_row(&sheet.name, s, &def, coil, (sink, reasons.get(&s.id)), dc.as_ref(), limit, &opts, lang));
        }
    }
    rows.sort_by(|a, b| natural_cmp(&a[1], &b[1]).then_with(|| a.cmp(b)));
    rows
}

#[allow(clippy::too_many_arguments)]
fn load_row(
    sheet: &str,
    s: &SymbolInstance,
    def: &SymbolDef,
    coil: bool,
    (sink, reasons): (Option<&AcSink>, Option<&Vec<&str>>),
    dc: Option<&Result<BTreeMap<EntityId, DcLoad>, crate::lang::Text>>,
    limit: f64,
    opts: &DeckOptions,
    lang: Lang,
) -> Vec<String> {
    let volts_key = if coil { "coil_v" } else { "rated_v" };
    // 値の欄は、電圧が書かれているときだけ使う (型番を定格電圧として載せない)
    let rated_volts = Some(written(s, volts_key))
        .filter(|v| !v.is_empty())
        .or_else(|| Some(s.value.clone()).filter(|v| crate::rating::names_voltage(v)))
        .unwrap_or_default();
    let rated = crate::spice::load_current(s, opts);
    let mut row = vec![
        sheet.to_string(),
        if s.reference.is_empty() { def.id.clone() } else { s.reference.clone() },
        match lang {
            Lang::Ja => def.name_ja.clone(),
            Lang::En => def.name.clone(),
        },
        String::new(),
        rated_volts,
        optional(rated),
        String::new(),
        String::new(),
        String::new(),
        lang.pick(NOT_JUDGED, "Not judged").to_string(),
        String::new(),
    ];
    if let Some(sink) = sink {
        row[3] = lang.pick("交流", "AC").into();
        row[6] = optional(sink.amps);
        row[7] = optional(sink.volts.zip(sink.drop_percent).map(|(v, p)| v * (1.0 - p / 100.0)));
        row[8] = optional(sink.drop_percent);
        match sink.drop_percent {
            Some(p) if p > limit + 1e-9 => row[9] = verdict_label(Verdict::Excess, lang).into(),
            Some(_) if sink.amps.is_some() => row[9] = verdict_label(Verdict::Pass, lang).into(),
            _ => row[10] = reasons.map(|r| r.join(lang.pick("。", ". "))).unwrap_or_default(),
        }
        if row[9] == verdict_label(Verdict::NotJudged, lang) && row[10].is_empty() {
            row[10] = if sink.amps.is_some() {
                lang.pick("同じ電源に電流の分からない負荷があるため、電圧降下は判定していません", "Voltage drop is not judged because the same supply has a load with an unknown current").into()
            } else {
                lang.pick("電流が分からないため、電圧降下は判定していません", "Voltage drop is not judged because the current is unknown").into()
            };
        }
        return row;
    }
    let solved = match dc {
        None => {
            row[10] = lang.pick("直流の回路計算プログラム (ngspice) がないため、計算していません", "Not calculated because the DC circuit calculation program (ngspice) is not available").into();
            return row;
        }
        Some(Err(reason)) => {
            row[10] = match lang {
                Lang::Ja => format!("直流の回路計算ができないため、判定していません ({})", reason.get(lang)),
                Lang::En => format!("Not judged because the DC circuit calculation is not possible ({})", reason.get(lang)),
            };
            return row;
        }
        Some(Ok(solved)) => solved,
    };
    let Some(dc) = solved.get(&s.id) else {
        row[10] = lang.pick("電源につながる回路として計算していません", "Not calculated as a circuit connected to a supply").into();
        return row;
    };
    row[3] = lang.pick("直流", "DC").into();
    let Some(rated) = rated else {
        row[10] = lang.pick("定格電流と消費電力が未入力のため、判定していません", "Not judged because rated current and power consumption are empty").into();
        return row;
    };
    // 開いた回路でも計算上はわずかに流れるので、検証と同じ割合で「流れていない」とみなす
    if dc.amps < rated * crate::verify::ENERGIZED_RATIO || dc.volts.is_none() {
        row[10] = lang.pick("電流が流れていないか、電源までたどれないため、判定していません", "Not judged because no current flows or the supply cannot be traced").into();
        return row;
    }
    row[6] = number(dc.amps);
    row[7] = optional(dc.volts);
    let percent = dc.drop_percent();
    match percent {
        Some(p) if p > limit + 1e-9 => {
            row[8] = number(p);
            row[9] = verdict_label(Verdict::Excess, lang).into();
        }
        _ if dc.gap == Some(DropReason::NoSize) => row[10] = lang.pick("太さが未入力の電線があるため、電圧降下は判定していません", "Voltage drop is not judged because a wire has no size").into(),
        _ if dc.gap.is_some() => row[10] = lang.pick("長さが未入力の電線があるため、電圧降下は判定していません", "Voltage drop is not judged because a wire has no length").into(),
        Some(p) => {
            row[8] = number(p);
            row[9] = verdict_label(Verdict::Pass, lang).into();
        }
        None => row[10] = lang.pick("電源の電圧が分からないため、判定していません", "Not judged because the supply voltage is unknown").into(),
    }
    row
}

/// 負荷ごとの1行。ngspiceがあれば直流の回路も計算する。
pub fn load_table_rows(project: &Project) -> Vec<Vec<String>> {
    load_table_rows_with(project, crate::ngspice::find_ngspice().as_deref())
}

fn csv(columns: &[&str], rows: Vec<Vec<String>>) -> String {
    let mut out = columns.join(",");
    out.push('\n');
    for row in rows {
        out.push_str(&csv_row(&row));
        out.push('\n');
    }
    out
}

pub fn protection_table_csv(project: &Project) -> String {
    csv(protection_table_columns(project.lang), protection_table_rows(project))
}

pub fn load_table_csv(project: &Project) -> String {
    csv(load_table_columns(project.lang), load_table_rows(project))
}

//! 保護の確認の帳票 (設計 `2026-12-25-electrical-model-design.md` 段階6): 負荷・電圧降下一覧と、保護機器一覧。
//!
//! 判定は検証と同じ計算から出す。値が足りず判定できないものは「未判定」と理由を載せ、「適合」にしない。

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

pub const LOAD_TABLE_COLUMNS: [&str; 11] = [
    "シート", "機器", "名称", "電源方式", "定格電圧", "定格電流(A)", "計算電流(A)", "負荷の電圧(V)", "電圧降下(%)", "電圧降下の判定", "理由",
];

const PASS: &str = "適合";
const EXCESS: &str = "超過";
const NOT_JUDGED: &str = "未判定";
const NOT_APPLICABLE: &str = "対象外";

fn verdict_label(verdict: Verdict) -> &'static str {
    match verdict {
        Verdict::Pass => PASS,
        Verdict::NotJudged => NOT_JUDGED,
        Verdict::Excess => EXCESS,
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

fn kind_label(kind: Option<&str>) -> &str {
    match kind {
        Some("fuse") => "ヒューズ",
        Some("mccb") => "配線用遮断器",
        Some("mcb") => "小形遮断器",
        Some("elcb") => "漏電遮断器",
        Some("thermal") => "サーマルリレー",
        Some(other) => other,
        None => "",
    }
}

fn sheet_names(project: &Project) -> BTreeMap<EntityId, String> {
    project.real_sheets().flat_map(|s| s.entities.keys().map(|id| (*id, s.name.clone()))).collect()
}

/// 保護機器ごとの1行。
pub fn protection_table_rows(project: &Project) -> Vec<Vec<String>> {
    let analysis = analyze(project, true);
    let sheets = sheet_names(project);
    let mut rows: Vec<Vec<String>> = analysis
        .guards
        .iter()
        .enumerate()
        .map(|(i, g)| {
            let mut notes: Vec<String> = g.notes.iter().map(|n| n.to_string()).collect();
            if g.rating.is_none() && !notes.iter().any(|n| n.contains("定格電流")) {
                notes.push("定格電流が未入力か読み取れません".into());
            }
            if g.wires == 0 {
                notes.push("下流の電線をたどれません".into());
            }
            if g.breaking_verdict == Some(Verdict::NotJudged) {
                notes.push(analysis.breaking_note(i).into());
            }
            vec![
                sheets.get(&g.id).cloned().unwrap_or_default(),
                g.reference.clone(),
                kind_label(g.kind.as_deref()).to_string(),
                optional(g.rating),
                optional(g.breaking_ka),
                optional(g.short_circuit_ka),
                format!("{}本", g.wires),
                optional(g.thinnest.map(|t| t.0)),
                optional(g.thinnest.and_then(|t| t.1)),
                verdict_label(g.wire_verdict).to_string(),
                g.breaking_verdict.map_or(NOT_APPLICABLE, verdict_label).to_string(),
                notes.join("。"),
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
    for f in ac.findings.iter().filter(|f| f.code == AcCode::NotJudged) {
        reasons.entry(f.entity_id).or_default().push(&f.message);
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
            rows.push(load_row(&sheet.name, s, &def, coil, (sink, reasons.get(&s.id)), dc.as_ref(), limit, &opts));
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
        def.name_ja.clone(),
        String::new(),
        rated_volts,
        optional(rated),
        String::new(),
        String::new(),
        String::new(),
        NOT_JUDGED.to_string(),
        String::new(),
    ];
    if let Some(sink) = sink {
        row[3] = "交流".into();
        row[6] = optional(sink.amps);
        row[7] = optional(sink.volts.zip(sink.drop_percent).map(|(v, p)| v * (1.0 - p / 100.0)));
        row[8] = optional(sink.drop_percent);
        match sink.drop_percent {
            Some(p) if p > limit + 1e-9 => row[9] = EXCESS.into(),
            Some(_) if sink.amps.is_some() => row[9] = PASS.into(),
            _ => row[10] = reasons.map(|r| r.join("。")).unwrap_or_default(),
        }
        if row[9] == NOT_JUDGED && row[10].is_empty() {
            row[10] = if sink.amps.is_some() {
                "同じ電源に電流の分からない負荷があるため、電圧降下は判定していません".into()
            } else {
                "電流が分からないため、電圧降下は判定していません".into()
            };
        }
        return row;
    }
    let solved = match dc {
        None => {
            row[10] = "直流の回路計算プログラム (ngspice) がないため、計算していません".into();
            return row;
        }
        Some(Err(reason)) => {
            row[10] = format!("直流の回路計算ができないため、判定していません ({reason})");
            return row;
        }
        Some(Ok(solved)) => solved,
    };
    let Some(dc) = solved.get(&s.id) else {
        row[10] = "電源につながる回路として計算していません".into();
        return row;
    };
    row[3] = "直流".into();
    let Some(rated) = rated else {
        row[10] = "定格電流と消費電力が未入力のため、判定していません".into();
        return row;
    };
    // 開いた回路でも計算上はわずかに流れるので、検証と同じ割合で「流れていない」とみなす
    if dc.amps < rated * crate::verify::ENERGIZED_RATIO || dc.volts.is_none() {
        row[10] = "電流が流れていないか、電源までたどれないため、判定していません".into();
        return row;
    }
    row[6] = number(dc.amps);
    row[7] = optional(dc.volts);
    let percent = dc.drop_percent();
    match percent {
        Some(p) if p > limit + 1e-9 => {
            row[8] = number(p);
            row[9] = EXCESS.into();
        }
        _ if dc.gap == Some(DropReason::NoSize) => row[10] = "太さが未入力の電線があるため、電圧降下は判定していません".into(),
        _ if dc.gap.is_some() => row[10] = "長さが未入力の電線があるため、電圧降下は判定していません".into(),
        Some(p) => {
            row[8] = number(p);
            row[9] = PASS.into();
        }
        None => row[10] = "電源の電圧が分からないため、判定していません".into(),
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
    csv(&PROTECTION_TABLE_COLUMNS, protection_table_rows(project))
}

pub fn load_table_csv(project: &Project) -> String {
    csv(&LOAD_TABLE_COLUMNS, load_table_rows(project))
}

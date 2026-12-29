//! 表示言語が英語のとき、Rust が作る文章、帳票、図面に日本語が残らないことの仕様テスト。
//! 見本図面 (manual/samples と manual/samples/en) と、それをわざと壊した図面で確認する。

use std::collections::BTreeSet;
use std::path::PathBuf;

use madake_core::report_sheet::{report_csv, report_pages, ReportKind};
use madake_core::{Entity, Lang, Localize, Project};
use serde_json::Value;

#[path = "support/decorated.rs"]
mod decorated;

const KINDS: [ReportKind; 15] = [
    ReportKind::WireList,
    ReportKind::TerminalChart,
    ReportKind::TerminalDiagram,
    ReportKind::Bom,
    ReportKind::Xref,
    ReportKind::PlcIo,
    ReportKind::PanelPlacement,
    ReportKind::CableList,
    ReportKind::PanelWiring,
    ReportKind::LoadTable,
    ReportKind::ProtectionTable,
    ReportKind::PlcAssignments,
    ReportKind::Harness,
    ReportKind::MarkTubes,
    ReportKind::WireCut,
];

fn is_japanese(c: char) -> bool {
    matches!(c, '\u{3001}'..='\u{303F}' | '\u{3041}'..='\u{30FF}' | '\u{4E00}'..='\u{9FFF}' | '\u{FF01}'..='\u{FF60}')
}

fn strings<'a>(value: &'a Value, out: &mut Vec<&'a str>) {
    match value {
        Value::String(s) => out.push(s),
        Value::Array(a) => a.iter().for_each(|v| strings(v, out)),
        Value::Object(o) => o.values().for_each(|v| strings(v, out)),
        _ => {}
    }
}

/// 図面に書かれた日本語 (利用者のデータ)。長いものから順。
fn typed_texts(project: &Project) -> Vec<String> {
    let json = serde_json::to_value(project).unwrap();
    let mut all = Vec::new();
    strings(&json, &mut all);
    let set: BTreeSet<&str> = all.into_iter().filter(|s| s.chars().any(is_japanese)).collect();
    let mut out: Vec<String> = set.into_iter().map(str::to_string).collect();
    out.sort_by_key(|s| std::cmp::Reverse(s.len()));
    out
}

fn collect(found: &mut BTreeSet<String>, typed: &[String], label: &str, value: &impl serde::Serialize) {
    let json = serde_json::to_value(value).unwrap();
    let mut all = Vec::new();
    strings(&json, &mut all);
    for s in all {
        let rest = typed.iter().fold(s.to_string(), |rest, t| rest.replace(t.as_str(), ""));
        if rest.chars().any(is_japanese) {
            found.insert(format!("{label}: {s}"));
        }
    }
}

fn samples() -> Vec<(String, Project)> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../manual/samples");
    let mut out = Vec::new();
    for dir in [root.clone(), root.join("en")] {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|e| e == "mdkproj") {
                out.push((path.display().to_string(), madake_core::io::load_project(&path).unwrap()));
            }
        }
    }
    assert_eq!(out.len(), 20);
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// すべての配線の両端に端末処理が付く写し (電線リストの端末処理の列を出す)。
fn with_treatments(project: &Project) -> Project {
    let mut project = project.clone();
    let treatment = serde_json::json!({ "kind": "ferrule", "strip_mm": 8.0 });
    let rule = serde_json::json!({ "treatment": treatment });
    project.termination_rules = vec![serde_json::from_value(rule).expect("termination rule")];
    project
}

/// 見本図面を、指摘が多く出るように壊す。
fn broken(project: &Project) -> Vec<(&'static str, Project)> {
    let edit = |f: &dyn Fn(usize, &mut Entity) -> bool| {
        let mut p = project.clone();
        let mut n = 0;
        for sheet in &mut p.sheets {
            sheet.entities.retain(|_, e| {
                n += 1;
                f(n, e)
            });
        }
        p
    };
    let attrs = |pairs: &'static [(&str, &str)]| {
        edit(&move |_, e| {
            if let Entity::Symbol(s) = e {
                s.attrs.extend(pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())));
            }
            true
        })
    };
    vec![
        ("as stored", project.clone()),
        ("no values", edit(&|_, e| {
            match e {
                Entity::Symbol(s) => {
                    s.value.clear();
                    s.attrs.clear();
                }
                Entity::Wire(w) => w.sq = 0.0,
                _ => {}
            }
            true
        })),
        ("holes", edit(&|n, e| !(matches!(e, Entity::Wire(_)) && n % 3 == 0))),
        ("one reference", edit(&|_, e| {
            if let Entity::Symbol(s) = e {
                s.reference = "X1".into();
            }
            true
        })),
        ("overload", attrs(&[("current_a", "1000"), ("rating_a", "0.001")])),
        ("unreadable", attrs(&[("current_a", "abc"), ("voltage", "abc"), ("rating_a", "abc")])),
        ("thin wires", edit(&|_, e| {
            match e {
                Entity::Wire(w) => {
                    w.sq = 0.05;
                    w.length_m = Some(5000.0);
                }
                Entity::Symbol(s) => {
                    s.attrs.insert("current_a".into(), "20".into());
                }
                _ => {}
            }
            true
        })),
        ("alternating", attrs(&[("voltage", "AC100")])),
        ("end treatments", with_treatments(project)),
        ("decorated", decorated::decorated(project)),
    ]
}

/// 見本図面とその壊した写しを1つずつ別のスレッドで調べ、見つかった日本語をまとめる。
fn japanese_left(check: impl Fn(&Project, &[String], &str, &mut BTreeSet<String>) + Sync) -> BTreeSet<String> {
    let samples = samples();
    std::thread::scope(|scope| {
        let runs: Vec<_> = samples
            .iter()
            .map(|(name, sample)| {
                let check = &check;
                scope.spawn(move || {
                    let mut found = BTreeSet::new();
                    for (case, project) in broken(sample) {
                        check(&project, &typed_texts(&project), &format!("{name} ({case})"), &mut found);
                    }
                    found
                })
            })
            .collect();
        runs.into_iter().flat_map(|r| r.join().unwrap()).collect()
    })
}

fn assert_none_left(found: BTreeSet<String>) {
    let shown: Vec<&String> = found.iter().take(60).collect();
    assert!(found.is_empty(), "{} texts: {shown:#?}", found.len());
}

/// No Japanese is left in verification, terminal check and simulation results asked for in English, for the sample drawings and broken copies of them.
/// 英語で求めた検証、端子台チェック、シミュレーションの結果には、見本図面とそれを壊した図面のどちらでも日本語が残りません。
#[test]
fn verification_and_simulation_texts_have_no_japanese() {
    assert_none_left(japanese_left(|project, typed, label, found| {
        let mut report = madake_core::verify::verify_project_report(project);
        report.localize(Lang::En);
        collect(found, typed, label, &report);

        for sheet in &project.sheets {
            let mut report = madake_core::device_function::verify_sheet_report_named(project, sheet);
            report.localize(Lang::En);
            collect(found, typed, label, &report);
            for id in sheet.entities.keys() {
                let mut messages = madake_core::terminal_chart::check_terminal_block_in_project(project, *id);
                messages.iter_mut().for_each(|m| m.localize(Lang::En));
                collect(found, typed, label, &messages);
            }
        }

        match madake_core::project_sim::simulate_project(project, None, &Default::default()) {
            Ok(mut result) => {
                result.localize(Lang::En);
                collect(found, typed, label, &result);
            }
            Err(e) => collect(found, typed, label, &e.text().get(Lang::En)),
        }
    }));
}

/// 帳票や図面の本文に残った日本語を1行ずつ集める。
fn collect_lines(found: &mut BTreeSet<String>, typed: &[String], label: &str, text: &str) {
    if !text.chars().any(is_japanese) {
        return;
    }
    // 欄に収まらない文字は「…」で切って書かれるので、先に切れた形を取り除く
    let mut cuts: Vec<String> = typed
        .iter()
        .flat_map(|t| t.char_indices().skip(1).map(|(i, _)| format!("{}…", &t[..i])))
        .collect();
    cuts.sort_by_key(|c| std::cmp::Reverse(c.len()));
    let cut = cuts.iter().fold(text.to_string(), |rest, c| rest.replace(c.as_str(), ""));
    let rest = typed.iter().fold(cut, |rest, t| rest.replace(t.as_str(), ""));
    for line in rest.lines().filter(|l| l.chars().any(is_japanese)) {
        found.insert(format!("{label}: {line}"));
    }
}

/// Reports (CSV and pages), the cover sheet, and the SVG and DXF drawings produced in English contain no Japanese except what the user typed, for the sample drawings and broken copies of them.
/// 英語で出力した帳票 (CSVとページ)、表紙、図面のSVGとDXFには、見本図面とそれを壊した図面のどちらでも、利用者が入力した文字のほかに日本語が残りません。
#[test]
fn reports_and_drawings_have_no_japanese() {
    assert_none_left(japanese_left(|project, typed, label, found| {
        let project = &*project.shown_in(Lang::En);
        for kind in KINDS {
            if let Ok(csv) = report_csv(project, kind, None) {
                collect_lines(found, typed, &format!("{label} {kind:?} csv"), &csv);
            }
            for page in report_pages(project, kind, None).unwrap_or_default() {
                collect_lines(found, typed, &format!("{label} {kind:?} page"), &page);
            }
        }
        collect_lines(found, typed, &format!("{label} cover"), &madake_core::report_sheet::cover_sheet_svg(project));
        for sheet in &project.sheets {
            let symbols = madake_core::symbol::sheet_symbol_defs(sheet);
            if let Some(svg) = madake_core::svg::project_sheet_to_svg(project, sheet.id, &symbols) {
                collect_lines(found, typed, &format!("{label} svg"), &svg);
            }
            if let Some((dxf, _)) = madake_core::dxf::project_sheet_to_dxf(project, sheet.id, &symbols) {
                collect_lines(found, typed, &format!("{label} dxf"), &madake_core::dxf::decode_text(&dxf));
            }
        }
    }));
}

/// On the English report pages no column heading is cut, for every report and the cover, also with the end treatment columns.
/// 英語の帳票のページと表紙では、端末処理の列があるときも、列見出しが省略されません。
#[test]
fn english_headings_are_not_cut() {
    for (name, sample) in samples() {
        let project = with_treatments(&sample);
        let project = &*project.shown_in(Lang::En);
        for kind in KINDS.into_iter().filter(|k| *k != ReportKind::TerminalDiagram && *k != ReportKind::PanelWiring) {
            let Ok(csv) = report_csv(project, kind, None) else { continue };
            let page = report_pages(project, kind, None).unwrap().remove(0);
            // 図面のページは見出しを空白で折り返すので、語ごとにページにあることを確認する
            let head = csv.lines().next().unwrap().trim_start_matches('\u{feff}');
            let headings: Vec<&str> = head.split(',').collect();
            for word in headings.iter().skip(usize::from(kind == ReportKind::TerminalChart)).flat_map(|h| h.split(' ')) {
                let shown = page.lines().any(|l| l.split(['<', '>', ' ']).any(|w| w == word));
                assert!(shown, "{name} {kind:?}: {word}");
            }
        }
        let cover = madake_core::report_sheet::cover_sheet_svg(project);
        assert!(["Sheet name", "Drawing no.", "Title"].iter().all(|h| cover.contains(&format!(">{h}<"))), "{name}");
    }
}

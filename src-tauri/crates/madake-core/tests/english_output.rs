//! 表示言語が英語のとき、Rust が作る文章に日本語が残らないことの仕様テスト。
//! 見本図面 (manual/samples と manual/samples/en) と、それをわざと壊した図面で確認する。

use std::collections::BTreeSet;
use std::path::PathBuf;

use madake_core::{Entity, Lang, Localize, Project};
use serde_json::Value;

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
    ]
}

/// No Japanese is left in verification, terminal check and simulation results asked for in English, for the sample drawings and broken copies of them.
/// 英語で求めた検証、端子台チェック、シミュレーションの結果には、見本図面とそれを壊した図面のどちらでも日本語が残りません。
#[test]
fn verification_and_simulation_texts_have_no_japanese() {
    let mut found = BTreeSet::new();
    for (name, sample) in samples() {
        for (case, project) in broken(&sample) {
            let typed = typed_texts(&project);
            let label = format!("{name} ({case})");

            let mut report = madake_core::verify::verify_project_report(&project);
            report.localize(Lang::En);
            collect(&mut found, &typed, &label, &report);

            for sheet in &project.sheets {
                let mut report = madake_core::device_function::verify_sheet_report_named(&project, sheet);
                report.localize(Lang::En);
                collect(&mut found, &typed, &label, &report);
                for id in sheet.entities.keys() {
                    let mut messages = madake_core::terminal_chart::check_terminal_block_in_project(&project, *id);
                    messages.iter_mut().for_each(|m| m.localize(Lang::En));
                    collect(&mut found, &typed, &label, &messages);
                }
            }

            match madake_core::project_sim::simulate_project(&project, None, &Default::default()) {
                Ok(mut result) => {
                    result.localize(Lang::En);
                    collect(&mut found, &typed, &label, &result);
                }
                Err(e) => collect(&mut found, &typed, &label, &e.text().get(Lang::En)),
            }
        }
    }
    let shown: Vec<&String> = found.iter().take(60).collect();
    assert!(found.is_empty(), "{} texts: {shown:#?}", found.len());
}

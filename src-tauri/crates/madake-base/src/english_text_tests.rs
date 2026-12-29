//! 英語の文章の、単数と複数、画面と同じ用語の仕様テスト。

use super::*;
use crate::cable::test_support::{core, insert, pin_end, run_cable, wire};
use crate::connection::{OrderProblem, ProblemKind};
use crate::geometry::Point;
use crate::model::*;
use crate::verify::verify_project_report;

fn project() -> Project {
    let mut p = Project::new("t");
    p.sheets = vec![Sheet::new("1", PaperSize::A3, Orientation::Landscape)];
    p
}

/// 検証の指摘と計算の前提の、英語の文章。
fn english(p: &Project) -> Vec<String> {
    let mut report = verify_project_report(p);
    report.localize(Lang::En);
    let findings = report.diagnostics.iter().map(|d| d.message.to_string());
    findings.chain(report.assumptions.iter().map(|a| a.to_string())).collect()
}

fn has(p: &Project, text: &str) {
    let all = english(p);
    assert!(all.iter().any(|m| m.contains(text)), "{text}: {all:#?}");
}

/// English findings write one loose wire end as "1 end" and two as "2 ends".
/// 英語の指摘は、つながっていない端が1つなら "1 end"、2つなら "2 ends" と書きます。
#[test]
fn loose_wire_ends_are_counted_in_singular_and_plural() {
    let mut p = project();
    insert(&mut p.sheets[0], Entity::Wire(wire(&[(10.0, 10.0), (30.0, 10.0)])));
    has(&p, "A wire has 2 ends connected to nothing");
    insert(&mut p.sheets[0], Entity::NetLabel(NetLabel { id: uuid::Uuid::new_v4(), at: Point::new(30.0, 10.0), name: "A".into(), rotation: 0, attrs: Default::default() }));
    has(&p, "A wire has 1 end connected to nothing");
}

/// English findings about cable cores use "Core ... is" for one core and "Cores ... are" for several.
/// 英語のケーブルの芯の指摘は、1本なら "Core ... is"、複数なら "Cores ... are" と書きます。
#[test]
fn cable_cores_are_named_in_singular_and_plural() {
    let gone = || pin_end(uuid::Uuid::new_v4(), "1");
    let cable = |cores: &[&str]| {
        let mut p = project();
        let cores = cores.iter().map(|n| core(n, "", gone(), gone())).collect::<Vec<CableCore>>();
        insert(&mut p.sheets[0], run_cable("W1", 0.5, cores));
        p
    };
    has(&cable(&["1"]), "Core 1 of cable W1 is missing a destination");
    has(&cable(&["1", "2"]), "Cores 1, 2 of cable W1 are missing a destination");
    has(&cable(&["1", "1"]), "Core 1 of cable W1 is used in two or more places");
}

/// The English reason for a broken connection order names one terminal or several with the right verb.
/// 接続順を使えない理由の英語は、端子が1つか複数かに合った動詞で書きます。
#[test]
fn order_reasons_agree_with_the_number_of_terminals() {
    let reason = |kind, names: &[&str]| {
        OrderProblem { kind, terminals: names.iter().map(|n| n.to_string()).collect() }.reason().get(Lang::En).to_string()
    };
    assert_eq!(reason(ProblemKind::Added, &["TB1:1"]), "because terminal TB1:1 was added");
    assert_eq!(reason(ProblemKind::Added, &["TB1:1", "TB1:2"]), "because terminals TB1:1, TB1:2 were added");
    assert_eq!(reason(ProblemKind::Removed, &["TB1:1", "TB1:2"]), "because terminals TB1:1, TB1:2 were removed from the net");
}

/// English messages use the words of the English screen, such as "Electrical ratings", "power mark" and "color".
/// 英語の文章は、"Electrical ratings"、"power mark"、"color" など、英語の画面と同じ用語を使います。
#[test]
fn english_messages_use_the_words_of_the_screen() {
    let other_words = ["Electrical properties", "power symbol", "earth symbol", "colour", "part view", "pickup voltage", "terminal block editor", "mating partner"];
    let mut found = Vec::new();
    for entry in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src")).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() || path.to_string_lossy().ends_with("_tests.rs") {
            continue;
        }
        let source = std::fs::read_to_string(&path).unwrap();
        for line in source.split("\nmod tests {").next().unwrap().lines() {
            let message = line.contains("t!(") || line.contains("Text::new(") || line.contains("format!(");
            found.extend(other_words.iter().filter(|w| message && line.contains(**w)).map(|w| format!("{}: {w}", path.display())));
        }
    }
    assert!(found.is_empty(), "{found:#?}");
}

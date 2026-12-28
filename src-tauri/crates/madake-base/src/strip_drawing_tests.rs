use serde_json::{json, Value};
use uuid::Uuid;

use super::{jumper_marks, JumperMark};
use crate::command::{Command, Engine};
use crate::geometry::Point;
use crate::model::{Entity, EntityId, Project, SheetId};
use crate::netlist::extract_netlist_project;

fn run(engine: &mut Engine, command: Value) {
    engine
        .execute(serde_json::from_value(command).unwrap())
        .unwrap();
}

/// 端子台(100,100)。8極の行は y = 82.5 + 5(r-1)、外形の左右の辺は x = 97.5 と 102.5。
fn strip(symbol_id: &str, rotation: u16) -> (Engine, SheetId, EntityId) {
    let mut engine = Engine::new(Project::new("test"));
    let sheet = engine.project().sheets[0].id;
    let id = Uuid::new_v4();
    let symbol: Entity =
        serde_json::from_value(json!({"kind": "symbol", "id": id, "symbol_id": symbol_id,
        "at": {"x": 100.0, "y": 100.0}, "rotation": rotation, "reference": "X1"}))
        .unwrap();
    engine
        .execute(Command::AddEntity {
            sheet_id: sheet,
            entity: symbol,
        })
        .unwrap();
    (engine, sheet, id)
}

fn jumpers(engine: &mut Engine, jumpers: Value) {
    let device = *engine.project().devices.keys().next().unwrap();
    run(
        engine,
        json!({"type": "set_strip_jumpers", "id": device, "jumpers": jumpers}),
    );
}

fn row(pole: usize) -> f64 {
    82.5 + 5.0 * (pole as f64 - 1.0)
}

fn lines(marks: &[JumperMark]) -> Vec<(Point, Point, f64)> {
    marks
        .iter()
        .filter_map(|m| match m {
            JumperMark::Line { from, to, width } => Some((*from, *to, *width)),
            _ => None,
        })
        .collect()
}

fn texts(marks: &[JumperMark]) -> Vec<(Point, String, bool)> {
    marks
        .iter()
        .filter_map(|m| match m {
            JumperMark::Text { at, text, end, .. } => Some((*at, text.clone(), *end)),
            _ => None,
        })
        .collect()
}

fn at(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

/// Adjacent terminals need no extra drawing; the thick bar already shows the jumper.
/// 隣の端子のジャンパは太線で描くので、ほかの図形は足さない。
#[test]
fn adjacent_jumpers_add_nothing() {
    let (mut engine, sheet, _) = strip("terminal_block_8p", 0);
    jumpers(
        &mut engine,
        json!([{"from": "1", "to": "2", "kind": "wire"}]),
    );
    assert_eq!(jumper_marks(engine.project(), sheet), []);
}

/// A jumper between distant terminals of one symbol is a line 1.25 mm outside the internal side with a dot at both ends.
/// 同じシンボルの離れた端子のジャンパは、内部側の外形から1.25mm外の線と両端の黒丸になる。
#[test]
fn distant_jumper_is_a_line_with_dots() {
    let (mut engine, sheet, _) = strip("terminal_block_8p", 0);
    jumpers(&mut engine, json!([{"from": "2", "to": "5"}]));
    let marks = jumper_marks(engine.project(), sheet);
    assert_eq!(lines(&marks), [(at(96.25, row(2)), at(96.25, row(5)), 0.8)]);
    assert!(marks.contains(&JumperMark::Dot {
        at: at(96.25, row(2))
    }));
    assert!(marks.contains(&JumperMark::Dot {
        at: at(96.25, row(5))
    }));
    assert_eq!(marks.len(), 3);
}

/// A wire jumper is thin, and the line is on the right when the internal side is the right.
/// 電線のジャンパは細い線になり、内部側が右なら右に描く。
#[test]
fn wire_jumper_on_the_right() {
    let (mut engine, sheet, _) = strip("terminal_block_8p", 0);
    jumpers(
        &mut engine,
        json!([{"from": "1", "to": "4", "kind": "wire"}]),
    );
    let device = *engine.project().devices.keys().next().unwrap();
    run(
        &mut engine,
        json!({"type": "set_strip_sides", "id": device, "sides": {"internal": "right"}}),
    );
    assert_eq!(
        lines(&jumper_marks(engine.project(), sheet)),
        [(at(103.75, row(1)), at(103.75, row(4)), 0.3)]
    );
}

/// Jumpers whose ranges overlap move 1.25 mm further out; separate ranges share one line.
/// 範囲が重なるジャンパは1.25mmずつ外へずれる。重ならない範囲は同じ位置に描く。
#[test]
fn overlapping_jumpers_move_outward() {
    let (mut engine, sheet, _) = strip("terminal_block_8p", 0);
    jumpers(
        &mut engine,
        json!([{"from": "1", "to": "4"}, {"from": "3", "to": "6"}, {"from": "6", "to": "8"}]),
    );
    let xs: Vec<f64> = lines(&jumper_marks(engine.project(), sheet))
        .iter()
        .map(|l| l.0.x)
        .collect();
    assert_eq!(xs, [96.25, 95.0, 96.25]);
}

/// Terminals on another symbol get a short line and the address of the other end on both sides.
/// 別のシンボルの端子とのジャンパは、両方の端子に短い線と相手先の文字を付ける。
#[test]
fn partner_on_another_symbol_gets_an_address() {
    let (mut engine, sheet, id) = strip("terminal_block_8p", 0);
    jumpers(
        &mut engine,
        json!([{"from": "2", "to": "7", "kind": "wire"}]),
    );
    engine
        .execute(Command::SplitStripSymbol {
            sheet_id: sheet,
            entity_id: id,
            poles: "5-8".into(),
            to_sheet_id: sheet,
            at: at(200.0, 100.0),
        })
        .unwrap();
    let marks = jumper_marks(engine.project(), sheet);
    let zone_of = |p: Point| crate::xref::zone_at(engine.project().sheet(sheet).unwrap(), p);
    let symbol_at: Vec<Point> = engine.project().sheets[0]
        .entities
        .values()
        .filter_map(|e| match e {
            Entity::Symbol(s) if s.id != id => Some(s.at),
            _ => None,
        })
        .collect();
    let expected = format!("X1:7 /1.{}", zone_of(symbol_at[0]));
    let found = texts(&marks);
    assert_eq!(found.len(), 2);
    let here = found
        .iter()
        .find(|t| t.1 == expected)
        .expect("端子2の側の文字");
    assert!(here.2, "内部側が左なら右揃え");
    assert_eq!(lines(&marks).len(), 2);
    assert_eq!(lines(&marks)[0].2, 0.3);
}

/// The other symbol on another sheet is addressed with its sheet number, and each sheet draws only its own end.
/// 別のシートの相手はシート番号で示し、各シートは自分の側だけを描く。
#[test]
fn partner_on_another_sheet() {
    let (mut engine, sheet, id) = strip("terminal_block_8p", 0);
    jumpers(&mut engine, json!([{"from": "4", "to": "5"}]));
    let second = crate::model::Sheet::new(
        "IO",
        crate::model::PaperSize::A3,
        crate::model::Orientation::Landscape,
    );
    let other = second.id;
    engine
        .execute(Command::RestoreSheet {
            index: 1,
            sheet: Box::new(second),
        })
        .unwrap();
    engine
        .execute(Command::SplitStripSymbol {
            sheet_id: sheet,
            entity_id: id,
            poles: "5-8".into(),
            to_sheet_id: other,
            at: at(100.0, 100.0),
        })
        .unwrap();
    let first = texts(&jumper_marks(engine.project(), sheet));
    let second = texts(&jumper_marks(engine.project(), other));
    assert_eq!((first.len(), second.len()), (1, 1));
    assert!(first[0].1.starts_with("X1:5 /2."), "{}", first[0].1);
    assert!(second[0].1.starts_with("X1:4 /1."), "{}", second[0].1);
}

/// Jumpers that connect nothing are not drawn.
/// 何もつながないジャンパは描かない。
#[test]
fn jumpers_that_connect_nothing_are_not_drawn() {
    let (mut engine, sheet, _) = strip("terminal_block_8p", 0);
    jumpers(
        &mut engine,
        json!([{"from": "1", "to": "5", "rejected": true}, {"from": "1", "to": "", "text": "1-99"},
        {"from": "2", "to": "20"}]),
    );
    assert_eq!(jumper_marks(engine.project(), sheet), []);
}

/// Drawing marks never change the netlist.
/// ジャンパの図形を求めても、接続は変わらない。
#[test]
fn drawing_does_not_change_connections() {
    let (mut engine, sheet, _) = strip("terminal_block_8p", 0);
    jumpers(&mut engine, json!([{"from": "2", "to": "5"}]));
    let before = serde_json::to_value(extract_netlist_project(engine.project())).unwrap();
    jumper_marks(engine.project(), sheet);
    assert_eq!(
        serde_json::to_value(extract_netlist_project(engine.project())).unwrap(),
        before
    );
}

/// A rotated symbol draws the line rotated with it.
/// 回転したシンボルでは、線もシンボルと一緒に回る。
#[test]
fn rotated_symbol() {
    let (mut engine, sheet, _) = strip("terminal_block_4p", 180);
    jumpers(&mut engine, json!([{"from": "1", "to": "3"}]));
    let device = *engine.project().devices.keys().next().unwrap();
    run(
        &mut engine,
        json!({"type": "set_strip_sides", "id": device, "sides": {"internal": "left"}}),
    );
    let drawn = lines(&jumper_marks(engine.project(), sheet));
    assert_eq!((drawn[0].0.x, drawn[0].0.y > drawn[0].1.y), (103.75, true));
}

/// The printed sheet (SVG, and PDF made from it) shows the line, the dots and the address.
/// 書き出した図面 (SVGと、そこから作るPDF) に、線と黒丸と相手先の文字が出る。
#[test]
fn svg_draws_the_marks() {
    let (mut engine, sheet, id) = strip("terminal_block_8p", 0);
    jumpers(
        &mut engine,
        json!([{"from": "1", "to": "4", "kind": "wire"}, {"from": "2", "to": "7"}]),
    );
    engine
        .execute(Command::SplitStripSymbol {
            sheet_id: sheet,
            entity_id: id,
            poles: "5-8".into(),
            to_sheet_id: sheet,
            at: at(200.0, 100.0),
        })
        .unwrap();
    let svg = crate::svg::project_sheet_to_svg(
        engine.project(),
        sheet,
        &crate::symbol::builtin_symbols(),
    )
    .unwrap();
    assert!(svg.contains("<circle cx=\"96.250\""), "{svg}");
    assert!(svg.contains(">X1:7 /1."), "{svg}");
    assert!(svg.contains("font-family=\"monospace\""));
}

/// 8極の端子台を置き、端子5から8を (250, 200) のシンボルに分ける。
fn split_strip(rotation: u16, content: Value) -> (Engine, SheetId) {
    let (mut engine, sheet, id) = strip("terminal_block_8p", rotation);
    jumpers(&mut engine, content);
    let command = Command::SplitStripSymbol {
        sheet_id: sheet,
        entity_id: id,
        poles: "5-8".into(),
        to_sheet_id: sheet,
        at: at(250.0, 200.0),
    };
    engine.execute(command).unwrap();
    (engine, sheet)
}

/// Several partners of one terminal are listed on one line, so they never cover the text of the next terminal.
/// 1つの端子に相手が複数あるときは1行に続けて書き、隣の端子の文字に重ねない。
#[test]
fn several_partners_share_one_line() {
    let (engine, sheet) = split_strip(
        0,
        json!([{"from": "2", "to": "5"}, {"from": "2", "to": "6"}, {"from": "1", "to": "7"}]),
    );
    let found = texts(&jumper_marks(engine.project(), sheet));
    let of_two = found.iter().find(|t| t.1.starts_with("X1:5 ")).unwrap();
    assert!(of_two.1.contains(" X1:6 /"), "{}", of_two.1);
    assert_eq!(of_two.0.y, row(2) - 1.0);
    assert_eq!(found.iter().filter(|t| t.2 && t.0.x < 100.0).count(), 2);
}

/// A partner mark is never placed on the line of a jumper that only passes the terminal; at the end of such a line they share the dot.
/// 途中を通るだけのジャンパの線の上には、相手先の黒丸を置かない。線の端の端子では黒丸を共有する。
#[test]
fn partner_dot_stays_off_a_passing_jumper() {
    let (engine, sheet) = split_strip(
        0,
        json!([{"from": "1", "to": "3"}, {"from": "2", "to": "6"}, {"from": "3", "to": "7"}]),
    );
    let marks = jumper_marks(engine.project(), sheet);
    let dots: Vec<Point> = marks
        .iter()
        .filter_map(|m| match m {
            JumperMark::Dot { at } if at.x < 100.0 => Some(*at),
            _ => None,
        })
        .collect();
    assert!(
        dots.contains(&at(95.0, row(2))) && !dots.contains(&at(96.25, row(2))),
        "{dots:?}"
    );
    assert_eq!(
        dots.iter().filter(|p| **p == at(96.25, row(3))).count(),
        2,
        "{dots:?}"
    );
}

/// The address stands above the wire on either side, and runs along the wire when the terminals stand side by side.
/// 相手先の文字は、左右どちらの側でも配線の上に書き、端子が横に並ぶ向きでは配線に沿って書く。
#[test]
fn addresses_follow_the_paper_direction() {
    for (rotation, vertical) in [(0, false), (90, true), (180, false), (270, true)] {
        for side in ["left", "right"] {
            let (mut engine, sheet) = split_strip(rotation, json!([{"from": "2", "to": "6"}]));
            let device = *engine.project().devices.keys().next().unwrap();
            run(
                &mut engine,
                json!({"type": "set_strip_sides", "id": device, "sides": {"internal": side}}),
            );
            for chunk in jumper_marks(engine.project(), sheet).chunks(3) {
                let [JumperMark::Dot { at: dot }, JumperMark::Line { to: tip, .. }, JumperMark::Text {
                    at,
                    end,
                    vertical: v,
                    ..
                }] = chunk
                else {
                    panic!("{chunk:?}")
                };
                assert_eq!(*v, vertical);
                match vertical {
                    true => assert!(
                        tip.x < dot.x && *end == (tip.y > dot.y) && (at.y - dot.y).abs() > 1.0
                    ),
                    false => assert!(tip.y < dot.y && *end == (tip.x < dot.x) && at.y < dot.y),
                }
            }
        }
    }
}

/// A terminal with swapped sides gets its partner's address on its own internal side.
/// 内外を入れ替えた端子の相手先は、その端子の内部側に書く。
#[test]
fn a_swapped_terminal_is_marked_on_its_internal_side() {
    let (mut engine, sheet) = split_strip(0, json!([{"from": "2", "to": "6"}]));
    let device = *engine.project().devices.keys().next().unwrap();
    run(
        &mut engine,
        json!({"type": "set_strip_sides", "id": device, "sides": {"internal": "left", "swapped": ["2"]}}),
    );
    let found = texts(&jumper_marks(engine.project(), sheet));
    assert!(found[0].0.x > 102.5 && !found[0].2, "{found:?}");
    assert!(found[1].0.x < 247.5 && found[1].2, "{found:?}");
}

/// The printed sheet turns the address when the terminals stand side by side.
/// 端子が横に並ぶ向きでは、書き出した図面の相手先の文字も配線に沿って回る。
#[test]
fn svg_turns_the_address() {
    let (engine, sheet) = split_strip(90, json!([{"from": "2", "to": "6"}]));
    let svg = crate::svg::project_sheet_to_svg(
        engine.project(),
        sheet,
        &crate::symbol::builtin_symbols(),
    )
    .unwrap();
    assert_eq!(
        svg.matches("<g transform=\"rotate(270 ").count(),
        2,
        "{svg}"
    );
}

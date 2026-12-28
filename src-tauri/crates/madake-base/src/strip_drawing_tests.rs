use serde_json::{json, Value};
use uuid::Uuid;

use super::{jumper_marks, JumperMark};
use crate::command::{Command, Engine};
use crate::geometry::Point;
use crate::model::{Entity, EntityId, Project, SheetId};
use crate::netlist::extract_netlist_project;

fn run(engine: &mut Engine, command: Value) {
    engine.execute(serde_json::from_value(command).unwrap()).unwrap();
}

/// 端子台(100,100)。8極の行は y = 82.5 + 5(r-1)、外形の左右の辺は x = 97.5 と 102.5。
fn strip(symbol_id: &str, rotation: u16) -> (Engine, SheetId, EntityId) {
    let mut engine = Engine::new(Project::new("test"));
    let sheet = engine.project().sheets[0].id;
    let id = Uuid::new_v4();
    let symbol: Entity = serde_json::from_value(json!({"kind": "symbol", "id": id, "symbol_id": symbol_id,
        "at": {"x": 100.0, "y": 100.0}, "rotation": rotation, "reference": "X1"}))
    .unwrap();
    engine.execute(Command::AddEntity { sheet_id: sheet, entity: symbol }).unwrap();
    (engine, sheet, id)
}

fn jumpers(engine: &mut Engine, jumpers: Value) {
    let device = *engine.project().devices.keys().next().unwrap();
    run(engine, json!({"type": "set_strip_jumpers", "id": device, "jumpers": jumpers}));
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
            JumperMark::Text { at, text, end } => Some((*at, text.clone(), *end)),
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
    jumpers(&mut engine, json!([{"from": "1", "to": "2", "kind": "wire"}]));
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
    assert!(marks.contains(&JumperMark::Dot { at: at(96.25, row(2)) }));
    assert!(marks.contains(&JumperMark::Dot { at: at(96.25, row(5)) }));
    assert_eq!(marks.len(), 3);
}

/// A wire jumper is thin, and the line is on the right when the internal side is the right.
/// 電線のジャンパは細い線になり、内部側が右なら右に描く。
#[test]
fn wire_jumper_on_the_right() {
    let (mut engine, sheet, _) = strip("terminal_block_8p", 0);
    jumpers(&mut engine, json!([{"from": "1", "to": "4", "kind": "wire"}]));
    let device = *engine.project().devices.keys().next().unwrap();
    run(&mut engine, json!({"type": "set_strip_sides", "id": device, "sides": {"internal": "right"}}));
    assert_eq!(lines(&jumper_marks(engine.project(), sheet)), [(at(103.75, row(1)), at(103.75, row(4)), 0.3)]);
}

/// Jumpers whose ranges overlap move 1.25 mm further out; separate ranges share one line.
/// 範囲が重なるジャンパは1.25mmずつ外へずれる。重ならない範囲は同じ位置に描く。
#[test]
fn overlapping_jumpers_move_outward() {
    let (mut engine, sheet, _) = strip("terminal_block_8p", 0);
    jumpers(&mut engine, json!([{"from": "1", "to": "4"}, {"from": "3", "to": "6"}, {"from": "6", "to": "8"}]));
    let xs: Vec<f64> = lines(&jumper_marks(engine.project(), sheet)).iter().map(|l| l.0.x).collect();
    assert_eq!(xs, [96.25, 95.0, 96.25]);
}

/// Terminals on another symbol get a short line and the address of the other end on both sides.
/// 別のシンボルの端子とのジャンパは、両方の端子に短い線と相手先の文字を付ける。
#[test]
fn partner_on_another_symbol_gets_an_address() {
    let (mut engine, sheet, id) = strip("terminal_block_8p", 0);
    jumpers(&mut engine, json!([{"from": "2", "to": "7", "kind": "wire"}]));
    engine
        .execute(Command::SplitStripSymbol { sheet_id: sheet, entity_id: id, poles: "5-8".into(), to_sheet_id: sheet, at: at(200.0, 100.0) })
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
    let here = found.iter().find(|t| t.1 == expected).expect("端子2の側の文字");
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
    let second = crate::model::Sheet::new("IO", crate::model::PaperSize::A3, crate::model::Orientation::Landscape);
    let other = second.id;
    engine.execute(Command::RestoreSheet { index: 1, sheet: Box::new(second) }).unwrap();
    engine
        .execute(Command::SplitStripSymbol { sheet_id: sheet, entity_id: id, poles: "5-8".into(), to_sheet_id: other, at: at(100.0, 100.0) })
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
    jumpers(&mut engine, json!([{"from": "1", "to": "5", "rejected": true}, {"from": "1", "to": "", "text": "1-99"},
        {"from": "2", "to": "20"}]));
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
    assert_eq!(serde_json::to_value(extract_netlist_project(engine.project())).unwrap(), before);
}

/// A rotated symbol draws the line rotated with it.
/// 回転したシンボルでは、線もシンボルと一緒に回る。
#[test]
fn rotated_symbol() {
    let (mut engine, sheet, _) = strip("terminal_block_4p", 180);
    jumpers(&mut engine, json!([{"from": "1", "to": "3"}]));
    let device = *engine.project().devices.keys().next().unwrap();
    run(&mut engine, json!({"type": "set_strip_sides", "id": device, "sides": {"internal": "left"}}));
    let drawn = lines(&jumper_marks(engine.project(), sheet));
    assert_eq!((drawn[0].0.x, drawn[0].0.y > drawn[0].1.y), (103.75, true));
}

/// The printed sheet (SVG, and PDF made from it) shows the line, the dots and the address.
/// 書き出した図面 (SVGと、そこから作るPDF) に、線と黒丸と相手先の文字が出る。
#[test]
fn svg_draws_the_marks() {
    let (mut engine, sheet, id) = strip("terminal_block_8p", 0);
    jumpers(&mut engine, json!([{"from": "1", "to": "4", "kind": "wire"}, {"from": "2", "to": "7"}]));
    engine
        .execute(Command::SplitStripSymbol { sheet_id: sheet, entity_id: id, poles: "5-8".into(), to_sheet_id: sheet, at: at(200.0, 100.0) })
        .unwrap();
    let svg = crate::svg::project_sheet_to_svg(engine.project(), sheet, &crate::symbol::builtin_symbols()).unwrap();
    assert!(svg.contains("<circle cx=\"96.250\""), "{svg}");
    assert!(svg.contains(">X1:7 /1."), "{svg}");
    assert!(svg.contains("font-family=\"monospace\""));
}

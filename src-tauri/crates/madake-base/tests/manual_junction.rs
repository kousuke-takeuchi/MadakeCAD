//! 手作業で置いた接続点とネットラベルが2つのネットをつないだときの、記録済みの内容の扱い。

use madake_base::model::{Entity, Project};
use madake_base::netlist::extract_wire_nets;
use madake_base::symbol::sheet_symbol_defs;
use madake_base::verify::verify_project;
use madake_base::{Command, Engine, SheetId};
use serde_json::{json, Value};
use uuid::Uuid;

fn id(n: u32) -> Uuid {
    format!("00000000-0000-0000-0000-{n:012}").parse().unwrap()
}

fn add(engine: &mut Engine, sheet_id: SheetId, entity: Value) {
    let entity: Entity = serde_json::from_value(entity).unwrap();
    engine.execute(Command::AddEntity { sheet_id, entity }).unwrap();
}

fn wire(n: u32, points: [(f64, f64); 2], net: &str) -> Value {
    json!({"kind": "wire", "id": id(n), "color": "red", "sq": 0.75, "length_m": f64::from(n), "net": net,
        "points": points.map(|(x, y)| json!({"x": x, "y": y}))})
}

fn label(n: u32, x: f64, y: f64, name: &str) -> Value {
    json!({"kind": "net_label", "id": id(n), "at": {"x": x, "y": y}, "name": name, "rotation": 0})
}

/// 線番1と2、長さ1 mと2 mの2本の配線が (50, 50) で交差する。
fn crossing() -> (Engine, SheetId) {
    let mut engine = Engine::new(Project::new("sample"));
    let sheet = engine.project().sheets[0].id;
    add(&mut engine, sheet, wire(1, [(20.0, 50.0), (80.0, 50.0)], "1"));
    add(&mut engine, sheet, wire(2, [(50.0, 20.0), (50.0, 80.0)], "2"));
    (engine, sheet)
}

fn net_count(engine: &Engine) -> usize {
    let sheet = &engine.project().sheets[0];
    extract_wire_nets(sheet, &sheet_symbol_defs(sheet)).len()
}

/// 接続点か同じ名前のラベルでつないだ結果を確かめ、元に戻す。
fn joins_and_undoes(engine: &mut Engine, sheet: SheetId, joint: Value) {
    let before = serde_json::to_value(engine.project()).unwrap();
    assert_eq!(net_count(engine), 2);
    add(engine, sheet, joint);
    assert_eq!(net_count(engine), 1);
    for n in [1, 2] {
        let Entity::Wire(w) = &engine.project().sheets[0].entities[&id(n)] else { panic!() };
        assert_eq!(w.net.as_deref(), Some(n.to_string().as_str()));
        assert_eq!(w.length_m, Some(f64::from(n)));
    }
    assert!(verify_project(engine.project()).iter().any(|d| d.code == "wireno.net_has_two"));
    engine.undo().unwrap();
    assert_eq!(serde_json::to_value(engine.project()).unwrap(), before);
}

/// A junction placed on a crossing joins the two nets without changing the wire numbers or lengths. The check reports the two numbers, and one undo restores the drawing.
/// 交差に接続点を置くと2つのネットがつながる。線番と長さは変わらず、線番が2つあることは検証で分かる。元に戻す1回で図面が元に戻る。
#[test]
fn a_junction_on_a_crossing_keeps_numbers_and_lengths_and_is_undone_at_once() {
    let (mut engine, sheet) = crossing();
    joins_and_undoes(&mut engine, sheet, json!({"kind": "junction", "id": id(9), "at": {"x": 50.0, "y": 50.0}}));
}

/// A net label with a name that is already in use joins the two nets in the same way.
/// すでに使われている名前のネットラベルを置いたときも、同じように2つのネットがつながる。
#[test]
fn a_label_with_a_used_name_keeps_numbers_and_lengths_and_is_undone_at_once() {
    let (mut engine, sheet) = crossing();
    add(&mut engine, sheet, label(8, 20.0, 50.0, "P24"));
    joins_and_undoes(&mut engine, sheet, label(9, 50.0, 20.0, "P24"));
}

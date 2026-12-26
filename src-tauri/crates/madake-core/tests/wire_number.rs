//! 線番の表: 旧ファイルの移行、ネット単位の指定、分割と結合、複製、図面の外から書かれた線番。

use madake_core::command::{Command, EditOrigin, Engine};
use madake_core::io::{load_project, project_text};
use madake_core::model::{Entity, Project, Wire};
use madake_core::wire_number::WireNumberState;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use uuid::Uuid;

/// 形式34 (線番の表が無い) の図面。
const FORMAT34: &str = include_str!("../../madake-base/tests/fixtures/format34-wire-numbers.mdkproj");

fn load(text: &str) -> Project {
    let dir = std::env::temp_dir().join(format!("madake-wire-number-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("drawing.mdkproj");
    std::fs::write(&path, text).unwrap();
    let project = load_project(&path).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    project
}

fn id(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

/// 配線のidごとの (線番の文字, 固定の印)。
fn printed(project: &Project) -> BTreeMap<Uuid, (String, bool)> {
    wires(project).map(|w| (w.id, (w.net.clone().unwrap_or_default(), w.net_fixed))).collect()
}

fn wires(project: &Project) -> impl Iterator<Item = &Wire> {
    project.sheets.iter().flat_map(|s| s.entities.values()).filter_map(|e| match e {
        Entity::Wire(w) => Some(w),
        _ => None,
    })
}

fn wire(project: &Project, n: u128) -> &Wire {
    wires(project).find(|w| w.id == id(n)).unwrap()
}

fn state_of(project: &Project, n: u128) -> Option<WireNumberState> {
    wire(project, n).number.map(|r| project.wire_numbers[&r.id].state)
}

fn command(value: Value) -> Command {
    serde_json::from_value(value).unwrap()
}

fn wire_json(n: u128, from: (f64, f64), to: (f64, f64), net: Option<&str>) -> Value {
    let mut wire = json!({"kind": "wire", "id": id(n), "color": "red", "sq": 0.75, "length_m": null, "part_no": null,
        "points": [{"x": from.0, "y": from.1}, {"x": to.0, "y": to.1}], "net": null});
    if let Some(net) = net {
        wire["net"] = json!(net);
    }
    wire
}

fn codes(engine: &Engine) -> Vec<String> {
    madake_core::verify::verify_project(engine.project())
        .into_iter()
        .map(|d| d.code)
        .filter(|c| c.starts_with("wireno."))
        .collect()
}

/// 端が繋がる2本 (1, 2) と、離れた1本 (3) を持つ図面。
fn engine_with_chain(numbers: [Option<&str>; 3]) -> (Engine, Uuid) {
    let mut engine = Engine::new(Project::new("t"));
    let sheet = engine.project().sheets[0].id;
    let spans = [((20.0, 20.0), (60.0, 20.0)), ((60.0, 20.0), (100.0, 20.0)), ((20.0, 60.0), (60.0, 60.0))];
    for (i, (from, to)) in spans.into_iter().enumerate() {
        let entity = wire_json(i as u128 + 1, from, to, numbers[i]);
        engine.execute(command(json!({"type": "add_entity", "sheet_id": sheet, "entity": entity}))).unwrap();
    }
    (engine, sheet)
}

fn set_number(engine: &mut Engine, anchor: u128, text: &str, state: &str, duplicate: bool) -> madake_core::Result<()> {
    engine
        .execute(command(json!({"type": "set_wire_number", "anchors": [id(anchor)], "text": text,
            "state": state, "allow_duplicate": duplicate})))
        .map(|_| ())
}

/// Opening a drawing made before the wire number table keeps every printed number and fixed mark on every wire, including conflicts, supply names used as numbers and unnumbered wires.
/// 線番の表が無かった形式の図面を開くと、食い違いや電源名の線番、番号の無い配線も含め、すべての配線の線番の文字と固定の印が変わらない。
#[test]
fn migration_keeps_every_printed_number() {
    let before: Value = serde_json::from_str(FORMAT34).unwrap();
    let mut expected = BTreeMap::new();
    for sheet in before["sheets"].as_array().unwrap() {
        for e in sheet["entities"].as_object().unwrap().values().filter(|e| e["kind"] == "wire") {
            let id: Uuid = serde_json::from_value(e["id"].clone()).unwrap();
            let net = e["net"].as_str().unwrap_or_default().to_string();
            expected.insert(id, (net, e["net_fixed"].as_bool().unwrap_or(false)));
        }
    }
    let project = load(FORMAT34);
    let after = printed(&project);
    for (id, (net, fixed)) in &expected {
        assert_eq!(&after[id].0, net, "{id}");
        // 同じネットの固定の番号と同じ文字の配線は、固定になる
        assert!(after[id].1 >= *fixed, "{id}");
    }
    assert_eq!(state_of(&project, 1), Some(WireNumberState::Issued));
    assert_eq!(state_of(&project, 3), Some(WireNumberState::Manual));
    assert_eq!(state_of(&project, 6), None);
}

/// Opening an old drawing whose terminal jumper joins wires numbered 5 and 6 keeps each wire's own number and reports the net with two numbers.
/// 端子の渡りで線番5と6の配線がつながる旧図面を開くと、それぞれの配線の番号は変わらず、1つのネットに2つの番号があると報告する。
#[test]
fn migration_keeps_both_numbers_across_a_jumper() {
    let mut old = Project::new("jumper");
    old.sheets = vec![madake_core::svg::jumpered_numbered_sheet("5", "6")];
    let mut file = serde_json::to_value(&old).unwrap();
    file["format_version"] = json!(34);
    let project = load(&file.to_string());
    assert_eq!(printed(&project), printed(&old));
    assert_eq!(codes(&Engine::new(project)), ["wireno.net_has_two"]);
}

/// A migrated drawing is saved with the table and without per-wire number text, and opening the saved file gives the same drawing.
/// 移行した図面は線番の表を持ち、配線ごとの線番の文字を書かずに保存し、開き直すと同じ図面になる。
#[test]
fn a_saved_drawing_holds_numbers_only_in_the_table() {
    let project = load(FORMAT34);
    let text = project_text(&project).unwrap();
    let saved: Value = serde_json::from_str(&text).unwrap();
    for sheet in saved["sheets"].as_array().unwrap() {
        for e in sheet["entities"].as_object().unwrap().values().filter(|e| e["kind"] == "wire") {
            // 番号の無い配線の空の文字 (旧ファイルの値) はそのまま残る
            assert!(e.get("net").is_none_or(|n| n.is_null() || n == "") && e.get("net_fixed").is_none(), "{e}");
        }
    }
    assert_eq!(serde_json::to_value(load(&text)).unwrap(), serde_json::to_value(&project).unwrap());
}

/// Numbering one wire numbers the whole net, and undo takes the number off the whole net again.
/// 1本の配線に線番を付けるとネット全体に付き、元に戻すとネット全体から消える。
#[test]
fn a_number_belongs_to_the_whole_net() {
    let (mut engine, _) = engine_with_chain([None, None, None]);
    let empty = serde_json::to_value(engine.project()).unwrap();
    set_number(&mut engine, 1, "7", "manual", false).unwrap();
    assert_eq!(printed(engine.project())[&id(2)], ("7".into(), false));
    assert_eq!(printed(engine.project())[&id(3)], (String::new(), false));
    assert_eq!(engine.project().wire_numbers.len(), 1);
    engine.undo().unwrap();
    assert_eq!(serde_json::to_value(engine.project()).unwrap(), empty);
}

/// A number already used on another net is refused unless a duplicate is allowed, and then verification reports it.
/// ほかのネットで使っている線番は、重複を許さない限り断り、許して付けると検証が報告する。
#[test]
fn a_number_used_on_another_net_needs_permission() {
    let (mut engine, _) = engine_with_chain([None, None, None]);
    set_number(&mut engine, 1, "7", "manual", false).unwrap();
    assert!(set_number(&mut engine, 3, "7", "manual", false).is_err());
    assert_eq!(printed(engine.project())[&id(3)].0, "");
    set_number(&mut engine, 3, "7", "issued", true).unwrap();
    assert_eq!(codes(&engine), ["wireno.duplicate_text"]);
}

/// Cutting a numbered net in two keeps the number on both parts and verification reports one number on two nets.
/// 線番のあるネットを2つに分けると両方が番号を持ち続け、検証は1つの線番が2つのネットにあると報告する。
#[test]
fn a_split_net_keeps_the_number_and_is_reported() {
    let (mut engine, sheet) = engine_with_chain([Some("7"), None, None]);
    set_number(&mut engine, 1, "7", "manual", false).unwrap();
    engine
        .execute(command(json!({"type": "move_entities", "sheet_id": sheet, "ids": [id(2)], "dx": 0.0, "dy": 20.0})))
        .unwrap();
    assert_eq!(printed(engine.project())[&id(1)].0, "7");
    assert_eq!(printed(engine.project())[&id(2)].0, "7");
    assert_eq!(codes(&engine), ["wireno.shared_by_nets"]);
}

/// Joining two numbered nets keeps both numbers and verification reports a net with two numbers; deleting one side removes its number from the table, and undo brings it back.
/// 線番のある2つのネットをつなぐと両方の番号が残り、検証は1つのネットに線番が2つあると報告する。片方を消すとその番号は表から消え、元に戻すと戻る。
#[test]
fn a_joined_net_keeps_both_numbers_and_is_reported() {
    let (mut engine, sheet) = engine_with_chain([Some("7"), None, Some("8")]);
    let link = wire_json(4, (20.0, 20.0), (20.0, 60.0), None);
    engine.execute(command(json!({"type": "add_entity", "sheet_id": sheet, "entity": link}))).unwrap();
    assert_eq!(printed(engine.project())[&id(1)].0, "7");
    assert_eq!(printed(engine.project())[&id(3)].0, "8");
    assert!(codes(&engine).contains(&"wireno.net_has_two".to_string()));
    let joined = serde_json::to_value(engine.project()).unwrap();
    engine.execute(command(json!({"type": "delete_entities", "sheet_id": sheet, "ids": [id(3)]}))).unwrap();
    assert_eq!(engine.project().wire_numbers.len(), 1);
    engine.undo().unwrap();
    assert_eq!(serde_json::to_value(engine.project()).unwrap(), joined);
}

/// A wire without its own number shows the net's number in the wire list and in the labels sent to the canvas.
/// 番号を持たない配線は、配線表と画面向けの線番で、ネットの番号を表示する。
#[test]
fn an_unnumbered_wire_shows_the_number_of_its_net() {
    let (engine, sheet) = engine_with_chain([Some("7"), None, None]);
    let rows = madake_core::reports::wire_list_rows(engine.project());
    let sheet = engine.project().sheet(sheet).unwrap();
    let labels = madake_core::number_table::number_labels(sheet, &madake_core::symbol::sheet_symbol_defs(sheet));
    assert_eq!(labels.len(), 1, "{rows:?}");
    assert_eq!(labels[0].wire_ids, [id(1)]);
}

/// A client that writes the number text straight onto a wire entity gets an entry in the table, and an agent's batch of such writes is one undo step.
/// 配線の要素に線番の文字を直接書くクライアントの変更は表に取り込み、エージェントのまとめた編集は1回で元に戻る。
#[test]
fn a_number_written_on_a_wire_goes_into_the_table() {
    let (mut engine, sheet) = engine_with_chain([None, None, None]);
    let before = serde_json::to_value(engine.project()).unwrap();
    let mut entity = serde_json::to_value(&engine.project().sheet(sheet).unwrap().entities[&id(3)]).unwrap();
    entity["net"] = json!("12");
    engine
        .execute_batch(vec![command(json!({"type": "update_entity", "sheet_id": sheet, "entity": entity}))], EditOrigin::Agent)
        .unwrap();
    assert_eq!(state_of(engine.project(), 3), Some(WireNumberState::Manual));
    engine.undo().unwrap();
    assert_eq!(serde_json::to_value(engine.project()).unwrap(), before);
}

/// Duplicating a sheet copies no wire numbers, and the originals stay.
/// シートを複製しても線番は写らず、元の線番は残る。
#[test]
fn a_duplicated_sheet_starts_without_numbers() {
    let (mut engine, sheet) = engine_with_chain([Some("7"), None, None]);
    engine.execute(command(json!({"type": "duplicate_sheet", "sheet_id": sheet}))).unwrap();
    let copy = &engine.project().sheets[1];
    assert!(copy.entities.values().all(|e| !matches!(e, Entity::Wire(w) if w.net.is_some() || w.number.is_some())));
    assert_eq!(engine.project().wire_numbers.len(), 1);
}

/// Pasting a copy of a numbered wire away from its net keeps the number text on the copy and verification reports it.
/// 線番のある配線の写しを離れた場所に貼り付けると、写しは線番の文字を持ち、検証が報告する。
#[test]
fn a_pasted_wire_keeps_the_number_and_is_reported() {
    let (mut engine, sheet) = engine_with_chain([Some("7"), None, None]);
    let mut copy = serde_json::to_value(&engine.project().sheet(sheet).unwrap().entities[&id(1)]).unwrap();
    copy["id"] = json!(id(9));
    copy["points"] = json!([{"x": 20.0, "y": 100.0}, {"x": 60.0, "y": 100.0}]);
    engine.execute(command(json!({"type": "add_entity", "sheet_id": sheet, "entity": copy}))).unwrap();
    assert_eq!(wire(engine.project(), 9).net.as_deref(), Some("7"));
    assert_eq!(codes(&engine), ["wireno.shared_by_nets"]);
}

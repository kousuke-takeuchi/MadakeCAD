//! サーマルリレー (画面47): ヒータ、b接点、a接点が1台になること。

use madake_base::model::{Entity, Project};
use madake_base::{Command, Engine};
use serde_json::json;
use uuid::Uuid;

fn id(n: u32) -> Uuid {
    format!("00000000-0000-0000-0000-{n:012}").parse().unwrap()
}

/// 参照記号F1のシンボルを順に置いた図面。
fn placed(symbols: &[&str]) -> Engine {
    let mut engine = Engine::new(Project::new("thermal"));
    let sheet_id = engine.project().sheets[0].id;
    for (n, symbol_id) in symbols.iter().enumerate() {
        let entity: Entity = serde_json::from_value(json!({"kind": "symbol", "id": id(n as u32 + 1), "symbol_id": symbol_id,
            "at": {"x": 30.0 + 40.0 * n as f64, "y": 50.0}, "reference": "F1", "value": "", "attrs": {}}))
        .unwrap();
        engine.execute(Command::AddEntity { sheet_id, entity }).unwrap();
    }
    engine
}

fn codes(engine: &Engine) -> Vec<String> {
    let project = engine.project();
    madake_base::device_function::verify_sheet_named(project, &project.sheets[0]).into_iter().map(|d| d.code).collect()
}

const THREE: [&str; 3] = ["thermal_overload_3p", "thermal_overload_contact_nc", "thermal_overload_contact_no"];

/// The heater and both contacts of one reference designator are one device in any placing order, with no duplicate or orphan finding and one line in the bill of materials.
/// 同じ参照記号のヒータと2つの接点は、置く順によらず1台です。参照記号の重複もコイルの無い接点も指摘せず、部品表は1行です。
#[test]
fn the_heater_and_its_contacts_are_one_device() {
    for order in [[0, 1, 2], [2, 1, 0], [1, 0, 2]] {
        let engine = placed(&order.map(|i| THREE[i]));
        assert_eq!(engine.project().devices.len(), 1, "{order:?}");
        let found = codes(&engine);
        assert!(found.iter().all(|c| c != "device.tag_duplicate" && c != "erc.orphan_contact"), "{found:?}");
        let rows = madake_base::reports::bom_rows(engine.project());
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert!(rows[0].iter().any(|c| c.contains("サーマルリレー ヒータ")), "{rows:?}");
    }
}

/// A second heater with the same reference designator is refused, and undo after adding the contacts removes them one by one.
/// 同じ参照記号のヒータは2個置けません。接点を置いたあとに取り消すと、1個ずつ取り消せます。
#[test]
fn a_second_heater_is_refused() {
    let mut engine = placed(&["thermal_overload_3p", "thermal_overload_contact_nc"]);
    let sheet_id = engine.project().sheets[0].id;
    let entity: Entity = serde_json::from_value(json!({"kind": "symbol", "id": id(9), "symbol_id": "thermal_overload_3p",
        "at": {"x": 150.0, "y": 50.0}, "reference": "F1", "value": "", "attrs": {}}))
    .unwrap();
    assert!(engine.execute(Command::AddEntity { sheet_id, entity }).is_err());
    engine.undo().unwrap();
    assert_eq!(engine.project().sheets[0].entities.len(), 1);
    assert_eq!(engine.project().devices.len(), 1);
}

/// The heater is shown with the thermal relay as its kind of protective device without anything being typed, and no attribute is written to the drawing.
/// ヒータの保護機器の種類は、入力しなくてもサーマルリレーになります。図面に属性は書き込みません。
#[test]
fn the_kind_of_protective_device_is_the_thermal_relay() {
    let engine = placed(&["thermal_overload_3p"]);
    let project = engine.project();
    let view = madake_base::electrical::view(project, project.sheets[0].id, &[id(1)], &Default::default()).unwrap();
    let field = view.fields.iter().find(|f| f.field == madake_base::electrical_data::Field::ProtectiveKind).unwrap();
    assert_eq!(field.text, "thermal");
}

/// A thermal relay has one break and one make contact, so a second one of the same kind is an error that names it; one of each is no finding.
/// サーマルリレーの接点はb接点とa接点が1個ずつなので、同じ種類の2個目はエラーになります。1個ずつなら指摘はありません。
#[test]
fn a_second_contact_of_one_kind_is_an_error() {
    let over = |symbols: &[&str]| -> Vec<(String, usize)> {
        madake_base::verify::verify_project(placed(symbols).project())
            .into_iter()
            .filter(|d| d.code == "erc.contact_overflow")
            .map(|d| (d.message.to_string(), d.entity_ids.len()))
            .collect()
    };
    assert_eq!(over(&THREE), []);
    let message = "F1: 接点構成「1NO+1NC」の実装数を超えて使っています: b接点 2個 (実装 1個)".to_string();
    assert_eq!(over(&[THREE[0], THREE[1], THREE[1], THREE[2]]), [(message, 2)]);
}

//! FreeCADとの対応付けの鍵 (設計 `2026-12-25-device-model-design.md` の段階6)。部品はデバイスのid、配線は配線のid。

use madake_base::model::{Entity, MechLink, Project};
use madake_base::{Command, Engine, SheetId};
use serde_json::json;
use uuid::Uuid;

fn sym(n: u128, symbol_id: &str, reference: &str, y: f64) -> Entity {
    serde_json::from_value(json!({"kind": "symbol", "id": Uuid::from_u128(n), "symbol_id": symbol_id,
        "at": {"x": 100.0, "y": y}, "reference": reference, "value": ""}))
    .unwrap()
}

/// K1のコイル (1) と接点 (2)、R1 (3)。
fn engine() -> (Engine, SheetId) {
    let mut e = Engine::new(Project::new("mech"));
    let s = e.project().sheets[0].id;
    for entity in [sym(1, "relay_coil", "K1", 20.0), sym(2, "relay_contact_no", "K1", 40.0), sym(3, "resistor", "R1", 60.0)] {
        e.execute(Command::AddEntity { sheet_id: s, entity }).unwrap();
    }
    (e, s)
}

fn device(e: &Engine, n: u128) -> Uuid {
    match &e.project().sheets[0].entities[&Uuid::from_u128(n)] {
        Entity::Symbol(s) => s.device.unwrap(),
        _ => panic!("symbol"),
    }
}

fn link(e: &mut Engine, key: Uuid, object: &str) {
    let link = MechLink {
        entity_id: key,
        fcstd_path: "/tmp/panel.FCStd".into(),
        object_name: object.into(),
        synced_at: String::new(),
        placement: None,
    };
    e.execute(Command::SetMechLink { link }).unwrap();
}

fn links(e: &Engine) -> Vec<(Uuid, String)> {
    e.project().mech_links.iter().map(|l| (l.entity_id, l.object_name.clone())).collect()
}

fn text(e: &Engine) -> String {
    serde_json::to_string(e.project()).unwrap()
}

fn delete(e: &mut Engine, s: SheetId, ids: &[u128]) {
    let ids = ids.iter().map(|n| Uuid::from_u128(*n)).collect();
    e.execute(Command::DeleteEntities { sheet_id: s, ids }).unwrap();
}

/// A link sent with the id of any symbol of a part is stored for the device, so one part is linked once.
/// 部品のどのシンボルのidで対応付けても、デバイスに対して保存するので、1つの部品の対応付けは1つです。
#[test]
fn a_symbol_id_links_the_device() {
    let (mut e, _) = engine();
    link(&mut e, Uuid::from_u128(1), "Relay001");
    let k1 = device(&e, 1);
    assert_eq!(links(&e), [(k1, "Relay001".to_string())]);
    link(&mut e, Uuid::from_u128(2), "Relay002");
    assert_eq!(links(&e), [(k1, "Relay002".to_string())]);
}

/// A link can be removed by the device id or by the id of one of its symbols, and undo brings it back.
/// 対応付けは、デバイスのidでもシンボルのidでも外せて、元に戻すと戻ります。
#[test]
fn a_link_is_removed_by_either_id() {
    for by_symbol in [false, true] {
        let (mut e, _) = engine();
        link(&mut e, Uuid::from_u128(1), "Relay001");
        let before = text(&e);
        let key = if by_symbol { Uuid::from_u128(2) } else { device(&e, 1) };
        e.execute(Command::RemoveMechLink { entity_id: key }).unwrap();
        assert!(links(&e).is_empty());
        e.undo().unwrap();
        assert_eq!(text(&e), before);
    }
}

/// Deleting one symbol of a linked part keeps the link, deleting the whole part removes it, and undo restores it.
/// 対応付けた部品のシンボルを1つ削除しても対応付けは残り、部品をすべて削除すると外れ、元に戻すと戻ります。
#[test]
fn the_link_goes_with_the_device() {
    let (mut e, s) = engine();
    link(&mut e, Uuid::from_u128(1), "Relay001");
    let k1 = device(&e, 1);
    delete(&mut e, s, &[1]);
    assert_eq!(links(&e), [(k1, "Relay001".to_string())]);
    let before = text(&e);
    delete(&mut e, s, &[2]);
    assert!(links(&e).is_empty());
    e.undo().unwrap();
    assert_eq!(text(&e), before);
    e.redo().unwrap();
    assert!(links(&e).is_empty());
}

/// When a linked part is moved to another device, its link moves with it.
/// 対応付けた部品を別のデバイスに移すと、対応付けも移ります。
#[test]
fn the_link_follows_a_symbol_to_its_new_device() {
    let (mut e, s) = engine();
    link(&mut e, Uuid::from_u128(3), "Resistor001");
    let before = text(&e);
    e.execute(Command::MoveToDevice { sheet_id: s, entity_id: Uuid::from_u128(3), reference: "R9".into(), aspects: None }).unwrap();
    assert_eq!(links(&e), [(device(&e, 3), "Resistor001".to_string())]);
    e.undo().unwrap();
    assert_eq!(text(&e), before);
}

/// A file of format 43 moves the links of symbols to their devices, keeps one link per device and tells which were dropped.
/// 形式43の図面はシンボルの対応付けをデバイスの対応付けに変え、デバイスごとに1つだけ残して、外した内容を知らせます。
#[test]
fn a_format_43_file_keys_part_links_by_device() {
    let dir = std::env::temp_dir().join(format!("madake-mech-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("drawing.mdkproj");
    std::fs::write(&path, include_str!("fixtures/before-device-aspects.mdkproj")).unwrap();
    let loaded = madake_base::io::load_project_with_notes(&path).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    let device = Uuid::from_u128(0xD1);
    let wire = Uuid::from_u128(0x10);
    let got: Vec<(Uuid, &str)> =
        loaded.project.mech_links.iter().map(|l| (l.entity_id, l.object_name.as_str())).collect();
    assert_eq!(got, [(device, "Relay001"), (wire, "Route_1")]);
    assert!(loaded.migration_notes.iter().any(|n| n.message.contains("Relay002")), "{:?}", loaded.migration_notes);
}

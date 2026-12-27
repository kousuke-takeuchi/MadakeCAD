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

/// Several links changed by one edit come back in their old order: undo restores the exact list, and redo repeats the edit.
/// 1回の操作で複数の対応付けが外れたり移ったりしても、元に戻すと並び順まで元どおりになり、やり直しもできます。
#[test]
fn many_links_changed_in_one_edit_are_undone_exactly() {
    let (mut e, s) = engine();
    for (n, reference) in [(4, "R2"), (5, "R3"), (6, "R4")] {
        e.execute(Command::AddEntity { sheet_id: s, entity: sym(n, "resistor", reference, 60.0 + n as f64 * 20.0) }).unwrap();
    }
    for n in [3, 1, 4, 5, 6] {
        link(&mut e, Uuid::from_u128(n), &format!("Part{n}"));
    }
    let before = text(&e);
    let ids = [3, 1, 2, 5].map(Uuid::from_u128).to_vec();
    let rename = |n: u128, reference: &str| Command::MoveToDevice {
        sheet_id: s,
        entity_id: Uuid::from_u128(n),
        reference: reference.into(),
        aspects: None,
    };
    let commands = vec![Command::DeleteEntities { sheet_id: s, ids }, rename(4, "R20"), rename(6, "R40")];
    e.execute_batch(commands, madake_base::EditOrigin::User).unwrap();
    assert_eq!(links(&e), [(device(&e, 4), "Part4".to_string()), (device(&e, 6), "Part6".to_string())]);
    let after = text(&e);
    e.undo().unwrap();
    assert_eq!(text(&e), before);
    e.redo().unwrap();
    assert_eq!(text(&e), after);
}

/// Opening a format 43 drawing keeps a link to a deleted symbol and a link to a symbol without a device as they were, and saving over the file leaves a copy of the old version.
/// 形式43の図面を開くと、削除済みのシンボルへの対応付けと、デバイスの無いシンボルの対応付けはそのまま残ります。上書き保存すると、以前の形式のファイルの写しが残ります。
#[test]
fn a_format_43_file_keeps_links_without_a_device_and_leaves_a_copy() {
    let mut file: serde_json::Value = serde_json::from_str(include_str!("fixtures/before-device-aspects.mdkproj")).unwrap();
    let ground = json!({"kind": "symbol", "id": Uuid::from_u128(0x20), "symbol_id": "ground",
        "at": {"x": 50.0, "y": 50.0}, "reference": "", "value": ""});
    file["sheets"][0]["entities"][Uuid::from_u128(0x20).to_string()] = ground;
    let links = file["mech_links"].as_array_mut().unwrap();
    for (n, object) in [(0x20, "Ground001"), (0x99, "Gone001")] {
        links.push(json!({"entity_id": Uuid::from_u128(n), "fcstd_path": "/tmp/panel.FCStd", "object_name": object}));
    }
    let dir = std::env::temp_dir().join(format!("madake-mech-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("drawing.mdkproj");
    let old = serde_json::to_string(&file).unwrap();
    std::fs::write(&path, &old).unwrap();
    let loaded = madake_base::io::load_project_with_notes(&path).unwrap();
    let got: Vec<(Uuid, &str)> = loaded.project.mech_links.iter().map(|l| (l.entity_id, l.object_name.as_str())).collect();
    let id = Uuid::from_u128;
    assert_eq!(got, [(id(0xD1), "Relay001"), (id(0x10), "Route_1"), (id(0x20), "Ground001"), (id(0x99), "Gone001")]);
    madake_base::io::save_project(&path, &loaded.project).unwrap();
    assert_eq!(std::fs::read_to_string(dir.join("drawing.v43.mdkproj.bak")).unwrap(), old);
    std::fs::remove_dir_all(&dir).unwrap();
}

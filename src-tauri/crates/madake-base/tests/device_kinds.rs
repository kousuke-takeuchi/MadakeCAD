//! リレー以外の、複数のシンボルで描くデバイス (電磁接触器、補助接点のある遮断器、接点ブロックのある押しボタン) と、
//! デバイスごとの部品表 (設計 `2026-12-25-device-model-design.md` の段階4)。

use std::collections::BTreeMap;

use madake_base::device::{DeviceKind, DevicePart};
use madake_base::model::{Entity, Project};
use madake_base::{Command, Engine, SheetId};
use serde_json::json;
use uuid::Uuid;

fn sym(n: u128, symbol_id: &str, reference: &str, value: &str, attrs: &[(&str, &str)]) -> Entity {
    let attrs: BTreeMap<&str, &str> = attrs.iter().copied().collect();
    serde_json::from_value(json!({"kind": "symbol", "id": Uuid::from_u128(n), "symbol_id": symbol_id,
        "at": {"x": 100.0, "y": 20.0 * n as f64}, "reference": reference, "value": value, "attrs": attrs}))
    .unwrap()
}

fn engine() -> (Engine, SheetId) {
    let engine = Engine::new(Project::new("kinds"));
    let sheet = engine.project().sheets[0].id;
    (engine, sheet)
}

fn add(e: &mut Engine, sheet_id: SheetId, entity: Entity) -> madake_base::Result<()> {
    e.execute(Command::AddEntity { sheet_id, entity }).map(|_| ())
}

/// 部品の行の (参照記号, 型番, 数量)。
fn bom(e: &Engine) -> Vec<(String, String, String)> {
    madake_base::reports::bom_rows(e.project()).into_iter().map(|r| (r[1].clone(), r[2].clone(), r[4].clone())).collect()
}

fn row(reference: &str, part: &str, quantity: &str) -> (String, String, String) {
    (reference.into(), part.into(), quantity.into())
}

fn codes(e: &Engine) -> Vec<String> {
    madake_base::verify::verify_project(e.project()).into_iter().map(|d| d.code).collect()
}

/// A contactor with its main contacts, coil and auxiliary contact is one device and one unit in the bill of materials.
/// 電磁接触器の主接点、コイル、補助接点は1つのデバイスで、部品表では1台です。
#[test]
fn a_contactor_is_one_device() {
    let (mut e, s) = engine();
    add(&mut e, s, sym(1, "relay_coil", "K1", "DEMO-MC", &[])).unwrap();
    add(&mut e, s, sym(2, "contactor_3p", "K1", "DEMO-MC", &[])).unwrap();
    add(&mut e, s, sym(3, "relay_contact_no", "K1", "", &[])).unwrap();
    assert_eq!(e.project().devices.len(), 1);
    assert_eq!(e.project().devices.values().next().unwrap().kind, DeviceKind::Contactor);
    assert_eq!(bom(&e), [row("K1", "DEMO-MC", "1")]);
    assert!(!codes(&e).contains(&"device.tag_duplicate".to_string()));
}

/// A circuit breaker and its auxiliary contact are one device, and the contact needs no coil.
/// 遮断器と補助接点は1つのデバイスで、補助接点にコイルは必要ありません。
#[test]
fn a_breaker_with_an_auxiliary_contact_is_one_device() {
    let (mut e, s) = engine();
    add(&mut e, s, sym(1, "breaker_3p", "Q1", "DEMO-CB", &[])).unwrap();
    add(&mut e, s, sym(2, "relay_contact_no", "Q1", "", &[])).unwrap();
    assert_eq!(e.project().devices.len(), 1);
    assert_eq!(e.project().devices.values().next().unwrap().kind, DeviceKind::Breaker);
    assert_eq!(bom(&e), [row("Q1", "DEMO-CB", "1")]);
    assert!(!codes(&e).contains(&"erc.orphan_contact".to_string()));
    assert!(add(&mut e, s, sym(3, "relay_coil", "Q1", "", &[])).is_err(), "遮断器にコイルは足せない");
}

/// Push button symbols form one device when one of them carries a contact configuration, and are refused otherwise.
/// 押しボタンのシンボルは、接点構成のある部品なら1つのデバイスになり、接点構成が無ければ同じ参照記号を断ります。
#[test]
fn a_push_button_with_contact_blocks_is_one_device() {
    let (mut e, s) = engine();
    add(&mut e, s, sym(1, "pushbutton_no", "PB1", "DEMO-PB", &[("contact_config", "1NO+1NC")])).unwrap();
    add(&mut e, s, sym(2, "pushbutton_nc", "PB1", "", &[])).unwrap();
    assert_eq!(e.project().devices.len(), 1);
    assert_eq!(bom(&e), [row("PB1", "DEMO-PB", "1")]);
    assert!(!codes(&e).contains(&"device.tag_duplicate".to_string()));
    add(&mut e, s, sym(3, "pushbutton_no", "PB2", "DEMO-PB", &[])).unwrap();
    assert!(add(&mut e, s, sym(4, "pushbutton_nc", "PB2", "", &[])).is_err());
}

/// The bill of materials lists every part of a device with its quantity.
/// 部品表は、デバイスを構成する部品を、数量と合わせてすべて表示します。
#[test]
fn every_part_of_a_device_is_listed() {
    let (mut e, s) = engine();
    add(&mut e, s, sym(1, "relay_coil", "K1", "DEMO-RLY", &[])).unwrap();
    let id = *e.project().devices.keys().next().unwrap();
    let parts = vec![
        DevicePart { part_no: "DEMO-RLY".into(), quantity: 1 },
        DevicePart { part_no: "DEMO-SOCKET".into(), quantity: 2 },
    ];
    e.execute(Command::UpdateDevice { id, tag: None, parts: Some(parts), description: None, attrs: None, tag_fixed: None })
        .unwrap();
    assert_eq!(bom(&e), [row("K1", "DEMO-RLY", "1"), row("K1", "DEMO-SOCKET", "2")]);
}

/// In an old file with two coils of one reference, the bill of materials counts two relays.
/// 旧形式の図面で同じ参照記号のコイルが2個あれば、部品表はリレーを2台と数えます。
#[test]
fn two_relays_with_one_reference_are_two_units() {
    let mut project = Project::new("old");
    for n in [1, 2] {
        let e = sym(n, "relay_coil", "K1", "DEMO-RLY", &[]);
        project.sheets[0].entities.insert(e.id(), e);
    }
    project.format_version = madake_base::device::DEVICE_TABLE_FORMAT - 1;
    madake_base::io::migrate(&mut project).unwrap();
    assert_eq!(bom(&Engine::new(project)), [row("K1, K1", "DEMO-RLY", "2")]);
}

/// Opening an old file joins a contactor's coil and main contacts into one device.
/// 旧形式の図面を開くと、電磁接触器のコイルと主接点は1つのデバイスになります。
#[test]
fn an_old_contactor_becomes_one_device() {
    let mut project = Project::new("old");
    for (n, symbol) in [(1, "relay_coil"), (2, "contactor_3p")] {
        let e = sym(n, symbol, "K1", "", &[]);
        project.sheets[0].entities.insert(e.id(), e);
    }
    project.format_version = madake_base::device::DEVICE_TABLE_FORMAT - 1;
    madake_base::io::migrate(&mut project).unwrap();
    assert_eq!(Engine::new(project).project().devices.len(), 1);
}

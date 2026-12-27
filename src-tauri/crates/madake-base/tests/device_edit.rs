//! 参照記号の変更・振り直し・移し替え (設計 `2026-12-25-device-model-design.md` の段階2)。

use std::collections::BTreeMap;

use madake_base::device::{DeviceId, DevicePart, DeviceTag};
use madake_base::device_edit::{renumber_plan, RenumberScope, RenumberState};
use madake_base::model::{Entity, PlcAssignment, Project, SimCase, SymbolInstance};
use madake_base::{Command, EditOrigin, Engine, SheetId};
use serde_json::json;
use uuid::Uuid;

fn entity(value: serde_json::Value) -> Entity {
    serde_json::from_value(value).unwrap()
}

fn sym(n: u128, symbol_id: &str, reference: &str, value: &str, y: f64, attrs: &[(&str, &str)]) -> Entity {
    let attrs: BTreeMap<&str, &str> = attrs.iter().copied().collect();
    entity(json!({"kind": "symbol", "id": Uuid::from_u128(n), "symbol_id": symbol_id,
        "at": {"x": 100.0, "y": y}, "reference": reference, "value": value, "attrs": attrs}))
}

fn engine() -> (Engine, SheetId) {
    let engine = Engine::new(Project::new("tags"));
    let sheet = engine.project().sheets[0].id;
    (engine, sheet)
}

fn add(e: &mut Engine, sheet_id: SheetId, entity: Entity) {
    e.execute(Command::AddEntity { sheet_id, entity }).unwrap();
}

fn add_sheet(e: &mut Engine, id: Uuid) {
    e.execute(serde_json::from_value(json!({"type": "add_sheet", "name": "2", "id": id, "size": "A3", "orientation": "Landscape"})).unwrap()).unwrap();
}

/// コイル1・a接点2 (K1、1枚目)、コイル11・a接点12 (K2)。接点構成はK1が2a、K2が1a。
fn relays() -> (Engine, SheetId) {
    let (mut e, s) = engine();
    add(&mut e, s, sym(1, "relay_coil", "K1", "DEMO-2A", 20.0, &[("contact_config", "2NO")]));
    add(&mut e, s, sym(2, "relay_contact_no", "K1", "DEMO-2A", 40.0, &[]));
    add(&mut e, s, sym(3, "relay_contact_no", "K1", "", 60.0, &[]));
    add(&mut e, s, sym(11, "relay_coil", "K2", "DEMO-1A", 80.0, &[("contact_config", "1NO")]));
    add(&mut e, s, sym(12, "relay_contact_no", "K2", "", 100.0, &[]));
    (e, s)
}

fn get(e: &Engine, n: u128) -> SymbolInstance {
    e.project()
        .sheets
        .iter()
        .find_map(|s| match s.entities.get(&Uuid::from_u128(n)) {
            Some(Entity::Symbol(s)) => Some(s.clone()),
            _ => None,
        })
        .expect("symbol")
}

fn device(e: &Engine, n: u128) -> DeviceId {
    get(e, n).device.expect("device")
}

fn refs(e: &Engine, ids: &[u128]) -> Vec<String> {
    ids.iter().map(|n| get(e, *n).reference).collect()
}

fn text(e: &Engine) -> String {
    serde_json::to_string(e.project()).unwrap()
}

fn rename(id: DeviceId, product: &str) -> Command {
    let tag = DeviceTag { product: product.into(), ..Default::default() };
    Command::UpdateDevice { id, tag: Some(tag), parts: None, description: None, attrs: None, tag_fixed: None }
}

fn fix(id: DeviceId) -> Command {
    Command::UpdateDevice { id, tag: None, parts: None, description: None, attrs: None, tag_fixed: Some(true) }
}

fn undo_redo_is_exact(e: &mut Engine, before: &str) {
    let after = text(e);
    e.undo().unwrap();
    assert_eq!(text(e), before, "undo");
    e.redo().unwrap();
    assert_eq!(text(e), after, "redo");
}

fn move_to(sheet_id: SheetId, n: u128, reference: &str) -> Command {
    Command::MoveToDevice { sheet_id, entity_id: Uuid::from_u128(n), reference: reference.into(), aspects: None }
}

/// Renaming a device rewrites the reference of all its symbols on every sheet in one step that undo restores.
/// デバイスの参照記号を変えると、全シートのシンボルの参照記号が1回の操作で変わり、元に戻すと元の内容になります。
#[test]
fn renaming_a_device_rewrites_every_symbol() {
    let (mut e, s) = relays();
    let second = Uuid::from_u128(0xAA);
    add_sheet(&mut e, second);
    add(&mut e, second, sym(4, "relay_contact_no", "K1", "", 40.0, &[]));
    let before = text(&e);
    let id = device(&e, 1);
    e.execute(rename(id, "K10")).unwrap();
    assert_eq!(refs(&e, &[1, 2, 3, 4]), ["K10"; 4]);
    assert_eq!(e.project().devices[&id].tag.product, "K10");
    assert_eq!(device(&e, 4), id);
    assert_eq!(e.project().sheets[0].id, s);
    undo_redo_is_exact(&mut e, &before);
}

/// A rename also updates the footprint, the PLC rows, the mating reference and the study cases that name the device.
/// 参照記号の変更は、盤の部品、PLC割付、嵌合相手、計算ケースの指定にも反映します。
#[test]
fn a_rename_follows_the_references_elsewhere() {
    let (mut e, s) = relays();
    add(&mut e, s, entity(json!({"kind": "footprint", "id": Uuid::from_u128(50), "at": {"x": 10.0, "y": 10.0},
        "w": 20.0, "h": 40.0, "reference": "K1"})));
    add(&mut e, s, sym(20, "connector_plug", "CN1", "", 120.0, &[("mates_with", "K1")]));
    let row = PlcAssignment { id: Uuid::from_u128(60), module_ref: "K1".into(), ..serde_json::from_value(json!({"id": Uuid::from_u128(60)})).unwrap() };
    e.execute(Command::SetPlcAssignments { assignments: vec![row] }).unwrap();
    let case: SimCase = serde_json::from_value(json!({"id": Uuid::from_u128(61), "name": "case",
        "open_switches": ["K1"], "operated": ["K1"], "overrides": {"K1": {"current_a": "2"}}})).unwrap();
    e.execute(Command::SetSimCase { case, at: None }).unwrap();
    let before = text(&e);
    e.execute(rename(device(&e, 1), "K10")).unwrap();
    let Entity::Footprint(f) = &e.project().sheets[0].entities[&Uuid::from_u128(50)] else { panic!() };
    assert_eq!(f.reference, "K10");
    assert_eq!(e.project().plc_assignments[0].module_ref, "K10");
    assert_eq!(get(&e, 20).attrs["mates_with"], "K10");
    let case = &e.project().sim_cases[0];
    assert_eq!((case.open_switches[0].as_str(), case.operated[0].as_str()), ("K10", "K10"));
    assert!(case.overrides.contains_key("K10"));
    undo_redo_is_exact(&mut e, &before);
}

/// A reference that another device uses is refused, and nothing changes.
/// ほかのデバイスが使う参照記号への変更は断り、何も変えません。
#[test]
fn a_used_reference_is_refused() {
    let (mut e, _) = relays();
    let before = text(&e);
    let refused = e.execute(rename(device(&e, 1), "K2")).unwrap_err();
    assert!(refused.to_string().contains("K2 は別のデバイスで使用しています"), "{refused}");
    assert_eq!(text(&e), before);
}

/// An empty reference is refused.
/// 参照記号を空にする変更は断ります。
#[test]
fn an_empty_reference_is_refused() {
    let (mut e, _) = relays();
    let before = text(&e);
    assert!(e.execute(rename(device(&e, 1), "  ")).is_err());
    assert_eq!(text(&e), before);
}

/// Changing the part number writes the new one on the symbols that carried a part number.
/// 型番を変えると、型番を持っていたシンボルの値が新しい型番になります。
#[test]
fn a_new_part_number_is_written_on_the_symbols() {
    let (mut e, _) = relays();
    let id = device(&e, 1);
    let before = text(&e);
    let parts = vec![DevicePart { part_no: "DEMO-NEW".into(), quantity: 1 }];
    e.execute(Command::UpdateDevice { id, tag: None, parts: Some(parts), description: None, attrs: None, tag_fixed: None })
        .unwrap();
    assert_eq!([get(&e, 1).value, get(&e, 2).value, get(&e, 3).value], ["DEMO-NEW", "DEMO-NEW", ""]);
    assert_eq!(e.project().devices[&id].parts[0].part_no, "DEMO-NEW");
    undo_redo_is_exact(&mut e, &before);
}

/// Only this symbol moves to another device: it takes a free contact and the part of that device.
/// このシンボルだけを別のデバイスへ移すと、空いた接点と移った先の型番になり、ほかのシンボルは変わりません。
#[test]
fn a_contact_moves_to_another_device() {
    let (mut e, s) = relays();
    e.execute(Command::DeleteEntities { sheet_id: s, ids: vec![Uuid::from_u128(12)] }).unwrap();
    let before = text(&e);
    e.execute(move_to(s, 2, "K2")).unwrap();
    assert_eq!(refs(&e, &[1, 2, 3]), ["K1", "K2", "K1"]);
    assert_eq!(device(&e, 2), device(&e, 11));
    assert_eq!(get(&e, 2).value, "DEMO-1A");
    assert_eq!(get(&e, 2).function.as_deref(), Some("13-14"));
    undo_redo_is_exact(&mut e, &before);
}

/// A device with no free contact of the kind refuses the symbol.
/// 移った先に空いた接点が無いときは断り、何も変えません。
#[test]
fn a_full_device_refuses_the_contact() {
    let (mut e, s) = relays();
    let before = text(&e);
    let refused = e.execute(move_to(s, 2, "K2")).unwrap_err();
    assert!(refused.to_string().contains("K2 には空いている a 接点がありません"), "{refused}");
    assert_eq!(text(&e), before);
}

/// Moving a symbol to an unused reference makes a new device.
/// 使っていない参照記号へ移すと、新しいデバイスになります。
#[test]
fn moving_to_an_unused_reference_makes_a_device() {
    let (mut e, s) = relays();
    e.execute(move_to(s, 2, "K9")).unwrap();
    assert_ne!(device(&e, 2), device(&e, 1));
    assert_eq!(e.project().devices[&device(&e, 2)].tag.product, "K9");
}

/// A part that cannot share a device cannot be moved onto a used reference.
/// 1つのデバイスを分け合えない部品は、使用中の参照記号へ移せません。
#[test]
fn a_part_cannot_move_onto_an_unrelated_device() {
    let (mut e, s) = relays();
    add(&mut e, s, sym(30, "resistor", "R1", "1k", 120.0, &[]));
    let before = text(&e);
    assert!(e.execute(move_to(s, 30, "K1")).is_err());
    assert_eq!(text(&e), before);
}

/// A symbol placed without a reference gets the next number of its prefix over the whole project.
/// 参照記号の無いシンボルを置くと、プロジェクト全体で次の番号が付きます。
#[test]
fn a_symbol_without_a_reference_is_numbered_over_the_project() {
    let (mut e, s) = relays();
    let second = Uuid::from_u128(0xAA);
    add_sheet(&mut e, second);
    add(&mut e, s, sym(30, "resistor", "R4", "", 120.0, &[]));
    let commands = vec![
        Command::AddEntity { sheet_id: second, entity: sym(31, "resistor", "", "", 40.0, &[]) },
        Command::AddEntity { sheet_id: second, entity: sym(32, "resistor", "", "", 60.0, &[]) },
    ];
    e.execute_batch(commands, EditOrigin::User).unwrap();
    assert_eq!(refs(&e, &[31, 32]), ["R5", "R6"]);
    let before = text(&e);
    add(&mut e, second, sym(33, "relay_coil", "", "", 80.0, &[]));
    assert_eq!(get(&e, 33).reference, "K3");
    undo_redo_is_exact(&mut e, &before);
}

/// 抵抗R7 (上)、R3 (下)、確定したR1 (一番下)。
fn resistors() -> (Engine, SheetId) {
    let (mut e, s) = engine();
    add(&mut e, s, sym(1, "resistor", "R7", "1k", 20.0, &[]));
    add(&mut e, s, sym(2, "resistor", "R3", "2k", 60.0, &[]));
    add(&mut e, s, sym(3, "resistor", "R1", "3k", 100.0, &[]));
    e.execute(fix(device(&e, 3))).unwrap();
    (e, s)
}

fn renumber(scope: RenumberScope, start: u32, overrides: BTreeMap<DeviceId, String>) -> Command {
    Command::RenumberDevices { scope, start, overrides }
}

/// Renumbering follows the reading order, keeps fixed references and does not reuse their numbers; undo restores all.
/// 振り直しは上から下の順に番号を付け、確定した参照記号とその番号は使いません。元に戻すと全部戻ります。
#[test]
fn renumbering_skips_fixed_references() {
    let (mut e, _) = resistors();
    let before = text(&e);
    e.execute(renumber(RenumberScope::Project, 1, BTreeMap::new())).unwrap();
    assert_eq!(refs(&e, &[1, 2, 3]), ["R2", "R3", "R1"]);
    undo_redo_is_exact(&mut e, &before);
}

/// Two devices can swap their references in one renumbering.
/// 振り直しでは、2つのデバイスの参照記号を入れ替えられます。
#[test]
fn renumbering_can_swap_references() {
    let (mut e, _) = resistors();
    let overrides = BTreeMap::from([(device(&e, 1), "R3".to_string()), (device(&e, 2), "R7".to_string())]);
    let before = text(&e);
    e.execute(renumber(RenumberScope::Project, 1, overrides)).unwrap();
    assert_eq!(refs(&e, &[1, 2]), ["R3", "R7"]);
    undo_redo_is_exact(&mut e, &before);
}

/// The preview marks a new reference that collides with a fixed one or with another row, and the command refuses it.
/// 一覧は、確定した参照記号や別の行と重なる変更後を示し、そのままでは実行できません。
#[test]
fn a_colliding_override_is_marked_and_refused() {
    let (mut e, _) = resistors();
    let fixed = BTreeMap::from([(device(&e, 1), "R1".to_string())]);
    let rows = renumber_plan(e.project(), &RenumberScope::Project, 1, &fixed);
    assert_eq!(rows[0].state, RenumberState::FixedConflict);
    let twice = BTreeMap::from([(device(&e, 1), "R9".to_string()), (device(&e, 2), "R9".to_string())]);
    let rows = renumber_plan(e.project(), &RenumberScope::Project, 1, &twice);
    assert_eq!([rows[0].state, rows[1].state], [RenumberState::Duplicate; 2]);
    let before = text(&e);
    assert!(e.execute(renumber(RenumberScope::Project, 1, fixed)).is_err());
    assert_eq!(text(&e), before);
}

/// Renumbering only the selected parts leaves the others and does not take their numbers.
/// 選んだ部品だけを振り直すと、ほかの部品は変わらず、その番号は使いません。
#[test]
fn renumbering_a_selection_avoids_the_other_numbers() {
    let (mut e, s) = resistors();
    let scope = RenumberScope::Selection { sheet_id: s, entity_ids: vec![Uuid::from_u128(1)] };
    e.execute(renumber(scope, 1, BTreeMap::new())).unwrap();
    assert_eq!(refs(&e, &[1, 2, 3]), ["R2", "R3", "R1"]);
}

/// The preview of an empty scope has no rows.
/// 対象のシートに部品が無ければ、一覧は空です。
#[test]
fn a_sheet_without_parts_has_no_rows() {
    let (e, _) = resistors();
    let rows = renumber_plan(e.project(), &RenumberScope::Sheet { sheet_id: Uuid::from_u128(9) }, 1, &BTreeMap::new());
    assert!(rows.is_empty());
}

/// An old file with two devices of one reference opens unchanged, reports device.tag_duplicate, and either one can be renamed.
/// 参照記号が重複した旧形式の図面は変えずに開き、検証で device.tag_duplicate を示し、どちらかを改名できます。
#[test]
fn an_old_duplicate_is_reported_and_can_be_renamed() {
    let mut project = Project::new("old");
    for n in [1, 2] {
        let e = sym(n, "pushbutton_no", "PB1", "", 20.0 * n as f64, &[]);
        project.sheets[0].entities.insert(e.id(), e);
    }
    project.format_version = madake_base::device::DEVICE_TABLE_FORMAT - 1;
    madake_base::io::migrate(&mut project).unwrap();
    let mut e = Engine::new(project);
    assert_eq!(refs(&e, &[1, 2]), ["PB1", "PB1"]);
    let found = madake_base::verify::verify_project(e.project());
    let duplicate = found.iter().find(|d| d.code == "device.tag_duplicate").expect("指摘");
    assert_eq!(duplicate.message, "PB1 を2つのデバイスで使用しています");
    assert_eq!(duplicate.entity_ids.len(), 2);
    let sheet_id = e.project().sheets[0].id;
    let mut moved = get(&e, 1);
    moved.at.x += 10.0;
    e.execute(Command::UpdateEntity { sheet_id, entity: Entity::Symbol(moved) }).unwrap();
    e.execute(rename(device(&e, 2), "PB2")).unwrap();
    assert_eq!(refs(&e, &[1, 2]), ["PB1", "PB2"]);
    assert!(!madake_base::verify::verify_project(e.project()).iter().any(|d| d.code == "device.tag_duplicate"));
}

/// Undoing an agent turn brings a renamed device back to its old reference.
/// エージェントの変更をまとめて戻すと、改名したデバイスは元の参照記号に戻ります。
#[test]
fn reverting_a_turn_restores_the_reference() {
    let (mut e, _) = relays();
    let start = e.undo_depth();
    let cmd = rename(device(&e, 1), "K7");
    e.execute_as(cmd, EditOrigin::Agent).unwrap();
    e.revert_range(start, e.undo_depth(), EditOrigin::Agent).unwrap();
    assert_eq!(refs(&e, &[1, 2, 3]), ["K1"; 3]);
}

/// A symbol without a reference does not take a number that a later command of the same edit gives.
/// 参照記号の無いシンボルに付ける番号は、同じ編集の後ろのコマンドが指定する参照記号とも重なりません。
#[test]
fn a_new_number_avoids_the_references_of_the_same_edit() {
    let (mut e, s) = engine();
    let commands = vec![
        Command::AddEntity { sheet_id: s, entity: sym(1, "resistor", "", "", 40.0, &[]) },
        Command::AddEntity { sheet_id: s, entity: sym(2, "resistor", "R1", "", 60.0, &[]) },
    ];
    e.execute_batch(commands, EditOrigin::User).unwrap();
    assert_eq!(refs(&e, &[1, 2]), ["R2", "R1"]);
}

/// Symbols placed without a reference on a comparison sheet get different numbers.
/// 比較用のシートに参照記号の無いシンボルを続けて置くと、別々の番号が付きます。
#[test]
fn numbers_on_a_comparison_sheet_do_not_repeat() {
    let (mut e, s) = engine();
    add(&mut e, s, sym(1, "resistor", "R1", "", 40.0, &[]));
    let (commands, run) = madake_base::variants::start_commands(&e.project().sheets[0].clone(), 1, 1).unwrap();
    e.execute_batch(commands, EditOrigin::User).unwrap();
    let copy = run.variants[0].sheet_id;
    add(&mut e, copy, sym(2, "resistor", "", "", 60.0, &[]));
    add(&mut e, copy, sym(3, "resistor", "", "", 80.0, &[]));
    assert_eq!(refs(&e, &[2, 3]), ["R2", "R3"]);
}

/// A copied sheet gives a reference without a number and a numbered one of the same letters different references.
/// シートを複製すると、番号の無い参照記号と、同じ文字で始まる番号付きの参照記号の写しは、別々の参照記号になります。
#[test]
fn a_copied_sheet_keeps_bare_and_numbered_references_apart() {
    let (mut e, s) = engine();
    add(&mut e, s, sym(1, "resistor", "RA", "", 40.0, &[]));
    add(&mut e, s, sym(2, "resistor", "RA2", "", 60.0, &[]));
    e.execute(Command::DuplicateSheet { sheet_id: s, name: None }).unwrap();
    let copies: std::collections::BTreeSet<String> = e.project().sheets[1]
        .entities
        .values()
        .filter_map(|e| match e {
            Entity::Symbol(s) => Some(s.reference.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(copies.into_iter().collect::<Vec<_>>(), ["RA3", "RA4"]);
}

/// Changing the part number of a mated connector keeps the different part number of the other half.
/// 嵌合するコネクタの型番を変えても、相手側の別の型番は変わりません。
#[test]
fn a_new_part_number_keeps_a_different_value() {
    let (mut e, s) = engine();
    add(&mut e, s, sym(1, "connector_plug", "J1", "DEMO-P", 20.0, &[]));
    add(&mut e, s, sym(2, "connector_socket", "J1", "DEMO-S", 40.0, &[]));
    let id = device(&e, 1);
    let before = text(&e);
    let parts = vec![DevicePart { part_no: "DEMO-P2".into(), quantity: 1 }];
    e.execute(Command::UpdateDevice { id, tag: None, parts: Some(parts), description: None, attrs: None, tag_fixed: None })
        .unwrap();
    assert_eq!([get(&e, 1).value, get(&e, 2).value], ["DEMO-P2", "DEMO-S"]);
    undo_redo_is_exact(&mut e, &before);
}

/// A contact that moves to a device without a part number does not bring the part number of its old device.
/// 型番の無いデバイスへ接点を移しても、元のデバイスの型番は持ち込みません。
#[test]
fn a_moved_contact_leaves_the_old_part_number() {
    let (mut e, s) = relays();
    add(&mut e, s, sym(20, "relay_coil", "K3", "", 120.0, &[]));
    let before = text(&e);
    e.execute(move_to(s, 2, "K3")).unwrap();
    assert_eq!(get(&e, 2).value, "");
    assert!(e.project().devices[&device(&e, 20)].parts.is_empty());
    undo_redo_is_exact(&mut e, &before);
}

/// An agent turn is not reverted when a later edit gave the old reference to another device.
/// 後の編集が元の参照記号を別のデバイスに使っていれば、エージェントの変更は戻さず、何も変えません。
#[test]
fn a_turn_is_not_reverted_onto_a_used_reference() {
    let (mut e, s) = relays();
    let start = e.undo_depth();
    let cmd = rename(device(&e, 1), "K7");
    e.execute_as(cmd, EditOrigin::Agent).unwrap();
    let end = e.undo_depth();
    add(&mut e, s, sym(20, "relay_coil", "K1", "", 120.0, &[]));
    let before = text(&e);
    let refused = e.revert_range(start, end, EditOrigin::Agent).unwrap_err();
    assert!(refused.to_string().contains("K1 は別のデバイスで使用しています"), "{refused}");
    assert_eq!(text(&e), before);
}

/// A start number at the upper limit still gives every device its own number.
/// 開始番号が上限でも、デバイスごとに別の番号が付きます。
#[test]
fn the_largest_start_number_does_not_repeat() {
    let (e, _) = resistors();
    let rows = renumber_plan(e.project(), &RenumberScope::Project, u32::MAX, &BTreeMap::new());
    assert_eq!([rows[0].next.as_str(), rows[1].next.as_str()], ["R4294967295", "R4294967296"]);
}

/// Renaming a device to the reference of a device it could share is refused too, so a rename never joins two devices.
/// 1つのデバイスを分け合える相手でも、使用中の参照記号への改名は断り、2つのデバイスをまとめません。
#[test]
fn a_rename_never_joins_two_devices() {
    let (mut e, s) = relays();
    add(&mut e, s, sym(20, "relay_contact_no", "K9", "", 120.0, &[]));
    let before = text(&e);
    assert!(e.execute(rename(device(&e, 20), "K1")).is_err());
    assert_eq!(text(&e), before);
}

/// A reference used only on a comparison sheet can be given on a real sheet.
/// 比較用のシートだけで使う参照記号は、通常のシートの部品に付けられます。
#[test]
fn a_comparison_sheet_does_not_hold_a_reference() {
    let (mut e, s) = engine();
    add(&mut e, s, sym(1, "resistor", "R1", "", 40.0, &[]));
    let (commands, run) = madake_base::variants::start_commands(&e.project().sheets[0].clone(), 1, 1).unwrap();
    e.execute_batch(commands, EditOrigin::User).unwrap();
    add(&mut e, run.variants[0].sheet_id, sym(2, "resistor", "R9", "", 60.0, &[]));
    e.execute(rename(device(&e, 1), "R9")).unwrap();
    assert_eq!(get(&e, 1).reference, "R9");
}

/// Changing a device's part number, or moving a symbol to another device, drops the ratings copied from the old part, and undo brings them back.
/// デバイスの型番を変えたときと、シンボルを別のデバイスへ移したときは、前の部品の定格を残しません。元に戻すと戻ります。
#[test]
fn ratings_of_the_old_part_do_not_stay_on_another_part() {
    let ratings = r#"{"coil_v":24.0}"#;
    let (mut e, s) = engine();
    add(&mut e, s, sym(1, "relay_coil", "K1", "DEMO-A", 20.0, &[("part_ratings", ratings)]));
    add(&mut e, s, sym(2, "relay_contact_no", "K1", "DEMO-A", 40.0, &[("part_ratings", ratings)]));
    add(&mut e, s, sym(3, "relay_coil", "K2", "DEMO-B", 60.0, &[]));

    let before = text(&e);
    let parts = Some(vec![serde_json::from_value::<DevicePart>(json!({"part_no": "DEMO-C", "quantity": 1})).unwrap()]);
    let id = device(&e, 1);
    e.execute(Command::UpdateDevice { id, tag: None, parts, description: None, attrs: None, tag_fixed: None }).unwrap();
    assert!([1, 2].iter().all(|n| !get(&e, *n).attrs.contains_key("part_ratings")));
    undo_redo_is_exact(&mut e, &before);
    e.undo().unwrap();

    e.execute(move_to(s, 2, "K2")).unwrap();
    assert!(!get(&e, 2).attrs.contains_key("part_ratings"));
    assert!(get(&e, 1).attrs.contains_key("part_ratings"));
}

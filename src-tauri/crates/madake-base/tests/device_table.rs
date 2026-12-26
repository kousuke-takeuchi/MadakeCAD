//! 機器表 (設計 `2026-12-25-device-model-design.md` の段階1): 前の形式からの移行と、編集で機器表が保たれること。

use std::collections::BTreeMap;
use std::path::PathBuf;

use madake_base::device::{DeviceId, DeviceKind};
use madake_base::device_table::{device_index, normalize};
use madake_base::io::{load_project, save_project};
use madake_base::model::{Entity, Project, SymbolInstance, FORMAT_VERSION};
use madake_base::{Command, CoreError, EditOrigin, Engine, PatchOp, SheetId};
use serde_json::json;
use uuid::Uuid;

/// 見本の図面のid (末尾の10桁が番号)。
fn id(n: u32) -> Uuid {
    format!("00000000-0000-0000-0000-{n:012}").parse().unwrap()
}

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/before-device-table.mdkproj")
}

fn old() -> Project {
    load_project(&fixture()).unwrap()
}

fn symbol(project: &Project, n: u32) -> &SymbolInstance {
    project
        .sheets
        .iter()
        .find_map(|s| match s.entities.get(&id(n)) {
            Some(Entity::Symbol(s)) => Some(s),
            _ => None,
        })
        .expect("symbol")
}

fn device(project: &Project, n: u32) -> DeviceId {
    symbol(project, n).device.expect("device")
}

fn tagged(project: &Project, tag: &str) -> Vec<DeviceId> {
    device_index(project).by_tag.get(tag).cloned().unwrap_or_default()
}

fn part(project: &Project, device: DeviceId) -> Option<&str> {
    project.devices[&device].parts.first().map(|p| p.part_no.as_str())
}

fn entity(value: serde_json::Value) -> Entity {
    serde_json::from_value(value).unwrap()
}

fn sym(symbol_id: &str, reference: &str, value: &str) -> Entity {
    entity(json!({"kind": "symbol", "id": Uuid::new_v4(), "symbol_id": symbol_id,
        "at": {"x": 100.0, "y": 100.0}, "reference": reference, "value": value}))
}

fn footprint(reference: &str) -> Entity {
    entity(json!({"kind": "footprint", "id": Uuid::new_v4(), "at": {"x": 10.0, "y": 10.0},
        "w": 20.0, "h": 40.0, "reference": reference}))
}

fn engine() -> (Engine, SheetId) {
    let engine = Engine::new(Project::new("devices"));
    let sheet = engine.project().sheets[0].id;
    (engine, sheet)
}

fn add(engine: &mut Engine, sheet_id: SheetId, e: Entity) -> Uuid {
    let id = e.id();
    engine.execute(Command::AddEntity { sheet_id, entity: e }).unwrap();
    id
}

fn get(engine: &Engine, entity_id: Uuid) -> SymbolInstance {
    engine
        .project()
        .sheets
        .iter()
        .find_map(|s| match s.entities.get(&entity_id) {
            Some(Entity::Symbol(s)) => Some(s.clone()),
            _ => None,
        })
        .expect("symbol")
}

fn update(engine: &mut Engine, entity_id: Uuid, change: impl FnOnce(&mut SymbolInstance)) {
    let sheet_id =
        engine.project().sheets.iter().find(|s| s.entities.contains_key(&entity_id)).expect("sheet").id;
    let mut s = get(engine, entity_id);
    change(&mut s);
    engine.execute(Command::UpdateEntity { sheet_id, entity: Entity::Symbol(s) }).unwrap();
}

fn delete(engine: &mut Engine, sheet_id: SheetId, ids: &[Uuid]) {
    engine.execute(Command::DeleteEntities { sheet_id, ids: ids.to_vec() }).unwrap();
}

fn text(engine: &Engine) -> String {
    serde_json::to_string(engine.project()).unwrap()
}

/// 直前の編集を元に戻して進め、前後の図面が1文字も違わないことを確かめる。
fn undo_redo_is_exact(engine: &mut Engine, before: &str) {
    let after = text(engine);
    engine.undo().unwrap();
    assert_eq!(text(engine), before, "undo");
    engine.redo().unwrap();
    assert_eq!(text(engine), after, "redo");
}

/// A coil and three contacts of one relay on two sheets become one relay device carrying the coil's part.
/// 2シートに分かれた1つのリレーのコイル1個と接点3個は、コイルの部品を持つ1台のリレーの機器になる。
#[test]
fn migration_joins_a_coil_and_its_contacts_into_one_device() {
    let p = old();
    assert_eq!(p.format_version, FORMAT_VERSION);
    let k1 = device(&p, 12);
    assert_eq!([11, 31, 32].map(|n| device(&p, n)), [k1; 3]);
    assert_eq!(tagged(&p, "K1"), [k1]);
    assert_eq!(p.devices[&k1].kind, DeviceKind::Relay);
    assert_eq!(part(&p, k1), Some("DEMO-RLY-24V"));
}

/// Two unrelated resistors that share a reference stay two devices with the same tag, and neither symbol is renamed.
/// 同じ参照記号の無関係な抵抗2個は、同じタグの2台の機器のままになり、どちらの参照記号も変わらない。
#[test]
fn migration_keeps_unrelated_parts_that_share_a_reference_apart() {
    let p = old();
    let (a, b) = (device(&p, 13), device(&p, 33));
    assert_ne!(a, b);
    assert_eq!(tagged(&p, "R1").len(), 2);
    assert_eq!((symbol(&p, 13).reference.as_str(), symbol(&p, 33).reference.as_str()), ("R1", "R1"));
    assert_eq!((part(&p, a), part(&p, b)), (Some("10k"), Some("1k")));
}

/// Two coils with one reference are two separate devices.
/// 同じ参照記号のコイル2個は、別々の2台の機器になる。
#[test]
fn migration_keeps_two_coils_with_one_reference_apart() {
    let p = old();
    assert_ne!(device(&p, 21), device(&p, 22));
    assert_eq!(tagged(&p, "K9").len(), 2);
}

/// A layout comparison sheet adds no device: its symbols belong to the devices of the sheet it copies.
/// 整え案のシートは機器を増やさず、そのシンボルは複製元のシートの機器に入る。
#[test]
fn migration_puts_comparison_sheet_symbols_into_the_original_devices() {
    let p = old();
    assert_eq!(device(&p, 41), device(&p, 31));
    assert_eq!(device(&p, 42), device(&p, 32));
    assert_eq!(device(&p, 43), device(&p, 33));
    let index = device_index(&p);
    assert_eq!(index.placements[&device(&p, 33)].iter().filter(|p| !p.variant).count(), 1);
}

/// The two halves of a mated connector become one device with a plug function and a socket function.
/// かみ合わせるコネクタの両側は、プラグとソケットの2つの機能を持つ1台の機器になる。
#[test]
fn migration_makes_the_halves_of_a_mated_connector_two_functions_of_one_device() {
    let p = old();
    let cn = device(&p, 14);
    assert_eq!(device(&p, 15), cn);
    assert_eq!(symbol(&p, 14).function.as_deref(), Some("plug"));
    assert_eq!(symbol(&p, 15).function.as_deref(), Some("socket"));
    let keys: Vec<&str> = p.devices[&cn].functions.iter().map(|f| f.key.as_str()).collect();
    assert_eq!(keys, ["plug", "socket"]);
}

/// Partial views of one block are one device.
/// 1つのブロックの部分表示は1台の機器になる。
#[test]
fn migration_joins_the_views_of_a_block() {
    let p = old();
    assert_eq!(device(&p, 19), device(&p, 20));
    assert_eq!(p.devices[&device(&p, 19)].kind, DeviceKind::Block);
}

/// A terminal block becomes a terminal strip device and keeps its terminal numbers on the symbol.
/// 端子台は端子台の機器になり、端子番号はシンボルに残る。
#[test]
fn migration_keeps_the_terminal_numbers_of_a_terminal_block() {
    let p = old();
    assert_eq!(p.devices[&device(&p, 16)].kind, DeviceKind::TerminalStrip);
    assert_eq!(symbol(&p, 16).attrs["terminal_numbers"], "11,12,13,14");
}

/// Symbols without a reference and power rail marks get no device.
/// 参照記号の無いシンボルと電源の印には、機器を作らない。
#[test]
fn migration_gives_no_device_to_empty_references_and_net_marks() {
    let p = old();
    assert_eq!(symbol(&p, 17).device, None);
    assert_eq!(symbol(&p, 18).device, None);
}

/// A panel footprint and a PLC assignment get the id of the only device with their tag, and none when two devices share it.
/// 盤のフットプリントとPLC割付は、同じタグの機器が1台ならそのidを持ち、2台あるときは持たない。
#[test]
fn migration_links_footprints_and_plc_rows_to_the_only_device_with_the_tag() {
    let p = old();
    let linked: BTreeMap<&str, Option<DeviceId>> = p
        .sheets
        .iter()
        .flat_map(|s| s.entities.values())
        .filter_map(|e| match e {
            Entity::Footprint(f) => Some((f.reference.as_str(), f.device)),
            _ => None,
        })
        .collect();
    assert_eq!(linked["K1"], Some(device(&p, 12)));
    assert_eq!(linked["R1"], None);
    assert_eq!(p.plc_assignments[0].device, Some(device(&p, 12)));
}

/// Opening the same old file twice gives the same devices, ids included, and a saved file reopens byte for byte.
/// 同じ前の形式のファイルは何度開いても機器のidまで同じになり、保存したファイルは開き直して保存しても1バイトも変わらない。
#[test]
fn migration_is_the_same_every_time_and_a_saved_file_reopens_unchanged() {
    assert_eq!(serde_json::to_value(old()).unwrap(), serde_json::to_value(old()).unwrap());
    let dir = std::env::temp_dir().join(format!("madake-devices-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (first, second) = (dir.join("a.mdkproj"), dir.join("b.mdkproj"));
    save_project(&first, &old()).unwrap();
    let reopened = Engine::new(load_project(&first).unwrap());
    save_project(&second, reopened.project()).unwrap();
    assert_eq!(std::fs::read_to_string(&first).unwrap(), std::fs::read_to_string(&second).unwrap());
    std::fs::remove_dir_all(&dir).ok();
}

/// Loading repairs a reference that disagrees with its device and a link to a device that does not exist.
/// 読み込みは、機器と違う参照記号を機器のタグに直し、無い機器への参照は参照記号から付け直す。
#[test]
fn loading_repairs_a_disagreeing_reference_and_a_missing_device() {
    let mut p = old();
    let r1 = device(&p, 13);
    for sheet in &mut p.sheets {
        if let Some(Entity::Symbol(s)) = sheet.entities.get_mut(&id(13)) {
            s.reference = "R99".into();
        }
        if let Some(Entity::Symbol(s)) = sheet.entities.get_mut(&id(16)) {
            s.device = Some(Uuid::new_v4());
        }
    }
    normalize(&mut p);
    assert_eq!((symbol(&p, 13).reference.as_str(), device(&p, 13)), ("R1", r1));
    assert_eq!(tagged(&p, "TB1"), [device(&p, 16)]);
}

/// Adding a symbol with only a reference creates a device, and a contact added later joins the relay of its coil.
/// 参照記号だけのシンボルを置くと機器ができ、後から置いた接点は同じ参照記号のコイルの機器に入る。
#[test]
fn adding_by_reference_creates_a_device_and_contacts_join_the_coil() {
    let (mut e, sheet) = engine();
    let coil = add(&mut e, sheet, sym("relay_coil", "K1", "DEMO-RLY"));
    let before = text(&e);
    let contact = add(&mut e, sheet, sym("relay_contact_no", "K1", ""));
    assert_eq!(get(&e, coil).device, get(&e, contact).device);
    assert_eq!(e.project().devices.len(), 1);
    undo_redo_is_exact(&mut e, &before);
}

/// A second resistor with a used reference is its own device with the same tag, so nothing is refused or renamed.
/// 使用中の参照記号の抵抗をもう1個置くと、断らず名前も変えず、同じタグの別の機器になる。
#[test]
fn a_second_part_with_a_used_reference_is_its_own_device() {
    let (mut e, sheet) = engine();
    let a = add(&mut e, sheet, sym("resistor", "R1", "1k"));
    let b = add(&mut e, sheet, sym("resistor", "R1", "2k"));
    assert_ne!(get(&e, a).device, get(&e, b).device);
    assert_eq!(tagged(e.project(), "R1").len(), 2);
}

/// A symbol added without a reference has no device, and the patch of an added symbol carries its device.
/// 参照記号の無いシンボルは機器を持たない。機器のあるシンボルを置いた通知には、機器の追加とシンボルの機器idが入る。
#[test]
fn the_patch_carries_the_device_and_an_unnamed_symbol_has_none() {
    let (mut e, sheet) = engine();
    let unnamed = add(&mut e, sheet, sym("resistor", "", ""));
    assert_eq!(get(&e, unnamed).device, None);
    let patch = e.execute(Command::AddEntity { sheet_id: sheet, entity: sym("lamp", "H1", "") }).unwrap();
    let mut device = None;
    let mut linked = None;
    for op in &patch.ops {
        match op {
            PatchOp::DeviceUpserted { device: d } => device = Some(d.id),
            PatchOp::EntityUpserted { entity: Entity::Symbol(s), .. } => linked = s.device,
            other => panic!("{other:?}"),
        }
    }
    assert!(device.is_some() && device == linked);
}

/// Renaming the only symbol of a device renames the device, keeping its id and part.
/// 機器の唯一のシンボルの参照記号を変えると、機器の名前が変わり、idと部品はそのまま残る。
#[test]
fn renaming_the_only_symbol_renames_its_device() {
    let (mut e, sheet) = engine();
    let r = add(&mut e, sheet, sym("resistor", "R1", "1k"));
    let device = get(&e, r).device.unwrap();
    let before = text(&e);
    update(&mut e, r, |s| s.reference = "R7".into());
    assert_eq!(get(&e, r).device, Some(device));
    assert_eq!(e.project().devices.len(), 1);
    assert_eq!(tagged(e.project(), "R7"), [device]);
    assert_eq!(part(e.project(), device), Some("1k"));
    undo_redo_is_exact(&mut e, &before);
}

/// Renaming a relay one symbol at a time moves each symbol to the new device and leaves no empty device.
/// リレーのシンボルを1個ずつ改名すると、それぞれが新しい機器へ移り、空の機器は残らない。
#[test]
fn renaming_a_relay_symbol_by_symbol_ends_with_one_device() {
    let (mut e, sheet) = engine();
    let coil = add(&mut e, sheet, sym("relay_coil", "K1", "DEMO-RLY"));
    let contact = add(&mut e, sheet, sym("relay_contact_nc", "K1", ""));
    let before = text(&e);
    update(&mut e, coil, |s| s.reference = "K5".into());
    assert_ne!(get(&e, coil).device, get(&e, contact).device);
    assert_eq!(e.project().devices.len(), 2);
    undo_redo_is_exact(&mut e, &before);
    update(&mut e, contact, |s| s.reference = "K5".into());
    assert_eq!(get(&e, coil).device, get(&e, contact).device);
    assert_eq!(e.project().devices.len(), 1);
}

/// Renaming every symbol of a device in one edit keeps the device id.
/// 機器のシンボルをまとめて1回で改名すると、機器のidはそのまま残る。
#[test]
fn renaming_all_symbols_of_a_device_at_once_keeps_the_device() {
    let (mut e, sheet) = engine();
    let ids = [add(&mut e, sheet, sym("relay_coil", "K1", "")), add(&mut e, sheet, sym("relay_contact_no", "K1", ""))];
    let device = get(&e, ids[0]).device.unwrap();
    let commands = ids
        .iter()
        .map(|id| {
            let mut s = get(&e, *id);
            s.reference = "K2".into();
            Command::UpdateEntity { sheet_id: sheet, entity: Entity::Symbol(s) }
        })
        .collect();
    e.execute_batch(commands, EditOrigin::User).unwrap();
    assert_eq!(ids.map(|id| get(&e, id).device), [Some(device); 2]);
    assert_eq!(e.project().devices.len(), 1);
}

/// A client that drops the device id on an update keeps the symbol on its device.
/// 機器idを落として更新する利用側でも、シンボルは同じ機器のままになる。
#[test]
fn an_update_without_a_device_id_keeps_the_device() {
    let (mut e, sheet) = engine();
    let a = add(&mut e, sheet, sym("resistor", "R1", "1k"));
    let b = add(&mut e, sheet, sym("resistor", "R1", "2k"));
    let device = get(&e, b).device;
    update(&mut e, b, |s| {
        s.device = None;
        s.at.x += 10.0;
    });
    assert_eq!(get(&e, b).device, device);
    assert_ne!(get(&e, a).device, device);
}

/// Clearing the reference takes the symbol off its device and removes the emptied device.
/// 参照記号を消すとシンボルは機器から外れ、空になった機器は取り除かれる。
#[test]
fn clearing_the_reference_removes_the_link_and_the_emptied_device() {
    let (mut e, sheet) = engine();
    let r = add(&mut e, sheet, sym("resistor", "R1", "1k"));
    update(&mut e, r, |s| s.reference = "  ".into());
    assert_eq!(get(&e, r).device, None);
    assert!(e.project().devices.is_empty());
}

/// Deleting the last symbol keeps a device that has a part and removes one without, and undo restores both exactly.
/// 最後のシンボルを消すと、部品のある機器は残り、無い機器は取り除かれる。元に戻すと1文字も違わず戻る。
#[test]
fn deleting_the_last_symbol_keeps_a_device_only_when_it_has_a_part() {
    let (mut e, sheet) = engine();
    let bought = add(&mut e, sheet, sym("resistor", "R1", "1k"));
    let bare = add(&mut e, sheet, sym("lamp", "H1", ""));
    let kept = get(&e, bought).device.unwrap();
    let before = text(&e);
    delete(&mut e, sheet, &[bought, bare]);
    assert_eq!(e.project().devices.keys().copied().collect::<Vec<_>>(), [kept]);
    undo_redo_is_exact(&mut e, &before);
    let again = add(&mut e, sheet, sym("resistor", "R1", ""));
    assert_eq!(get(&e, again).device, Some(kept), "残した機器を同じ種類のシンボルが引き継ぐ");
    assert_eq!(part(e.project(), kept), Some("1k"));
}

/// A pasted copy of a contact joins the relay, while a pasted copy of a resistor becomes its own device even when it carries the same device id.
/// 接点を貼り付けた写しは同じリレーに入り、抵抗の写しは元の機器idを持っていても別の機器になる。
#[test]
fn pasted_copies_join_only_where_a_device_can_be_shared() {
    let (mut e, sheet) = engine();
    let contact = add(&mut e, sheet, sym("relay_contact_no", "K1", ""));
    let resistor = add(&mut e, sheet, sym("resistor", "R1", "1k"));
    let copy = |e: &Engine, of: Uuid| {
        let mut s = get(e, of);
        s.id = Uuid::new_v4();
        Entity::Symbol(s)
    };
    let contact_copy = copy(&e, contact);
    let contact_copy = add(&mut e, sheet, contact_copy);
    let resistor_copy = copy(&e, resistor);
    let resistor_copy = add(&mut e, sheet, resistor_copy);
    assert_eq!(get(&e, contact_copy).device, get(&e, contact).device);
    assert_ne!(get(&e, resistor_copy).device, get(&e, resistor).device);
}

/// Symbols brought from another drawing with unknown device ids are attached by their reference.
/// ほかの図面の機器idを持ったシンボル (マクロなど) は、参照記号で機器を付ける。
#[test]
fn foreign_device_ids_are_replaced_by_the_reference() {
    let (mut e, sheet) = engine();
    let foreign = Uuid::new_v4();
    let commands = ["relay_coil", "relay_contact_no"]
        .map(|symbol| {
            let Entity::Symbol(mut s) = sym(symbol, "K3", "") else { unreachable!() };
            s.device = Some(foreign);
            Command::AddEntity { sheet_id: sheet, entity: Entity::Symbol(s) }
        })
        .to_vec();
    e.execute_batch(commands, EditOrigin::User).unwrap();
    assert_eq!(e.project().devices.len(), 1);
    assert!(!e.project().devices.contains_key(&foreign));
}

/// Duplicating a sheet gives the copied relay one new device and leaves the original's device alone.
/// シートを複製すると、複製のリレーは新しい1台の機器になり、元の機器は変わらない。
#[test]
fn duplicating_a_sheet_gives_the_copies_their_own_devices() {
    let (mut e, sheet) = engine();
    let coil = add(&mut e, sheet, sym("relay_coil", "K1", "DEMO-RLY"));
    add(&mut e, sheet, sym("relay_contact_no", "K1", ""));
    add(&mut e, sheet, sym("switch_spst", "SW", ""));
    let original = get(&e, coil).device;
    let before = text(&e);
    e.execute(Command::DuplicateSheet { sheet_id: sheet, name: None }).unwrap();
    let copy = &e.project().sheets[1];
    let devices: Vec<(String, DeviceId)> = copy
        .entities
        .values()
        .filter_map(|x| match x {
            Entity::Symbol(s) => Some((s.reference.clone(), s.device.unwrap())),
            _ => None,
        })
        .collect();
    let relay: Vec<DeviceId> = devices.iter().filter(|(r, _)| r == "K2").map(|(_, d)| *d).collect();
    assert_eq!(relay.len(), 2);
    assert_eq!(relay[0], relay[1]);
    assert_ne!(Some(relay[0]), original);
    assert_eq!(tagged(e.project(), "SW").len(), 2, "番号の無い参照記号の写しも別の機器");
    undo_redo_is_exact(&mut e, &before);
}

/// Comparison variants of a sheet keep the device ids, and adopting one keeps them too.
/// 整え案は機器idを引き継ぎ、案を採用しても変わらない。
#[test]
fn comparison_variants_and_their_adoption_keep_the_devices() {
    let (mut e, sheet) = engine();
    let r = add(&mut e, sheet, sym("resistor", "R1", "1k"));
    let device = get(&e, r).device;
    let original = e.project().sheet(sheet).unwrap().clone();
    let (commands, run) = madake_base::variants::start_commands(&original, 2, 1).unwrap();
    e.execute_batch(commands, EditOrigin::User).unwrap();
    assert_eq!(e.project().devices.len(), 1);
    let chosen = e.project().sheets[1].clone();
    let ids: Vec<SheetId> = e.project().sheets[1..].iter().map(|s| s.id).collect();
    let commands = madake_base::variants::adopt_commands(&original, &chosen, &run.variants[0].id_map, &ids);
    e.execute_batch(commands, EditOrigin::User).unwrap();
    assert_eq!(get(&e, r).device, device);
    assert_eq!(e.project().devices.len(), 1);
}

/// A footprint follows its device when the tag is given to a symbol, renamed or taken away, and undo restores it.
/// フットプリントは、同じタグの機器ができる・名前が変わる・無くなるのに合わせて指し直し、元に戻すと戻る。
#[test]
fn a_footprint_follows_the_device_with_its_tag() {
    let (mut e, sheet) = engine();
    let fp = add(&mut e, sheet, footprint("R1"));
    let linked = |e: &Engine| match &e.project().sheets[0].entities[&fp] {
        Entity::Footprint(f) => f.device,
        _ => unreachable!(),
    };
    assert_eq!(linked(&e), None);
    let r = add(&mut e, sheet, sym("resistor", "R1", ""));
    assert_eq!(linked(&e), get(&e, r).device);
    let before = text(&e);
    update(&mut e, r, |s| s.reference = "R2".into());
    assert_eq!(linked(&e), None);
    undo_redo_is_exact(&mut e, &before);
}

/// The command that restores the device table cannot be sent by a client.
/// 機器表を戻すコマンドは、利用側から送ると断られる。
#[test]
fn restore_devices_is_refused_from_outside() {
    let (mut e, _) = engine();
    let result = e.execute(Command::RestoreDevices { devices: Vec::new(), remove: Vec::new() });
    assert!(matches!(result, Err(CoreError::InvalidCommand(_))));
}

/// Reverting an agent's rename keeps a later edit of the user and gives back the old device.
/// エージェントの改名を巻き戻すと、後のユーザーの編集は残り、機器は元の名前とidに戻る。
#[test]
fn reverting_an_agent_edit_restores_the_device_and_keeps_later_edits() {
    let (mut e, sheet) = engine();
    let r = add(&mut e, sheet, sym("resistor", "R1", "1k"));
    let device = get(&e, r).device;
    let start = e.undo_depth();
    let mut renamed = get(&e, r);
    renamed.reference = "R2".into();
    e.execute_as(Command::UpdateEntity { sheet_id: sheet, entity: Entity::Symbol(renamed) }, EditOrigin::Agent)
        .unwrap();
    let extra = e
        .execute_as(Command::AddEntity { sheet_id: sheet, entity: sym("lamp", "H1", "") }, EditOrigin::Agent)
        .unwrap();
    assert!(!extra.ops.is_empty());
    let end = e.undo_depth();
    let user = add(&mut e, sheet, sym("resistor", "R3", ""));
    let before = text(&e);
    e.revert_range(start, end, EditOrigin::Agent).unwrap().unwrap();
    assert_eq!((get(&e, r).reference.as_str(), get(&e, r).device), ("R1", device));
    assert!(tagged(e.project(), "H1").is_empty());
    assert_eq!(tagged(e.project(), "R3"), [get(&e, user).device.unwrap()]);
    assert_eq!(e.project().devices.len(), 2);
    undo_redo_is_exact(&mut e, &before);
}

/// A relay pasted again with the same reference stays together: the copied coil and contact share one new device.
/// 同じ参照記号のまま貼り付けたリレーは分かれず、写しのコイルと接点が1台の新しい機器になる。
#[test]
fn a_pasted_relay_with_the_same_reference_stays_together() {
    let (mut e, sheet) = engine();
    let ids = [add(&mut e, sheet, sym("relay_coil", "K1", "")), add(&mut e, sheet, sym("relay_contact_no", "K1", ""))];
    let original = get(&e, ids[0]).device;
    let commands = ids
        .iter()
        .rev()
        .map(|id| {
            let mut s = get(&e, *id);
            s.id = Uuid::new_v4();
            Command::AddEntity { sheet_id: sheet, entity: Entity::Symbol(s) }
        })
        .collect();
    e.execute_batch(commands, EditOrigin::User).unwrap();
    let devices: Vec<DeviceId> = e
        .project()
        .sheets[0]
        .entities
        .keys()
        .filter(|id| !ids.contains(id))
        .map(|id| get(&e, *id).device.unwrap())
        .collect();
    assert_eq!(devices.len(), 2);
    assert_eq!(devices[0], devices[1]);
    assert_ne!(Some(devices[0]), original);
}

/// A drawing handed to the engine without devices, as an importer builds it, gets them by the same grouping as an old file.
/// 取り込みで作った機器の無い図面をエンジンに渡すと、前の形式のファイルと同じまとめ方で機器ができる。
#[test]
fn a_replaced_drawing_without_devices_gets_them() {
    let (mut e, _) = engine();
    let mut project = Project::new("imported");
    for symbol in ["relay_coil", "relay_contact_no", "connector_plug", "connector_socket"] {
        let reference = if symbol.starts_with("relay") { "K1" } else { "CN1" };
        let entity = sym(symbol, reference, "");
        project.sheets[0].entities.insert(entity.id(), entity);
    }
    e.replace_project(project);
    assert_eq!(tagged(e.project(), "K1").len(), 1);
    assert_eq!(tagged(e.project(), "CN1").len(), 1);
}

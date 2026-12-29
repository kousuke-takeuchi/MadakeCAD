//! 機器表 (設計 `2026-12-25-device-model-design.md` の段階1): 前の形式からの移行と、編集で機器表が保たれること。

use std::collections::BTreeMap;
use std::path::PathBuf;

use madake_base::device::{DeviceId, DeviceKind, DEVICE_TABLE_FORMAT};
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

/// 使い終わったら消す一時フォルダ。
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("madake-devices-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

fn save_and_load(p: &Project) -> Project {
    let dir = TempDir::new(&Uuid::new_v4().to_string());
    let path = dir.0.join("a.mdkproj");
    save_project(&path, p).unwrap();
    load_project(&path).unwrap()
}

/// 図面の中のシンボルを直接書き換える (アプリの外でファイルを変えた代わり)。
fn edit(project: &mut Project, n: u32, change: impl FnOnce(&mut SymbolInstance)) {
    let found = project.sheets.iter_mut().find_map(|s| match s.entities.get_mut(&id(n)) {
        Some(Entity::Symbol(s)) => Some(s),
        _ => None,
    });
    change(found.expect("symbol"));
}

/// (シンボル, 参照記号, 値) を並べた、機器の無い図面。
fn project_of(symbols: &[(&str, &str, &str)]) -> Project {
    let mut p = Project::new("devices");
    for (symbol_id, reference, value) in symbols {
        let e = sym(symbol_id, reference, value);
        p.sheets[0].entities.insert(e.id(), e);
    }
    p
}

/// [`project_of`]を機器表の無い形式の図面として移行する。
fn migrated(symbols: &[(&str, &str, &str)]) -> Project {
    let mut p = project_of(symbols);
    p.format_version = DEVICE_TABLE_FORMAT - 1;
    madake_base::io::migrate(&mut p).unwrap();
    p
}

fn find(project: &Project, entity_id: Uuid) -> SymbolInstance {
    let mut all = project.sheets.iter().filter_map(|s| s.entities.get(&entity_id));
    match all.next() {
        Some(Entity::Symbol(s)) => s.clone(),
        other => panic!("{other:?}"),
    }
}

fn by_value(project: &Project, value: &str) -> Vec<Uuid> {
    let entities = project.sheets.iter().flat_map(|s| s.entities.values());
    entities.filter(|e| matches!(e, Entity::Symbol(s) if s.value == value)).map(Entity::id).collect()
}

fn rename(engine: &mut Engine, entity_id: Uuid, reference: &str) -> madake_base::Patch {
    rename_all(engine, &[(entity_id, reference)])
}

/// 1枚目のシートのシンボルを1回の編集で改名する。
fn rename_all(engine: &mut Engine, names: &[(Uuid, &str)]) -> madake_base::Patch {
    let sheet_id = engine.project().sheets[0].id;
    let commands = names.iter().map(|(id, reference)| {
        let mut s = get(engine, *id);
        s.reference = reference.to_string();
        Command::UpdateEntity { sheet_id, entity: Entity::Symbol(s) }
    });
    let commands = commands.collect();
    engine.execute_batch(commands, EditOrigin::User).unwrap()
}

/// 画面と同じようにpatchだけを写しに当てる。
fn apply(mirror: &mut Project, ops: &[PatchOp]) {
    for op in ops {
        match op {
            PatchOp::EntityUpserted { sheet_id, entity } => {
                mirror.sheet_mut(*sheet_id).unwrap().entities.insert(entity.id(), entity.clone());
            }
            PatchOp::DeviceUpserted { device } => {
                mirror.devices.insert(device.id, device.clone());
            }
            PatchOp::DeviceRemoved { id } => {
                mirror.devices.remove(id);
            }
            other => panic!("{other:?}"),
        }
    }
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

/// A link to a device that does not exist is replaced on loading by a device found or made from the reference.
/// 読み込みは、無い機器への参照を、参照記号から付け直す。
#[test]
fn loading_replaces_a_link_to_a_missing_device() {
    let mut p = old();
    edit(&mut p, 16, |s| s.device = Some(Uuid::new_v4()));
    normalize(&mut p);
    assert_eq!(tagged(&p, "TB1"), [device(&p, 16)]);
}

/// When a script changed only the reference in the file, loading keeps the changed reference and renames the device, with its id and part.
/// スクリプトがファイルの参照記号だけを変更した図面を開くと、変更後の参照記号がそのまま残り、機器の名前がそれに合う (idと部品は変わらない)。
#[test]
fn loading_keeps_a_reference_changed_outside_and_renames_the_device() {
    let mut p = old();
    let (r1, k1) = (device(&p, 13), device(&p, 12));
    edit(&mut p, 13, |s| s.reference = "R99".into());
    for n in [11, 12, 31, 32, 41, 42] {
        edit(&mut p, n, |s| s.reference = "K77".into());
    }
    let p = save_and_load(&p);
    assert_eq!((symbol(&p, 13).reference.as_str(), device(&p, 13)), ("R99", r1));
    assert_eq!((tagged(&p, "R99"), part(&p, r1)), (vec![r1], Some("10k")));
    assert_eq!([11, 12, 31, 32, 41, 42].map(|n| (symbol(&p, n).reference.as_str(), device(&p, n))), [("K77", k1); 6]);
    assert!(tagged(&p, "K1").is_empty());
}

/// When a script renamed one contact of a relay in the file, only that contact leaves the relay.
/// スクリプトがファイルでリレーの接点1個だけの参照記号を変更したときは、その接点だけがリレーの機器から外れる。
#[test]
fn loading_moves_only_the_contact_renamed_outside() {
    let mut p = old();
    let k1 = device(&p, 12);
    edit(&mut p, 11, |s| s.reference = "K50".into());
    let p = save_and_load(&p);
    assert_eq!((symbol(&p, 11).reference.as_str(), symbol(&p, 12).reference.as_str()), ("K50", "K1"));
    assert_eq!((device(&p, 12), device(&p, 31)), (k1, k1));
    assert_eq!(tagged(&p, "K50"), [device(&p, 11)]);
}

/// Swapping two references in the file swaps the names of the two devices and leaves each part where it was.
/// ファイルで2つの参照記号を入れ替えた図面を開くと、2台の機器の名前が入れ替わり、部品はそれぞれの機器に残る。
#[test]
fn loading_two_references_swapped_outside_swaps_the_names() {
    let mut p = project_of(&[("resistor", "R1", "1k"), ("resistor", "R2", "")]);
    normalize(&mut p);
    let ids: Vec<Uuid> = p.sheets[0].entities.keys().copied().collect();
    let before: BTreeMap<Uuid, SymbolInstance> = ids.iter().map(|id| (*id, find(&p, *id))).collect();
    for e in p.sheets[0].entities.values_mut() {
        let Entity::Symbol(s) = e else { unreachable!() };
        s.reference = if s.reference == "R1" { "R2" } else { "R1" }.into();
    }
    normalize(&mut p);
    for id in ids {
        let now = find(&p, id);
        assert_ne!(now.reference, before[&id].reference);
        assert_eq!(now.device, before[&id].device);
        let value = Some(now.value.as_str()).filter(|v| !v.is_empty());
        assert_eq!(part(&p, now.device.unwrap()), value);
    }
}

/// Clearing a reference in the file leaves it empty on loading and removes the device it was the only symbol of.
/// ファイルで参照記号を空にした図面を開くと、空のまま残り、ほかにシンボルの無い機器は取り除かれる。
#[test]
fn loading_keeps_a_reference_cleared_outside() {
    let mut p = project_of(&[("resistor", "R1", "1k")]);
    normalize(&mut p);
    for e in p.sheets[0].entities.values_mut() {
        let Entity::Symbol(s) = e else { unreachable!() };
        s.reference.clear();
    }
    normalize(&mut p);
    let Some(Entity::Symbol(s)) = p.sheets[0].entities.values().next() else { unreachable!() };
    assert_eq!((s.reference.as_str(), s.device), ("", None));
    assert!(p.devices.is_empty());
}

/// A value changed in the file by a script becomes the part of the device on loading.
/// スクリプトがファイルで変更した値は、読み込むと機器の部品になる。
#[test]
fn loading_follows_a_value_changed_outside() {
    let mut p = old();
    edit(&mut p, 13, |s| s.value = "47k".into());
    let p = save_and_load(&p);
    assert_eq!(part(&p, device(&p, 13)), Some("47k"));
}

/// An unrelated lamp that also says K1 does not take the relay apart: coil and contacts are one device, the lamp is another.
/// 無関係のランプに同じK1が書かれていても、リレーは分かれない。コイルと接点が1台、ランプが別の1台になる。
#[test]
fn migration_keeps_a_relay_together_beside_a_stray_symbol_with_its_reference() {
    let p = migrated(&[
        ("relay_coil", "K1", "DEMO-RLY"),
        ("relay_contact_no", "K1", ""),
        ("relay_contact_nc", "K1", ""),
        ("lamp", "K1", "DEMO-LAMP"),
    ]);
    let mut groups: Vec<(DeviceKind, usize)> =
        device_index(&p).placements.iter().map(|(id, l)| (p.devices[id].kind, l.len())).collect();
    groups.sort_by_key(|g| g.1);
    assert_eq!(groups, [(DeviceKind::General, 1), (DeviceKind::Relay, 3)]);
}

/// The main poles, coil and auxiliary contact of a contactor are one contactor device, and a breaker and its auxiliary contact are one breaker device.
/// 電磁接触器の主接点・コイル・補助接点は1台の電磁接触器の機器に、遮断器と補助接点は1台の遮断器の機器になる。
#[test]
fn migration_joins_a_contactor_and_a_breaker_with_its_auxiliary_contact() {
    let p = migrated(&[
        ("contactor_3p", "MC1", "DEMO-MC"),
        ("relay_coil", "MC1", ""),
        ("relay_contact_no", "MC1", ""),
        ("breaker_3p", "CB1", "DEMO-CB"),
        ("relay_contact_no", "CB1", ""),
    ]);
    let mc = tagged(&p, "MC1");
    assert_eq!(mc.len(), 1);
    assert_eq!((p.devices[&mc[0]].kind, part(&p, mc[0])), (DeviceKind::Contactor, Some("DEMO-MC")));
    assert_eq!(device_index(&p).placements[&mc[0]].len(), 3);
    let cb = tagged(&p, "CB1");
    assert_eq!(cb.len(), 1);
    assert_eq!((p.devices[&cb[0]].kind, part(&p, cb[0])), (DeviceKind::Breaker, Some("DEMO-CB")));
}

/// After the duplicate coil that kept a relay apart is renamed, the coil and the contacts left with the reference become one device, and undo brings back the exact drawing.
/// リレーを1台にまとめられなくしていた重複のコイルを改名すると、残ったコイルと接点が1台の機器になる。元に戻すと1文字も違わず戻る。
#[test]
fn removing_the_conflict_joins_the_symbols_it_kept_apart() {
    let mut e = Engine::new(migrated(&[
        ("relay_coil", "K9", "A"),
        ("relay_coil", "K9", "B"),
        ("relay_contact_no", "K9", ""),
        ("relay_contact_nc", "K9", ""),
    ]));
    assert_eq!(tagged(e.project(), "K9").len(), 4);
    let coil = *by_value(e.project(), "B").first().unwrap();
    let before = text(&e);
    let mut mirror = e.project().clone();
    let patch = rename(&mut e, coil, "K10");
    apply(&mut mirror, &patch.ops);
    assert_eq!(serde_json::to_string(&mirror).unwrap(), text(&e), "patchだけで画面の図面も同じになる");
    let left = tagged(e.project(), "K9");
    assert_eq!(left.len(), 1);
    assert_eq!(device_index(e.project()).placements[&left[0]].len(), 3);
    assert_eq!(part(e.project(), left[0]), Some("A"));
    undo_redo_is_exact(&mut e, &before);
}

/// Reverting an agent's rename that joined other symbols keeps what the user changed on those symbols afterwards.
/// ほかのシンボルをまとめることになったエージェントの改名を巻き戻しても、そのあと利用者がそのシンボルを動かした分は残る。
#[test]
fn reverting_a_rename_that_joined_symbols_keeps_later_moves() {
    let mut e = Engine::new(migrated(&[
        ("relay_coil", "K9", "A"),
        ("relay_coil", "K9", "B"),
        ("relay_contact_no", "K9", "C"),
    ]));
    let sheet_id = e.project().sheets[0].id;
    let (coil, contact) = (by_value(e.project(), "B")[0], by_value(e.project(), "C")[0]);
    let mut s = get(&e, coil);
    s.reference = "K10".into();
    e.execute_as(Command::UpdateEntity { sheet_id, entity: Entity::Symbol(s) }, EditOrigin::Agent).unwrap();
    e.execute(Command::MoveEntities { sheet_id, ids: vec![contact], dx: 25.0, dy: 0.0 }).unwrap();
    let before = text(&e);
    e.revert_range(0, 1, EditOrigin::Agent).unwrap().unwrap();
    assert_eq!(get(&e, contact).at.x, 125.0);
    assert_eq!(get(&e, coil).reference, "K9");
    undo_redo_is_exact(&mut e, &before);
}

/// Swapping two references in one edit keeps each symbol on its device and each part with its symbol.
/// 1回の編集で2つの参照記号を入れ替えても、シンボルは同じ機器のままで、部品もそのシンボルに付いたまま残る。
#[test]
fn swapping_two_references_in_one_edit_swaps_only_the_names() {
    let (mut e, sheet) = engine();
    let a = add(&mut e, sheet, sym("resistor", "R1", ""));
    let b = add(&mut e, sheet, sym("resistor", "R2", "2k"));
    let devices = [a, b].map(|id| get(&e, id).device);
    let before = text(&e);
    rename_all(&mut e, &[(a, "R2"), (b, "R1")]);
    assert_eq!([a, b].map(|id| get(&e, id).reference), ["R2", "R1"]);
    assert_eq!([a, b].map(|id| get(&e, id).device), devices);
    assert_eq!([a, b].map(|id| part(e.project(), get(&e, id).device.unwrap()).map(str::to_string)), [None, Some("2k".into())]);
    undo_redo_is_exact(&mut e, &before);
}

/// Renumbering R1, R2, R3 to R2, R3, R4 in one edit keeps the three devices and their parts.
/// R1・R2・R3を1回の編集でR2・R3・R4に振り直しても、3台の機器と部品はそのまま残る。
#[test]
fn shifting_references_in_one_edit_keeps_every_device() {
    let (mut e, sheet) = engine();
    let ids = [("R1", ""), ("R2", "2k"), ("R3", "")].map(|(r, v)| add(&mut e, sheet, sym("resistor", r, v)));
    let devices = ids.map(|id| get(&e, id).device);
    rename_all(&mut e, &[(ids[0], "R2"), (ids[1], "R3"), (ids[2], "R4")]);
    assert_eq!(ids.map(|id| get(&e, id).device), devices);
    assert_eq!(e.project().devices.values().filter(|d| !d.parts.is_empty()).count(), 1);
}

/// Renaming a relay to the reference of a coil that already exists is refused.
/// リレーを、既にあるコイルの参照記号へ改名する編集は断る。
#[test]
fn renaming_a_relay_to_a_used_reference_is_refused() {
    let (mut e, sheet) = engine();
    add(&mut e, sheet, sym("relay_coil", "K1", "A"));
    let ids = [add(&mut e, sheet, sym("relay_coil", "K2", "B")), add(&mut e, sheet, sym("relay_contact_no", "K2", ""))];
    let before = text(&e);
    let commands = ids.iter().map(|id| {
        let mut s = get(&e, *id);
        s.reference = "K1".into();
        Command::UpdateEntity { sheet_id: sheet, entity: Entity::Symbol(s) }
    });
    let commands = commands.collect();
    assert!(e.execute_batch(commands, EditOrigin::User).is_err());
    assert_eq!(text(&e), before);
}

/// Renaming a part to the reference of a deleted part does not hand it the deleted part's number.
/// 削除した部品の参照記号へ改名しても、削除した部品の型番は付かない。
#[test]
fn renaming_to_the_reference_of_a_deleted_part_does_not_take_its_part_number() {
    let (mut e, sheet) = engine();
    let bought = add(&mut e, sheet, sym("resistor", "R2", "2k"));
    let bare = add(&mut e, sheet, sym("resistor", "R1", ""));
    let device = get(&e, bare).device;
    delete(&mut e, sheet, &[bought]);
    update(&mut e, bare, |s| s.reference = "R2".into());
    assert_eq!(get(&e, bare).device, device);
    assert_eq!(part(e.project(), device.unwrap()), None);
}

/// Changing a contact into a second coil is refused, because one reference would then name two devices.
/// 接点を2つ目のコイルに変える編集は、1つの参照記号が2台を指すことになるので断り、何も変えない。
#[test]
fn a_contact_changed_into_a_second_coil_is_refused() {
    let (mut e, sheet) = engine();
    add(&mut e, sheet, sym("relay_coil", "K1", "A"));
    let contact = add(&mut e, sheet, sym("relay_contact_no", "K1", ""));
    let before = text(&e);
    let mut coil = get(&e, contact);
    coil.symbol_id = "relay_coil".into();
    let refused = e.execute(Command::UpdateEntity { sheet_id: sheet, entity: Entity::Symbol(coil) });
    assert!(matches!(refused, Err(CoreError::InvalidCommand(_))), "{refused:?}");
    assert_eq!(text(&e), before);
}

/// References that differ only in surrounding spaces are one tag and the text on the drawing stays as typed; upper and lower case are different tags.
/// 前後の空白だけが違う参照記号は同じタグとして扱い、図面の文字は入力したまま残る。大文字と小文字は別のタグになる。
#[test]
fn spaces_around_a_reference_are_ignored_and_case_is_not() {
    let (mut e, sheet) = engine();
    let coil = add(&mut e, sheet, sym("relay_coil", "K1", ""));
    let spaced = add(&mut e, sheet, sym("relay_contact_no", " K1 ", ""));
    let lower = add(&mut e, sheet, sym("relay_contact_no", "k1", ""));
    assert_eq!(get(&e, spaced).device, get(&e, coil).device);
    assert_eq!(get(&e, spaced).reference, " K1 ");
    assert_ne!(get(&e, lower).device, get(&e, coil).device);
}

/// Renaming a part while a comparison sheet still shows the old reference keeps the device with the real part, and discarding the comparison leaves no device behind.
/// 整え案に前の参照記号が残っているときに部品を改名しても、機器は元の図面の部品に付いたまま残る。案を破棄すると余分な機器は残らない。
#[test]
fn renaming_beside_a_comparison_sheet_keeps_the_device_and_leaves_nothing_behind() {
    let (mut e, sheet) = engine();
    let r = add(&mut e, sheet, sym("resistor", "R1", "1k"));
    let device = get(&e, r).device;
    let original = e.project().sheet(sheet).unwrap().clone();
    let (commands, run) = madake_base::variants::start_commands(&original, 1, 1).unwrap();
    e.execute_batch(commands, EditOrigin::User).unwrap();
    let before = text(&e);
    update(&mut e, r, |s| s.reference = "R5".into());
    assert_eq!(get(&e, r).device, device);
    let copy = get(&e, run.variants[0].id_map[&r]);
    assert_eq!(copy.reference, "R1");
    assert_ne!(copy.device, device);
    undo_redo_is_exact(&mut e, &before);
    e.execute(Command::RemoveSheet { sheet_id: run.variants[0].sheet_id }).unwrap();
    assert_eq!(e.project().devices.keys().copied().collect::<Vec<_>>(), [device.unwrap()]);
}

/// A batch refused halfway leaves the drawing, the device table and the history as they were.
/// 途中で断られたまとめての編集は、図面も機器表も履歴も変えない。
#[test]
fn a_refused_batch_leaves_the_device_table_unchanged() {
    let (mut e, sheet) = engine();
    let r = add(&mut e, sheet, sym("resistor", "R1", "1k"));
    let (before, depth) = (text(&e), e.undo_depth());
    let mut s = get(&e, r);
    s.reference = "R9".into();
    let commands = vec![
        Command::UpdateEntity { sheet_id: sheet, entity: Entity::Symbol(s) },
        Command::AddEntity { sheet_id: sheet, entity: sym("relay_coil", "K1", "") },
        Command::RestoreDevices { devices: Vec::new(), remove: Vec::new(), links: Vec::new() },
    ];
    assert!(e.execute_batch(commands, EditOrigin::Mcp).is_err());
    assert_eq!((text(&e), e.undo_depth()), (before, depth));
}

/// A device kept only for its part is counted by none of the parts list, the device tree, the panel list and the checks.
/// 部品だけを残した機器は、部品表・機器ツリー・盤の未配置の一覧・検証のどれにも数えない。
#[test]
fn a_device_without_symbols_is_not_counted_anywhere() {
    let (mut e, sheet) = engine();
    add(&mut e, sheet, sym("resistor", "R1", "1k"));
    let gone = add(&mut e, sheet, sym("relay_coil", "K1", "DEMO-RLY"));
    let outputs = |e: &Engine| {
        let p = e.project();
        [
            format!("{:?}", madake_base::reports::bom_rows(p)),
            format!("{:?}", madake_base::search::device_tree(p)),
            format!("{:?}", madake_base::panel::unplaced_components(p, &Default::default())),
            format!("{:?}", madake_base::verify::verify_project(p)),
        ]
    };
    delete(&mut e, sheet, &[gone]);
    assert_eq!(e.project().devices.len(), 2);
    let with_orphan = outputs(&e);
    let mut without = e.project().clone();
    without.devices.retain(|_, d| d.tag.product != "K1");
    assert_eq!(with_orphan, outputs(&Engine::new(without)));
    assert!(with_orphan.iter().all(|t| !t.contains("DEMO-RLY")));
}

/// A file of the previous format that already has fields of another format change, or that already has devices, opens with its devices intact.
/// 前の形式のファイルに、ほかの形式の変更で増えた項目や機器表が既にあっても、機器はそのまま開く。
#[test]
fn migration_works_beside_the_fields_of_another_format_change() {
    let mut json: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(fixture()).unwrap()).unwrap();
    json["wire_numbers"] = json!({});
    json["added_by_another_change"] = json!({ "a": 1 });
    let dir = TempDir::new("other-fields");
    let path = dir.0.join("a.mdkproj");
    std::fs::write(&path, json.to_string()).unwrap();
    let first = load_project(&path).unwrap();
    assert_eq!(first.devices, old().devices);
    save_project(&path, &first).unwrap();
    let mut saved: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    saved["format_version"] = json!(DEVICE_TABLE_FORMAT - 1);
    std::fs::write(&path, saved.to_string()).unwrap();
    assert_eq!(serde_json::to_value(load_project(&path).unwrap()).unwrap(), serde_json::to_value(first).unwrap());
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

/// A second resistor with a used reference is refused, and nothing is renamed.
/// 使用中の参照記号の抵抗をもう1個置く操作は断り、参照記号を勝手に変えない。
#[test]
fn a_second_part_with_a_used_reference_is_refused() {
    let (mut e, sheet) = engine();
    add(&mut e, sheet, sym("resistor", "R1", "1k"));
    let before = text(&e);
    let refused = e.execute(Command::AddEntity { sheet_id: sheet, entity: sym("resistor", "R1", "2k") });
    assert!(refused.is_err());
    assert_eq!(text(&e), before);
    assert_eq!(tagged(e.project(), "R1").len(), 1);
}

/// A power mark has no device, and the patch of an added part carries its device.
/// 電源の印は機器を持たない。部品のシンボルを置いた通知には、機器の追加とシンボルの機器idが入る。
#[test]
fn the_patch_carries_the_device_and_an_unnamed_symbol_has_none() {
    let (mut e, sheet) = engine();
    let unnamed = add(&mut e, sheet, sym("power_rail", "", "24V"));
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
    // 同じ参照記号の抵抗2本は、前の形式の図面にだけある
    let mut e = Engine::new(migrated(&[("resistor", "R1", "1k"), ("resistor", "R1", "2k")]));
    let (a, b) = (by_value(e.project(), "1k")[0], by_value(e.project(), "2k")[0]);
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

/// A newly placed part that reuses the reference of a deleted one does not take over the ratings typed for the old part, and undo brings them back exactly.
/// 削除した部品の参照記号を使って新しく置いた部品は、前の部品に入力した定格を引き継がない。元に戻すと、前の定格がそのまま戻る。
#[test]
fn a_new_part_does_not_take_over_the_ratings_of_a_deleted_one() {
    for value in ["", "DEMO-L2"] {
        let (mut e, sheet) = engine();
        let old = add(&mut e, sheet, sym("inductor", "L1", "DEMO-L1"));
        let device = get(&e, old).device.unwrap();
        let values = serde_json::from_value(json!({ "rated_a": 2.0 })).unwrap();
        e.execute(Command::SetDeviceElectrical { id: device, values }).unwrap();
        delete(&mut e, sheet, &[old]);
        assert!(!e.project().devices[&device].electrical.is_empty(), "部品だけの機器はそのまま");
        let before = text(&e);
        let new = add(&mut e, sheet, sym("inductor", "L1", value));
        let now = get(&e, new).device.unwrap();
        assert!(e.project().devices[&now].electrical.is_empty(), "{:?}", e.project().devices[&now].electrical);
        undo_redo_is_exact(&mut e, &before);
    }
}

/// A symbol put back with the device id of the deleted one (cut and paste) keeps the ratings typed for it.
/// 削除した部品を、同じ機器の指し先のまま置き直す (切り取りと貼り付け) と、入力した定格は残る。
#[test]
fn a_part_pasted_back_on_its_device_keeps_the_ratings() {
    let (mut e, sheet) = engine();
    let old = add(&mut e, sheet, sym("inductor", "L1", "DEMO-L1"));
    let device = get(&e, old).device.unwrap();
    let values = serde_json::from_value(json!({ "rated_a": 2.0 })).unwrap();
    e.execute(Command::SetDeviceElectrical { id: device, values }).unwrap();
    let kept = e.project().devices[&device].electrical.clone();
    let pasted = get(&e, old);
    delete(&mut e, sheet, &[old]);
    let again = add(&mut e, sheet, Entity::Symbol(pasted));
    assert_eq!(get(&e, again).device, Some(device));
    assert_eq!(e.project().devices[&device].electrical, kept);
}

/// A copy of a contact joins the relay, while a copy of a resistor with the same reference is refused.
/// 接点の写しは同じリレーに入り、同じ参照記号の抵抗の写しは断られる。
#[test]
fn copies_join_only_where_a_device_can_be_shared() {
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
    assert_eq!(get(&e, contact_copy).device, get(&e, contact).device);
    let resistor_copy = copy(&e, resistor);
    let before = text(&e);
    assert!(e.execute(Command::AddEntity { sheet_id: sheet, entity: resistor_copy }).is_err());
    assert_eq!(text(&e), before);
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
    assert_eq!(tagged(e.project(), "SW2").len(), 1, "番号の無い参照記号の写しは番号を付けて別の機器");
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
    let result = e.execute(Command::RestoreDevices { devices: Vec::new(), remove: Vec::new(), links: Vec::new() });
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

/// A relay copied under a new reference stays together: the copied coil and contact share one new device.
/// 新しい参照記号で写したリレーは分かれず、写しのコイルと接点が1台の新しい機器になる。
#[test]
fn a_relay_added_with_a_new_reference_stays_together() {
    let (mut e, sheet) = engine();
    let ids = [add(&mut e, sheet, sym("relay_coil", "K1", "")), add(&mut e, sheet, sym("relay_contact_no", "K1", ""))];
    let original = get(&e, ids[0]).device;
    let commands = ids
        .iter()
        .rev()
        .map(|id| {
            let mut s = get(&e, *id);
            s.id = Uuid::new_v4();
            (s.reference, s.device, s.function) = ("K2".into(), None, None);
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

/// Placing a reserved contact of a relay whose symbols were all deleted keeps the ratings typed for that relay.
/// シンボルを全部削除したリレーの未配置の接点を置いても、そのリレーに入力した定格は残る。
#[test]
fn placing_a_contact_keeps_the_ratings_of_its_relay() {
    let (mut e, sheet) = engine();
    let coil = add(&mut e, sheet, sym("relay_coil", "K1", "DEMO-K1"));
    let device = get(&e, coil).device.unwrap();
    let values = serde_json::from_value(json!({ "coil_a": 0.1 })).unwrap();
    e.execute(Command::SetDeviceElectrical { id: device, values }).unwrap();
    let kept = e.project().devices[&device].electrical.clone();
    delete(&mut e, sheet, &[coil]);
    let contact = add(&mut e, sheet, sym("relay_contact_no", "K1", ""));
    assert_eq!(get(&e, contact).device, Some(device));
    assert_eq!(e.project().devices[&device].electrical, kept);
}

/// A new switch does not take over the contact rating typed for a deleted switch with the same reference.
/// 新しく置いたスイッチは、同じ参照記号の削除したスイッチに入力した接点の定格を引き継がない。
#[test]
fn a_new_switch_drops_the_rating_of_a_deleted_one() {
    let (mut e, sheet) = engine();
    let old = add(&mut e, sheet, sym("switch_spst", "SW1", "DEMO-SW"));
    let device = get(&e, old).device.unwrap();
    let values = serde_json::from_value(json!({ "contact_a": 5.0 })).unwrap();
    e.execute(Command::SetDeviceElectrical { id: device, values }).unwrap();
    delete(&mut e, sheet, &[old]);
    let new = add(&mut e, sheet, sym("switch_spst", "SW1", ""));
    let now = get(&e, new).device.unwrap();
    assert!(e.project().devices[&now].electrical.is_empty());
}

/// Moving a part to another sheet in one edit, as a deletion and an addition without a device id, keeps its typed ratings; replacing it with another part number does not.
/// 部品をほかのシートへ1回の編集 (削除と、機器の指定がない追加) で移すと、入力した定格は残る。別の型番の部品に置き換えたときは残らない。
#[test]
fn a_part_moved_to_another_sheet_in_one_edit_keeps_its_ratings() {
    for (value, kept) in [("DEMO-F1", true), ("DEMO-F2", false)] {
        let (mut e, sheet) = engine();
        e.execute(serde_json::from_value(json!({"type": "add_sheet", "name": "2", "size": "A3", "orientation": "Landscape"})).unwrap()).unwrap();
        let other = e.project().sheets[1].id;
        let old = add(&mut e, sheet, sym("fuse", "F1", "DEMO-F1"));
        let device = get(&e, old).device.unwrap();
        let values = serde_json::from_value(json!({ "rated_a": 2.0 })).unwrap();
        e.execute(Command::SetDeviceElectrical { id: device, values }).unwrap();
        let before = text(&e);
        let new = sym("fuse", "F1", value);
        let id = new.id();
        let edit = vec![
            Command::DeleteEntities { sheet_id: sheet, ids: vec![old] },
            Command::AddEntity { sheet_id: other, entity: new },
        ];
        e.execute_batch(edit, EditOrigin::User).unwrap();
        let now = get(&e, id).device.unwrap();
        assert_eq!(!e.project().devices[&now].electrical.is_empty(), kept, "{value}");
        undo_redo_is_exact(&mut e, &before);
    }
}

/// Cutting a part and pasting it on another sheet keeps the ratings typed for it.
/// 部品を切り取ってほかのシートへ貼り付けても、入力した定格は残る。
#[test]
fn a_part_cut_and_pasted_keeps_its_ratings() {
    let (mut e, sheet) = engine();
    e.execute(serde_json::from_value(json!({"type": "add_sheet", "name": "2", "size": "A3", "orientation": "Landscape"})).unwrap()).unwrap();
    let other = e.project().sheets[1].id;
    let old = add(&mut e, sheet, sym("fuse", "F1", "DEMO-F1"));
    let device = get(&e, old).device.unwrap();
    let values = serde_json::from_value(json!({ "rated_a": 2.0 })).unwrap();
    e.execute(Command::SetDeviceElectrical { id: device, values }).unwrap();
    let rated = |e: &Engine, sheet: SheetId| {
        let ids: Vec<Uuid> = e.project().sheet(sheet).unwrap().entities.keys().copied().collect();
        let view = madake_base::electrical::view(e.project(), sheet, &ids, &Default::default()).unwrap();
        view.fields.into_iter().find(|f| f.field == madake_base::electrical_data::Field::RatedA).unwrap().text
    };
    let typed = rated(&e, sheet);
    assert!(typed.contains('2'), "{typed}");
    let meta = serde_json::from_value(json!({"name": "m"})).unwrap();
    let copied = madake_base::macros::save_macro(e.project(), sheet, &[old], &meta).unwrap();
    delete(&mut e, sheet, &[old]);
    let at = madake_base::geometry::Point::new(50.0, 50.0);
    madake_base::macros::insert_macro(&mut e, &copied, None, None, other, at, 0, EditOrigin::User).unwrap();
    assert_eq!(rated(&e, other), typed);
}

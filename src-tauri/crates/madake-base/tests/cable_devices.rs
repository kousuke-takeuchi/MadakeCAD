//! ケーブルのデバイス (設計 `2026-12-25-connection-model-design.md` の段階6)。

use std::path::PathBuf;

use madake_base::cable_device::{
    check_devices, CoreDef, CABLE_CORE_DUPLICATE, CABLE_CORE_FREE, CABLE_CORE_UNKNOWN, CABLE_DEVICE_FORMAT,
};
use madake_base::device::{Device, DeviceKind, DeviceTag};
use madake_base::io::{load_project, load_project_with_notes, project_text};
use madake_base::macros::{insert_macro, save_macro, MacroMeta};
use madake_base::model::{Cable, CableCore, CableShield, CoreEnd, Entity, Project, FORMAT_VERSION};
use madake_base::parts::{Part, PartsDb};
use madake_base::{Command, EditOrigin, Engine, Point, SheetId};
use serde_json::{json, Value};
use uuid::Uuid;

fn id(n: u32) -> Uuid {
    format!("00000000-0000-0000-0000-{n:012}").parse().unwrap()
}

fn run(engine: &mut Engine, command: Command) {
    engine.execute(command).unwrap();
}

fn engine() -> (Engine, SheetId) {
    let engine = Engine::new(Project::new("sample"));
    let sheet = engine.project().sheets[0].id;
    (engine, sheet)
}

fn core(name: &str, color: &str) -> CableCore {
    CableCore { core: name.into(), color: color.into(), ..Default::default() }
}

fn drawing(n: u32, reference: &str, cores: &[&str]) -> Cable {
    Cable {
        id: id(n),
        reference: reference.into(),
        part_no: "SAMPLE-CBL".into(),
        core_count: 4,
        sq: 0.75,
        points: vec![Point::new(f64::from(n), 40.0), Point::new(f64::from(n), 80.0)],
        cores: cores.iter().map(|c| core(c, "black")).collect(),
        shield: None,
        length_m: Some(5.0),
        run: Vec::new(),
        device: None,
    }
}

fn add(engine: &mut Engine, sheet_id: SheetId, cable: Cable) {
    run(engine, Command::AddEntity { sheet_id, entity: Entity::Cable(cable) });
}

fn update(engine: &mut Engine, sheet_id: SheetId, n: u32, edit: impl FnOnce(&mut Cable)) {
    let mut c = get(engine, n);
    edit(&mut c);
    run(engine, Command::UpdateEntity { sheet_id, entity: Entity::Cable(c) });
}

fn get_in(project: &Project, n: u32) -> Cable {
    project
        .sheets
        .iter()
        .find_map(|s| match s.entities.get(&id(n)) {
            Some(Entity::Cable(c)) => Some(c.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("ケーブル {n}"))
}

fn get(engine: &Engine, n: u32) -> Cable {
    get_in(engine.project(), n)
}

fn cable_devices(project: &Project) -> Vec<&Device> {
    project.devices.values().filter(|d| d.kind == DeviceKind::Cable).collect()
}

fn device_of<'a>(engine: &'a Engine, n: u32) -> &'a Device {
    &engine.project().devices[&get(engine, n).device.expect("デバイス")]
}

fn state(engine: &Engine) -> Value {
    serde_json::to_value(engine.project()).unwrap()
}

/// 図2つが1本のケーブル W1。
fn two_drawings() -> (Engine, SheetId) {
    let (mut engine, sheet) = engine();
    add(&mut engine, sheet, drawing(1, "W1", &["1", "2"]));
    add(&mut engine, sheet, drawing(2, "W1", &["3"]));
    (engine, sheet)
}

fn codes(engine: &Engine) -> Vec<String> {
    let project = engine.project();
    project.sheets.iter().flat_map(|s| check_devices(project, s)).map(|d| d.code).collect()
}

fn table(keys: &[(&str, &str)]) -> Vec<CoreDef> {
    keys.iter().map(|(k, c)| CoreDef { key: (*k).into(), color: (*c).into(), sq: None }).collect()
}

/// A new cable with a reference gets a cable device that holds its part number, core count and length.
/// 参照記号のあるケーブルを追加すると、型番・芯数・長さを持つケーブルのデバイスができる。
#[test]
fn a_new_cable_gets_a_device() {
    let (mut engine, sheet) = engine();
    add(&mut engine, sheet, drawing(1, "W1", &["1", "2"]));
    let device = device_of(&engine, 1);
    assert_eq!(device.tag.product, "W1");
    assert_eq!(device.parts[0].part_no, "SAMPLE-CBL");
    let content = device.content.cable().unwrap();
    assert_eq!((content.core_count, content.length_m, content.defined), (4, Some(5.0), false));
    assert_eq!(content.cores.iter().map(|c| c.key.as_str()).collect::<Vec<_>>(), ["1", "2"]);
}

/// A cable without a reference has no device.
/// 参照記号の無いケーブルには、デバイスができない。
#[test]
fn a_cable_without_a_reference_has_no_device() {
    let (mut engine, sheet) = engine();
    add(&mut engine, sheet, drawing(1, "", &["1"]));
    assert_eq!(get(&engine, 1).device, None);
    assert!(cable_devices(engine.project()).is_empty());
}

/// Two drawings with the same reference, the same data and different cores are one cable.
/// 参照記号と内容が同じで、使う芯が違う2つの図は、1本のケーブルになる。
#[test]
fn drawings_with_different_cores_are_one_cable() {
    let (engine, _) = two_drawings();
    assert_eq!(get(&engine, 1).device, get(&engine, 2).device);
    assert_eq!(cable_devices(engine.project()).len(), 1);
    assert_eq!(device_of(&engine, 1).content.cable().unwrap().cores.len(), 3);
}

/// Drawings that would use one core twice stay separate cables, and verification warns about each drawing.
/// 同じ芯を2回使う図は別のケーブルのままになり、検証はそれぞれの図に警告を出す。
#[test]
fn a_core_used_twice_is_never_merged_and_is_reported() {
    let (mut engine, sheet) = engine();
    add(&mut engine, sheet, drawing(1, "W1", &["1"]));
    add(&mut engine, sheet, drawing(2, "W1", &["1"]));
    assert_ne!(get(&engine, 1).device, get(&engine, 2).device);
    assert_eq!(codes(&engine), [CABLE_CORE_DUPLICATE, CABLE_CORE_DUPLICATE]);
}

/// Changing the part number of one drawing changes every drawing of the cable, and undo restores all of them.
/// 1つの図の型番を変えると、そのケーブルのすべての図が変わる。元に戻すと、すべて戻る。
#[test]
fn data_edits_reach_every_drawing_and_undo_exactly() {
    let (mut engine, sheet) = two_drawings();
    let before = state(&engine);
    update(&mut engine, sheet, 1, |c| c.part_no = "SAMPLE-CBL-2".into());
    assert_eq!(get(&engine, 2).part_no, "SAMPLE-CBL-2");
    let after = state(&engine);
    engine.undo().unwrap();
    assert_eq!(state(&engine), before);
    engine.redo().unwrap();
    assert_eq!(state(&engine), after);
}

/// Renaming the only drawing of a cable renames its device.
/// ケーブルの図が1つだけのとき、参照記号を変えるとデバイスの参照記号が変わる。
#[test]
fn renaming_a_lone_drawing_renames_the_device() {
    let (mut engine, sheet) = engine();
    add(&mut engine, sheet, drawing(1, "W1", &["1"]));
    let device = get(&engine, 1).device;
    update(&mut engine, sheet, 1, |c| c.reference = "W5".into());
    assert_eq!(get(&engine, 1).device, device);
    assert_eq!(device_of(&engine, 1).tag.product, "W5");
}

/// Renaming one of two drawings takes it out of the cable; renaming it back joins them again.
/// 2つある図の片方の参照記号を変えると別のケーブルになり、戻すとまた1本になる。
#[test]
fn renaming_one_drawing_splits_and_joins() {
    let (mut engine, sheet) = two_drawings();
    update(&mut engine, sheet, 2, |c| c.reference = "W2".into());
    assert_ne!(get(&engine, 1).device, get(&engine, 2).device);
    assert_eq!(device_of(&engine, 1).tag.product, "W1");
    update(&mut engine, sheet, 2, |c| c.reference = "W1".into());
    assert_eq!(get(&engine, 1).device, get(&engine, 2).device);
    assert_eq!(cable_devices(engine.project()).len(), 1);
}

/// Deleting the last drawing removes the cable device, and undo brings it back unchanged.
/// 最後の図を削除するとケーブルのデバイスも削除され、元に戻すと元のとおりに戻る。
#[test]
fn the_device_goes_with_its_last_drawing() {
    let (mut engine, sheet) = two_drawings();
    let before = state(&engine);
    run(&mut engine, Command::DeleteEntities { sheet_id: sheet, ids: vec![id(1), id(2)] });
    assert!(cable_devices(engine.project()).is_empty());
    engine.undo().unwrap();
    assert_eq!(state(&engine), before);
}

/// Renaming the cable device renames every drawing of the cable.
/// ケーブルのデバイスの参照記号を変えると、すべての図の参照記号が変わる。
#[test]
fn renaming_the_device_renames_the_drawings() {
    let (mut engine, _) = two_drawings();
    let device = get(&engine, 1).device.unwrap();
    let before = state(&engine);
    run(&mut engine, Command::UpdateDevice {
        id: device,
        tag: Some(DeviceTag { product: "W7".into(), ..Default::default() }),
        parts: None,
        description: None,
        attrs: None,
        tag_fixed: None,
    });
    assert_eq!((get(&engine, 1).reference.as_str(), get(&engine, 2).reference.as_str()), ("W7", "W7"));
    engine.undo().unwrap();
    assert_eq!(state(&engine), before);
}

/// Setting the core table sets the colours and sizes of the drawn cores and the core count.
/// 芯の表を設定すると、描いてある芯の色と線径、ケーブルの芯数が表のとおりになる。
#[test]
fn the_core_table_gives_the_colours() {
    let (mut engine, _) = two_drawings();
    let device = get(&engine, 1).device.unwrap();
    let before = state(&engine);
    let mut cores = table(&[("1", "brown"), ("2", "white"), ("3", "red"), ("4", "green")]);
    cores[1].sq = Some(0.3);
    run(&mut engine, Command::SetCableCores { cable: device, cores });
    let one = get(&engine, 1);
    assert_eq!(one.cores[0].color, "brown");
    assert_eq!((one.cores[0].sq_in(&one), one.cores[1].sq_in(&one)), (0.75, 0.3));
    assert_eq!(one.core_count, 4);
    assert_eq!(codes(&engine), [CABLE_CORE_FREE]);
    engine.undo().unwrap();
    assert_eq!(state(&engine), before);
}

/// An empty core table goes back to the table collected from the drawn cores.
/// 空の芯の表を設定すると、描いてある芯を集めた表に戻る。
#[test]
fn an_empty_core_table_is_collected_from_the_drawings() {
    let (mut engine, _) = two_drawings();
    let device = get(&engine, 1).device.unwrap();
    run(&mut engine, Command::SetCableCores { cable: device, cores: table(&[("A", "")]) });
    run(&mut engine, Command::SetCableCores { cable: device, cores: Vec::new() });
    let content = device_of(&engine, 1).content.cable().unwrap().clone();
    assert!(!content.defined);
    assert_eq!(content.cores.iter().map(|c| c.key.as_str()).collect::<Vec<_>>(), ["1", "2", "3"]);
}

/// A drawn core that is not in the core table stays on the drawing and is reported.
/// 芯の表に無い芯は、図面に残したまま検証で指摘する。
#[test]
fn a_core_outside_the_table_is_reported_and_kept() {
    let (mut engine, _) = two_drawings();
    let device = get(&engine, 1).device.unwrap();
    run(&mut engine, Command::SetCableCores { cable: device, cores: table(&[("1", "brown"), ("2", "white")]) });
    assert_eq!(get(&engine, 2).cores[0].core, "3");
    assert_eq!(codes(&engine), ["erc.cable_core_overflow", CABLE_CORE_UNKNOWN]);
}

/// A core table with a blank or repeated core name is refused.
/// 芯の呼びが空欄か重複している芯の表は、受け付けない。
#[test]
fn a_core_table_needs_unique_names() {
    let (mut engine, _) = two_drawings();
    let device = get(&engine, 1).device.unwrap();
    for cores in [table(&[("1", ""), ("1", "")]), table(&[("", "")])] {
        assert!(engine.execute(Command::SetCableCores { cable: device, cores }).is_err());
    }
}

/// Assigning a core of a single-line cable sets where it goes, and leaving out both ends frees the core.
/// 1本線のケーブルの芯に行き先を設定でき、両端を省くと芯が空きになる。
#[test]
fn a_core_of_a_single_line_cable_is_assigned_and_freed() {
    let (mut engine, sheet) = engine();
    for (n, x) in [(11, 50.0), (12, 150.0)] {
        let entity = serde_json::from_value(json!({"kind": "symbol", "id": id(n), "symbol_id": "terminal_block_4p",
            "at": {"x": x, "y": 60.0}, "reference": format!("TB{n}")}))
        .unwrap();
        run(&mut engine, Command::AddEntity { sheet_id: sheet, entity });
    }
    let pin = |n: u32, p: &str| Some(CoreEnd::Pin { part: id(n), pin: p.into(), index: None, contact: None });
    let mut c = drawing(1, "W1", &[]);
    c.points.clear();
    c.run = vec![Point::new(57.5, 60.0), Point::new(142.5, 60.0)];
    add(&mut engine, sheet, c);
    let device = get(&engine, 1).device.unwrap();
    let assign = |a, b| Command::AssignCore { cable: device, core: "2".into(), end_a: a, end_b: b };
    run(&mut engine, assign(pin(11, "2"), pin(12, "2")));
    assert_eq!(get(&engine, 1).cores[0].end_b, pin(12, "2"));
    run(&mut engine, assign(None, None));
    assert!(get(&engine, 1).cores.is_empty());
}

/// Adding a cable with the reference of an existing one continues that cable with the unused cores.
/// 既存のケーブルと同じ参照記号で追加すると、そのケーブルの続きになり、使っていない芯が割り当たる。
#[test]
fn adding_a_cable_with_an_existing_reference_takes_the_unused_cores() {
    let (mut engine, sheet) = engine();
    add(&mut engine, sheet, drawing(1, "W1", &["1", "2"]));
    let mut next = drawing(2, "W1", &["1"]);
    (next.part_no, next.length_m, next.sq) = (String::new(), None, 0.0);
    run(&mut engine, Command::AddCable { sheet_id: sheet, cable: next });
    let next = get(&engine, 2);
    assert_eq!(next.device, get(&engine, 1).device);
    assert_eq!((next.part_no.as_str(), next.sq, next.length_m), ("SAMPLE-CBL", 0.75, Some(5.0)));
    assert!(next.cores.iter().all(|c| c.core != "1" && c.core != "2"), "{:?}", next.cores);
}

/// A shield drain core does not count against the core count.
/// ドレイン線の芯は、芯数に数えない。
#[test]
fn the_drain_core_is_not_counted() {
    let (mut engine, sheet) = engine();
    let mut c = drawing(1, "W1", &["1", "SH"]);
    c.core_count = 1;
    c.shield = Some(CableShield { grounded: true, drain_core: Some("SH".into()) });
    add(&mut engine, sheet, c);
    let device = get(&engine, 1).device.unwrap();
    run(&mut engine, Command::SetCableCores { cable: device, cores: table(&[("1", "black"), ("SH", "")]) });
    assert_eq!(get(&engine, 1).core_count, 1);
}

/// Duplicating a sheet copies the cable as a second cable with the same reference and the same core table.
/// シートを複製すると、同じ参照記号と芯の表を持つ、もう1本のケーブルになる。
#[test]
fn duplicating_a_sheet_copies_the_cable() {
    let (mut engine, sheet) = engine();
    add(&mut engine, sheet, drawing(1, "W1", &["1"]));
    let device = get(&engine, 1).device.unwrap();
    run(&mut engine, Command::SetCableCores { cable: device, cores: table(&[("1", "brown"), ("2", "white")]) });
    let before = state(&engine);
    run(&mut engine, Command::DuplicateSheet { sheet_id: sheet, name: None });
    let devices = cable_devices(engine.project());
    assert_eq!(devices.len(), 2);
    assert!(devices.iter().all(|d| d.content.cable().unwrap().cores.len() == 2), "{devices:?}");
    engine.undo().unwrap();
    assert_eq!(state(&engine), before);
}

/// A proposal sheet points at the same cable and never changes it.
/// 整え案のシートの図は同じケーブルを指し、内容を変えても元のケーブルは変わらない。
#[test]
fn a_variant_sheet_never_changes_the_cable() {
    let (mut engine, sheet) = engine();
    add(&mut engine, sheet, drawing(1, "W1", &["1"]));
    let original = engine.project().sheets[0].clone();
    let (commands, _) = madake_base::variants::start_commands(&original, 1, 1).unwrap();
    engine.execute_batch(commands, EditOrigin::User).unwrap();
    assert_eq!(cable_devices(engine.project()).len(), 1);
    let variant = engine.project().sheets[1].id;
    let copy = engine.project().sheets[1].entities.values().next().unwrap().clone();
    let Entity::Cable(mut c) = copy else { panic!() };
    c.length_m = Some(9.0);
    run(&mut engine, Command::UpdateEntity { sheet_id: variant, entity: Entity::Cable(c) });
    assert_eq!(get(&engine, 1).length_m, Some(5.0));
}

/// A saved macro carries no cable device, and inserting it makes a new cable with a new reference.
/// マクロにはケーブルのデバイスを保存せず、挿入すると新しい参照記号の新しいケーブルになる。
#[test]
fn a_macro_inserts_a_new_cable() {
    let (mut engine, sheet) = engine();
    add(&mut engine, sheet, drawing(1, "W1", &["1"]));
    let meta = MacroMeta { name: "cable".into(), ..Default::default() };
    let saved = save_macro(engine.project(), sheet, &[id(1)], &meta).unwrap();
    assert!(!serde_json::to_string(&saved).unwrap().contains("\"device\""));
    insert_macro(&mut engine, &saved, None, None, sheet, Point::new(200.0, 100.0), 0, EditOrigin::User).unwrap();
    assert_eq!(cable_devices(engine.project()).len(), 2);
}

/// A saved and reopened drawing keeps its cable devices byte for byte.
/// 保存して開き直しても、ケーブルのデバイスは変わらない。
#[test]
fn a_reopened_drawing_keeps_the_devices() {
    let (mut engine, _) = two_drawings();
    let device = get(&engine, 1).device.unwrap();
    run(&mut engine, Command::SetCableCores { cable: device, cores: table(&[("1", "brown"), ("2", ""), ("3", "")]) });
    let dir = std::env::temp_dir().join(format!("madake-cable-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("a.mdkproj");
    let text = project_text(engine.project()).unwrap();
    std::fs::write(&path, &text).unwrap();
    let loaded = load_project(&path);
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(project_text(&loaded.unwrap()).unwrap(), text);
}

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/before-cable-devices.mdkproj")
}

/// Opening an older drawing keeps every cable drawing as it was and links it to a cable device.
/// 以前の形式の図面を開くと、ケーブルの図は内容を変えずにデバイスへ結び付く。
#[test]
fn an_older_drawing_keeps_every_cable() {
    let old: Value = serde_json::from_str(&std::fs::read_to_string(fixture()).unwrap()).unwrap();
    let project = load_project(&fixture()).unwrap();
    assert_eq!(project.format_version, FORMAT_VERSION);
    // 後の形式の追加があっても、このファイルはケーブルのデバイス化を通る
    assert!(FORMAT_VERSION >= CABLE_DEVICE_FORMAT);
    let new: Value = serde_json::from_str(&project_text(&project).unwrap()).unwrap();
    for (i, sheet) in old["sheets"].as_array().unwrap().iter().enumerate() {
        for (key, entity) in sheet["entities"].as_object().unwrap().iter().filter(|e| e.1["kind"] != "symbol") {
            let mut saved = new["sheets"][i]["entities"][key].clone();
            saved.as_object_mut().unwrap().remove("device");
            assert_eq!(&saved, entity, "{key}");
        }
    }
}

/// Opening an older drawing merges the drawings of one cable and keeps a core used twice apart, and says so.
/// 以前の図面を開くと、1本のケーブルの図はまとめ、同じ芯を使う図は分けたままにして、内容を知らせる。
#[test]
fn an_older_drawing_reports_what_was_merged() {
    let loaded = load_project_with_notes(&fixture()).unwrap();
    let project = &loaded.project;
    assert_eq!(get_in(project, 21).device, get_in(project, 23).device);
    assert_ne!(get_in(project, 24).device, get_in(project, 25).device);
    assert_eq!(get_in(project, 26).device, None);
    assert_eq!(cable_devices(project).len(), 4);
    assert_eq!(get_in(project, 22).shield.unwrap().drain_core, None);
    let notes: Vec<String> = loaded.migration_notes.iter().map(|n| format!("{n:?}")).collect();
    assert!(notes.iter().any(|n| n.contains("W1") && n.contains("まとめました")), "{notes:?}");
    assert!(notes.iter().any(|n| n.contains("W3") && n.contains("別のケーブル")), "{notes:?}");
}

fn part(engine: &mut Engine, sheet: SheetId, n: u32, symbol: &str, reference: &str, x: f64) {
    let entity = serde_json::from_value(json!({"kind": "symbol", "id": id(n), "symbol_id": symbol,
        "at": {"x": x, "y": 60.0}, "reference": reference}))
    .unwrap();
    run(engine, Command::AddEntity { sheet_id: sheet, entity });
}

/// W1の芯1が、シート1のTB1のピン1から、シート2のTB2のピン1へ行く図面。
fn across_sheets() -> (Engine, SheetId, SheetId) {
    let (mut engine, first) = engine();
    let sheet = serde_json::from_value(json!({"id": id(900), "name": "2", "size": "A3", "orientation": "Landscape",
        "zone_cols": 4, "zone_rows": 6, "title_block": {}, "revisions": [], "entities": {}}))
    .unwrap();
    run(&mut engine, Command::RestoreSheet { index: 1, sheet: Box::new(sheet) });
    let second = engine.project().sheets[1].id;
    part(&mut engine, first, 11, "terminal_block_4p", "TB1", 50.0);
    part(&mut engine, second, 12, "terminal_block_4p", "TB2", 150.0);
    let pin = |n: u32| Some(CoreEnd::Pin { part: id(n), pin: "1".into(), index: None, contact: None });
    let mut c = drawing(1, "W1", &[]);
    c.points.clear();
    c.run = vec![Point::new(52.5, 60.0), Point::new(147.5, 60.0)];
    c.cores = vec![CableCore { end_a: pin(11), end_b: pin(12), ..core("1", "black") }];
    add(&mut engine, first, c);
    (engine, first, second)
}

/// A core of a single-line cable can end on a part on another sheet, and both pins are then in one net.
/// 1本線のケーブルの芯はほかのシートの部品へ行けて、両方のピンは同じネットになる。
#[test]
fn a_core_across_sheets_joins_the_two_pins_into_one_net() {
    let (engine, _, _) = across_sheets();
    let netlist = madake_base::netlist::extract_netlist_project(engine.project());
    let nets: Vec<Vec<String>> = netlist
        .nets
        .iter()
        .map(|n| {
            let mut pins: Vec<String> =
                n.members.iter().flat_map(|m| m.net.pins.iter().map(|p| format!("{}:{}", p.reference, p.pin))).collect();
            pins.sort();
            pins
        })
        .collect();
    assert_eq!(nets, [["TB1:1", "TB2:1"]]);
}

/// The connection table and the wire list show a core across sheets as one connection.
/// ほかのシートへ行く芯は、接続の一覧に1つの接続として出る。
#[test]
fn a_core_across_sheets_is_one_connection() {
    let (engine, _, _) = across_sheets();
    let list = madake_base::connection_data::listing(engine.project());
    let pairs: Vec<(String, String)> = list.connections.iter().map(|c| (c.from.clone(), c.to.clone())).collect();
    assert_eq!(pairs.len(), 1, "{pairs:?}");
    assert!(pairs[0].0.starts_with("TB1") && pairs[0].1.starts_with("TB2"), "{pairs:?}");
}

/// The cable list names the part on the other sheet, and verification reports neither a detached end nor an unconnected pin.
/// ケーブル一覧はほかのシートの部品を行き先に挙げ、検証は外れた端や未接続のピンを指摘しない。
#[test]
fn a_core_across_sheets_is_not_reported_as_loose() {
    let (engine, _, _) = across_sheets();
    let row = madake_base::cable::cable_list_rows(engine.project()).remove(0);
    assert!(row.iter().any(|c| c.contains("TB1")) && row.iter().any(|c| c.contains("TB2")), "{row:?}");
    let report = madake_base::verify::verify_project(engine.project());
    let text = serde_json::to_string(&report).unwrap();
    assert!(!text.contains("cable_run_end_detached"), "{text}");
    let pins: Vec<&str> = text.matches("TB2:1").collect();
    assert!(!text.contains("TB1:1 ") && pins.is_empty(), "{text}");
}

/// A cable drawn twice is one row in the cable list and is counted once in the parts list.
/// 2つの図で描いたケーブルは、ケーブル一覧で1行になり、部品表の長さは1回だけ数える。
#[test]
fn a_cable_drawn_twice_is_one_report_row() {
    let (engine, _) = two_drawings();
    let rows = madake_base::cable::cable_list_rows(engine.project());
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!((rows[0][0].as_str(), rows[0][4].as_str(), rows[0][10].as_str()), ("W1", "5", "Sheet1"));
    let bom = madake_base::cable::cable_bom_rows(engine.project());
    assert_eq!((bom[0][1].as_str(), bom[0][4].as_str()), ("W1", "5.00 m"));
}

fn temp_dir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("madake-cable-db-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The parts database keeps the core table of a cable part; saving the part without one keeps it, and an empty one removes it.
/// 部品DBはケーブル部品の芯の表を保存する。表を指定せずに登録し直すと残り、空の表を指定すると削除される。
#[test]
fn a_cable_part_keeps_its_core_table() {
    let dir = temp_dir();
    let db = PartsDb::open(&dir.join("parts.sqlite")).unwrap();
    let part = Part { part_no: "SAMPLE-CBL".into(), cable_cores: Some(table(&[("1", "brown")])), ..Default::default() };
    db.upsert_part(&part).unwrap();
    let read = |db: &PartsDb| db.get_part("SAMPLE-CBL").unwrap().unwrap().cable_cores;
    assert_eq!(read(&db), Some(table(&[("1", "brown")])));
    db.upsert_part(&Part { cable_cores: None, ..part.clone() }).unwrap();
    assert_eq!(read(&db), Some(table(&[("1", "brown")])));
    db.upsert_part(&Part { cable_cores: Some(Vec::new()), ..part }).unwrap();
    assert_eq!(read(&db), None);
    drop(db);
    std::fs::remove_dir_all(dir).unwrap();
}

/// A parts database made before core tables opens with its parts and gains the column, and a copy of the old database stays next to it.
/// 芯の表ができる前の部品DBは、部品を保ったまま開ける。更新する前のデータベースの写しは、隣に残る。
#[test]
fn an_older_parts_database_gains_the_core_table() {
    let dir = temp_dir();
    let path = dir.join("parts.sqlite");
    let db = PartsDb::open(&path).unwrap();
    db.upsert_part(&Part { part_no: "SAMPLE-CBL".into(), ..Default::default() }).unwrap();
    drop(db);
    let conn = rusqlite::Connection::open(&path).unwrap();
    conn.execute_batch(
        "ALTER TABLE parts DROP COLUMN cable_cores; UPDATE meta SET value='10' WHERE key='schema_version';",
    )
    .unwrap();
    drop(conn);
    let db = PartsDb::open(&path).unwrap();
    assert_eq!(db.get_part("SAMPLE-CBL").unwrap().unwrap().cable_cores, None);
    drop(db);
    // 更新する前の写しは、前の版のまま残る
    let copy = rusqlite::Connection::open(dir.join("parts.v10.sqlite.bak")).unwrap();
    let version: String = copy.query_row("SELECT value FROM meta WHERE key='schema_version'", [], |r| r.get(0)).unwrap();
    assert_eq!(version, "10");
    let kept: u32 = copy.query_row("SELECT count(*) FROM parts WHERE part_no='SAMPLE-CBL'", [], |r| r.get(0)).unwrap();
    assert_eq!(kept, 1);
    drop(copy);
    std::fs::remove_dir_all(dir).unwrap();
}

/// A pasted copy of a drawing with the same reference stays a separate cable, and keeps the core table.
/// 同じ参照記号で貼り付けた図の写しは別のケーブルになり、芯の表を引き継ぐ。
#[test]
fn a_pasted_copy_is_another_cable() {
    let (mut engine, sheet) = engine();
    add(&mut engine, sheet, drawing(1, "W1", &["1"]));
    let device = get(&engine, 1).device.unwrap();
    run(&mut engine, Command::SetCableCores { cable: device, cores: table(&[("1", "brown"), ("2", "blue")]) });
    let mut copy = get(&engine, 1);
    copy.id = id(2);
    add(&mut engine, sheet, copy.clone());
    copy.id = id(3);
    copy.reference = "W9".into();
    add(&mut engine, sheet, copy);
    assert_ne!(get(&engine, 2).device, Some(device));
    assert_ne!(get(&engine, 3).device, Some(device));
    for n in [2, 3] {
        assert_eq!(device_of(&engine, n).content.cable().unwrap().cores.len(), 2);
    }
}

/// 図面を、ケーブルのデバイスができる前の版 (42) のファイルの内容にする。
fn as_version_42(project: &Project) -> String {
    let mut v: Value = serde_json::from_str(&project_text(project).unwrap()).unwrap();
    v["format_version"] = json!(42);
    let devices = v["devices"].as_object_mut().unwrap();
    devices.retain(|_, d| d["kind"] != "cable");
    for sheet in v["sheets"].as_array_mut().unwrap() {
        for e in sheet["entities"].as_object_mut().unwrap().values_mut().filter(|e| e["kind"] == "cable") {
            e.as_object_mut().unwrap().remove("device");
        }
    }
    serde_json::to_string_pretty(&v).unwrap()
}

/// An older file with cables that share a reference opens without losing or silently joining any of them, saves next to a copy of the old file, and reopens unchanged.
/// 同じ参照記号のケーブルがある以前の図面を開いても、ケーブルは無くならず、別のものがまとまることもありません。保存すると元のファイルの写しが残り、開き直しても変わりません。
#[test]
fn an_older_file_is_converted_safely() {
    let (mut engine, first) = engine();
    let other = serde_json::from_value(json!({"id": id(900), "name": "2", "size": "A3", "orientation": "Landscape",
        "zone_cols": 4, "zone_rows": 6, "title_block": {}, "revisions": [], "entities": {}}))
    .unwrap();
    run(&mut engine, Command::RestoreSheet { index: 1, sheet: Box::new(other) });
    let second = engine.project().sheets[1].id;
    // W1: 2枚のシートで芯が重なる / W2: 芯の無い同じ内容の図が2つ / W3: 部品と同じ参照記号 / 空欄
    add(&mut engine, first, drawing(1, "W1", &["1", "2"]));
    add(&mut engine, second, drawing(2, "W1", &["2", "3"]));
    add(&mut engine, first, drawing(3, "W2", &[]));
    add(&mut engine, second, drawing(4, "W2", &[]));
    part(&mut engine, first, 11, "terminal_block_4p", "W3", 50.0);
    add(&mut engine, first, drawing(5, "W3", &["1"]));
    add(&mut engine, first, drawing(6, "", &["1"]));
    let dir = temp_dir();
    let path = dir.join("a.mdkproj");
    let old = as_version_42(engine.project());
    std::fs::write(&path, &old).unwrap();

    let loaded = load_project_with_notes(&path).unwrap();
    let project = &loaded.project;
    let device = |n: u32| get_in(project, n).device;
    for n in 1..=6 {
        assert_eq!(get_in(project, n).cores, get(&engine, n).cores, "{n}");
    }
    assert_ne!(device(1), device(2));
    assert_ne!(device(3), device(4), "続きと分からないケーブルはまとめない");
    assert_eq!(device(6), None);
    let Some(Entity::Symbol(tb)) = project.sheets[0].entities.get(&id(11)) else { panic!() };
    assert!(tb.device.is_some() && tb.device != device(5));
    assert_eq!(cable_devices(project).len(), 5);
    let notes = format!("{:?}", loaded.migration_notes);
    assert!(notes.contains("W1") && notes.contains("W2"), "{notes}");

    madake_base::io::save_project(&path, project).unwrap();
    assert_eq!(std::fs::read_to_string(dir.join("a.v42.mdkproj.bak")).unwrap(), old);
    let saved = std::fs::read_to_string(&path).unwrap();
    let again = load_project(&path).unwrap();
    assert_eq!(project_text(&again).unwrap(), saved);
    std::fs::remove_dir_all(dir).unwrap();
}

/// A panel outline stays linked to its part when a cable has the same reference.
/// ケーブルと部品の参照記号が同じでも、盤の外形は部品のデバイスに結び付いたままです。
#[test]
fn a_cable_with_the_reference_of_a_part_keeps_the_panel_link() {
    let (mut engine, sheet) = engine();
    part(&mut engine, sheet, 11, "terminal_block_4p", "TB1", 50.0);
    let footprint = serde_json::from_value(json!({"kind": "footprint", "id": id(12), "reference": "TB1",
        "at": {"x": 100, "y": 100}, "w": 20, "h": 30}))
    .unwrap();
    let panel = serde_json::from_value(json!({"id": id(900), "name": "盤", "kind": "panel", "size": "A3", "orientation": "Landscape",
        "zone_cols": 4, "zone_rows": 6, "title_block": {}, "revisions": [], "entities": {}}))
    .unwrap();
    run(&mut engine, Command::RestoreSheet { index: 1, sheet: Box::new(panel) });
    run(&mut engine, Command::AddEntity { sheet_id: id(900), entity: footprint });
    let link = |e: &Engine| match e.project().sheets[1].entities.get(&id(12)) {
        Some(Entity::Footprint(f)) => f.device,
        _ => panic!(),
    };
    let before = link(&engine);
    assert!(before.is_some());
    add(&mut engine, sheet, drawing(1, "TB1", &["1"]));
    part(&mut engine, sheet, 13, "terminal_block_4p", "TB9", 150.0);
    assert_eq!(link(&engine), before);
    let reopened: Project = {
        let dir = temp_dir();
        let path = dir.join("a.mdkproj");
        std::fs::write(&path, as_version_42(engine.project())).unwrap();
        let p = load_project(&path).unwrap();
        std::fs::remove_dir_all(dir).unwrap();
        p
    };
    let Some(Entity::Footprint(f)) = reopened.sheets[1].entities.get(&id(12)) else { panic!() };
    assert_eq!(f.device, before);
}

struct Rng(u64);

impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
}

/// 図とデバイスの約束: 参照記号のある図は同じ参照記号のデバイスを指して内容が同じで、どの図も指さない
/// デバイスは無く、読み込み直しても何も変わらない。
fn assert_cables_consistent(engine: &Engine, context: &str) {
    let project = engine.project();
    let mut used = std::collections::BTreeSet::new();
    for sheet in &project.sheets {
        for e in sheet.entities.values() {
            let Entity::Cable(c) = e else { continue };
            if c.reference.is_empty() {
                assert_eq!(c.device, None, "{context}");
                continue;
            }
            let device = &project.devices[&c.device.expect(context)];
            assert_eq!(device.tag.product, c.reference, "{context}");
            let content = device.content.cable().expect(context);
            assert_eq!(
                (content.core_count, content.sq, content.length_m, &content.shield),
                (c.core_count, c.sq, c.length_m, &c.shield),
                "{context}"
            );
            used.insert(device.id);
        }
    }
    assert!(cable_devices(project).iter().all(|d| used.contains(&d.id)), "{context}");
    let text = project_text(project).unwrap();
    let dir = temp_dir();
    let path = dir.join("a.mdkproj");
    std::fs::write(&path, &text).unwrap();
    let loaded = load_project(&path);
    std::fs::remove_dir_all(dir).unwrap();
    assert_eq!(project_text(&loaded.unwrap()).unwrap(), text, "{context}");
}

/// After any series of cable edits every drawing agrees with its device, and undoing everything restores the start exactly.
/// ケーブルをどう編集しても図とデバイスは一致し、すべて元に戻すと最初の状態に戻る。
#[test]
fn random_cable_edits_stay_consistent_and_undo_exactly() {
    for seed in 1..=40u64 {
        let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let (mut engine, sheet) = engine();
        let start = state(&engine);
        let mut states = Vec::new();
        for step in 0..25u32 {
            let context = format!("seed {seed} step {step}");
            let cables: Vec<(SheetId, Cable)> = engine
                .project()
                .sheets
                .iter()
                .flat_map(|s| s.entities.values().map(move |e| (s.id, e.clone())))
                .filter_map(|(s, e)| match e {
                    Entity::Cable(c) => Some((s, c)),
                    _ => None,
                })
                .collect();
            let reference = ["W1", "W2", ""][rng.below(3) as usize];
            let cores = ["1", "2", "3"][rng.below(3) as usize];
            let action = if cables.is_empty() { 0 } else { rng.below(9) };
            let pick = cables.get(rng.below(cables.len().max(1) as u64) as usize).cloned();
            let command = match (action, pick) {
                (0, _) => {
                    let c = drawing(1000 + step, reference, &[cores]);
                    Command::AddEntity { sheet_id: sheet, entity: Entity::Cable(c) }
                }
                (kind @ 1..=5, Some((sheet_id, mut c))) => {
                    match kind {
                        1 => c.reference = reference.into(),
                        2 => c.length_m = Some(f64::from(step)),
                        3 => c.part_no = format!("SAMPLE-{}", rng.below(2)),
                        4 => c.cores = vec![core(cores, "red")],
                        _ => c.shield = Some(CableShield { grounded: rng.below(2) == 0, drain_core: None }),
                    }
                    Command::UpdateEntity { sheet_id, entity: Entity::Cable(c) }
                }
                (6, Some((sheet_id, c))) => Command::DeleteEntities { sheet_id, ids: vec![c.id] },
                (7, Some((_, Cable { device: Some(device), .. }))) => {
                    let cores = if rng.below(3) == 0 { Vec::new() } else { table(&[("1", "brown"), ("2", "")]) };
                    Command::SetCableCores { cable: device, cores }
                }
                (8, Some((sheet_id, _))) if engine.project().sheets.len() < 3 => {
                    Command::DuplicateSheet { sheet_id, name: None }
                }
                _ => continue,
            };
            let depth = engine.undo_depth();
            if engine.execute(command).is_err() || engine.undo_depth() == depth {
                continue;
            }
            assert_cables_consistent(&engine, &context);
            states.push(state(&engine));
        }
        let mut back = states.len();
        while back > 0 {
            back -= 1;
            engine.undo().unwrap();
            assert_eq!(state(&engine), if back == 0 { start.clone() } else { states[back - 1].clone() }, "seed {seed}");
        }
        for (i, expected) in states.iter().enumerate() {
            engine.redo().unwrap();
            assert_eq!(&state(&engine), expected, "seed {seed} redo {i}");
        }
    }
}

/// A core with its own size in the core table shows that size on its connection.
/// 芯の表で芯ごとの線径を指定すると、その芯の接続はその線径になる。
#[test]
fn a_core_size_reaches_its_connection() {
    let (engine_and, _, _) = across_sheets();
    let mut engine = engine_and;
    let device = get(&engine, 1).device.unwrap();
    let mut cores = table(&[("1", "black")]);
    cores[0].sq = Some(0.3);
    run(&mut engine, Command::SetCableCores { cable: device, cores });
    let list = madake_base::connection_data::listing(engine.project());
    let text = serde_json::to_string(&list.connections[0]).unwrap();
    assert!(text.contains("0.3") && !text.contains("0.75"), "{text}");
}

//! 接続ごとのデータ (設計 `2026-12-25-connection-model-design.md` の段階4): 長さ、端末処理、端末処理のルール、
//! 端子に接続できる本数。

use std::path::PathBuf;

use madake_base::connection_data::{
    listing, ConnectionData, ConnectionDataChange, ConnectionInfo, ConnectionKey, ConnectionLength, EndKind,
    EndTreatment, TerminationRule, CONNECTION_DATA_FORMAT,
};
use madake_base::io::{load_project, project_text};
use madake_base::macros::{insert_macro, save_macro, MacroMeta};
use madake_base::model::{Entity, LengthSource, Project, SymbolInstance, FORMAT_VERSION};
use madake_base::netlist::pin_positions;
use madake_base::reports::{bom_rows, wire_list_csv, wire_list_rows};
use madake_base::symbol::resolve_symbol;
use madake_base::{Command, EditOrigin, Engine, Point, SheetId};
use serde_json::json;
use uuid::Uuid;

fn id(n: u32) -> Uuid {
    format!("00000000-0000-0000-0000-{n:012}").parse().unwrap()
}

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

fn engine() -> (Engine, SheetId) {
    let engine = Engine::new(Project::new("sample"));
    let sheet = engine.project().sheets[0].id;
    (engine, sheet)
}

fn run(engine: &mut Engine, command: Command) {
    engine.execute(command).unwrap();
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

/// 端子台1個 (端子1-4、左右に接続点)。
fn block(engine: &mut Engine, sheet_id: SheetId, n: u32, reference: &str, at: (f64, f64)) {
    block_with(engine, sheet_id, n, reference, at, json!({}));
}

fn block_with(engine: &mut Engine, sheet_id: SheetId, n: u32, reference: &str, at: (f64, f64), attrs: serde_json::Value) {
    let entity = serde_json::from_value(json!({"kind": "symbol", "id": id(n), "symbol_id": "terminal_block_4p",
        "at": {"x": at.0, "y": at.1}, "reference": reference, "attrs": attrs}))
    .unwrap();
    run(engine, Command::AddEntity { sheet_id, entity });
}

/// シンボル`n`のピン`pin`の、左 (0) か右 (1) の接続点。
fn point(engine: &Engine, n: u32, pin: &str, side: usize) -> Point {
    let inst = symbol(engine.project(), n);
    let def = resolve_symbol(&inst.symbol_id).unwrap();
    let mut at: Vec<Point> = pin_positions(inst, &def).into_iter().filter(|(p, _)| p == pin).map(|(_, p)| p).collect();
    at.sort_by(|a, b| a.x.total_cmp(&b.x));
    at[side.min(at.len() - 1)]
}

fn wire_entity(n: u32, points: &[Point], sq: f64, length_m: Option<f64>) -> Entity {
    serde_json::from_value(json!({"kind": "wire", "id": id(n), "color": "red", "sq": sq, "points": points,
        "length_m": length_m}))
    .unwrap()
}

/// 直角に折れる配線の点。
fn elbow(a: Point, b: Point, x: f64) -> Vec<Point> {
    vec![a, Point::new(x, a.y), Point::new(x, b.y), b]
}

/// TB1の端子1の右から、TB2の端子1の左への配線。
fn wire(engine: &mut Engine, sheet_id: SheetId, n: u32, from: (u32, &str), to: (u32, &str), length_m: Option<f64>) {
    let (a, b) = (point(engine, from.0, from.1, 1), point(engine, to.0, to.1, 0));
    let entity = wire_entity(n, &elbow(a, b, (a.x + b.x) / 2.0 + f64::from(n % 7) * 2.5), 0.75, length_m);
    run(engine, Command::AddEntity { sheet_id, entity });
}

/// TB1とTB2の端子1どうしを配線1本でつないだ図面。
fn pair() -> (Engine, SheetId) {
    let (mut engine, sheet) = engine();
    block(&mut engine, sheet, 1, "TB1", (100.0, 60.0));
    block(&mut engine, sheet, 2, "TB2", (200.0, 60.0));
    wire(&mut engine, sheet, 10, (1, "1"), (2, "1"), None);
    (engine, sheet)
}

fn connections(engine: &Engine) -> Vec<ConnectionInfo> {
    listing(engine.project()).connections
}

fn only(engine: &Engine) -> ConnectionInfo {
    let list = connections(engine);
    assert_eq!(list.len(), 1, "{list:?}");
    list[0].clone()
}

fn ferrule() -> EndTreatment {
    EndTreatment { kind: EndKind::Ferrule, part_no: "SAMPLE-F075".into(), strip_mm: Some(8.0) }
}

fn ring() -> EndTreatment {
    EndTreatment { kind: EndKind::Ring, ..Default::default() }
}

fn data(length_m: Option<f64>, a_end: Option<EndTreatment>) -> ConnectionData {
    ConnectionData { length_m, a_end, ..Default::default() }
}

fn set(engine: &mut Engine, key: &ConnectionKey, data: Option<ConnectionData>) {
    let entries = vec![ConnectionDataChange { key: key.clone(), data }];
    run(engine, Command::SetConnectionData { entries, skip_missing: false });
}

/// 接続に長さと端末処理を入れた図面。
fn with_data() -> (Engine, SheetId, ConnectionKey) {
    let (mut engine, sheet) = pair();
    let key = only(&engine).key;
    set(&mut engine, &key, Some(data(Some(0.42), Some(ferrule()))));
    (engine, sheet, key)
}

fn assert_data(engine: &Engine) -> ConnectionInfo {
    let c = only(engine);
    assert_eq!(c.length_m, Some(0.42));
    assert!(listing(engine.project()).orphans.is_empty());
    c
}

fn state(engine: &Engine) -> serde_json::Value {
    serde_json::to_value(engine.project()).unwrap()
}

fn move_symbol(engine: &mut Engine, sheet_id: SheetId, n: u32, edit: impl FnOnce(&mut SymbolInstance)) {
    let mut s = symbol(engine.project(), n).clone();
    edit(&mut s);
    run(engine, Command::UpdateEntity { sheet_id, entity: Entity::Symbol(s) });
}

/// A length and an end treatment can be recorded for one connection, and undo takes them away again.
/// 接続1件に長さと端末処理を記録でき、元に戻すと取り消されます。
#[test]
fn length_and_treatment_are_recorded_per_connection() {
    let (mut engine, _) = pair();
    let before = state(&engine);
    let key = only(&engine).key;
    set(&mut engine, &key, Some(data(Some(0.42), Some(ferrule()))));
    let c = only(&engine);
    assert_eq!((c.from.as_str(), c.to.as_str()), ("TB1:1", "TB2:1"));
    assert_eq!(c.length_m, Some(0.42));
    assert_eq!(c.from_end.as_ref().map(|e| e.treatment.clone()), Some(ferrule()));
    assert!(c.to_end.is_none());
    let after = state(&engine);
    engine.undo().unwrap();
    assert_eq!(state(&engine), before);
    engine.redo().unwrap();
    assert_eq!(state(&engine), after);
}

/// The recorded data stays with its connection when a part is moved and its wire is drawn again.
/// 部品を移動して配線を描き直しても、記録した内容は同じ接続に残ります。
#[test]
fn data_stays_when_a_part_moves_and_the_wire_is_redrawn() {
    let (mut engine, sheet, _) = with_data();
    run(&mut engine, Command::DeleteEntities { sheet_id: sheet, ids: vec![id(10)] });
    move_symbol(&mut engine, sheet, 2, |s| s.at = Point::new(220.0, 100.0));
    wire(&mut engine, sheet, 11, (1, "1"), (2, "1"), None);
    assert!(assert_data(&engine).from_end.is_some());
}

/// The recorded data stays with its connection when the wire is split into two drawn pieces.
/// 配線を2本に分けても、記録した内容は同じ接続に残ります。
#[test]
fn data_stays_when_the_wire_is_split() {
    let (mut engine, sheet, _) = with_data();
    let (a, b) = (point(&engine, 1, "1", 1), point(&engine, 2, "1", 0));
    let mid = Point::new((a.x + b.x) / 2.0, a.y);
    run(&mut engine, Command::DeleteEntities { sheet_id: sheet, ids: vec![id(10)] });
    run(&mut engine, Command::AddEntity { sheet_id: sheet, entity: wire_entity(12, &[a, mid], 0.75, None) });
    run(&mut engine, Command::AddEntity { sheet_id: sheet, entity: wire_entity(13, &[mid, b], 0.75, None) });
    assert_data(&engine);
}

/// The recorded data stays with its connection when the terminals of the strip are numbered again.
/// 端子台の端子番号を振り直しても、記録した内容は同じ接続に残ります。
#[test]
fn data_stays_when_terminals_are_renumbered() {
    let (mut engine, sheet, _) = with_data();
    run(&mut engine, Command::RenumberTerminals { sheet_id: sheet, entity_id: id(1), start: 21, step: 1, prefix: String::new() });
    assert_eq!(assert_data(&engine).from, "TB1:21");
}

/// The recorded data stays with its connection when the device is renamed and From and To change places.
/// デバイスの名前を変えてFromとToが入れ替わっても、端末処理は同じ端子に残ります。
#[test]
fn data_stays_with_its_terminals_when_a_device_is_renamed() {
    let (mut engine, sheet, _) = with_data();
    move_symbol(&mut engine, sheet, 1, |s| s.reference = "TB9".into());
    let c = assert_data(&engine);
    assert_eq!((c.from.as_str(), c.to.as_str()), ("TB2:1", "TB9:1"));
    assert!(c.from_end.is_none());
    assert_eq!(c.to_end.map(|e| e.treatment), Some(ferrule()));
}

/// The recorded data stays with its connection when the parts are mirrored with their wire.
/// 部品を配線と一緒に左右反転しても、記録した内容は同じ接続に残ります。
#[test]
fn data_stays_when_the_drawing_is_rotated() {
    let (mut engine, sheet, _) = with_data();
    let turn = serde_json::from_value(json!({"type": "transform_entities", "sheet_id": sheet, "ids": [id(1), id(2), id(10)],
        "transform": {"kind": "mirror_x"}}))
    .unwrap();
    run(&mut engine, turn);
    assert_data(&engine);
}

/// When a connection disappears, its data is kept and listed as having no connection, and is not moved to another one.
/// 接続がなくなると、データは接続がないデータとして残り、他の接続には移りません。
#[test]
fn data_of_a_removed_connection_is_kept_and_not_given_to_another() {
    let (mut engine, sheet, key) = with_data();
    run(&mut engine, Command::DeleteEntities { sheet_id: sheet, ids: vec![id(10)] });
    wire(&mut engine, sheet, 11, (1, "1"), (2, "2"), None);
    let c = only(&engine);
    assert_eq!(c.length_m, None);
    assert!(c.from_end.is_none());
    let orphans = listing(engine.project()).orphans;
    assert_eq!(orphans.len(), 1);
    assert_eq!(orphans[0].key, key);
    assert_eq!((orphans[0].from.as_str(), orphans[0].to.as_str()), ("TB1:1", "TB2:1"));
}

/// Connecting the same two terminals again brings the recorded data back.
/// 同じ2つの端子をもう一度接続すると、記録した内容が再び表示されます。
#[test]
fn data_applies_again_when_the_same_terminals_are_connected_again() {
    let (mut engine, sheet, _) = with_data();
    run(&mut engine, Command::DeleteEntities { sheet_id: sheet, ids: vec![id(10)] });
    wire(&mut engine, sheet, 11, (1, "1"), (2, "1"), None);
    assert_data(&engine);
}

/// Deleting data without a connection removes only that data, and undo brings it back.
/// 接続がないデータの削除は、そのデータだけを削除し、元に戻すと復元されます。
#[test]
fn pruning_removes_only_the_data_without_a_connection() {
    let (mut engine, sheet, _) = with_data();
    wire(&mut engine, sheet, 11, (1, "2"), (2, "2"), None);
    let second = connections(&engine).into_iter().find(|c| c.from == "TB1:2").unwrap().key;
    set(&mut engine, &second, Some(data(Some(1.0), None)));
    run(&mut engine, Command::DeleteEntities { sheet_id: sheet, ids: vec![id(10)] });
    let before = state(&engine);
    run(&mut engine, Command::PruneConnectionData {});
    assert_eq!(engine.project().connection_data.len(), 1);
    assert_eq!(engine.project().connection_data[0].key, second);
    engine.undo().unwrap();
    assert_eq!(state(&engine), before);
}

/// Deleting data without a connection when there is none changes nothing and adds no undo step.
/// 接続がないデータがないときに削除しても何も変わらず、元に戻す操作も増えません。
#[test]
fn pruning_without_orphans_does_nothing() {
    let (mut engine, _, _) = with_data();
    let depth = engine.undo_depth();
    run(&mut engine, Command::PruneConnectionData {});
    assert_eq!(engine.undo_depth(), depth);
}

/// Data cannot be recorded for two terminals that are not connected.
/// つながっていない2つの端子には、データを記録できません。
#[test]
fn data_for_terminals_without_a_connection_is_refused() {
    let (mut engine, sheet, key) = with_data();
    run(&mut engine, Command::DeleteEntities { sheet_id: sheet, ids: vec![id(10)] });
    let entries = vec![ConnectionDataChange { key, data: Some(data(Some(2.0), None)) }];
    assert!(engine.execute(Command::SetConnectionData { entries, skip_missing: false }).is_err());
}

/// A length or a stripping length that is not above zero is refused and nothing changes.
/// 0以下の長さやストリップ長は受け付けず、何も変わりません。
#[test]
fn a_length_that_is_not_above_zero_is_refused() {
    let (mut engine, _) = pair();
    let key = only(&engine).key;
    let before = state(&engine);
    for bad in [
        data(Some(0.0), None),
        data(Some(-1.0), None),
        data(None, Some(EndTreatment { strip_mm: Some(-8.0), ..ferrule() })),
    ] {
        let entries = vec![ConnectionDataChange { key: key.clone(), data: Some(bad) }];
        assert!(engine.execute(Command::SetConnectionData { entries, skip_missing: false }).is_err());
    }
    assert_eq!(state(&engine), before);
}

/// The two ends of a key can be given in either order, and each treatment follows its own terminal.
/// 接続の指定は端子の順が逆でもよく、端末処理はそれぞれの端子に付きます。
#[test]
fn a_key_given_in_the_other_order_keeps_each_treatment_on_its_terminal() {
    let (mut engine, _) = pair();
    let key = only(&engine).key;
    let swapped = ConnectionKey { a: key.b.clone(), b: key.a.clone() };
    set(&mut engine, &swapped, Some(ConnectionData { a_end: Some(ring()), b_end: Some(ferrule()), ..Default::default() }));
    let c = only(&engine);
    assert_eq!(c.from_end.map(|e| e.treatment), Some(ferrule()));
    assert_eq!(c.to_end.map(|e| e.treatment), Some(ring()));
}

/// Writing lengths keeps the end treatments that were recorded before.
/// 長さを書き込んでも、記録済みの端末処理は残ります。
#[test]
fn writing_lengths_keeps_the_treatments() {
    let (mut engine, _, key) = with_data();
    let lengths = vec![ConnectionLength { key, length_m: Some(1.5), source: LengthSource::Freecad }];
    run(&mut engine, Command::SetConnectionLengths { lengths });
    let c = only(&engine);
    assert_eq!((c.length_m, c.length_source.as_deref()), (Some(1.5), Some("freecad")));
    assert_eq!(c.from_end.map(|e| e.treatment), Some(ferrule()));
}

/// Duplicating a sheet copies the recorded data to the copy, and undo removes the copy and its data.
/// シートを複製すると記録した内容も複製先に入り、元に戻すと複製先と一緒に削除されます。
#[test]
fn duplicating_a_sheet_copies_the_data() {
    let (mut engine, sheet, _) = with_data();
    let before = state(&engine);
    run(&mut engine, Command::DuplicateSheet { sheet_id: sheet, name: None });
    let list = connections(&engine);
    assert_eq!(list.len(), 2);
    assert!(list.iter().all(|c| c.length_m == Some(0.42) && c.from_end.is_some()), "{list:?}");
    assert!(listing(engine.project()).orphans.is_empty());
    let after = state(&engine);
    engine.undo().unwrap();
    assert_eq!(state(&engine), before);
    engine.redo().unwrap();
    assert_eq!(state(&engine), after);
}

/// Copying connected parts and pasting them copies the recorded data to the pasted connection.
/// 接続した部品をコピーして貼り付けると、記録した内容も貼り付けた接続に入ります。
#[test]
fn pasting_copies_the_data_to_the_pasted_connection() {
    let (mut engine, sheet, _) = with_data();
    let copy = save_macro(engine.project(), sheet, &[id(1), id(2), id(10)], &MacroMeta { name: "sample".into(), ..Default::default() }).unwrap();
    insert_macro(&mut engine, &copy, None, None, sheet, Point::new(100.0, 200.0), 0, EditOrigin::User).unwrap();
    let list = connections(&engine);
    assert_eq!(list.len(), 2);
    assert!(list.iter().all(|c| c.length_m == Some(0.42) && c.from_end.is_some()), "{list:?}");
    assert!(listing(engine.project()).orphans.is_empty());
}

/// Pasting part of a connection pastes the parts without any leftover data.
/// 接続の片方だけを貼り付けたときは、データは貼り付けられません。
#[test]
fn pasting_one_end_of_a_connection_leaves_no_data_behind() {
    let (mut engine, sheet, _) = with_data();
    let copy = save_macro(engine.project(), sheet, &[id(1)], &MacroMeta { name: "sample".into(), ..Default::default() }).unwrap();
    insert_macro(&mut engine, &copy, None, None, sheet, Point::new(100.0, 200.0), 0, EditOrigin::User).unwrap();
    assert_eq!(engine.project().connection_data.len(), 1);
}

/// The wire list prints the recorded length, and the wire keeps the same length so the drawing agrees.
/// 電線リストは記録した長さを印字し、1本の配線の接続では配線の長さも同じ値になります。
#[test]
fn a_single_wire_connection_and_its_wire_hold_the_same_length() {
    let (engine, _, _) = with_data();
    assert_eq!(wire_list_rows(engine.project())[0][8], "0.42");
    let Entity::Wire(w) = &engine.project().sheets[0].entities[&id(10)] else { panic!() };
    assert_eq!(w.length_m, Some(0.42));
}

/// Removing a recorded length also removes it from the single wire of the connection, and undo restores both.
/// 記録した長さを削除すると1本の配線の長さも削除され、元に戻すと両方が復元されます。
#[test]
fn removing_a_recorded_length_also_removes_it_from_the_wire() {
    let (mut engine, _, key) = with_data();
    let wire_length = |engine: &Engine| match &engine.project().sheets[0].entities[&id(10)] {
        Entity::Wire(w) => w.length_m,
        _ => panic!(),
    };
    let before = state(&engine);
    set(&mut engine, &key, Some(data(None, Some(ferrule()))));
    assert_eq!((only(&engine).length_m, wire_length(&engine)), (None, None));
    engine.undo().unwrap();
    assert_eq!(state(&engine), before);
    set(&mut engine, &key, None);
    assert_eq!(wire_length(&engine), None);
}

/// Writing an empty length by key removes the length that was drawn on the wire.
/// 接続の鍵を指定して長さを空で書き込むと、配線に入力した長さを削除します。
#[test]
fn an_empty_length_written_by_key_removes_the_wire_length() {
    let (mut engine, sheet) = engine();
    block(&mut engine, sheet, 1, "TB1", (100.0, 60.0));
    block(&mut engine, sheet, 2, "TB2", (200.0, 60.0));
    wire(&mut engine, sheet, 10, (1, "1"), (2, "1"), Some(3.0));
    let key = only(&engine).key;
    set(&mut engine, &key, Some(data(None, Some(ferrule()))));
    assert_eq!(only(&engine).length_m, Some(3.0));
    let lengths = vec![ConnectionLength { key, length_m: None, source: LengthSource::Manual }];
    run(&mut engine, Command::SetConnectionLengths { lengths });
    assert_eq!(only(&engine).length_m, None);
}

fn wire_length(engine: &Engine, n: u32) -> Option<f64> {
    match engine.project().sheets.iter().find_map(|s| s.entities.get(&id(n))) {
        Some(Entity::Wire(w)) => w.length_m,
        _ => panic!("wire"),
    }
}

/// Changing the number of levels of a terminal strip keeps the recorded data on the connection, and undo restores the drawing exactly.
/// 端子台の段数を変更しても、記録した内容は同じ接続に残り、元に戻すと図面は完全に元どおりになります。
#[test]
fn changing_the_levels_of_a_strip_keeps_the_data() {
    let (mut engine, sheet, _) = with_data();
    let before = state(&engine);
    for levels in [2, 1] {
        run(&mut engine, Command::SetTerminalLevels { sheet_id: sheet, entity_id: id(2), levels });
        assert!(assert_data(&engine).from_end.is_some());
    }
    let after = state(&engine);
    engine.undo().unwrap();
    assert_data(&engine);
    engine.undo().unwrap();
    assert_eq!(state(&engine), before);
    engine.redo().unwrap();
    engine.redo().unwrap();
    assert_eq!(state(&engine), after);
}

/// Deleting recorded data does not delete a different length that was entered on the wire later.
/// 記録した内容を削除しても、後から配線に入力した別の長さは削除されません。
#[test]
fn deleting_a_record_keeps_a_different_length_of_the_wire() {
    let (mut engine, sheet, key) = with_data();
    run(&mut engine, Command::DeleteEntities { sheet_id: sheet, ids: vec![id(10)] });
    wire(&mut engine, sheet, 11, (1, "1"), (2, "1"), Some(3.0));
    set(&mut engine, &key, None);
    assert_eq!(wire_length(&engine, 11), Some(3.0));
    assert_eq!(only(&engine).length_m, Some(3.0));
}

/// Moving a wire to another terminal together with a new length leaves the data of the old connection as it was.
/// 配線を別の端子へ移しながら長さを変更しても、元の接続のデータの長さは変わりません。
#[test]
fn a_wire_moved_to_another_terminal_does_not_change_the_old_record() {
    let (mut engine, sheet, key) = with_data();
    let before = state(&engine);
    let points = elbow(point(&engine, 1, "1", 1), point(&engine, 2, "2", 0), 150.0);
    run(&mut engine, Command::UpdateEntity { sheet_id: sheet, entity: wire_entity(10, &points, 0.75, Some(3.0)) });
    let entry = &engine.project().connection_data[0];
    assert_eq!((&entry.key, entry.data.length_m), (&key, Some(0.42)));
    assert_eq!(only(&engine).length_m, Some(3.0));
    engine.undo().unwrap();
    assert_eq!(state(&engine), before);
}

/// Writing through another drawing of the same terminal replaces the data of that connection instead of adding a second record.
/// 同じ端子を描いた別のシンボルを指定して書き込んでも、記録は増えず、その接続の内容を置き換えます。
#[test]
fn a_terminal_drawn_twice_keeps_one_record() {
    let (mut engine, sheet) = engine();
    // 同じ参照記号と同じ番号のコネクタの接点は、1つの端子
    let contact = |n: u32| -> Entity {
        serde_json::from_value(json!({"kind": "symbol", "id": id(n), "symbol_id": "connector_plug", "at": {"x": 200.0, "y": 100.0},
            "reference": "J1", "attrs": {"pole": "1"}}))
        .unwrap()
    };
    run(&mut engine, Command::AddEntity { sheet_id: sheet, entity: contact(3) });
    block(&mut engine, sheet, 2, "TB2", (100.0, 100.0));
    wire(&mut engine, sheet, 10, (2, "1"), (3, "1"), None);
    let pin = point(&engine, 3, "1", 0);
    let single = only(&engine).key;
    set(&mut engine, &single, Some(data(Some(0.42), None)));
    // 2つ目のシンボルが同じ端子を描く
    let add = json!({"type": "add_sheet", "name": "2", "size": "A3", "orientation": "Landscape"});
    run(&mut engine, serde_json::from_value(add).unwrap());
    let second = engine.project().sheets[1].id;
    run(&mut engine, Command::AddEntity { sheet_id: second, entity: contact(1) });
    let at = point(&engine, 1, "1", 0);
    for (sheet_id, n, pos) in [(sheet, 20, pin), (second, 21, at)] {
        let entity = serde_json::from_value(json!({"kind": "net_label", "id": id(n), "at": pos, "name": "X0"})).unwrap();
        run(&mut engine, Command::AddEntity { sheet_id, entity });
    }
    let c = only(&engine);
    assert_eq!(c.length_m, Some(0.42), "{c:?}");
    let other = |r: &madake_base::connection_data::EndRef| match r.entity == id(3) {
        true => madake_base::connection_data::EndRef { entity: id(1), ..r.clone() },
        false => r.clone(),
    };
    let key = ConnectionKey { a: other(&single.a), b: other(&single.b) };
    assert_ne!(key, single);
    let lengths = vec![ConnectionLength { key: key.clone(), length_m: Some(2.0), source: LengthSource::Freecad }];
    run(&mut engine, Command::SetConnectionLengths { lengths });
    assert_eq!(engine.project().connection_data.len(), 1);
    assert_eq!(only(&engine).length_m, Some(2.0));
    set(&mut engine, &key, Some(data(Some(4.0), None)));
    assert_eq!(engine.project().connection_data.len(), 1);
    assert_eq!(only(&engine).length_m, Some(4.0));
    set(&mut engine, &key, None);
    assert!(engine.project().connection_data.is_empty());
}

/// TB1からTB2を通り抜けてTB3まで、1本の配線を引いた図面。
fn through() -> (Engine, SheetId, Vec<ConnectionInfo>) {
    let (mut engine, sheet) = engine();
    for (n, x) in [(1, 100.0), (2, 150.0), (3, 220.0)] {
        block(&mut engine, sheet, n, &format!("TB{n}"), (x, 60.0));
    }
    let points = [point(&engine, 1, "1", 1), point(&engine, 3, "1", 0)];
    run(&mut engine, Command::AddEntity { sheet_id: sheet, entity: wire_entity(10, &points, 0.75, None) });
    let list = connections(&engine);
    assert_eq!(list.len(), 2, "{list:?}");
    (engine, sheet, list)
}

fn wire_total(engine: &Engine) -> Vec<String> {
    bom_rows(engine.project()).into_iter().filter(|r| r[3] == "電線").map(|r| r[4].clone()).collect()
}

/// When one drawn wire passes a terminal, the parts list adds the lengths recorded for the connections on both sides.
/// 1本の配線が端子を通り抜けるとき、部品表は前後の接続に記録した長さを合計します。
#[test]
fn lengths_of_connections_that_share_a_wire_are_added() {
    let (mut engine, _, list) = through();
    set(&mut engine, &list[0].key, Some(data(Some(1.0), None)));
    set(&mut engine, &list[1].key, Some(data(Some(2.0), None)));
    assert_eq!(wire_total(&engine), ["3.00 m"]);
}

/// A length recorded for one part of a drawn wire does not replace the length entered for the whole wire.
/// 1本の配線の一部にあたる接続に長さを記録しても、配線全体に入力した長さは部品表で変わりません。
#[test]
fn a_recorded_part_does_not_replace_the_length_of_the_whole_wire() {
    let (mut engine, sheet, list) = through();
    let lengths = vec![madake_base::command::WireLength { wire_id: id(10), length_m: Some(5.0), source: LengthSource::Manual }];
    run(&mut engine, Command::SetWireLengths { sheet_id: sheet, lengths });
    let before = wire_total(&engine);
    set(&mut engine, &list[0].key, Some(data(Some(1.0), None)));
    assert_eq!(wire_total(&engine), before);
}

/// The drawing prints a recorded length once, on the longest wire of the connection, and the list for the screen names the same wires.
/// 図面は、記録した長さを、その接続で一番長い配線に1回だけ書き、画面用の一覧も同じ配線を示します。
#[test]
fn the_drawing_prints_the_recorded_length_once() {
    let (mut engine, sheet, _) = with_data();
    assert!(listing(engine.project()).printed_lengths.is_empty(), "配線が同じ長さを持つ");
    let (a, b) = (point(&engine, 1, "1", 1), point(&engine, 2, "1", 0));
    let near = Point::new(a.x + 20.0, a.y);
    run(&mut engine, Command::DeleteEntities { sheet_id: sheet, ids: vec![id(10)] });
    run(&mut engine, Command::AddEntity { sheet_id: sheet, entity: wire_entity(12, &[a, near], 0.75, Some(9.0)) });
    run(&mut engine, Command::AddEntity { sheet_id: sheet, entity: wire_entity(13, &[near, b], 0.75, None) });
    let printed: Vec<_> = listing(engine.project()).printed_lengths.iter().map(|p| (p.sheet_id, p.wire_id, p.length_m)).collect();
    assert_eq!(printed, [(sheet, id(12), None), (sheet, id(13), Some(0.42))]);
    let svg = madake_base::svg::project_sheet_to_svg(engine.project(), sheet, &madake_base::symbol::builtin_symbols()).unwrap();
    assert_eq!((svg.matches("0.42m").count(), svg.matches("9m").count()), (1, 0));
}

/// Duplicating a sheet does not copy data that has no connection.
/// シートを複製しても、接続がないデータは複製されません。
#[test]
fn duplicating_a_sheet_leaves_data_without_a_connection_behind() {
    let (mut engine, sheet, _) = with_data();
    run(&mut engine, Command::DeleteEntities { sheet_id: sheet, ids: vec![id(10)] });
    run(&mut engine, Command::DuplicateSheet { sheet_id: sheet, name: None });
    assert_eq!(engine.project().connection_data.len(), 1);
}

/// Changing the length of the wire changes the length of its connection too.
/// 配線の長さを変更すると、接続の長さも同じ値に変わります。
#[test]
fn editing_the_wire_length_updates_the_connection() {
    let (mut engine, sheet, _) = with_data();
    let before = state(&engine);
    let lengths = vec![madake_base::command::WireLength { wire_id: id(10), length_m: Some(2.0), source: LengthSource::Manual }];
    run(&mut engine, Command::SetWireLengths { sheet_id: sheet, lengths });
    assert_eq!(only(&engine).length_m, Some(2.0));
    engine.undo().unwrap();
    assert_eq!(state(&engine), before);
}

/// A drawing without connection data keeps the wire lengths it had, in the list and in the parts list.
/// 接続のデータがない図面は、電線リストと部品表の長さがこれまでと変わりません。
#[test]
fn wire_lengths_of_a_drawing_without_data_are_unchanged() {
    let (mut engine, sheet) = engine();
    block(&mut engine, sheet, 1, "TB1", (100.0, 60.0));
    block(&mut engine, sheet, 2, "TB2", (200.0, 60.0));
    wire(&mut engine, sheet, 10, (1, "1"), (2, "1"), Some(3.0));
    let c = only(&engine);
    assert_eq!((c.length_m, c.length_source.as_deref()), (Some(3.0), Some("manual")));
    assert_eq!(wire_list_rows(engine.project())[0].len(), 12);
    assert!(matches!(
        madake_base::connection_data::with_connection_lengths(engine.project()),
        std::borrow::Cow::Borrowed(_)
    ));
}

/// The parts list adds up the recorded length of a connection that runs over two drawn wires.
/// 2本の配線にまたがる接続の長さは、部品表の電線の長さに合計されます。
#[test]
fn the_parts_list_counts_a_recorded_length_over_two_wires() {
    let (mut engine, sheet, _) = with_data();
    let (a, b) = (point(&engine, 1, "1", 1), point(&engine, 2, "1", 0));
    let mid = Point::new((a.x + b.x) / 2.0, a.y);
    run(&mut engine, Command::DeleteEntities { sheet_id: sheet, ids: vec![id(10)] });
    run(&mut engine, Command::AddEntity { sheet_id: sheet, entity: wire_entity(12, &[a, mid], 0.75, None) });
    run(&mut engine, Command::AddEntity { sheet_id: sheet, entity: wire_entity(13, &[mid, b], 0.75, None) });
    let total: Vec<String> = bom_rows(engine.project()).into_iter().filter(|r| r[3] == "電線").map(|r| r[4].clone()).collect();
    assert_eq!(total, ["0.42 m"]);
}

/// The wire list gets the two end treatment columns once a treatment exists.
/// 端末処理があると、電線リストにFromとToの端末処理の列が追加されます。
#[test]
fn the_wire_list_shows_the_end_treatments() {
    let (engine, _, _) = with_data();
    let csv = wire_list_csv(engine.project());
    let mut lines = csv.lines();
    assert!(lines.next().unwrap().ends_with("ケーブル芯,From端末処理,To端末処理"));
    assert!(lines.next().unwrap().ends_with(",棒端子 SAMPLE-F075 8mm,"));
}

fn rule(sq_min: Option<f64>, sq_max: Option<f64>, terminal_kind: &str, treatment: EndTreatment) -> TerminationRule {
    TerminationRule { sq_min, sq_max, terminal_kind: terminal_kind.into(), treatment }
}

/// The first rule that matches the size and the kind of terminal proposes the treatment, and a recorded one wins.
/// 線径と端子の種類に合う最初のルールが端末処理を提案し、記録した端末処理があればそちらを使います。
#[test]
fn a_rule_proposes_a_treatment_until_one_is_recorded() {
    let (mut engine, sheet) = engine();
    block_with(&mut engine, sheet, 1, "TB1", (100.0, 60.0), json!({"terminal_kind": "fuse"}));
    block(&mut engine, sheet, 2, "TB2", (200.0, 60.0));
    wire(&mut engine, sheet, 10, (1, "1"), (2, "1"), None);
    let rules = vec![
        rule(None, None, "fuse", ring()),
        rule(Some(0.5), Some(1.25), "", ferrule()),
    ];
    run(&mut engine, Command::SetTerminationRules { rules: rules.clone() });
    let c = only(&engine);
    let from = c.from_end.unwrap();
    assert_eq!((from.treatment, from.source.as_str()), (ring(), "rule"));
    assert_eq!(c.to_end.unwrap().treatment, ferrule());
    set(&mut engine, &c.key, Some(data(None, Some(ferrule()))));
    let c = only(&engine);
    assert_eq!(c.from_end.map(|e| e.source), Some("stored".into()));
    engine.undo().unwrap();
    engine.undo().unwrap();
    assert!(engine.project().termination_rules.is_empty());
}

/// A wire without a size gets no treatment from a rule that asks for a size.
/// 線径のない配線には、線径を指定したルールを適用しません。
#[test]
fn a_rule_with_a_size_range_does_not_apply_to_a_wire_without_a_size() {
    let (mut engine, sheet) = engine();
    block(&mut engine, sheet, 1, "TB1", (100.0, 60.0));
    block(&mut engine, sheet, 2, "TB2", (200.0, 60.0));
    let (a, b) = (point(&engine, 1, "1", 1), point(&engine, 2, "1", 0));
    run(&mut engine, Command::AddEntity { sheet_id: sheet, entity: wire_entity(10, &[a, b], 0.0, None) });
    run(&mut engine, Command::SetTerminationRules { rules: vec![rule(Some(0.5), None, "", ferrule())] });
    assert!(only(&engine).from_end.is_none());
}

/// A rule whose size range is reversed or negative is refused.
/// 線径の範囲が逆順や負の値のルールは受け付けません。
#[test]
fn a_rule_with_a_broken_size_range_is_refused() {
    let (mut engine, _) = engine();
    for bad in [rule(Some(2.0), Some(1.0), "", ferrule()), rule(Some(-1.0), None, "", ferrule())] {
        assert!(engine.execute(Command::SetTerminationRules { rules: vec![bad] }).is_err());
    }
}

/// 端子TB1:1の右に、他の端子台の端子`count`本の配線を集めた図面。
fn crowded(count: u32, attrs: serde_json::Value) -> Engine {
    let (mut engine, sheet) = engine();
    block_with(&mut engine, sheet, 1, "TB1", (100.0, 60.0), attrs);
    let hub = point(&engine, 1, "1", 1);
    for i in 0..count {
        let n = 2 + i;
        block(&mut engine, sheet, n, &format!("TB{n}"), (200.0, 60.0 + 40.0 * f64::from(i)));
        let to = point(&engine, n, "1", 0);
        run(&mut engine, Command::AddEntity { sheet_id: sheet, entity: wire_entity(100 + i, &elbow(hub, to, 130.0), 0.75, None) });
    }
    engine
}

fn capacity_findings(engine: &Engine) -> Vec<(String, String)> {
    madake_base::verify::verify_project(engine.project())
        .into_iter()
        .filter(|d| d.code.starts_with("conn.terminal_"))
        .map(|d| (d.code, d.message.to_string()))
        .collect()
}

/// The wires of a star drawn at one terminal are chained, so only a terminal that really holds them all is counted.
/// 1つの端子に配線を集めると、その端子の接続の本数を数えます。
#[test]
fn more_wires_than_the_part_allows_are_reported() {
    let engine = crowded(1, json!({"terminal_max_wires": "1"}));
    assert!(capacity_findings(&engine).is_empty());
    let engine = crowded(2, json!({"terminal_max_wires": "0"}));
    assert!(capacity_findings(&engine).iter().all(|f| f.0 != "conn.terminal_overfilled"), "0は未登録");
    let mut engine = crowded(1, json!({"terminal_max_wires": "1"}));
    let sheet = engine.project().sheets[0].id;
    block(&mut engine, sheet, 50, "TB5", (200.0, 140.0));
    let (hub, to) = (point(&engine, 1, "1", 1), point(&engine, 50, "1", 0));
    run(&mut engine, Command::AddEntity { sheet_id: sheet, entity: wire_entity(150, &elbow(hub, to, 130.0), 0.75, None) });
    let found = capacity_findings(&engine);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, "conn.terminal_overfilled");
    assert!(found[0].1.starts_with("TB1:1"), "{found:?}");
}

/// A wire thicker than the part allows is reported.
/// 部品の端子に接続できる線径より太い配線は、指摘されます。
#[test]
fn a_thicker_wire_than_the_part_allows_is_reported() {
    let engine = crowded(1, json!({"terminal_max_sq": "0.5"}));
    let found = capacity_findings(&engine);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, "conn.terminal_overfilled");
    assert!(capacity_findings(&crowded(1, json!({"terminal_max_sq": "0.75"}))).is_empty());
}

/// Three wires on a terminal whose part has no capacity data give an information message, not a judgement.
/// 本数の登録がない端子に3本接続すると、判定はせずにお知らせを表示します。
#[test]
fn three_wires_without_capacity_data_are_only_announced() {
    let engine = crowded(3, json!({}));
    let found = capacity_findings(&engine);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, "conn.terminal_many_wires");
    assert!(found[0].1.contains("判定していません"), "{found:?}");
    assert!(capacity_findings(&crowded(2, json!({}))).is_empty());
    assert!(capacity_findings(&crowded(3, json!({"terminal_max_wires": "3"}))).is_empty());
}

/// Data without a connection is reported once by the drawing check.
/// 接続がないデータは、図面の検証が1件の指摘にまとめて知らせます。
#[test]
fn the_check_reports_data_without_a_connection() {
    let (mut engine, sheet, _) = with_data();
    let orphaned = |engine: &Engine| {
        madake_base::verify::verify_project(engine.project()).into_iter().filter(|d| d.code == "conn.data_orphaned").count()
    };
    assert_eq!(orphaned(&engine), 0);
    run(&mut engine, Command::DeleteEntities { sheet_id: sheet, ids: vec![id(10)] });
    assert_eq!(orphaned(&engine), 1);
}

/// A saved drawing opens with the same connection data and rules.
/// 保存した図面を開くと、接続のデータと端末処理のルールはそのままです。
#[test]
fn saving_and_opening_keeps_the_data() {
    let (mut engine, _, _) = with_data();
    run(&mut engine, Command::SetTerminationRules { rules: vec![rule(None, None, "", ring())] });
    let text = project_text(engine.project()).unwrap();
    let reopened = Engine::new(serde_json::from_str(&text).unwrap());
    assert_eq!(state(&reopened), state(&engine));
}

/// A drawing of the previous format opens with no connection data and the same wire list.
/// 前の形式の図面は、接続のデータがない状態で開き、電線リストは変わりません。
#[test]
fn an_older_drawing_opens_without_data() {
    let project = load_project(&fixture("before-connection-data.mdkproj")).unwrap();
    assert_eq!(project.format_version, FORMAT_VERSION);
    assert_eq!(CONNECTION_DATA_FORMAT, 41);
    assert!(project.connection_data.is_empty() && project.termination_rules.is_empty());
    assert_eq!(wire_list_rows(&project)[0][8], "3");
    assert!(!project_text(&project).unwrap().contains("connection_data"));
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

/// 図面と接続のデータの両方を変える、でたらめな1コマンド。
fn random_command(rng: &mut Rng, engine: &Engine, next: &mut u32) -> Option<Command> {
    let project = engine.project();
    let sheet = &project.sheets[rng.below(project.sheets.len() as u64) as usize];
    let keys: Vec<ConnectionKey> = listing(project)
        .connections
        .into_iter()
        .map(|c| c.key)
        .chain(project.connection_data.iter().map(|e| e.key.clone()))
        .collect();
    let symbols: Vec<&SymbolInstance> = sheet
        .entities
        .values()
        .filter_map(|e| match e {
            Entity::Symbol(s) => Some(s),
            _ => None,
        })
        .collect();
    let wires: Vec<Uuid> = sheet.entities.values().filter(|e| matches!(e, Entity::Wire(_))).map(Entity::id).collect();
    let pick_key = |rng: &mut Rng| (!keys.is_empty()).then(|| keys[rng.below(keys.len() as u64) as usize].clone());
    let length = |rng: &mut Rng| (rng.below(3) > 0).then(|| 0.5 + rng.below(5) as f64);
    Some(match rng.below(17) {
        14 | 15 => {
            // 1つのネットの端子を、でたらめな順で指定する
            let list = listing(project).connections;
            let net = list.get(rng.below(list.len().max(1) as u64) as usize)?.net;
            let mut ends: Vec<_> =
                list.iter().filter(|c| c.net == net).flat_map(|c| [c.key.a.clone(), c.key.b.clone()]).collect();
            ends.sort();
            ends.dedup();
            for i in (1..ends.len()).rev() {
                ends.swap(i, rng.below(i as u64 + 1) as usize);
            }
            Command::SetNetSequence { ends, skip_unfit: rng.below(2) == 0 }
        }
        16 => {
            let sequences = &project.net_sequences;
            let ends = sequences.get(rng.below(sequences.len().max(1) as u64) as usize)?.ends.clone();
            Command::RemoveNetSequence { ends }
        }
        0 | 1 => {
            let data = (rng.below(4) > 0).then(|| ConnectionData {
                length_m: length(rng),
                a_end: (rng.below(2) > 0).then(ferrule),
                b_end: (rng.below(2) > 0).then(ring),
                ..Default::default()
            });
            let entries = vec![ConnectionDataChange { key: pick_key(rng)?, data }];
            Command::SetConnectionData { entries, skip_missing: rng.below(2) == 0 }
        }
        2 => Command::SetConnectionLengths {
            lengths: vec![ConnectionLength { key: pick_key(rng)?, length_m: length(rng), source: LengthSource::Freecad }],
        },
        3 => Command::PruneConnectionData {},
        4 => {
            let rules = (0..rng.below(3)).map(|_| rule(None, None, "", ring())).collect();
            Command::SetTerminationRules { rules }
        }
        5 if symbols.len() >= 2 => {
            let a = symbols[rng.below(symbols.len() as u64) as usize];
            let b = symbols[rng.below(symbols.len() as u64) as usize];
            // 段を増やした端子台は、どの段の端子も配線の相手になる
            let pin = |rng: &mut Rng, s: &SymbolInstance| {
                let pins = pin_positions(s, &resolve_symbol(&s.symbol_id).unwrap());
                pins[rng.below(pins.len() as u64) as usize].1
            };
            let (pa, pb) = (pin(rng, a), pin(rng, b));
            *next += 1;
            Command::AddEntity { sheet_id: sheet.id, entity: wire_entity(*next, &elbow(pa, pb, 150.0), 0.75, length(rng)) }
        }
        6 if !wires.is_empty() => {
            Command::DeleteEntities { sheet_id: sheet.id, ids: vec![wires[rng.below(wires.len() as u64) as usize]] }
        }
        7 if !wires.is_empty() => {
            let wire_id = wires[rng.below(wires.len() as u64) as usize];
            let lengths = vec![madake_base::command::WireLength { wire_id, length_m: length(rng), source: LengthSource::Manual }];
            Command::SetWireLengths { sheet_id: sheet.id, lengths }
        }
        8 if project.sheets.len() < 3 => Command::DuplicateSheet { sheet_id: sheet.id, name: None },
        9 if !symbols.is_empty() => {
            let mut s = symbols[rng.below(symbols.len() as u64) as usize].clone();
            s.reference = format!("TB{}", 1 + rng.below(30));
            // 電線を1本だけ接続できる端子台にすると、図面の順も変わる
            if rng.below(3) == 0 {
                s.attrs.insert("terminal_max_wires".into(), "1".into());
            }
            Command::UpdateEntity { sheet_id: sheet.id, entity: Entity::Symbol(s) }
        }
        10 if !symbols.is_empty() => {
            let entity_id = symbols[rng.below(symbols.len() as u64) as usize].id;
            Command::SetTerminalLevels { sheet_id: sheet.id, entity_id, levels: 1 + rng.below(3) as usize }
        }
        11 | 12 if !wires.is_empty() && symbols.len() >= 2 => {
            // 配線の端を別の端子へ移しながら、長さも変える
            let wire_id = wires[rng.below(wires.len() as u64) as usize];
            let Some(Entity::Wire(w)) = sheet.entities.get(&wire_id) else { return None };
            let mut w = w.clone();
            let to = symbols[rng.below(symbols.len() as u64) as usize];
            let pins = pin_positions(to, &resolve_symbol(&to.symbol_id)?);
            let end = pins[rng.below(pins.len() as u64) as usize].1;
            if rng.below(3) > 0 {
                w.points = elbow(w.points[0], end, 150.0);
            }
            w.length_m = length(rng);
            Command::UpdateEntity { sheet_id: sheet.id, entity: Entity::Wire(w) }
        }
        13 if !symbols.is_empty() => {
            let mut s = symbols[rng.below(symbols.len() as u64) as usize].clone();
            s.at = Point::new(s.at.x + 2.5 * rng.below(5) as f64, s.at.y + 2.5 * rng.below(5) as f64);
            Command::UpdateEntity { sheet_id: sheet.id, entity: Entity::Symbol(s) }
        }
        _ => return None,
    })
}

/// 接続順を指定しても、接続の本数と、接続につながる端子は図面の順と同じ (欠けたり重なったりしない)。
fn assert_same_conductors(project: &Project, context: &str) {
    if project.net_sequences.is_empty() {
        return;
    }
    let shape = |project: &Project| {
        let list = listing(project).connections;
        let mut ends: Vec<(usize, String)> =
            list.iter().flat_map(|c| [(c.net, c.from.clone()), (c.net, c.to.clone())]).collect();
        ends.sort();
        ends.dedup();
        let mut wires: Vec<_> = list.iter().flat_map(|c| c.wires.clone()).collect();
        wires.sort();
        wires.dedup();
        (list.len(), ends, wires)
    };
    let mut plain = project.clone();
    plain.net_sequences.clear();
    assert_eq!(shape(project), shape(&plain), "{context}");
}

/// (受け付けたまとまりの数, そのうち接続のデータが変わったものの数, 接続順の指定が変わったものの数)
fn series(series: u64) -> (usize, usize, usize) {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15 ^ (series + 1).wrapping_mul(0xBF58_476D_1CE4_E5B9));
    let (mut engine, sheet) = engine();
    for n in 1..=4 {
        block(&mut engine, sheet, n, &format!("TB{n}"), (100.0 + 60.0 * f64::from(n % 2), 40.0 * f64::from(n)));
    }
    wire(&mut engine, sheet, 10, (1, "1"), (2, "1"), None);
    wire(&mut engine, sheet, 11, (3, "1"), (4, "1"), Some(1.0));
    let mut next = 1000;
    let (mut accepted, mut changed, mut reordered) = (0, 0, 0);
    let mut states = vec![state(&engine)];
    let base = engine.undo_depth();
    for step in 0..30 {
        let commands: Vec<Command> = (0..1 + rng.below(3))
            .filter_map(|_| random_command(&mut rng, &engine, &mut next))
            .collect();
        let context = format!("series {series} step {step}: {commands:?}");
        let depth = engine.undo_depth();
        if engine.execute_batch(commands, EditOrigin::User).is_err() {
            assert_eq!(&state(&engine), states.last().unwrap(), "refused {context}");
            continue;
        }
        if engine.undo_depth() == depth {
            continue;
        }
        accepted += 1;
        let after = state(&engine);
        assert_same_conductors(engine.project(), &context);
        reordered += usize::from(after["net_sequences"] != states.last().unwrap()["net_sequences"]);
        changed += usize::from(after["connection_data"] != states.last().unwrap()["connection_data"]);
        engine.undo().unwrap();
        assert_eq!(&state(&engine), states.last().unwrap(), "undo {context}");
        engine.redo().unwrap();
        assert_eq!(state(&engine), after, "redo {context}");
        let text = project_text(engine.project()).unwrap();
        assert_eq!(state(&Engine::new(serde_json::from_str(&text).unwrap())), after, "reopened {context}");
        states.push(after);
    }
    for expected in states.iter().rev().skip(1) {
        engine.undo().unwrap();
        assert_eq!(&state(&engine), expected, "series {series}");
    }
    assert_eq!(engine.undo_depth(), base);
    (accepted, changed, reordered)
}

/// Over many generated edits of the drawing and of connection data, alone or in batches, a refused edit changes nothing, undo and redo are exact, and a saved drawing opens the same.
/// 図面と接続のデータの編集を自動で多数作っても、断った編集は何も変えず、元に戻す・やり直すは完全に一致し、保存して開いた図面は同じになります。
#[test]
fn generated_connection_edits_are_exact() {
    // 系列は互いに独立なので、8本のスレッドに分ける
    let counts: Vec<(usize, usize, usize)> = std::thread::scope(|scope| {
        let workers: Vec<_> =
            (0..8).map(|w| scope.spawn(move || (w..48).step_by(8).map(series).collect::<Vec<_>>())).collect();
        workers.into_iter().flat_map(|w| w.join().unwrap()).collect()
    });
    let (accepted, changed, reordered) = counts.iter().fold((0, 0, 0), |a, c| (a.0 + c.0, a.1 + c.1, a.2 + c.2));
    assert!(accepted > 400 && changed > 150 && reordered > 30, "{accepted} {changed} {reordered}");
}

/// A length recorded on a connection drawn with two wires is used by the circuit calculation.
/// 2本の配線にまたがる接続に記録した長さは、回路の計算に使います。
#[test]
fn the_calculation_uses_a_recorded_length_over_two_wires() {
    let Some(exe) = madake_base::ngspice::find_ngspice() else {
        eprintln!("ngspice未検出のためスキップ");
        return;
    };
    let (mut engine, sheet) = engine();
    let part = |n: u32, symbol: &str, reference: &str, x: f64, attrs: serde_json::Value| -> Entity {
        serde_json::from_value(json!({"kind": "symbol", "id": id(n), "symbol_id": symbol, "at": {"x": x, "y": 100.0},
            "reference": reference, "value": "DC24V", "attrs": attrs}))
        .unwrap()
    };
    run(&mut engine, Command::AddEntity { sheet_id: sheet, entity: part(1, "battery", "BT1", 100.0, json!({})) });
    run(&mut engine, Command::AddEntity { sheet_id: sheet, entity: part(2, "lamp", "PL1", 200.0, json!({"current_a": "1"})) });
    let pins = |engine: &Engine, n: u32| {
        let s = symbol(engine.project(), n);
        pin_positions(s, &resolve_symbol(&s.symbol_id).unwrap())
    };
    let (battery, lamp) = (pins(&engine, 1), pins(&engine, 2));
    for (i, (from, to)) in battery.iter().zip(&lamp).enumerate() {
        let y = 60.0 + 80.0 * i as f64;
        let (a, b) = (Point::new(from.1.x, y), Point::new(to.1.x, y));
        let n = 10 + 2 * i as u32;
        run(&mut engine, Command::AddEntity { sheet_id: sheet, entity: wire_entity(n, &[from.1, a, Point::new(150.0, y)], 0.3, None) });
        run(&mut engine, Command::AddEntity { sheet_id: sheet, entity: wire_entity(n + 1, &[Point::new(150.0, y), b, to.1], 0.3, None) });
    }
    let amps = |engine: &Engine| {
        let r = madake_base::project_sim::simulate_project_with(&exe, engine.project(), None, &Default::default()).unwrap();
        r.components.iter().find(|c| c.reference == "PL1").and_then(|c| c.amps).unwrap()
    };
    let short = amps(&engine);
    for c in connections(&engine) {
        set(&mut engine, &c.key, Some(data(Some(200.0), None)));
    }
    assert!(amps(&engine) < short - 0.005, "{short} {}", amps(&engine));
}

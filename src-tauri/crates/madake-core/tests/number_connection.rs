//! 接続ごとの線番と端子台の両側の線番を、設定の切り替え・一部だけの採番・手入力・削除のあとも、図面と帳票が
//! 同じ番号で示すことを確かめる。

use madake_core::command::{Command, Engine};
use madake_core::connection::{connection_table, Conductor};
use madake_core::manufacturing;
use madake_core::model::{Entity, Project};
use madake_core::netlist::pin_positions;
use madake_core::number_table::{printed_sheet, project_number_labels};
use madake_core::numbering_rule::NumberingRule;
use madake_core::symbol::resolve_symbol;
use madake_core::wire_number::WireNumberState;
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap};
use uuid::Uuid;

fn id(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

fn engine() -> (Engine, Uuid) {
    let engine = Engine::new(Project::new("t"));
    let sheet = engine.project().sheets[0].id;
    (engine, sheet)
}

fn run(engine: &mut Engine, command: Value) {
    try_run(engine, command).unwrap();
}

fn try_run(engine: &mut Engine, command: Value) -> Result<(), String> {
    let command: Command = serde_json::from_value(command).unwrap();
    engine.execute(command).map(|_| ()).map_err(|e| e.to_string())
}

fn add(engine: &mut Engine, sheet: Uuid, entity: Value) {
    run(engine, json!({"type": "add_entity", "sheet_id": sheet, "entity": entity}));
}

fn symbol(engine: &mut Engine, sheet: Uuid, n: u128, symbol_id: &str, reference: &str, at: (f64, f64)) {
    add(engine, sheet, json!({"kind": "symbol", "id": id(n), "symbol_id": symbol_id, "reference": reference, "at": {"x": at.0, "y": at.1}}));
}

/// シンボル`n`のピン`pin`の接続点 (2つあれば、左が0、右が1)。
fn pin(engine: &Engine, n: u128, pin: &str, side: usize) -> (f64, f64) {
    let Some(Entity::Symbol(s)) = engine.project().sheets.iter().find_map(|s| s.entities.get(&id(n))) else { panic!("symbol") };
    let def = resolve_symbol(&s.symbol_id).unwrap();
    let mut at: Vec<_> = pin_positions(s, &def).into_iter().filter(|(p, _)| p == pin).map(|(_, p)| (p.x, p.y)).collect();
    at.sort_by(|a, b| a.partial_cmp(b).unwrap());
    at[side.min(at.len() - 1)]
}

fn wire(engine: &mut Engine, sheet: Uuid, n: u128, points: &[(f64, f64)]) {
    let points: Vec<Value> = points.iter().map(|p| json!({"x": p.0, "y": p.1})).collect();
    add(engine, sheet, json!({"kind": "wire", "id": id(n), "color": "black", "sq": 0.75, "points": points}));
}

fn label(engine: &mut Engine, sheet: Uuid, n: u128, name: &str, at: (f64, f64)) {
    add(engine, sheet, json!({"kind": "net_label", "id": id(n), "name": name, "at": {"x": at.0, "y": at.1}}));
}

fn rule(engine: &mut Engine, over: Value) {
    let mut rule = serde_json::to_value(NumberingRule::default()).unwrap();
    for (k, v) in over.as_object().unwrap() {
        rule[k] = v.clone();
    }
    run(engine, json!({"type": "set_wire_numbering", "rule": rule}));
}

fn renumber(engine: &mut Engine, mode: &str) {
    run(engine, json!({"type": "renumber_wires", "mode": mode}));
}

/// 端子台の端子1の両側に配線が1本ずつある図面。
fn through_strip() -> (Engine, Uuid) {
    let (mut engine, sheet) = engine();
    symbol(&mut engine, sheet, 10, "terminal_block_4p", "TB1", (60.0, 40.0));
    let (left, right) = (pin(&engine, 10, "1", 0), pin(&engine, 10, "1", 1));
    wire(&mut engine, sheet, 1, &[(20.0, left.1), left]);
    wire(&mut engine, sheet, 2, &[right, (110.0, right.1)]);
    (engine, sheet)
}

/// R1とR2を1本でつなぎ、途中の接続点からR3へ分岐した図面。配線1 (幹) と配線2 (分岐)。
fn branch() -> (Engine, Uuid) {
    let (mut engine, sheet) = engine();
    symbol(&mut engine, sheet, 11, "resistor", "R1", (40.0, 40.0));
    symbol(&mut engine, sheet, 12, "resistor", "R2", (140.0, 40.0));
    symbol(&mut engine, sheet, 13, "resistor", "R3", (140.0, 90.0));
    let (a, b, c) = (pin(&engine, 11, "2", 0), pin(&engine, 12, "1", 0), pin(&engine, 13, "1", 0));
    wire(&mut engine, sheet, 1, &[a, b]);
    wire(&mut engine, sheet, 2, &[(90.0, a.1), (90.0, c.1), c]);
    add(&mut engine, sheet, json!({"kind": "junction", "id": id(20), "at": {"x": 90.0, "y": a.1}}));
    (engine, sheet)
}


fn per_connection(engine: &mut Engine) {
    rule(engine, json!({"scope": "connection"}));
}

fn set(engine: &mut Engine, wires: &[u128], text: &str, state: &str) -> Result<(), String> {
    let anchors: Vec<Uuid> = wires.iter().map(|n| id(*n)).collect();
    try_run(engine, json!({"type": "set_wire_number", "anchors": anchors, "text": text, "state": state}))
}

/// 図面に描く線番 (画面と印刷)。
fn drawn(engine: &Engine) -> Vec<String> {
    let project = engine.project();
    let labels = project.real_sheets().flat_map(|s| project_number_labels(project, s));
    let mut list: Vec<String> = labels.map(|l| l.number).collect();
    list.sort();
    list
}

/// 帳票に出す、電線の接続ごとの線番。
fn reported(engine: &Engine) -> Vec<String> {
    let table = connection_table(engine.project());
    let wires = table.connections.iter().filter(|c| c.conductor == Conductor::Wire);
    let mut list: Vec<String> = wires.map(|c| c.data.numbers.join("/")).collect();
    list.sort();
    list
}

fn entries(engine: &Engine) -> Vec<(String, WireNumberState)> {
    let mut list: Vec<_> = engine.project().wire_numbers.values().map(|e| (e.text.clone(), e.state)).collect();
    list.sort_by(|a, b| a.0.cmp(&b.0));
    list
}

fn number_codes(engine: &Engine, sheet: Uuid) -> Vec<String> {
    let project = engine.project();
    let found = madake_core::device_function::verify_sheet_named(project, project.sheet(sheet).unwrap());
    found.into_iter().map(|d| d.code).filter(|c| c.starts_with("wireno.")).collect()
}

fn state(engine: &Engine) -> Value {
    serde_json::to_value(engine.project()).unwrap()
}

/// 芯だけでつながる接続 (R1-R2) と、配線の接続 (R1-R3) のある図面。
fn cable_drawing() -> (Engine, Uuid) {
    let (mut engine, sheet) = engine();
    symbol(&mut engine, sheet, 11, "resistor", "R1", (40.0, 40.0));
    symbol(&mut engine, sheet, 12, "resistor", "R2", (140.0, 40.0));
    symbol(&mut engine, sheet, 13, "resistor", "R3", (40.0, 90.0));
    let (a, b, c) = (pin(&engine, 11, "2", 0), pin(&engine, 12, "1", 0), pin(&engine, 13, "1", 0));
    let (x, left) = (a.0 + 5.0, c.0 - 5.0);
    wire(&mut engine, sheet, 1, &[a, (x, a.1), (x, 70.0), (left, 70.0), (left, c.1), c]);
    let line = json!([{"x": a.0 + 10.0, "y": 20.0}, {"x": b.0 - 10.0, "y": 20.0}]);
    let core = json!({"core": "1", "end_a": {"kind": "pin", "part": id(11), "pin": "2"}, "end_b": {"kind": "pin", "part": id(12), "pin": "1"}});
    add(&mut engine, sheet, json!({"kind": "cable", "id": id(50), "reference": "W1", "core_count": 2, "points": line, "run": line, "cores": [core]}));
    (engine, sheet)
}

/// Switching back to one number per net keeps every connection number on the drawing and in the reports until the next run.
/// 単位をネットに戻しても、次に採番するまで、接続の番号は図面と帳票に残ります。
#[test]
fn switching_back_to_nets_keeps_the_numbers_until_a_run() {
    let (mut engine, _) = branch();
    per_connection(&mut engine);
    renumber(&mut engine, "new");
    rule(&mut engine, json!({}));
    assert_eq!(drawn(&engine), ["1", "2"]);
    assert_eq!(reported(&engine), ["1", "2"]);
}

/// A per-net run after switching back leaves one number per net and no leftovers, and undo brings the connection numbers back.
/// 単位をネットに戻して採番すると、ネットの番号は1つになり、前の番号は残りません。元に戻すと接続の番号に戻ります。
#[test]
fn a_net_run_after_switching_back_leaves_one_number() {
    let (mut engine, _) = branch();
    per_connection(&mut engine);
    renumber(&mut engine, "new");
    rule(&mut engine, json!({}));
    let before = state(&engine);
    renumber(&mut engine, "new");
    assert_eq!((drawn(&engine), reported(&engine)), (vec!["1".to_string()], vec!["1".to_string(); 2]));
    assert_eq!(entries(&engine), [("1".to_string(), WireNumberState::Auto)]);
    assert!(engine.project().connection_data.is_empty());
    engine.undo().unwrap();
    assert_eq!(state(&engine), before);
}

/// An issued connection number survives a full per-net run after switching back, and becomes the number of the net.
/// 確定した接続の番号は、単位をネットに戻して「すべて」を採番しても残り、ネットの番号になります。
#[test]
fn an_issued_connection_number_survives_a_net_run() {
    let (mut engine, _) = branch();
    per_connection(&mut engine);
    renumber(&mut engine, "new");
    run(&mut engine, json!({"type": "set_wire_number", "anchors": [id(1)], "text": "I9", "state": "issued"}));
    rule(&mut engine, json!({}));
    renumber(&mut engine, "all");
    assert_eq!(reported(&engine), ["I9", "I9"]);
    assert_eq!(entries(&engine), [("I9".to_string(), WireNumberState::Issued)]);
}

/// After switching back to nets, numbering one net does not reuse a number that a connection of another net still has.
/// 単位をネットに戻して一部だけを採番するとき、ほかのネットの接続に残る番号は使いません。
#[test]
fn a_partial_net_run_skips_numbers_of_other_connections() {
    let (mut engine, sheet) = branch();
    per_connection(&mut engine);
    renumber(&mut engine, "new");
    wire(&mut engine, sheet, 30, &[(20.0, 150.0), (60.0, 150.0)]);
    rule(&mut engine, json!({}));
    run(&mut engine, json!({"type": "renumber_wires", "mode": "new", "wires": [id(30)]}));
    assert_eq!(drawn(&engine), ["1", "2", "3"]);
}

/// A full per-net run also clears the number of a connection made of a cable core only.
/// 単位をネットに戻してすべてを採番すると、ケーブルの芯だけの接続に付けた番号も残りません。
#[test]
fn a_net_run_clears_the_number_of_a_core_only_connection() {
    let (mut engine, sheet) = cable_drawing();
    run(&mut engine, json!({"type": "delete_entities", "sheet_id": sheet, "ids": [id(1)]}));
    per_connection(&mut engine);
    renumber(&mut engine, "new");
    assert_eq!(entries(&engine).len(), 1);
    rule(&mut engine, json!({}));
    renumber(&mut engine, "new");
    assert!(entries(&engine).is_empty());
}

/// Numbers written by an older client or by editing a wire directly reach the drawing and the reports alike.
/// 旧形式のコマンドや配線の編集で書いた番号も、図面と帳票に同じように出ます。
#[test]
fn numbers_written_directly_agree_on_drawing_and_reports() {
    let (mut engine, sheet) = branch();
    per_connection(&mut engine);
    renumber(&mut engine, "new");
    let before = state(&engine);
    run(&mut engine, json!({"type": "set_wire_numbers", "sheet_id": sheet, "numbers": [{"wire_id": id(2), "number": "X"}]}));
    assert_eq!((drawn(&engine), reported(&engine)), (vec!["1".to_string(), "X".into()], vec!["1".to_string(), "X".into()]));
    engine.undo().unwrap();
    assert_eq!(state(&engine), before);
    let mut edited = serde_json::to_value(engine.project().sheets[0].entities.get(&id(1)).unwrap()).unwrap();
    edited["net"] = json!("Y");
    run(&mut engine, json!({"type": "update_entity", "sheet_id": sheet, "entity": edited}));
    assert_eq!((drawn(&engine), reported(&engine)), (vec!["2".to_string(), "Y".into()], vec!["2".to_string(), "Y".into()]));
}

/// With through_terminal set to change, a number on one side of a terminal is not listed for the wire on the other side.
/// 端子台で番号を変える設定では、片側の番号は、反対側の配線の番号として電線リストに出ません。
#[test]
fn a_number_is_not_lent_across_a_terminal() {
    let (mut engine, _) = through_strip();
    rule(&mut engine, json!({"through_terminal": "change"}));
    set(&mut engine, &[2], "OUT1", "manual").unwrap();
    let rows = madake_core::reports::wire_list_rows(engine.project());
    let listed: Vec<&str> = rows.iter().map(|r| r[5].as_ref()).collect();
    assert_eq!(listed.iter().filter(|n| **n == "OUT1").count(), 1, "{listed:?}");
    let project = engine.project();
    let labels = project_number_labels(project, &project.sheets[0]);
    assert!(labels.iter().all(|l| !l.borrowing_wire_ids.contains(&id(1))));
}

/// Verifying one sheet reports no conflict for the two sides of a terminal that have different numbers on purpose.
/// 端子台で番号を変える設定では、シート1枚の検証でも、両側の番号の違いを指摘しません。
#[test]
fn verifying_one_sheet_accepts_different_numbers_across_a_terminal() {
    let (mut engine, sheet) = through_strip();
    rule(&mut engine, json!({"through_terminal": "change"}));
    renumber(&mut engine, "new");
    assert_eq!(drawn(&engine), ["1", "2"]);
    assert_eq!(number_codes(&engine, sheet), Vec::<String>::new());
    rule(&mut engine, json!({}));
    assert_eq!(number_codes(&engine, sheet), ["wireno.net_has_two"]);
}

/// Verifying one sheet finds a connection number that is used twice.
/// シート1枚の検証でも、2つの接続に使われた番号を見つけます。
#[test]
fn verifying_one_sheet_finds_a_repeated_connection_number() {
    let (mut engine, sheet) = branch();
    per_connection(&mut engine);
    renumber(&mut engine, "new");
    assert_eq!(number_codes(&engine, sheet), Vec::<String>::new());
    run(&mut engine, json!({"type": "set_wire_number", "anchors": [id(2)], "text": "1", "allow_duplicate": true}));
    assert_eq!(number_codes(&engine, sheet), ["wireno.duplicate_text"]);
}

/// Numbering one selected wire gives it a new number when an unselected connection already uses the automatic one, and undo is exact.
/// 選んだ配線だけの採番では、対象の外の接続が使う自動の番号と重ならない番号が付き、元に戻すと完全に戻ります。
#[test]
fn numbering_a_selected_wire_does_not_share_a_number() {
    let (mut engine, _) = branch();
    renumber(&mut engine, "new");
    per_connection(&mut engine);
    let before = state(&engine);
    run(&mut engine, json!({"type": "renumber_wires", "mode": "new", "wires": [id(2)]}));
    assert_eq!(reported(&engine), ["1", "2"]);
    engine.undo().unwrap();
    assert_eq!(state(&engine), before);
}

/// Numbering one sheet numbers only its connections, avoids the numbers of the other sheet, and undo and redo are exact.
/// シート1枚の採番は、そのシートの接続だけに、ほかのシートと重ならない番号を付けます。元に戻す・やり直しも正確です。
#[test]
fn numbering_one_sheet_leaves_the_other_alone() {
    let (mut engine, first) = branch();
    run(&mut engine, json!({"type": "add_sheet", "name": "S2", "size": "A3", "orientation": "Landscape"}));
    let second = engine.project().sheets[1].id;
    symbol(&mut engine, second, 21, "resistor", "R21", (40.0, 40.0));
    symbol(&mut engine, second, 22, "resistor", "R22", (140.0, 40.0));
    let (a, b) = (pin(&engine, 21, "2", 0), pin(&engine, 22, "1", 0));
    wire(&mut engine, second, 5, &[a, b]);
    per_connection(&mut engine);
    let before = state(&engine);
    run(&mut engine, json!({"type": "renumber_wires", "mode": "new", "sheet_id": second}));
    assert_eq!(reported(&engine), ["", "", "1"]);
    let after = state(&engine);
    engine.undo().unwrap();
    assert_eq!(state(&engine), before);
    engine.redo().unwrap();
    assert_eq!(state(&engine), after);
    run(&mut engine, json!({"type": "renumber_wires", "mode": "new", "sheet_id": first}));
    assert_eq!(reported(&engine), ["1", "2", "3"]);
}

/// Typing a connection number is one undo step in each state, and undo and redo restore the drawing exactly.
/// 接続の番号の入力は、どの状態でも1回で元に戻り、元に戻す・やり直しで図面が正確に戻ります。
#[test]
fn typing_a_connection_number_undoes_exactly() {
    let (mut engine, _) = branch();
    per_connection(&mut engine);
    renumber(&mut engine, "new");
    for (text, kind) in [("A", "manual"), ("B", "issued"), ("C", "auto"), ("", "manual")] {
        let before = state(&engine);
        let command = json!({"type": "set_wire_number", "anchors": [id(2)], "text": text, "state": kind, "change_issued": true});
        run(&mut engine, command);
        let after = state(&engine);
        assert_ne!(after, before);
        assert_eq!(reported(&engine), if text.is_empty() { ["", "1"] } else { ["1", text] });
        engine.undo().unwrap();
        assert_eq!(state(&engine), before, "{text}");
        engine.redo().unwrap();
        assert_eq!(state(&engine), after, "{text}");
    }
}

/// The label of a connection number names its wires and its entry, so it can be fixed from the drawing. A full run then keeps it.
/// 接続の番号のラベルには配線と番号のidがあり、図面から確定できます。確定した番号は「すべて」の採番でも変わりません。
#[test]
fn a_connection_number_can_be_fixed_from_its_label() {
    let (mut engine, _) = branch();
    per_connection(&mut engine);
    renumber(&mut engine, "new");
    let project = engine.project();
    let labels = project_number_labels(project, &project.sheets[0]);
    let label = labels.iter().find(|l| l.wire_ids == [id(2)]).unwrap();
    let number = label.number_id.unwrap();
    assert_eq!(project.wire_numbers[&number].text, "2");
    let before = state(&engine);
    run(&mut engine, json!({"type": "set_wire_number_state", "ids": [number], "state": "issued"}));
    engine.undo().unwrap();
    assert_eq!(state(&engine), before);
    engine.redo().unwrap();
    rule(&mut engine, json!({"scope": "connection", "start": 10}));
    renumber(&mut engine, "all");
    assert_eq!(reported(&engine), ["10", "2"]);
}

/// A number for wires of two nets or for a missing wire is refused, and the drawing does not change.
/// 別々のネットの配線や、無い配線を指定した番号の入力は拒否され、図面は変わりません。
#[test]
fn a_number_for_unrelated_wires_is_refused() {
    let (mut engine, sheet) = branch();
    wire(&mut engine, sheet, 30, &[(20.0, 150.0), (60.0, 150.0)]);
    per_connection(&mut engine);
    renumber(&mut engine, "new");
    let before = state(&engine);
    assert!(set(&mut engine, &[1, 30], "Q", "manual").is_err());
    assert!(set(&mut engine, &[1, 999], "Q", "manual").is_err());
    assert_eq!(state(&engine), before);
}

/// A wire that reaches no terminal cannot take a number that a connection already uses.
/// 端子に届かない配線にも、接続が使っている番号は付けられません。
#[test]
fn an_open_wire_cannot_repeat_a_connection_number() {
    let (mut engine, sheet) = branch();
    wire(&mut engine, sheet, 30, &[(20.0, 150.0), (60.0, 150.0)]);
    per_connection(&mut engine);
    run(&mut engine, json!({"type": "renumber_wires", "mode": "new", "wires": [id(1), id(2)]}));
    let error = set(&mut engine, &[30], "2", "manual").unwrap_err();
    assert!(error.contains("別の接続で使われています"), "{error}");
    set(&mut engine, &[30], "Z", "manual").unwrap();
    assert_eq!(drawn(&engine), ["1", "2", "Z"]);
}

/// Removing one connection does not hand its number to the rest of the net. A typed number is kept for reconnecting and not issued again.
/// 接続を1つ削除しても、その番号はネットの残りへ移りません。手入力の番号は、つなぎ直すと戻り、ほかの接続には付きません。
#[test]
fn a_removed_connection_keeps_its_typed_number_for_itself() {
    let (mut engine, sheet) = branch();
    per_connection(&mut engine);
    renumber(&mut engine, "new");
    set(&mut engine, &[2], "3", "manual").unwrap();
    let branch_wire = serde_json::to_value(engine.project().sheets[0].entities.get(&id(2)).unwrap()).unwrap();
    run(&mut engine, json!({"type": "delete_entities", "sheet_id": sheet, "ids": [id(2)]}));
    assert_eq!(reported(&engine), ["1"]);
    symbol(&mut engine, sheet, 21, "resistor", "R21", (40.0, 200.0));
    symbol(&mut engine, sheet, 22, "resistor", "R22", (140.0, 200.0));
    symbol(&mut engine, sheet, 23, "resistor", "R23", (240.0, 200.0));
    for (n, from, to) in [(5, 21, 22), (6, 22, 23)] {
        let (a, b) = (pin(&engine, from, "2", 0), pin(&engine, to, "1", 0));
        wire(&mut engine, sheet, n, &[a, b]);
    }
    renumber(&mut engine, "new");
    assert_eq!(reported(&engine), ["1", "2", "4"]);
    add(&mut engine, sheet, branch_wire);
    assert_eq!(reported(&engine), ["1", "2", "3", "4"]);
}

/// PLC I/O, panel wiring and harness tables show the number of each connection.
/// PLCの入出力表、盤内配線表、ハーネス表にも、接続ごとの線番が出ます。
#[test]
fn other_tables_show_the_number_of_each_connection() {
    let (mut engine, sheet) = engine();
    symbol(&mut engine, sheet, 10, "plc_di_8p", "PLC1", (150.0, 40.0));
    symbol(&mut engine, sheet, 11, "resistor", "R1", (40.0, 40.0));
    symbol(&mut engine, sheet, 12, "resistor", "R2", (40.0, 120.0));
    let (point, a, b) = (pin(&engine, 10, "1", 0), pin(&engine, 11, "2", 0), pin(&engine, 12, "2", 0));
    wire(&mut engine, sheet, 1, &[a, (90.0, a.1), (90.0, point.1), point]);
    wire(&mut engine, sheet, 2, &[b, (90.0, b.1), (90.0, a.1)]);
    add(&mut engine, sheet, json!({"kind": "junction", "id": id(20), "at": {"x": 90.0, "y": a.1}}));
    run(&mut engine, json!({"type": "set_plc_assignments", "assignments": [{"id": id(60), "module_ref": "PLC1", "address": "X0"}]}));
    let area = [(0.0, 0.0), (300.0, 0.0), (300.0, 250.0), (0.0, 250.0)].map(|p| json!({"x": p.0, "y": p.1}));
    add(&mut engine, sheet, json!({"kind": "harness", "id": id(70), "name": "H1", "points": area}));
    run(&mut engine, json!({"type": "add_sheet", "name": "PANEL", "size": "A3", "orientation": "Landscape", "kind": "panel"}));
    let panel = engine.project().sheets[1].id;
    add(&mut engine, panel, json!({"kind": "footprint", "id": id(80), "at": {"x": 10.0, "y": 10.0}, "w": 20.0, "h": 20.0, "reference": "R2"}));
    per_connection(&mut engine);
    renumber(&mut engine, "new");
    set(&mut engine, &[1], "N66", "manual").unwrap();
    set(&mut engine, &[2], "N77", "manual").unwrap();
    assert_eq!(reported(&engine), ["N66", "N77"]);
    let project = engine.project();
    let text = |rows: Vec<Vec<String>>| rows.into_iter().map(|r| r.join("|")).collect::<Vec<_>>().join("\n");
    let tables = [
        ("plc", madake_core::plc::plc_io_csv(project), "N77"),
        ("panel", madake_core::panel_wiring::panel_wiring_csv(project), "N77"),
        ("harness", text(manufacturing::harness_table(project).rows), "N77"),
    ];
    for (name, table, number) in tables {
        assert!(table.split(['|', ',', '\n', '/', ' ']).any(|cell| cell == number), "{name}: {table}");
    }
}

/// A short circuit given by a connection number is applied to the net of that connection.
/// 接続の番号で指定した地絡は、その接続のネットに適用されます。
#[test]
fn a_short_can_be_given_by_a_connection_number() {
    let Some(exe) = madake_core::ngspice::find_ngspice() else {
        eprintln!("ngspice not found, skipping");
        return;
    };
    let (mut engine, sheet) = branch();
    symbol(&mut engine, sheet, 14, "battery", "BT1", (40.0, 150.0));
    let (plus, minus) = (pin(&engine, 14, "1", 0), pin(&engine, 14, "2", 0));
    let (r1, r2) = (pin(&engine, 11, "1", 0), pin(&engine, 12, "2", 0));
    wire(&mut engine, sheet, 5, &[plus, (plus.0, 130.0), (10.0, 130.0), (10.0, r1.1), r1]);
    wire(&mut engine, sheet, 6, &[minus, (minus.0, 170.0), (180.0, 170.0), (180.0, r2.1), r2]);
    per_connection(&mut engine);
    renumber(&mut engine, "new");
    set(&mut engine, &[2], "N77", "manual").unwrap();
    let options = |name: &str| madake_core::sim::SimOptions { shorts: vec![name.into()], ..Default::default() };
    let warnings = |name: &str| match madake_core::project_sim::simulate_project_with(&exe, engine.project(), None, &options(name)) {
        Ok(result) => format!("{:?}", result.warnings),
        Err(error) => format!("{error:?}"),
    };
    assert!(warnings("NOPE").contains("図面にありません"), "{}", warnings("NOPE"));
    assert!(warnings("N77").contains("短絡指定: N77"), "{}", warnings("N77"));
}

struct Random(u64);

impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n
    }

    fn pick<T: Copy>(&mut self, list: &[T]) -> T {
        list[self.below(list.len())]
    }
}

/// 接続ごとに、図面でその配線に描く番号と帳票の番号を比べる。
fn check_drawing_and_reports(engine: &Engine, log: &[String]) {
    let project = engine.project();
    let table = connection_table(project);
    let printed: HashMap<Uuid, _> = project.real_sheets().map(|s| (s.id, printed_sheet(project, s).into_owned())).collect();
    let labels: HashMap<Uuid, _> = project.real_sheets().map(|s| (s.id, project_number_labels(project, s))).collect();
    let mut uses: HashMap<(Uuid, Uuid), usize> = HashMap::new();
    table.connections.iter().flat_map(|c| &c.data.own_wires).for_each(|w| *uses.entry(*w).or_default() += 1);
    let on = |wires: &[(Uuid, Uuid)]| -> BTreeSet<String> {
        let mut found = BTreeSet::new();
        for (sheet, wire) in wires {
            if let Some(Entity::Wire(w)) = printed[sheet].entities.get(wire) {
                found.extend(w.net.clone().filter(|n| !n.trim().is_empty()));
            }
            let labels = labels[sheet].iter().filter(|l| l.wire_ids.contains(wire) || l.borrowing_wire_ids.contains(wire));
            found.extend(labels.map(|l| l.number.clone()));
        }
        found
    };
    // 区間が無い接続 (ほかの接続の配線だけを通る) と、1本の配線を分け合う接続は、配線1本ずつでは比べられない
    let plain = |c: &&madake_core::connection::Connection| {
        c.conductor == Conductor::Wire && !c.data.own_wires.is_empty() && c.data.own_wires.iter().all(|w| uses[w] == 1)
    };
    for c in table.connections.iter().filter(plain) {
        let reported: BTreeSet<String> = c.data.numbers.iter().cloned().collect();
        let (own, path) = (on(&c.data.own_wires), on(&c.data.wires));
        assert!(reported.is_subset(&path) && own.is_subset(&reported), "{reported:?} {own:?} {path:?}\n{}", log.join("\n"));
    }
}

/// Whatever is edited, numbered or switched, the drawing and the reports show the same numbers, a refused edit changes nothing, and undo and redo are exact.
/// 編集・採番・設定の切り替えをどの順に行っても、図面と帳票の番号は一致し、拒否された編集は何も変えず、元に戻す・やり直しは正確です。
#[test]
fn random_edits_keep_drawing_reports_and_undo_in_step() {
    for seed in 1..=24u64 {
        let mut r = Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let (mut engine, _) = match seed % 3 {
            0 => branch(),
            1 => cable_drawing(),
            _ => through_strip(),
        };
        run(&mut engine, json!({"type": "add_sheet", "name": "S2", "size": "A3", "orientation": "Landscape"}));
        rule(&mut engine, json!({"show": "every_wire"}));
        let depth = engine.undo_depth();
        let mut states = vec![state(&engine)];
        let mut log = Vec::new();
        for step in 0..25u128 {
            let command = random_edit(&engine, &mut r, id(1000 + step));
            log.push(command.to_string());
            let steps = engine.undo_depth();
            if try_run(&mut engine, command).is_err() {
                assert_eq!(&state(&engine), states.last().unwrap(), "{}", log.join("\n"));
                continue;
            }
            if engine.undo_depth() > steps {
                states.push(state(&engine));
            }
            check_drawing_and_reports(&engine, &log);
        }
        assert_eq!(engine.undo_depth() - depth, states.len() - 1);
        for expected in states.iter().rev().skip(1) {
            engine.undo().unwrap();
            assert_eq!(&state(&engine), expected, "seed {seed}");
        }
        for expected in states.iter().skip(1) {
            engine.redo().unwrap();
            assert_eq!(&state(&engine), expected, "seed {seed}");
        }
    }
}

fn random_edit(engine: &Engine, r: &mut Random, new: Uuid) -> Value {
    let project = engine.project();
    let sheets: Vec<Uuid> = project.sheets.iter().map(|s| s.id).collect();
    let sheet = r.pick(&sheets);
    let here: Vec<Uuid> = project.sheet(sheet).unwrap().entities.keys().copied().collect();
    let any = if here.is_empty() { id(1) } else { r.pick(&here) };
    let wires: Vec<(Uuid, Uuid)> = project
        .sheets
        .iter()
        .flat_map(|s| s.entities.values().filter(|e| matches!(e, Entity::Wire(_))).map(|e| (s.id, e.id())))
        .collect();
    let (on, wire) = if wires.is_empty() { (sheet, id(1)) } else { r.pick(&wires) };
    let text = r.pick(&["A", "B", "1", "2", "C7", ""]);
    let mode = r.pick(&["new", "except_manual", "all"]);
    let yes = r.below(2) == 0;
    match r.below(20) {
        0..=2 => {
            let mut rule = serde_json::to_value(NumberingRule::default()).unwrap();
            rule["show"] = json!("every_wire");
            rule["scope"] = json!(r.pick(&["net", "connection", "connection"]));
            rule["through_terminal"] = json!(r.pick(&["keep", "change"]));
            json!({"type": "set_wire_numbering", "rule": rule})
        }
        3 | 4 => json!({"type": "renumber_wires", "mode": mode}),
        5 => json!({"type": "renumber_wires", "mode": mode, "wires": [wire]}),
        6 => json!({"type": "renumber_wires", "mode": mode, "sheet_id": sheet}),
        7..=9 => {
            let kind = r.pick(&["manual", "issued", "auto"]);
            json!({"type": "set_wire_number", "anchors": [wire], "text": text, "state": kind, "allow_duplicate": yes, "change_issued": r.below(2) == 0})
        }
        10 => json!({"type": "set_wire_numbers", "sheet_id": on, "numbers": [{"wire_id": wire, "number": text, "fixed": yes}]}),
        11 => json!({"type": "delete_entities", "sheet_id": sheet, "ids": [any]}),
        12 => json!({"type": "move_entities", "sheet_id": sheet, "ids": [any], "dx": r.pick(&[2.5, 5.0, 50.0]), "dy": r.pick(&[0.0, 5.0])}),
        13 => json!({"type": "duplicate_sheet", "sheet_id": sheet}),
        14 if sheets.len() > 1 => json!({"type": "remove_sheet", "sheet_id": sheet}),
        15 => {
            let mut entity = project.sheet(on).and_then(|s| s.entities.get(&wire)).map(|e| serde_json::to_value(e).unwrap()).unwrap_or_default();
            if entity.is_null() {
                return json!({"type": "renumber_wires", "mode": mode});
            }
            entity["net"] = json!(text);
            entity["number"] = Value::Null;
            json!({"type": "update_entity", "sheet_id": on, "entity": entity})
        }
        16 => {
            let at = match project.sheet(on).and_then(|s| s.entities.get(&wire)) {
                Some(Entity::Wire(w)) => w.points[0],
                _ => return json!({"type": "duplicate_sheet", "sheet_id": sheet}),
            };
            json!({"type": "add_entity", "sheet_id": on, "entity": {"kind": "net_label", "id": new, "name": r.pick(&["SIG", "P24"]), "at": {"x": at.x, "y": at.y}}})
        }
        _ => {
            let symbols = project.sheet(sheet).unwrap().entities.values().filter_map(|e| match e {
                Entity::Symbol(s) => Some(s),
                _ => None,
            });
            let mut ends: Vec<(f64, f64)> =
                symbols.flat_map(|s| pin_positions(s, &resolve_symbol(&s.symbol_id).unwrap())).map(|(_, p)| (p.x, p.y)).collect();
            ends.extend([(200.0, 200.0), (220.0, 210.0)]);
            let (a, b) = (r.pick(&ends), r.pick(&ends));
            let points: Vec<Value> = [a, (a.0, b.1), b].iter().map(|p| json!({"x": p.0, "y": p.1})).collect();
            json!({"type": "add_entity", "sheet_id": sheet, "entity": {"kind": "wire", "id": new, "color": "black", "sq": 0.75, "points": points}})
        }
    }
}

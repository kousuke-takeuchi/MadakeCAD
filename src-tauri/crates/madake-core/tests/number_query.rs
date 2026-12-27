//! 線番の画面が問い合わせる値 (配線の番号の状況、状態ごとの件数) と、選んだ配線だけの採番。

use madake_core::command::{Command, Engine};
use madake_core::model::{Entity, Project, SheetId, Wire};
use serde_json::{json, Value};
use uuid::Uuid;

fn id(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

fn command(value: Value) -> Command {
    serde_json::from_value(value).unwrap()
}

fn run(engine: &mut Engine, value: Value) {
    engine.execute(command(value)).unwrap();
}

/// `count`枚のシートを持つ空の図面。
fn sheets(count: usize) -> (Engine, Vec<SheetId>) {
    let mut engine = Engine::new(Project::new("t"));
    for n in 1..count {
        run(&mut engine, json!({"type": "add_sheet", "name": format!("S{}", n + 1), "size": "A3", "orientation": "Landscape"}));
    }
    let ids = engine.project().sheets.iter().map(|s| s.id).collect();
    (engine, ids)
}

fn wire_json(n: u128, y: f64, net: Option<&str>) -> Value {
    json!({"kind": "wire", "id": id(n), "color": "red", "sq": 0.75,
        "points": [{"x": 20.0, "y": y}, {"x": 60.0, "y": y}], "net": net})
}

fn add_wire(engine: &mut Engine, sheet: SheetId, n: u128, y: f64) {
    run(engine, json!({"type": "add_entity", "sheet_id": sheet, "entity": wire_json(n, y, None)}));
}

/// 高さ`y`の配線の始点に置くラベル。
fn label_json(n: u128, y: f64, name: &str) -> Value {
    json!({"kind": "net_label", "id": id(n), "at": {"x": 20.0, "y": y}, "name": name, "rotation": 0})
}

fn add_label(engine: &mut Engine, sheet: SheetId, n: u128, y: f64, name: &str) {
    run(engine, json!({"type": "add_entity", "sheet_id": sheet, "entity": label_json(n, y, name)}));
}

fn wire(engine: &Engine, n: u128) -> &Wire {
    engine
        .project()
        .sheets
        .iter()
        .find_map(|s| match s.entities.get(&id(n)) {
            Some(Entity::Wire(w)) => Some(w),
            _ => None,
        })
        .unwrap()
}

/// 配線1〜4に書いてある線番 (無ければ空)。
fn numbers(engine: &Engine, wires: &[u128]) -> Vec<String> {
    wires.iter().map(|n| wire(engine, *n).net.clone().unwrap_or_default()).collect()
}

fn renumber(engine: &mut Engine, mode: &str) {
    run(engine, json!({"type": "renumber_wires", "mode": mode}));
}

fn set_number(engine: &mut Engine, anchor: u128, text: &str, state: &str) {
    run(engine, json!({"type": "set_wire_number", "anchors": [id(anchor)], "text": text, "state": state,
        "allow_duplicate": true}));
}

use madake_core::wire_number::WireNumberState;
use madake_core::number_query::{number_counts, wire_number_info, NumberCounts};

fn info(engine: &Engine, n: u128, text: &str) -> madake_core::number_query::WireNumberInfo {
    wire_number_info(engine.project(), id(n), text).unwrap()
}

fn texts(info: &madake_core::number_query::WireNumberInfo) -> Vec<&str> {
    info.numbers.iter().map(|n| n.text.as_str()).collect()
}

/// The information for a wire lists every number of its net, the one that is shown first, and counts the wires of the net.
/// 配線の情報は、ネットにある線番を表示する順に並べ、ネットの配線の本数を返します。
#[test]
fn a_wire_reports_the_numbers_of_its_net_and_the_wire_count() {
    let (mut engine, s) = sheets(1);
    add_wire(&mut engine, s[0], 1, 20.0);
    add_wire(&mut engine, s[0], 2, 40.0);
    set_number(&mut engine, 1, "108", "manual");
    set_number(&mut engine, 2, "102", "issued");
    add_label(&mut engine, s[0], 101, 20.0, "X");
    add_label(&mut engine, s[0], 102, 40.0, "X");
    let got = info(&engine, 1, "");
    assert_eq!(texts(&got), ["102", "108"]);
    assert_eq!(got.net_wires, 2);
    assert_eq!(got.shared_nets, 1);
}

/// Typing a number that another net uses is reported as a duplicate, while the net's own number is not.
/// ほかのネットで使っている番号を指定すると重複と答え、そのネット自身の番号は重複ではありません。
#[test]
fn a_number_used_elsewhere_is_a_duplicate() {
    let (mut engine, s) = sheets(1);
    add_wire(&mut engine, s[0], 1, 20.0);
    add_wire(&mut engine, s[0], 2, 40.0);
    set_number(&mut engine, 1, "101", "manual");
    set_number(&mut engine, 2, "102", "manual");
    assert!(info(&engine, 1, "102").duplicate);
    assert!(!info(&engine, 1, "101").duplicate);
    assert!(!info(&engine, 1, "").duplicate);
    assert!(!info(&engine, 1, "103").duplicate);
}

/// A number held by two nets that are not connected is reported as shared on both.
/// つながっていない2つのネットが同じ番号を持つと、どちらの配線でも共有と答えます。
#[test]
fn a_number_on_two_nets_is_reported_as_shared() {
    let (mut engine, s) = sheets(1);
    add_wire(&mut engine, s[0], 1, 20.0);
    add_wire(&mut engine, s[0], 2, 40.0);
    set_number(&mut engine, 1, "103", "auto");
    set_number(&mut engine, 2, "103", "auto");
    assert_eq!((info(&engine, 1, "").shared_nets, info(&engine, 2, "").shared_nets), (2, 2));
}

/// The information names the supply name of a supply net that has no number, and fails for an id that is not a wire.
/// 番号の無い電源のネットは名前を返し、配線でないidには情報がありません。
#[test]
fn a_supply_net_reports_its_name() {
    let (mut engine, s) = sheets(1);
    add_wire(&mut engine, s[0], 1, 20.0);
    add_label(&mut engine, s[0], 101, 20.0, "P24");
    assert_eq!(info(&engine, 1, "").supply_name.as_deref(), Some("P24"));
    assert!(wire_number_info(engine.project(), id(101), "").is_none());
}

/// The counts give the nets of the target per state, leaving out supply nets; a net with a signal label counts like any other net.
/// 件数は対象のネットを状態ごとに数え、電源のネットは数えません。信号の名前のラベルが付いたネットは、ほかのネットと同じように数えます。
#[test]
fn counts_are_per_state_and_skip_nets_a_run_leaves_alone() {
    let (mut engine, s) = sheets(2);
    for (n, y) in [(1, 20.0), (2, 40.0), (3, 60.0), (4, 80.0), (5, 100.0), (6, 120.0)] {
        add_wire(&mut engine, s[0], n, y);
    }
    add_wire(&mut engine, s[1], 7, 20.0);
    set_number(&mut engine, 2, "2", "auto");
    set_number(&mut engine, 3, "3", "manual");
    set_number(&mut engine, 4, "4", "issued");
    add_label(&mut engine, s[0], 101, 100.0, "P24");
    add_label(&mut engine, s[0], 102, 120.0, "EMG");
    let all = number_counts(engine.project(), None, &[]);
    assert_eq!(all, NumberCounts { unnumbered: 3, auto: 1, manual: 1, issued: 1, changes: true });
    assert_eq!(number_counts(engine.project(), Some(s[1]), &[]).unnumbered, 1);
    let picked = number_counts(engine.project(), Some(s[0]), &[id(2), id(3)]);
    assert_eq!((picked.unnumbered, picked.auto, picked.manual, picked.changes), (0, 1, 1, false));
}

/// Numbering only the chosen wires numbers their nets and leaves the other nets as they are.
/// 選んだ配線だけの採番は、その配線のネットに番号を付け、ほかのネットは変えません。
#[test]
fn a_run_on_chosen_wires_touches_only_their_nets() {
    let (mut engine, s) = sheets(1);
    for (n, y) in [(1, 20.0), (2, 40.0), (3, 60.0)] {
        add_wire(&mut engine, s[0], n, y);
    }
    run(&mut engine, json!({"type": "renumber_wires", "mode": "append", "wires": [id(2)]}));
    assert_eq!(numbers(&engine, &[1, 2, 3]), ["", "1", ""]);
    engine.undo().unwrap().unwrap();
    assert_eq!(numbers(&engine, &[2]), [""]);
}

/// Renumbering one of two nets that share an automatic number, chosen by its wire, gives that net a new number.
/// 同じ自動の番号を持つ2つのネットの片方を配線で選んで振り直すと、そのネットだけに新しい番号が付きます。
#[test]
fn renumbering_one_of_two_nets_sharing_a_number_gives_it_a_new_one() {
    let (mut engine, s) = sheets(1);
    add_wire(&mut engine, s[0], 1, 20.0);
    add_wire(&mut engine, s[0], 2, 40.0);
    set_number(&mut engine, 1, "1", "auto");
    set_number(&mut engine, 2, "1", "auto");
    run(&mut engine, json!({"type": "renumber_wires", "mode": "except_manual", "wires": [id(1)]}));
    assert_eq!(numbers(&engine, &[1, 2]), ["2", "1"]);
}

fn try_set(engine: &mut Engine, n: u128, text: &str, extra: Value) -> Result<(), String> {
    let mut value = json!({"type": "set_wire_number", "anchors": [id(n)], "text": text});
    value.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    engine.execute(command(value)).map(|_| ()).map_err(|e| e.to_string())
}

/// Changing or clearing an issued number is refused with its number in the message unless the edit says that issued numbers may change; undo restores the issued number.
/// 確定した線番の変更と削除は、確定の変更を認める指定がなければ、線番を示して断ります。認めた変更は、元に戻すと確定した線番に戻ります。
#[test]
fn an_issued_number_changes_only_with_permission() {
    let (mut engine, s) = sheets(1);
    add_wire(&mut engine, s[0], 1, 20.0);
    set_number(&mut engine, 1, "102", "issued");
    for text in ["110", ""] {
        let refused = try_set(&mut engine, 1, text, json!({"allow_duplicate": true})).unwrap_err();
        assert!(refused.contains("102") && refused.contains("確定"), "{refused}");
        assert_eq!(numbers(&engine, &[1]), ["102"]);
        try_set(&mut engine, 1, text, json!({"change_issued": true})).unwrap();
        assert_eq!(numbers(&engine, &[1]), [text]);
        engine.undo().unwrap().unwrap();
        assert_eq!(info(&engine, 1, "").numbers[0].state, WireNumberState::Issued);
        assert_eq!(numbers(&engine, &[1]), ["102"]);
    }
}

/// On a net with two numbers, an edit from the wire with the automatic number does not silently remove the issued one.
/// 2つの線番があるネットでは、自動の線番の配線から変更しても、確定した線番を黙って削除しません。
#[test]
fn an_issued_number_elsewhere_on_the_net_is_protected() {
    let (mut engine, s) = sheets(1);
    add_wire(&mut engine, s[0], 1, 20.0);
    add_wire(&mut engine, s[0], 2, 40.0);
    set_number(&mut engine, 1, "102", "issued");
    set_number(&mut engine, 2, "108", "auto");
    run(&mut engine, json!({"type": "add_entity", "sheet_id": s[0], "entity": {"kind": "wire", "id": id(3), "color": "red",
        "sq": 0.75, "points": [{"x": 20.0, "y": 20.0}, {"x": 20.0, "y": 40.0}]}}));
    assert_eq!(info(&engine, 2, "").numbers.len(), 2);
    assert!(try_set(&mut engine, 2, "110", json!({})).is_err());
    assert_eq!(numbers(&engine, &[1, 2]), ["102", "108"]);
    // 確定した線番にそろえるのは、確定した線番を変えない
    try_set(&mut engine, 2, "102", json!({})).unwrap();
    assert_eq!(numbers(&engine, &[1, 2, 3]), ["102", "102", "102"]);
    assert_eq!(info(&engine, 2, "").numbers[0].state, WireNumberState::Issued);
}

/// The answer "something to number" agrees with what the run changes, for the project, a sheet and chosen wires, also when only two automatic numbers of one net are left to unify.
/// 「採番するものがある」の答えは、図面全体・シート・選んだ配線のどれでも、実際の採番で変わるかどうかと同じです。自動の線番が2つ残るネットを1つにそろえるだけのときも同じです。
#[test]
fn the_count_says_whether_a_run_changes_anything() {
    let (mut engine, s) = sheets(2);
    for (n, y) in [(1, 20.0), (2, 40.0), (3, 80.0)] {
        add_wire(&mut engine, s[0], n, y);
        set_number(&mut engine, n, &n.to_string(), "auto");
    }
    run(&mut engine, json!({"type": "add_entity", "sheet_id": s[0], "entity": {"kind": "wire", "id": id(9), "color": "red",
        "sq": 0.75, "net": "2", "points": [{"x": 20.0, "y": 20.0}, {"x": 20.0, "y": 40.0}]}}));
    let cases = [
        (None, vec![], true),
        (Some(s[0]), vec![], true),
        (Some(s[1]), vec![], false),
        (Some(s[0]), vec![id(1)], true),
        (Some(s[0]), vec![id(3)], false),
    ];
    for (sheet, wires, expected) in cases {
        let changes = number_counts(engine.project(), sheet, &wires).changes;
        let before = numbers(&engine, &[1, 2, 3, 9]);
        run(&mut engine, json!({"type": "renumber_wires", "mode": "append", "sheet_id": sheet, "wires": wires}));
        let ran = numbers(&engine, &[1, 2, 3, 9]) != before;
        assert_eq!((changes, ran), (expected, expected), "{sheet:?} {wires:?}");
        if ran {
            engine.undo().unwrap().unwrap();
        }
    }
}

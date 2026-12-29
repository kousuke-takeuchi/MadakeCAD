//! ネットの接続順 (設計 `2026-12-25-connection-model-design.md` の段階5)。

use std::path::PathBuf;

use madake_base::connection_data::{listing, ConnectionData, ConnectionDataChange, ConnectionInfo, EndKind, EndRef, EndTreatment};
use madake_base::io::{load_project, project_text};
use madake_base::macros::{insert_macro, save_macro, MacroMeta};
use madake_base::model::{Entity, Project, SymbolInstance, FORMAT_VERSION};
use madake_base::net_sequence::{view, NetOrderRequest, NetOrderView, NET_SEQUENCE_FORMAT};
use madake_base::reports::wire_list_rows;
use madake_base::{Command, EditOrigin, Engine, Point, SheetId};
use serde_json::json;
use uuid::Uuid;

fn id(n: u32) -> Uuid {
    format!("00000000-0000-0000-0000-{n:012}").parse().unwrap()
}

fn run(engine: &mut Engine, command: Command) {
    engine.execute(command).unwrap();
}

/// 抵抗1本。ピン1は`x-7.5`、ピン2は`x+7.5`。
fn part_with(engine: &mut Engine, sheet_id: SheetId, n: u32, x: f64, attrs: serde_json::Value) {
    let entity = serde_json::from_value(json!({"kind": "symbol", "id": id(n), "symbol_id": "resistor",
        "at": {"x": x, "y": 50.0}, "reference": format!("R{n}"), "attrs": attrs}))
    .unwrap();
    run(engine, Command::AddEntity { sheet_id, entity });
}

fn wire_json(n: u32, points: &[(f64, f64)], color: &str, length_m: Option<f64>) -> Entity {
    let points: Vec<_> = points.iter().map(|&(x, y)| json!({"x": x, "y": y})).collect();
    serde_json::from_value(json!({"kind": "wire", "id": id(n), "color": color, "sq": 0.75, "points": points,
        "length_m": length_m}))
    .unwrap()
}

fn add(engine: &mut Engine, sheet_id: SheetId, entity: Entity) {
    run(engine, Command::AddEntity { sheet_id, entity });
}

/// `R{from}`のピン1から`R{from+1}`のピン1へ、下を通る配線 (id は 100+from)。
fn link(from: u32, color: &str, length_m: Option<f64>) -> Entity {
    let (a, b) = (x_of(from) - 7.5, x_of(from + 1) - 7.5);
    let y = 60.0 + 5.0 * f64::from(from);
    wire_json(100 + from, &[(a, 50.0), (a, y), (b, y), (b, 50.0)], color, length_m)
}

fn x_of(n: u32) -> f64 {
    50.0 * f64::from(n)
}

/// R1..Rn のピン1を順につないだ1つのネット。
fn chain_with(count: u32, attrs: impl Fn(u32) -> serde_json::Value) -> (Engine, SheetId) {
    let mut engine = Engine::new(Project::new("sample"));
    let sheet = engine.project().sheets[0].id;
    for n in 1..=count {
        part_with(&mut engine, sheet, n, x_of(n), attrs(n));
    }
    for n in 1..count {
        add(&mut engine, sheet, link(n, "red", None));
    }
    (engine, sheet)
}

fn chain(count: u32) -> (Engine, SheetId) {
    chain_with(count, |_| json!({}))
}

fn end(n: u32) -> EndRef {
    EndRef { entity: id(n), pin: "1".into(), side: None, contact: None }
}

fn ends(list: &[u32]) -> Vec<EndRef> {
    list.iter().map(|&n| end(n)).collect()
}

fn set_order(engine: &mut Engine, list: &[u32]) {
    run(engine, Command::SetNetSequence { ends: ends(list), skip_unfit: false });
}

fn refused(engine: &mut Engine, list: &[u32]) -> String {
    let before = state(engine);
    let error = engine.execute(Command::SetNetSequence { ends: ends(list), skip_unfit: false }).unwrap_err().to_string();
    assert_eq!(state(engine), before);
    error
}

/// 電線の接続を「From>To」にしたもの (表の順)。
fn pairs(engine: &Engine) -> Vec<String> {
    listing(engine.project())
        .connections
        .iter()
        .filter(|c| c.conductor == "wire" || c.conductor == "core")
        .map(|c| format!("{}>{}", c.from, c.to))
        .collect()
}

fn sorted_pairs(engine: &Engine) -> Vec<String> {
    let mut list = pairs(engine);
    list.sort();
    list
}

fn stale(engine: &Engine) -> Vec<String> {
    madake_base::verify::verify_project(engine.project())
        .into_iter()
        .filter(|d| d.code == "conn.sequence_stale")
        .map(|d| d.message.to_string())
        .collect()
}

fn state(engine: &Engine) -> serde_json::Value {
    serde_json::to_value(engine.project()).unwrap()
}

fn symbol(engine: &Engine, n: u32) -> SymbolInstance {
    match engine.project().sheets[0].entities.get(&id(n)) {
        Some(Entity::Symbol(s)) => s.clone(),
        other => panic!("{other:?}"),
    }
}

fn find(engine: &Engine, from: &str, to: &str) -> ConnectionInfo {
    listing(engine.project()).connections.into_iter().find(|c| c.from == from && c.to == to).unwrap()
}

const DRAWN: [&str; 3] = ["R1:1>R2:1", "R2:1>R3:1", "R3:1>R4:1"];
const CUSTOM: [&str; 3] = ["R1:1>R3:1", "R3:1>R2:1", "R2:1>R4:1"];

fn ordered() -> (Engine, SheetId) {
    let (mut engine, sheet) = chain(4);
    set_order(&mut engine, &[1, 3, 2, 4]);
    (engine, sheet)
}

/// A specified order makes the consecutive terminals the connections, with the earlier one as From.
/// 接続順を指定すると、並びの隣どうしが接続になり、先の端子がFromになります。
#[test]
fn a_specified_order_decides_the_connections() {
    let (engine, _) = ordered();
    assert_eq!(pairs(&engine), CUSTOM);
    assert!(stale(&engine).is_empty());
}

/// The wire list prints the pairs of the specified order, From and To in that order.
/// From-To電線リストは、指定した順の組をFromとToの向きも合わせて出力します。
#[test]
fn the_wire_list_follows_the_order() {
    let (engine, _) = ordered();
    let mut rows: Vec<String> = wire_list_rows(engine.project()).iter().map(|r| format!("{}>{}", r[1], r[2])).collect();
    rows.sort();
    let mut expected: Vec<String> = CUSTOM.iter().map(|p| p.to_string()).collect();
    expected.sort();
    assert_eq!(rows, expected);
}

/// Returning to the drawing order restores the wire list exactly as before.
/// 図面の順に戻すと、電線リストは指定する前と同じになります。
#[test]
fn removing_the_order_restores_the_drawing_order() {
    let (mut engine, _) = chain(4);
    let before = wire_list_rows(engine.project());
    set_order(&mut engine, &[1, 3, 2, 4]);
    assert_ne!(wire_list_rows(engine.project()), before);
    run(&mut engine, Command::RemoveNetSequence { ends: ends(&[3]) });
    assert_eq!(wire_list_rows(engine.project()), before);
    assert!(engine.project().net_sequences.is_empty());
}

/// Setting an order is one step that undo and redo restore exactly.
/// 接続順の指定は1回の操作で、元に戻す・やり直すは完全に一致します。
#[test]
fn undo_and_redo_of_an_order_are_exact() {
    let (mut engine, _) = chain(4);
    let before = state(&engine);
    set_order(&mut engine, &[4, 3, 2, 1]);
    let after = state(&engine);
    engine.undo().unwrap();
    assert_eq!(state(&engine), before);
    engine.redo().unwrap();
    assert_eq!(state(&engine), after);
}

/// An order of a net with two terminals, or one that names only some terminals, is refused.
/// 端子が2個のネットと、端子の一部だけを指定した順は受け付けません。
#[test]
fn an_order_needs_every_terminal_of_a_net_of_three_or_more() {
    let (mut two, _) = chain(2);
    assert!(refused(&mut two, &[2, 1]).contains("3個以上"));
    let (mut four, _) = chain(4);
    assert!(refused(&mut four, &[3, 1, 2]).contains("すべて"));
    assert!(refused(&mut four, &[1, 2, 3, 4, 1]).contains("すべて"));
}

/// When a terminal joins the net the drawing order is used, no connection is missing, and the check reports it.
/// ネットに端子が増えると図面の順に戻り、接続は欠けず、検証が知らせます。
#[test]
fn an_added_terminal_makes_the_order_stale() {
    let (mut engine, sheet) = ordered();
    part_with(&mut engine, sheet, 5, x_of(5), json!({}));
    add(&mut engine, sheet, link(4, "red", None));
    assert_eq!(pairs(&engine), ["R1:1>R2:1", "R2:1>R3:1", "R3:1>R4:1", "R4:1>R5:1"]);
    assert_eq!(stale(&engine), ["端子 R5:1 が追加されたため、指定した接続順を使用していません"]);
}

/// When a terminal is deleted the drawing order is used and the check reports it; undo brings the order back.
/// 端子が削除されると図面の順に戻って検証が知らせ、元に戻すと指定した順も戻ります。
#[test]
fn a_removed_terminal_makes_the_order_stale_until_it_returns() {
    let (mut engine, sheet) = ordered();
    run(&mut engine, Command::DeleteEntities { sheet_id: sheet, ids: vec![id(4), id(103)] });
    assert_eq!(pairs(&engine), ["R1:1>R2:1", "R2:1>R3:1"]);
    assert_eq!(stale(&engine).len(), 1);
    engine.undo().unwrap();
    assert_eq!(pairs(&engine), CUSTOM);
}

/// When the net splits in two the stored order attaches to neither part and is reported once.
/// ネットが2つに分かれると、指定した順はどちらにも使わず、検証が1件知らせます。
#[test]
fn a_split_net_does_not_take_the_order() {
    let (mut engine, sheet) = ordered();
    run(&mut engine, Command::DeleteEntities { sheet_id: sheet, ids: vec![id(102)] });
    assert_eq!(sorted_pairs(&engine), ["R1:1>R2:1", "R3:1>R4:1"]);
    assert_eq!(stale(&engine).len(), 1);
}

/// When two ordered nets are joined the drawing order is used for all terminals.
/// 順を指定した2つのネットをつなぐと、全部の端子が図面の順になります。
#[test]
fn joined_nets_use_the_drawing_order() {
    let (mut engine, sheet) = chain(6);
    run(&mut engine, Command::DeleteEntities { sheet_id: sheet, ids: vec![id(103)] });
    set_order(&mut engine, &[2, 1, 3]);
    set_order(&mut engine, &[5, 4, 6]);
    add(&mut engine, sheet, link(3, "red", None));
    assert_eq!(pairs(&engine), ["R1:1>R2:1", "R2:1>R3:1", "R3:1>R4:1", "R4:1>R5:1", "R5:1>R6:1"]);
    assert!(!stale(&engine).is_empty());
}

/// Renaming, moving and rerouting keep the order on the same terminals.
/// 参照記号の変更、部品の移動、配線の引き直しをしても、指定した順は同じ端子に使います。
#[test]
fn the_order_survives_edits_that_keep_the_net() {
    let (mut engine, sheet) = ordered();
    let mut s = symbol(&engine, 2);
    s.reference = "R20".into();
    s.at = Point::new(s.at.x, s.at.y - 10.0);
    run(&mut engine, Command::UpdateEntity { sheet_id: sheet, entity: Entity::Symbol(s) });
    let (a, b) = (x_of(1) - 7.5, x_of(2) - 7.5);
    let rerouted = wire_json(101, &[(a, 50.0), (a, 90.0), (b, 90.0), (b, 40.0)], "red", None);
    run(&mut engine, Command::UpdateEntity { sheet_id: sheet, entity: rerouted });
    let wired = wire_json(102, &[(b, 40.0), (b, 70.0), (x_of(3) - 7.5, 70.0), (x_of(3) - 7.5, 50.0)], "red", None);
    run(&mut engine, Command::UpdateEntity { sheet_id: sheet, entity: wired });
    assert_eq!(pairs(&engine), ["R1:1>R3:1", "R3:1>R20:1", "R20:1>R4:1"]);
}

/// Duplicating a sheet copies the order to the copied net.
/// シートを複製すると、複製したネットにも同じ順が付きます。
#[test]
fn duplicating_a_sheet_copies_the_order() {
    let (mut engine, sheet) = ordered();
    let before = state(&engine);
    run(&mut engine, Command::DuplicateSheet { sheet_id: sheet, name: None });
    assert_eq!(engine.project().net_sequences.len(), 2);
    assert_eq!(pairs(&engine).len(), 6);
    assert!(stale(&engine).is_empty());
    engine.undo().unwrap();
    assert_eq!(state(&engine), before);
}

/// Pasting parts and wires as a macro carries their order to the pasted net.
/// 部品と配線をマクロで貼り付けると、貼り付けたネットにも同じ順が付きます。
#[test]
fn pasting_copies_the_order() {
    let (mut engine, sheet) = ordered();
    let picked: Vec<Uuid> = (1..=4).map(id).chain((101..=103).map(id)).collect();
    let meta: MacroMeta = serde_json::from_value(json!({"id": "m", "name": "m", "name_ja": "m"})).unwrap();
    let saved = save_macro(engine.project(), sheet, &picked, &meta).unwrap();
    insert_macro(&mut engine, &saved, None, None, sheet, Point::new(50.0, 150.0), 0, EditOrigin::User).unwrap();
    assert_eq!(engine.project().net_sequences.len(), 2);
    assert!(stale(&engine).is_empty());
}

fn record(engine: &mut Engine, from: &str, to: &str, length: f64) -> ConnectionInfo {
    let c = find(engine, from, to);
    let data = ConnectionData {
        length_m: Some(length),
        a_end: Some(EndTreatment { kind: EndKind::Ferrule, ..Default::default() }),
        ..Default::default()
    };
    let entries = vec![ConnectionDataChange { key: c.key.clone(), data: Some(data) }];
    run(engine, Command::SetConnectionData { entries, skip_missing: false });
    c
}

fn wire_length(engine: &Engine, n: u32) -> Option<f64> {
    match engine.project().sheets[0].entities.get(&id(n)) {
        Some(Entity::Wire(w)) => w.length_m,
        other => panic!("{other:?}"),
    }
}

/// Data of a pair the order no longer connects is kept, reported and never moved to another pair.
/// 順を変えて接続でなくなった組の長さと端末処理は残して知らせ、ほかの組には当てません。
#[test]
fn data_of_a_pair_that_is_no_longer_connected_is_kept() {
    let (mut engine, _) = chain(4);
    let c = record(&mut engine, "R1:1", "R2:1", 0.4);
    set_order(&mut engine, &[1, 3, 2, 4]);
    let list = listing(engine.project());
    assert!(list.connections.iter().all(|c| c.length_m.is_none() && c.from_end.is_none()), "{:?}", list.connections);
    assert_eq!(list.orphans.len(), 1);
    assert_eq!(list.orphans[0].key, c.key);
}

/// The length mirrored on a wire leaves the drawing with its pair and returns with the drawing order.
/// 配線に写した長さは、組がなくなると配線からも消え、図面の順に戻すと戻ります。
#[test]
fn a_mirrored_wire_length_follows_its_pair() {
    let (mut engine, _) = chain(4);
    record(&mut engine, "R1:1", "R2:1", 0.4);
    assert_eq!(wire_length(&engine, 101), Some(0.4));
    set_order(&mut engine, &[1, 3, 2, 4]);
    assert_eq!(wire_length(&engine, 101), None);
    run(&mut engine, Command::RemoveNetSequence { ends: ends(&[1]) });
    assert_eq!(wire_length(&engine, 101), Some(0.4));
    assert_eq!(find(&engine, "R1:1", "R2:1").length_m, Some(0.4));
}

/// A wire with a length of its own that joins two terminals keeps them next to each other.
/// 長さを入力した配線が直接つなぐ2つの端子は、順でも隣り合わせにします。
#[test]
fn a_wire_with_its_own_length_keeps_its_pair() {
    let (mut engine, sheet) = chain(4);
    run(&mut engine, Command::UpdateEntity { sheet_id: sheet, entity: link(1, "red", Some(2.0)) });
    assert!(refused(&mut engine, &[1, 3, 2, 4]).contains("長さ"));
    set_order(&mut engine, &[2, 1, 3, 4]);
    assert_eq!(find(&engine, "R2:1", "R1:1").length_m, Some(2.0));
}

/// A net whose wires differ in colour cannot be reordered, and a colour change later drops a stored order.
/// 線色の異なる配線があるネットは順を変更できず、後から色を変えると指定した順を使いません。
#[test]
fn differing_wires_keep_the_drawing_order() {
    let (mut engine, sheet) = ordered();
    run(&mut engine, Command::UpdateEntity { sheet_id: sheet, entity: link(1, "blue", None) });
    assert_eq!(sorted_pairs(&engine), DRAWN);
    assert_eq!(stale(&engine).len(), 1);
    assert!(refused(&mut engine, &[1, 3, 2, 4]).contains("線色"));
}

/// A terminal that holds one conductor cannot be put in the middle.
/// 電線を1本だけ接続できる端子は、途中には指定できません。
#[test]
fn a_one_conductor_terminal_is_refused_in_the_middle() {
    let (mut engine, _) = chain_with(4, |n| if n == 4 { json!({"terminal_max_wires": "1"}) } else { json!({}) });
    assert!(refused(&mut engine, &[1, 4, 2, 3]).contains("R4:1"));
    set_order(&mut engine, &[4, 1, 2, 3]);
}

/// Without a stored order, a one-conductor terminal drawn in the middle is moved to an end of the chain.
/// 順の指定がなくても、途中に描いた「1本だけ」の端子は、順の端へ移します。
#[test]
fn the_drawing_order_puts_a_one_conductor_terminal_at_an_end() {
    let (engine, _) = chain_with(4, |n| if n == 2 { json!({"terminal_max_wires": "1"}) } else { json!({}) });
    assert_eq!(pairs(&engine), ["R1:1>R2:1", "R1:1>R3:1", "R3:1>R4:1"]);
}

/// An order whose terminals are all gone is removed by pruning.
/// 指定した端子が全部なくなった順は、不要なデータの削除で削除します。
#[test]
fn pruning_removes_an_order_without_terminals() {
    let (mut engine, sheet) = ordered();
    run(&mut engine, Command::DeleteEntities { sheet_id: sheet, ids: (1..=4).map(id).collect() });
    assert_eq!(engine.project().net_sequences.len(), 1);
    run(&mut engine, Command::PruneConnectionData {});
    assert!(engine.project().net_sequences.is_empty());
    engine.undo().unwrap();
    assert_eq!(engine.project().net_sequences.len(), 1);
}

/// Saving and opening keeps the order.
/// 保存して開き直しても、指定した順は残ります。
#[test]
fn saving_and_opening_keeps_the_order() {
    let (engine, _) = ordered();
    let text = project_text(engine.project()).unwrap();
    let reopened = Engine::new(serde_json::from_str(&text).unwrap());
    assert_eq!(state(&reopened), state(&engine));
    assert_eq!(pairs(&reopened), CUSTOM);
}

/// A drawing saved before orders existed opens without any, with the same wire list.
/// 接続順ができる前の図面は、指定なしで開き、電線リストは変わりません。
#[test]
fn an_older_drawing_opens_without_orders() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/before-net-sequences.mdkproj");
    let project = load_project(&path).unwrap();
    assert_eq!(project.format_version, FORMAT_VERSION);
    assert!(FORMAT_VERSION >= NET_SEQUENCE_FORMAT);
    assert!(project.net_sequences.is_empty());
    assert_eq!(wire_list_rows(&project)[0][8], "3");
    assert!(!project_text(&project).unwrap().contains("net_sequences"));
}

fn request(order: Option<&[u32]>, reset: bool) -> NetOrderRequest {
    NetOrderRequest { sheet_id: Uuid::nil(), wire_id: Some(id(101)), terminals: Vec::new(), order: order.map(ends), reset }
}

fn shown(engine: &Engine, sheet: SheetId, order: Option<&[u32]>, reset: bool) -> NetOrderView {
    view(engine.project(), &NetOrderRequest { sheet_id: sheet, ..request(order, reset) }).unwrap()
}

fn terminals(v: &NetOrderView) -> Vec<&str> {
    v.terminals.iter().map(|t| t.text.as_str()).collect()
}

/// The order view lists the terminals of the net in the order in use, with the part and where it is drawn.
/// 接続順の表示は、使っている順で端子を並べ、部品名とシート・位置を添えます。
#[test]
fn the_order_view_lists_the_terminals() {
    let (engine, sheet) = ordered();
    let v = shown(&engine, sheet, None, false);
    assert_eq!(terminals(&v), ["R1:1", "R3:1", "R2:1", "R4:1"]);
    assert!(v.custom && v.stored);
    assert_eq!((v.terminals[0].sheet, v.terminals[0].part_ja.as_str()), (1, "抵抗器"));
    assert_eq!(v.connections.len(), 3);
}

/// A preview shows the connections of a new order and how many change, without editing the drawing.
/// 順の確認は、図面を変えずに、新しい順の接続と変わる本数を示します。
#[test]
fn previewing_an_order_changes_nothing() {
    let (engine, sheet) = chain(4);
    let before = state(&engine);
    let v = shown(&engine, sheet, Some(&[1, 2, 4, 3]), false);
    assert_eq!(state(&engine), before);
    assert_eq!(v.changed, 1);
    assert!(v.error.is_none());
    assert_eq!(v.connections.iter().map(|c| format!("{}>{}", c.from, c.to)).collect::<Vec<_>>(), ["R1:1>R2:1", "R2:1>R4:1", "R4:1>R3:1"]);
}

/// A preview of an order that cannot be used still shows its connections, with the reason.
/// 使えない順の確認は、その順の接続と理由を示します。
#[test]
fn previewing_a_broken_order_names_the_reason() {
    let (engine, sheet) = chain_with(4, |n| if n == 4 { json!({"terminal_max_wires": "1"}) } else { json!({}) });
    let v = shown(&engine, sheet, Some(&[1, 4, 2, 3]), false);
    assert_eq!(serde_json::to_value(v.error).unwrap(), json!({"kind": "capacity", "terminals": ["R4:1"]}));
    assert_eq!(v.connections.len(), 3);
}

/// The view of a stale order marks the added terminal and says why the order is not used.
/// 使えなくなった順の表示は、追加された端子に印を付け、理由を示します。
#[test]
fn the_view_of_a_stale_order_marks_the_added_terminal() {
    let (mut engine, sheet) = ordered();
    part_with(&mut engine, sheet, 5, x_of(5), json!({}));
    add(&mut engine, sheet, link(4, "red", None));
    let v = shown(&engine, sheet, None, false);
    assert!(!v.custom && v.stored && v.confirmable);
    assert_eq!(serde_json::to_value(v.stale).unwrap(), json!({"kind": "added", "terminals": ["R5:1"]}));
    assert_eq!(v.terminals.iter().filter(|t| t.added).map(|t| t.text.as_str()).collect::<Vec<_>>(), ["R5:1"]);
}

/// An order and the data of its new connections can be recorded together as one step.
/// 順の指定と、新しい接続の長さの記録は、まとめて1回の操作にできます。
#[test]
fn an_order_and_its_data_are_one_step() {
    let (mut engine, sheet) = chain(4);
    let before = state(&engine);
    let new = shown(&engine, sheet, Some(&[1, 3, 2, 4]), false).connections[0].key.clone();
    let data = ConnectionData { length_m: Some(0.7), ..Default::default() };
    engine
        .execute_batch(
            vec![
                Command::SetNetSequence { ends: ends(&[1, 3, 2, 4]), skip_unfit: false },
                Command::SetConnectionData { entries: vec![ConnectionDataChange { key: new, data: Some(data) }], skip_missing: false },
            ],
            EditOrigin::User,
        )
        .unwrap();
    assert_eq!(find(&engine, "R1:1", "R3:1").length_m, Some(0.7));
    engine.undo().unwrap();
    assert_eq!(state(&engine), before);
}

fn label(n: u32, at: (f64, f64), name: &str) -> Entity {
    serde_json::from_value(json!({"kind": "net_label", "id": id(n), "at": {"x": at.0, "y": at.1}, "name": name})).unwrap()
}

/// 検証結果の行をクリックしたときと同じ、指摘のシンボルから開いた内容。
fn shown_from_finding(engine: &Engine) -> NetOrderView {
    let found = madake_base::verify::verify_project(engine.project());
    let finding = found.iter().find(|d| d.code == "conn.sequence_stale").expect("finding");
    let request = json!({"sheet_id": finding.sheet_id, "terminals": finding.entity_ids});
    view(engine.project(), &serde_json::from_value(request).unwrap()).expect("view")
}

/// A one-conductor terminal in the middle stays there while the pair it is drawn with has recorded data, so no length is lost; the check reports the terminal instead.
/// 途中に描いた「1本だけ」の端子は、描いた組に長さの記録があれば移しません。記録は失われず、検証が本数の超過を知らせます。
#[test]
fn a_recorded_pair_keeps_a_one_conductor_terminal_in_place() {
    let (mut engine, sheet) = chain(4);
    record(&mut engine, "R2:1", "R3:1", 0.4);
    let mut s = symbol(&engine, 2);
    s.attrs.insert("terminal_max_wires".into(), "1".into());
    run(&mut engine, Command::UpdateEntity { sheet_id: sheet, entity: Entity::Symbol(s) });
    assert_eq!(pairs(&engine), DRAWN);
    assert!(listing(engine.project()).orphans.is_empty());
    assert_eq!(find(&engine, "R2:1", "R3:1").length_m, Some(0.4));
    let found = madake_base::verify::verify_project(engine.project());
    assert!(found.iter().any(|d| d.code == "conn.terminal_overfilled"));
}

/// A wire with its own length keeps its two terminals together also when it reaches one of them through a net label.
/// 長さを入力した配線は、ネットラベルを通して端子に届く場合も、両端の端子を隣り合わせにします。
#[test]
fn a_wire_with_its_own_length_through_a_label_keeps_its_pair() {
    let (mut engine, sheet) = chain(3);
    part_with(&mut engine, sheet, 4, x_of(4), json!({}));
    let (a, b) = (x_of(3) - 7.5, x_of(4) - 7.5);
    add(&mut engine, sheet, wire_json(103, &[(a, 50.0), (a, 90.0), (b - 10.0, 90.0)], "red", Some(2.0)));
    add(&mut engine, sheet, label(201, (b - 10.0, 90.0), "NET1"));
    add(&mut engine, sheet, label(202, (b, 50.0), "NET1"));
    assert_eq!(find(&engine, "R3:1", "R4:1").length_m, Some(2.0));
    assert!(refused(&mut engine, &[3, 1, 2, 4]).contains("長さ"));
    set_order(&mut engine, &[2, 1, 3, 4]);
    assert_eq!(find(&engine, "R3:1", "R4:1").length_m, Some(2.0));
}

/// After a net splits in two and one part gets a new order, the check still reports the other part until it is confirmed too.
/// ネットが2つに分かれて片方の順を指定し直しても、もう片方を指定し直すまで検証が知らせます。
#[test]
fn both_parts_of_a_split_net_are_reported_until_they_are_ordered() {
    let (mut engine, sheet) = chain(6);
    set_order(&mut engine, &[2, 1, 3, 5, 4, 6]);
    run(&mut engine, Command::DeleteEntities { sheet_id: sheet, ids: vec![id(103)] });
    set_order(&mut engine, &[2, 1, 3]);
    assert_eq!(stale(&engine), ["端子 R2:1、R1:1、R3:1 がネットから外れたため、指定した接続順を使用していません"]);
    set_order(&mut engine, &[5, 4, 6]);
    assert!(stale(&engine).is_empty());
    assert_eq!(engine.project().net_sequences.len(), 2);
}

/// A stale order of a net whose wires are all gone can still be opened from the check result and removed.
/// 配線が全部なくなったネットの使えない順も、検証結果から開いて削除できます。
#[test]
fn a_stale_order_without_wires_opens_from_the_finding() {
    let (mut engine, sheet) = ordered();
    run(&mut engine, Command::DeleteEntities { sheet_id: sheet, ids: (101..=103).map(id).collect() });
    let v = shown_from_finding(&engine);
    assert!(v.stored && v.stale.is_some() && !v.confirmable && v.connections.is_empty());
    let ends = v.terminals.iter().map(|t| t.end.clone()).collect();
    run(&mut engine, Command::RemoveNetSequence { ends });
    assert!(engine.project().net_sequences.is_empty() && stale(&engine).is_empty());
}

/// The check result of a stale order opens the net with its added terminal, ready to be confirmed.
/// 使えなくなった順の検証結果から、追加された端子を含むネットを開いて指定し直せます。
#[test]
fn a_stale_order_opens_from_the_finding_and_is_confirmed() {
    let (mut engine, sheet) = ordered();
    part_with(&mut engine, sheet, 5, x_of(5), json!({}));
    add(&mut engine, sheet, link(4, "red", None));
    let v = shown_from_finding(&engine);
    assert!(v.confirmable);
    let ends = v.terminals.iter().map(|t| t.end.clone()).collect();
    run(&mut engine, Command::SetNetSequence { ends, skip_unfit: false });
    assert!(stale(&engine).is_empty());
    assert_eq!(engine.project().net_sequences.len(), 1);
}

/// 端子台TB1からTB3の端子1を、左側どうしと右側どうしでそれぞれ1つのネットにした図面 (配線は左が101-102、右が111-112)。
fn strips() -> (Engine, SheetId) {
    let mut engine = Engine::new(Project::new("sample"));
    let sheet = engine.project().sheets[0].id;
    for n in 1..=3u32 {
        let entity = serde_json::from_value(json!({"kind": "symbol", "id": id(n), "symbol_id": "terminal_block_4p",
            "at": {"x": 100.0 * f64::from(n), "y": 60.0}, "reference": format!("TB{n}")}))
        .unwrap();
        add(&mut engine, sheet, entity);
    }
    let at = |engine: &Engine, n: u32, side: usize| {
        let s = symbol(engine, n);
        let def = madake_base::symbol::resolve_symbol(&s.symbol_id).unwrap();
        let mut at: Vec<Point> =
            madake_base::netlist::pin_positions(&s, &def).into_iter().filter(|(p, _)| p == "1").map(|(_, p)| p).collect();
        at.sort_by(|a, b| a.x.total_cmp(&b.x));
        (at[side].x, at[side].y)
    };
    for side in 0..2 {
        for n in 1..=2u32 {
            let (a, b) = (at(&engine, n, side), at(&engine, n + 1, side));
            let y = 5.0 + 5.0 * f64::from(n) + 20.0 * side as f64;
            add(&mut engine, sheet, wire_json(100 + 10 * side as u32 + n, &[a, (a.0, y), (b.0, y), b], "red", None));
        }
    }
    (engine, sheet)
}

fn view_of(engine: &Engine, sheet: SheetId, wire: u32) -> NetOrderView {
    view(engine.project(), &serde_json::from_value(json!({"sheet_id": sheet, "wire_id": id(wire)})).unwrap()).unwrap()
}

/// The two sides of a strip terminal have their own orders; a wire opens the order of its side.
/// 端子台の端子は左右で別々に順を持ち、配線からはその側の順が開きます。
#[test]
fn the_sides_of_a_strip_are_ordered_separately() {
    let (mut engine, sheet) = strips();
    let (left, right) = (view_of(&engine, sheet, 101), view_of(&engine, sheet, 111));
    assert_eq!((left.connections.len(), right.connections.len()), (2, 2));
    assert_eq!(terminals(&left), terminals(&right));
    assert!(left.terminals.iter().zip(&right.terminals).all(|(l, r)| l.end != r.end));
    let right_before = right.connections.iter().map(|c| c.key.clone()).collect::<Vec<_>>();
    let ends: Vec<EndRef> = [1, 0, 2].iter().map(|&i: &usize| left.terminals[i].end.clone()).collect();
    run(&mut engine, Command::SetNetSequence { ends, skip_unfit: false });
    assert_eq!(terminals(&view_of(&engine, sheet, 101)), ["TB2:1", "TB1:1", "TB3:1"]);
    let after = view_of(&engine, sheet, 111);
    assert!(!after.custom && !after.stored);
    assert_eq!(after.connections.iter().map(|c| c.key.clone()).collect::<Vec<_>>(), right_before);
}

/// Changing the number of levels of a strip keeps the order on the same terminal under its new name, and undo is exact.
/// 端子台の段数を変えると、順は名前の変わった同じ端子を指し、元に戻すと完全に一致します。
#[test]
fn the_order_survives_a_change_of_strip_levels() {
    let (mut engine, sheet) = strips();
    let left = view_of(&engine, sheet, 101);
    let ends: Vec<EndRef> = [1, 0, 2].iter().map(|&i: &usize| left.terminals[i].end.clone()).collect();
    run(&mut engine, Command::SetNetSequence { ends, skip_unfit: false });
    let before = state(&engine);
    run(&mut engine, Command::SetTerminalLevels { sheet_id: sheet, entity_id: id(2), levels: 2 });
    let pins: Vec<String> = engine.project().net_sequences[0].ends.iter().map(|e| e.pin.clone()).collect();
    assert_eq!(pins, ["1a", "1", "1"]);
    engine.undo().unwrap();
    assert_eq!(state(&engine), before);
}

/// The two ends of a cable core stay next to each other in an order.
/// ケーブルの芯の両端の端子は、順でも隣り合わせにします。
#[test]
fn a_cable_core_keeps_its_pair() {
    let (mut engine, sheet) = chain(4);
    let cable = serde_json::from_value(json!({"kind": "cable", "id": id(300), "reference": "W1", "core_count": 2,
        "points": [{"x": 60.0, "y": 62.5}, {"x": 60.0, "y": 67.5}], "cores": [{"core": "1", "wire": id(101)}]}))
    .unwrap();
    add(&mut engine, sheet, cable);
    assert_eq!(find(&engine, "R1:1", "R2:1").cores, ["W1/1"]);
    assert!(refused(&mut engine, &[1, 3, 2, 4]).contains("芯"));
    set_order(&mut engine, &[1, 2, 4, 3]);
    assert_eq!(find(&engine, "R1:1", "R2:1").cores, ["W1/1"]);
}

/// Terminals placed on top of each other stay next to each other in an order.
/// 重ねて配置した端子は、順でも隣り合わせにします。
#[test]
fn stacked_terminals_keep_their_pair() {
    let (mut engine, sheet) = chain(3);
    let stacked = serde_json::from_value(json!({"kind": "symbol", "id": id(4), "symbol_id": "resistor",
        "at": {"x": x_of(3) - 15.0, "y": 50.0}, "reference": "R4", "rotation": 180}))
    .unwrap();
    add(&mut engine, sheet, stacked);
    let v = shown(&engine, sheet, None, false);
    let all: Vec<EndRef> = v.terminals.iter().map(|t| t.end.clone()).collect();
    assert_eq!(all.len(), 4, "{:?}", terminals(&v));
    let torn = vec![all[2].clone(), all[0].clone(), all[1].clone(), all[3].clone()];
    let error = engine.execute(Command::SetNetSequence { ends: torn, skip_unfit: false }).unwrap_err().to_string();
    assert!(error.contains("重ねて"), "{error}");
}

/// An order covers a net joined by labels over two sheets, and a second wire between two terminals stays listed.
/// 順は、ネットラベルで2枚のシートにまたがるネットにも使え、二重に描いた配線は電線リストに残ります。
#[test]
fn an_order_spans_sheets_and_keeps_a_parallel_wire() {
    let (mut engine, first) = chain(2);
    run(&mut engine, serde_json::from_value(json!({"type": "add_sheet", "name": "2", "size": "A3", "orientation": "Landscape"})).unwrap());
    let second = engine.project().sheets[1].id;
    part_with(&mut engine, second, 3, x_of(3), json!({}));
    add(&mut engine, first, label(201, (x_of(2) - 7.5, 50.0), "NET1"));
    add(&mut engine, second, label(202, (x_of(3) - 7.5, 50.0), "NET1"));
    let (a, b) = (x_of(1) - 7.5, x_of(2) - 7.5);
    add(&mut engine, first, wire_json(110, &[(a, 50.0), (a, 90.0), (b, 90.0), (b, 50.0)], "red", None));
    let rows = wire_list_rows(engine.project()).len();
    set_order(&mut engine, &[2, 1, 3]);
    assert_eq!(pairs(&engine), ["R2:1>R1:1", "R1:1>R3:1"]);
    assert_eq!(wire_list_rows(engine.project()).len(), rows);
}

/// Trying drafts of a sheet side by side and taking one over keeps the order of the original net.
/// 整え案を作って1案を採用しても、元のネットの順は残ります。
#[test]
fn adopting_a_draft_keeps_the_order() {
    use madake_base::variants::{adopt_commands, start_commands};
    let (mut engine, sheet) = ordered();
    let stored = engine.project().net_sequences.clone();
    let (commands, run_info) = start_commands(engine.project().sheet(sheet).unwrap(), 2, 1).unwrap();
    engine.execute_batch(commands, EditOrigin::User).unwrap();
    assert_eq!(pairs(&engine), CUSTOM);
    let chosen = &run_info.variants[0];
    let copy = engine.project().sheet(chosen.sheet_id).unwrap().clone();
    let mut moved = match copy.entities.get(&chosen.id_map[&id(102)]) {
        Some(Entity::Wire(w)) => w.clone(),
        other => panic!("{other:?}"),
    };
    for p in &mut moved.points[1..3] {
        p.y += 40.0;
    }
    run(&mut engine, Command::UpdateEntity { sheet_id: chosen.sheet_id, entity: Entity::Wire(moved) });
    let project = engine.project();
    let ids: Vec<SheetId> = run_info.variants.iter().map(|v| v.sheet_id).collect();
    let commands =
        adopt_commands(project.sheet(sheet).unwrap(), project.sheet(chosen.sheet_id).unwrap(), &chosen.id_map, &ids);
    engine.execute_batch(commands, EditOrigin::User).unwrap();
    assert_eq!(engine.project().net_sequences, stored);
    assert_eq!(pairs(&engine), CUSTOM);
    assert!(stale(&engine).is_empty());
}

/// The check says that an order is not part of the circuit calculation, only while an order is in use.
/// 検証の計算の前提は、指定した接続順を計算に使わないことを、順を使っているときだけ示します。
#[test]
fn the_assumptions_say_that_the_order_is_not_calculated() {
    let (mut engine, sheet) = chain(4);
    let source = serde_json::from_value(json!({"kind": "symbol", "id": id(9), "symbol_id": "battery",
        "at": {"x": 50.0, "y": 200.0}, "reference": "BT1", "value": "24V"}))
    .unwrap();
    add(&mut engine, sheet, source);
    let told = |engine: &Engine| {
        let report = madake_base::verify::verify_project_report(engine.project());
        let listed = report.assumptions.iter().any(|a| a.contains("接続順"));
        let finding = report.diagnostics.iter().any(|d| d.code == "elec.assumptions" && d.message.contains("接続順"));
        assert_eq!(listed, finding);
        listed
    };
    assert!(!told(&engine));
    set_order(&mut engine, &[1, 3, 2, 4]);
    assert!(told(&engine));
}

//! 線番の段階5と6: 電位名、端子台の扱い、接続ごとの採番。

use madake_core::command::{Command, Engine};
use madake_core::model::{Entity, Project};
use madake_core::netlist::pin_positions;
use madake_core::numbering_rule::NumberingRule;
use madake_core::symbol::resolve_symbol;
use serde_json::{json, Value};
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

fn potential(engine: &mut Engine, sheet: Uuid, n: u128, volts: f64) {
    run(engine, json!({"type": "set_potential", "sheet_id": sheet, "id": id(n), "potential": {"kind": "dc", "nominal_v": volts}}));
}

fn number(engine: &Engine, n: u128) -> String {
    let Some(Entity::Wire(w)) = engine.project().sheets.iter().find_map(|s| s.entities.get(&id(n))) else { panic!("wire") };
    w.net.clone().unwrap_or_default()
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

fn by_potential() -> Value {
    json!({"format": [{"type": "potential_name"}, {"type": "text", "text": "-"}, {"type": "counter", "digits": 1}], "reset": "potential"})
}

/// ラベル`name`の電位を持つ横向きの配線。
fn named_wire(engine: &mut Engine, sheet: Uuid, n: u128, name: &str, y: f64) {
    wire(engine, sheet, n, &[(20.0, y), (40.0, y)]);
    label(engine, sheet, n + 100, name, (20.0, y));
    potential(engine, sheet, n + 100, 24.0);
}

/// The potential name element writes the name of the label that defines the potential of the net.
/// 電位名の要素は、ネットの電位を指定したラベルの名前を書きます。
#[test]
fn potential_name_is_the_name_of_the_defining_label() {
    let (mut engine, sheet) = engine();
    named_wire(&mut engine, sheet, 1, "CTRL", 20.0);
    named_wire(&mut engine, sheet, 2, "AUX", 40.0);
    rule(&mut engine, by_potential());
    renumber(&mut engine, "new");
    assert_eq!([number(&engine, 1), number(&engine, 2)], ["CTRL-1", "AUX-1"]);
}

/// A net without a potential name gets the number without that element and its separator.
/// 電位名の無いネットは、電位名とその区切りを除いた番号になります。
#[test]
fn a_net_without_a_potential_name_leaves_the_element_out() {
    let (mut engine, sheet) = engine();
    wire(&mut engine, sheet, 1, &[(20.0, 20.0), (40.0, 20.0)]);
    named_wire(&mut engine, sheet, 2, "CTRL", 40.0);
    rule(&mut engine, by_potential());
    renumber(&mut engine, "new");
    assert_eq!([number(&engine, 1), number(&engine, 2)], ["1", "CTRL-1"]);
}

/// A net behind a fuse carries the potential name of the net in front of it, and the counter continues per potential.
/// ヒューズの先のネットは手前の電位名を引き継ぎ、連番は電位ごとに続きます。
#[test]
fn a_potential_followed_through_a_fuse_keeps_its_name() {
    let (mut engine, sheet) = engine();
    symbol(&mut engine, sheet, 10, "fuse", "F1", (60.0, 20.0));
    let (a, b) = (pin(&engine, 10, "1", 0), pin(&engine, 10, "2", 0));
    wire(&mut engine, sheet, 1, &[(20.0, a.1), a]);
    wire(&mut engine, sheet, 2, &[b, (100.0, b.1)]);
    label(&mut engine, sheet, 101, "CTRL", (20.0, a.1));
    potential(&mut engine, sheet, 101, 24.0);
    rule(&mut engine, by_potential());
    renumber(&mut engine, "new");
    assert_eq!([number(&engine, 1), number(&engine, 2)], ["CTRL-1", "CTRL-2"]);
    let names: Vec<_> = madake_core::potential::project_potentials(engine.project()).nets.into_iter().map(|n| n.potential_name).collect();
    assert!(names.iter().all(|n| n.as_deref() == Some("CTRL")), "{names:?}");
}

/// When one net carries several potential names, the first in natural order is used on every run, whatever the drawing order.
/// 1つのネットに電位名がいくつもあるときは、名前順で最初のものを使います。描いた順では変わりません。
#[test]
fn the_first_of_several_potential_names_is_used() {
    for names in [["CTRL10", "CTRL2"], ["CTRL2", "CTRL10"]] {
        let (mut engine, sheet) = engine();
        wire(&mut engine, sheet, 1, &[(20.0, 20.0), (60.0, 20.0)]);
        for (i, name) in names.into_iter().enumerate() {
            let n = 100 + i as u128;
            label(&mut engine, sheet, n, name, (20.0 + 40.0 * i as f64, 20.0));
            potential(&mut engine, sheet, n, 24.0);
        }
        rule(&mut engine, by_potential());
        renumber(&mut engine, "new");
        assert_eq!(number(&engine, 1), "CTRL2-1");
    }
}

/// Supply nets stay unnumbered in both scopes, and their name is shown instead of a number.
/// 電源・接地のネットは、どちらの単位でも線番を付けず、番号の代わりに名前が出ます。
#[test]
fn supply_nets_stay_unnumbered_in_both_scopes() {
    for scope in ["net", "connection"] {
        let (mut engine, sheet) = branch();
        label(&mut engine, sheet, 100, "P24", (90.0, 40.0));
        potential(&mut engine, sheet, 100, 24.0);
        named_wire(&mut engine, sheet, 30, "CTRL", 150.0);
        rule(&mut engine, json!({"scope": scope, "format": by_potential()["format"], "reset": "potential"}));
        renumber(&mut engine, "all");
        assert_eq!((number(&engine, 1), number(&engine, 30)), (String::new(), "CTRL-1".into()), "{scope}");
        assert_eq!(wire_numbers_of(&engine), ["P24", "P24"], "{scope}");
        assert_eq!(engine.project().wire_numbers.len(), 1, "{scope}");
    }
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

/// By default both sides of a strip terminal carry one number.
/// 既定では、端子台の端子の両側は同じ線番です。
#[test]
fn both_sides_of_a_strip_terminal_share_a_number_by_default() {
    let (mut engine, _) = through_strip();
    renumber(&mut engine, "new");
    assert_eq!([number(&engine, 1), number(&engine, 2)], ["1", "1"]);
}

/// With through_terminal set to change, a strip terminal starts a new number, and saving the setting alone changes nothing.
/// 端子台で番号を変える設定では、端子の両側が別の番号になります。設定を保存しただけでは番号は変わりません。
#[test]
fn a_strip_terminal_starts_a_new_number_when_asked() {
    let (mut engine, _) = through_strip();
    renumber(&mut engine, "new");
    rule(&mut engine, json!({"through_terminal": "change"}));
    assert_eq!([number(&engine, 1), number(&engine, 2)], ["1", "1"]);
    renumber(&mut engine, "new");
    assert_eq!([number(&engine, 1), number(&engine, 2)], ["1", "2"]);
    let findings = madake_core::verify::verify_project(engine.project());
    assert!(findings.iter().all(|d| !d.code.starts_with("wireno.")), "{findings:?}");
    engine.undo().unwrap();
    assert_eq!([number(&engine, 1), number(&engine, 2)], ["1", "1"]);
}

/// With through_terminal set to change, a number typed on one side does not reach the other side.
/// 端子台で番号を変える設定では、片側に入力した線番は反対側に付きません。
#[test]
fn a_typed_number_stays_on_its_side_of_the_terminal() {
    let (mut engine, _) = through_strip();
    rule(&mut engine, json!({"through_terminal": "change"}));
    run(&mut engine, json!({"type": "set_wire_number", "anchors": [id(2)], "text": "OUT1"}));
    assert_eq!([number(&engine, 1), number(&engine, 2)], ["", "OUT1"]);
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

fn svg_of(engine: &Engine, sheet: Uuid) -> String {
    let symbols = madake_core::symbol::sheet_symbol_defs(engine.project().sheet(sheet).unwrap());
    madake_core::svg::project_sheet_to_svg(engine.project(), sheet, &symbols).unwrap()
}

fn listed(engine: &Engine) -> Vec<(String, String, String)> {
    madake_core::reports::wire_list_rows(engine.project())
        .into_iter()
        .map(|r| (r[0].clone(), r[1].clone(), r[2].clone()))
        .collect()
}

fn wire_numbers_of(engine: &Engine) -> Vec<String> {
    let table = madake_core::connection::connection_table(engine.project());
    table.connections.iter().map(|c| c.data.numbers.join("/")).collect()
}

/// Saving the per-connection setting changes nothing on the drawing or in the reports.
/// 接続ごとの設定を保存しただけでは、図面も帳票も変わりません。
#[test]
fn saving_the_connection_setting_changes_nothing() {
    let (mut engine, sheet) = branch();
    renumber(&mut engine, "new");
    let before = (listed(&engine), svg_of(&engine, sheet));
    rule(&mut engine, json!({"scope": "connection"}));
    assert_eq!(before, (listed(&engine), svg_of(&engine, sheet)));
}

/// Numbering per connection gives each conductor of a branched net its own number in the wire list and on the drawing.
/// 接続ごとの採番では、分岐のあるネットの接続それぞれに番号が付き、電線リストと図面に出ます。
#[test]
fn each_connection_of_a_branch_gets_its_own_number() {
    let (mut engine, sheet) = branch();
    rule(&mut engine, json!({"scope": "connection"}));
    renumber(&mut engine, "new");
    assert_eq!(wire_numbers_of(&engine), ["1", "2"]);
    assert_eq!([number(&engine, 1), number(&engine, 2)], ["", ""]);
    let svg = svg_of(&engine, sheet);
    assert!(svg.contains(">1</text>") && svg.contains(">2</text>"), "{svg}");
    let drawn = madake_core::number_table::project_number_labels(engine.project(), &engine.project().sheets[0]);
    assert_eq!(drawn.iter().map(|l| (l.number.as_str(), l.segment.is_some())).collect::<Vec<_>>(), [("1", true), ("2", true)]);
    let symbols = madake_core::symbol::sheet_symbol_defs(&engine.project().sheets[0]);
    let dxf = madake_core::dxf::project_sheet_to_dxf(engine.project(), sheet, &symbols).unwrap().0;
    assert!(dxf.contains("\n1\n2\n") || dxf.matches("WIRENO").count() >= 2, "{}", dxf.len());
    let rows = madake_core::xref::xref_table_rows(engine.project());
    assert!(rows.iter().any(|r| r[1] == "1, 2"), "{rows:?}");
}

/// Undo of a per-connection run restores the drawing exactly, and a second run changes nothing.
/// 接続ごとの採番は元に戻すと図面が完全に元どおりになり、続けて採番しても何も変わりません。
#[test]
fn a_connection_run_undoes_exactly_and_is_stable() {
    let (mut engine, _) = branch();
    rule(&mut engine, json!({"scope": "connection"}));
    renumber(&mut engine, "new");
    let done = serde_json::to_value(engine.project()).unwrap();
    renumber(&mut engine, "new");
    assert_eq!(done, serde_json::to_value(engine.project()).unwrap());
    engine.undo().unwrap();
    engine.undo().unwrap();
    assert!(engine.project().connection_data.is_empty() && engine.project().wire_numbers.is_empty());
    engine.redo().unwrap();
    engine.redo().unwrap();
    assert_eq!(done, serde_json::to_value(engine.project()).unwrap());
}

/// An automatic number shared by two connections stays on the first one and the other gets a new number.
/// 2つの接続が持つ自動の番号は、最初の接続に残り、もう一方は新しい番号になります。
#[test]
fn a_shared_automatic_number_stays_on_the_first_connection() {
    let (mut engine, _) = branch();
    renumber(&mut engine, "new");
    rule(&mut engine, json!({"scope": "connection"}));
    renumber(&mut engine, "new");
    assert_eq!(wire_numbers_of(&engine), ["1", "2"]);
}

/// A typed number shared by the connections of a net stays until all numbers are renumbered, and an issued one never changes.
/// ネットの接続が持つ手動の番号は「すべて」の採番まで残り、確定の番号は変わりません。
#[test]
fn typed_and_issued_numbers_follow_the_mode_table() {
    let (mut engine, _) = branch();
    run(&mut engine, json!({"type": "set_wire_number", "anchors": [id(1)], "text": "P1"}));
    rule(&mut engine, json!({"scope": "connection"}));
    renumber(&mut engine, "new");
    renumber(&mut engine, "except_manual");
    assert_eq!(wire_numbers_of(&engine), ["P1", "P1"]);
    assert_eq!([number(&engine, 1), number(&engine, 2)], ["P1", "P1"]);
    run(&mut engine, json!({"type": "set_wire_number", "anchors": [id(2)], "text": "I9", "state": "issued"}));
    renumber(&mut engine, "all");
    assert_eq!(wire_numbers_of(&engine), ["1", "I9"]);
}

/// A number typed on a branch wire goes to that connection only, and a text used by another connection is refused.
/// 分岐の配線に入力した番号はその接続だけに付き、別の接続が使う番号は拒否されます。
#[test]
fn a_typed_number_goes_to_the_connection_of_the_wire() {
    let (mut engine, _) = branch();
    rule(&mut engine, json!({"scope": "connection"}));
    renumber(&mut engine, "new");
    run(&mut engine, json!({"type": "set_wire_number", "anchors": [id(2)], "text": "B7"}));
    assert_eq!(wire_numbers_of(&engine), ["1", "B7"]);
    let refused = try_run(&mut engine, json!({"type": "set_wire_number", "anchors": [id(2)], "text": "1"}));
    assert!(refused.is_err(), "{refused:?}");
    run(&mut engine, json!({"type": "set_wire_number", "anchors": [id(2)], "text": "1", "allow_duplicate": true}));
    let findings = madake_core::verify::verify_project(engine.project());
    assert!(findings.iter().any(|d| d.code == "wireno.duplicate_text"), "{findings:?}");
}

/// Entering a length for a connection keeps its number.
/// 接続の長さを入力しても、その接続の番号は残ります。
#[test]
fn a_connection_length_keeps_the_number() {
    let (mut engine, _) = branch();
    rule(&mut engine, json!({"scope": "connection"}));
    renumber(&mut engine, "new");
    let key = engine.project().connection_data[0].key.clone();
    run(&mut engine, json!({"type": "set_connection_data", "entries": [{"key": key, "data": {"length_m": 2.0}}]}));
    assert_eq!(wire_numbers_of(&engine), ["1", "2"]);
    run(&mut engine, json!({"type": "set_connection_data", "entries": [{"key": key, "data": null}]}));
    assert_eq!(wire_numbers_of(&engine), ["1", "2"]);
}

/// Removing a branch leaves no leftover automatic number after the next run.
/// 分岐を削除して採番し直すと、使われなくなった自動の番号は残りません。
#[test]
fn a_run_drops_numbers_of_removed_connections() {
    let (mut engine, sheet) = branch();
    rule(&mut engine, json!({"scope": "connection"}));
    renumber(&mut engine, "new");
    run(&mut engine, json!({"type": "delete_entities", "sheet_id": sheet, "ids": [id(2), id(20)]}));
    let findings = madake_core::verify::verify_project(engine.project());
    assert!(findings.iter().all(|d| d.code != "conn.data_orphaned"), "{findings:?}");
    renumber(&mut engine, "new");
    assert_eq!(wire_numbers_of(&engine), ["1"]);
    assert_eq!((engine.project().connection_data.len(), engine.project().wire_numbers.len()), (1, 1));
}

/// The number dialog counts connections, previews one number per connection and reports the number of the chosen wire.
/// 採番の件数と書式の例は接続ごとに数え、選んだ配線の状況はその接続の番号を返します。
#[test]
fn queries_count_and_preview_per_connection() {
    let (mut engine, _) = branch();
    rule(&mut engine, json!({"scope": "connection"}));
    let counts = madake_core::number_query::number_counts(engine.project(), None, &[]);
    assert_eq!((counts.unnumbered, counts.changes), (2, true));
    let preview = madake_core::number_query::preview_numbering(engine.project(), &engine.project().wire_numbering);
    assert_eq!(preview.iter().map(|r| r.number.as_str()).collect::<Vec<_>>(), ["1", "2"]);
    renumber(&mut engine, "new");
    let info = madake_core::number_query::wire_number_info(engine.project(), id(2), "").unwrap();
    assert_eq!((info.numbers.iter().map(|e| e.text.as_str()).collect::<Vec<_>>(), info.shared_nets), (vec!["2"], 1));
    assert!(!madake_core::number_query::number_counts(engine.project(), None, &[]).changes);
}

/// A saved per-connection drawing opens with the same numbers.
/// 接続ごとの番号を持つ図面は、保存して開いても同じ番号です。
#[test]
fn connection_numbers_survive_saving() {
    let (mut engine, _) = branch();
    rule(&mut engine, json!({"scope": "connection"}));
    renumber(&mut engine, "new");
    let text = madake_core::io::project_text(engine.project()).unwrap();
    let opened = Engine::new(serde_json::from_str(&text).unwrap());
    assert_eq!(wire_numbers_of(&opened), ["1", "2"]);
    assert_eq!(opened.project().wire_numbers.len(), 2);
}

/// A format 43 drawing opens with its wire numbers unchanged, and the default per-net rule numbers it as before.
/// 形式43の図面は線番を変えずに開き、既定のネットごとの書式は以前と同じ番号を付けます。
#[test]
fn a_format_43_drawing_keeps_its_numbers() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/before-number-potentials.mdkproj");
    let loaded = madake_core::io::load_project(&path).unwrap();
    assert_eq!(loaded.format_version, madake_core::model::FORMAT_VERSION);
    assert!(loaded.wire_numbering.is_default());
    let mut engine = Engine::new(loaded);
    assert_eq!([number(&engine, 1), number(&engine, 2), number(&engine, 3)], ["7", "P1", ""]);
    renumber(&mut engine, "new");
    assert_eq!([number(&engine, 1), number(&engine, 2), number(&engine, 3)], ["7", "P1", "1"]);
    renumber(&mut engine, "all");
    assert_eq!([number(&engine, 1), number(&engine, 2), number(&engine, 3)], ["1", "2", "3"]);
}

/// With numbering per connection, the wire list, terminal chart, mark tube data and wire cut list show the number of each conductor.
/// 接続ごとの採番では、電線リスト・端子台チャート・マークチューブ・電線切断表に、電線ごとの線番が出ます。
#[test]
fn reports_show_the_number_of_each_connection() {
    let (mut engine, sheet) = engine();
    symbol(&mut engine, sheet, 10, "terminal_block_4p", "TB1", (90.0, 40.0));
    symbol(&mut engine, sheet, 11, "resistor", "R1", (40.0, 40.0));
    symbol(&mut engine, sheet, 12, "resistor", "R2", (150.0, 40.0));
    let (left, right) = (pin(&engine, 10, "1", 0), pin(&engine, 10, "1", 1));
    let (a, b) = (pin(&engine, 11, "2", 0), pin(&engine, 12, "1", 0));
    wire(&mut engine, sheet, 1, &[a, (a.0 + 5.0, a.1), (a.0 + 5.0, left.1), left]);
    wire(&mut engine, sheet, 2, &[right, (b.0 - 5.0, right.1), (b.0 - 5.0, b.1), b]);
    rule(&mut engine, json!({"scope": "connection"}));
    renumber(&mut engine, "new");
    let project = engine.project();
    let text = |rows: Vec<Vec<String>>| rows.into_iter().map(|r| r.join("|")).collect::<Vec<_>>().join("\n");
    let tables = [
        ("wire list", text(madake_core::reports::wire_list_rows(project).into_iter().map(|r| r.to_vec()).collect())),
        ("terminal chart", format!("{:?}", madake_core::terminal_chart::terminal_chart_in_project(project, id(10)))),
        ("mark tube", text(madake_core::manufacturing::mark_tube_data(project).rows)),
        ("wire cut list", text(madake_core::manufacturing::wire_cut_list(project).rows)),
    ];
    // 端子台チャートは端子番号にも1や2があるので、線番の欄を調べる
    assert!(tables[1].1.contains("wire_no: \"1/2\""), "{}", tables[1].1);
    for (name, table) in tables {
        for number in ["1", "2"] {
            let found = table.split(['|', '\n', '"']).any(|cell| cell == number);
            assert!(found, "{name} {number}: {table}");
        }
    }
}

/// Search finds a connection number, KiCad export reports that it leaves connection numbers out, and the netlist carries the potential name.
/// 検索は接続の番号を見つけ、KiCadの書き出しは接続の番号を省いたことを知らせ、ネットリストには電位名が付きます。
#[test]
fn search_kicad_and_netlist_handle_the_new_data() {
    let (mut engine, sheet) = branch();
    rule(&mut engine, json!({"scope": "connection"}));
    renumber(&mut engine, "new");
    let symbols = madake_core::symbol::sheet_symbol_defs(&engine.project().sheets[0]);
    let report = madake_core::kicad::export_project_kicad_sch(engine.project(), sheet, &symbols).unwrap().1;
    let report = serde_json::to_string(&report).unwrap();
    assert!(report.contains("接続ごとの線番"), "{report}");
    let hits = madake_core::search::search_project(engine.project(), "2", &[madake_core::search::SearchKind::WireNo]);
    assert_eq!(hits.iter().map(|h| h.text.as_str()).collect::<Vec<_>>(), ["2"]);
    named_wire(&mut engine, sheet, 30, "CTRL", 150.0);
    let mut nets = madake_core::netlist::extract_netlist(&engine.project().sheets[0], &symbols);
    madake_core::potential::annotate_nets(engine.project(), sheet, &mut nets);
    assert_eq!(nets.iter().filter_map(|n| n.potential.as_deref()).collect::<Vec<_>>(), ["CTRL"]);
}

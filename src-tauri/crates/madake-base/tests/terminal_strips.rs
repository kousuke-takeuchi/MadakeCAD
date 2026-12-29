//! 端子台の機器 (設計 `2026-12-25-connection-model-design.md` の段階3): 前の形式からの移行、端子台の内容の
//! コマンド、ジャンパ、複数のシンボルに分けた端子台、内部側と外部側。

use std::path::PathBuf;

use madake_base::connection::{connection_table, Conductor};
use madake_base::device::DeviceId;
use madake_base::io::{load_project, load_project_with_notes, project_text};
use madake_base::model::{Entity, Orientation, PaperSize, Project, SymbolInstance, FORMAT_VERSION};
use madake_base::netlist::extract_netlist;
use madake_base::reports::wire_list_csv;
use madake_base::strip::{
    JumperKind, PinSide, StripAccessory, StripContent, StripJumper, StripSides, StripTerminal, STRIP_FORMAT,
};
use madake_base::symbol::{resolve_symbol, sheet_symbol_defs};
use madake_base::terminal_chart::{
    terminal_block_ids, terminal_block_infos, terminal_chart_in_project, terminal_charts_csv,
    terminal_check_messages, TerminalChart,
};
use madake_base::{Command, EditOrigin, Engine, SheetId};
use serde_json::json;
use uuid::Uuid;

fn id(n: u32) -> Uuid {
    format!("00000000-0000-0000-0000-{n:012}").parse().unwrap()
}

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

fn expected(name: &str) -> String {
    std::fs::read_to_string(fixture(name)).unwrap()
}

fn old() -> Project {
    load_project(&fixture("before-terminal-strips.mdkproj")).unwrap()
}

/// シート1枚のネット (名前: 端子台の番号.ピン)。
fn netlist_text(project: &Project) -> String {
    let sheet = &project.sheets[0];
    let mut lines: Vec<String> = extract_netlist(sheet, &sheet_symbol_defs(sheet))
        .iter()
        .map(|n| {
            let mut pins: Vec<String> =
                n.pins.iter().map(|p| format!("{}.{}", &p.entity_id.to_string()[24..], p.pin)).collect();
            pins.sort();
            format!("{}: {}", n.name, pins.join(" "))
        })
        .collect();
    lines.sort();
    lines.join("\n") + "\n"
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

fn device(engine: &Engine, n: u32) -> DeviceId {
    symbol(engine.project(), n).device.expect("device")
}

fn content(engine: &Engine, n: u32) -> StripContent {
    engine.project().devices[&device(engine, n)].content.strip().expect("strip").clone()
}

fn chart(engine: &Engine, n: u32) -> TerminalChart {
    terminal_chart_in_project(engine.project(), id(n)).expect("chart")
}

fn attr<'a>(engine: &'a Engine, n: u32, key: &str) -> Option<&'a str> {
    symbol(engine.project(), n).attrs.get(key).map(String::as_str)
}

/// (端子, 内部側, 外部側)。
fn sides(chart: &TerminalChart) -> Vec<(String, String, String)> {
    chart.rows.iter().map(|r| (r.terminal.clone(), r.internal.clone(), r.external.clone())).collect()
}

fn run(engine: &mut Engine, command: Command) {
    engine.execute(command).unwrap();
}

/// 端子台のシンボル1個と、全端子の左右に配線とネットラベル (`L<n>-<番号>` / `R<n>-<番号>`)。
fn place(engine: &mut Engine, sheet_id: SheetId, n: u32, reference: &str, at: (f64, f64), attrs: serde_json::Value) {
    let entity: Entity = serde_json::from_value(json!({"kind": "symbol", "id": id(n), "symbol_id": "terminal_block_4p",
        "at": {"x": at.0, "y": at.1}, "reference": reference, "attrs": attrs}))
    .unwrap();
    run(engine, Command::AddEntity { sheet_id, entity });
    let def = resolve_symbol("terminal_block_4p").unwrap();
    let inst = symbol(engine.project(), n).clone();
    for (i, (no, p)) in madake_base::netlist::pin_positions(&inst, &def).into_iter().enumerate() {
        let left = p.x < inst.at.x;
        let end = if left { p.x - 10.0 } else { p.x + 10.0 };
        let base = n * 100 + i as u32 * 2;
        let wire = serde_json::from_value(json!({"kind": "wire", "id": id(base), "color": "red", "sq": 0.75,
            "points": [{"x": p.x, "y": p.y}, {"x": end, "y": p.y}]}))
        .unwrap();
        run(engine, Command::AddEntity { sheet_id, entity: wire });
        let label = serde_json::from_value(json!({"kind": "net_label", "id": id(base + 1),
            "at": {"x": end, "y": p.y}, "name": format!("{}{n}-{no}", if left { "L" } else { "R" })}))
        .unwrap();
        run(engine, Command::AddEntity { sheet_id, entity: label });
    }
}

fn engine() -> (Engine, SheetId) {
    let engine = Engine::new(Project::new("sample"));
    let sheet = engine.project().sheets[0].id;
    (engine, sheet)
}

/// 2枚のシートに分けた端子台 TB1: シンボル1が端子1-4、シンボル2が端子5-8。
fn split_strip() -> (Engine, SheetId, SheetId) {
    let (mut engine, first) = engine();
    place(&mut engine, first, 1, "TB1", (100.0, 60.0), json!({}));
    run(&mut engine, Command::AddSheet { name: "2".into(), size: PaperSize::A3, orientation: Orientation::Landscape, id: None, kind: Default::default() });
    let second = engine.project().sheets[1].id;
    place(&mut engine, second, 2, "TB1", (100.0, 60.0), json!({"strip_poles": "5-8"}));
    (engine, first, second)
}

fn set_attr(engine: &mut Engine, n: u32, key: &str, value: Option<&str>) {
    let sheet_id = engine
        .project()
        .sheets
        .iter()
        .find(|s| s.entities.contains_key(&id(n)))
        .unwrap()
        .id;
    let mut s = symbol(engine.project(), n).clone();
    match value {
        Some(v) => s.attrs.insert(key.into(), v.into()),
        None => s.attrs.remove(key),
    };
    run(engine, Command::UpdateEntity { sheet_id, entity: Entity::Symbol(s) });
}

fn state(engine: &Engine) -> serde_json::Value {
    serde_json::to_value(engine.project()).unwrap()
}

/// 2つの図面の違う場所。
fn differences(a: &serde_json::Value, b: &serde_json::Value, at: &str, out: &mut Vec<String>) {
    if let (Some(x), Some(y)) = (a.as_array(), b.as_array()) {
        if x.len() == y.len() {
            return x.iter().zip(y).enumerate().for_each(|(i, (x, y))| differences(x, y, &format!("{at}/{i}"), out));
        }
    }
    match (a.as_object(), b.as_object()) {
        (Some(x), Some(y)) => {
            for key in x.keys().chain(y.keys().filter(|k| !x.contains_key(*k))) {
                let null = serde_json::Value::Null;
                differences(x.get(key).unwrap_or(&null), y.get(key).unwrap_or(&null), &format!("{at}/{key}"), out);
            }
        }
        _ if a != b => out.push(format!("{at}: {a} != {b}")),
        _ => {}
    }
}

fn assert_same(a: &serde_json::Value, b: &serde_json::Value, context: &str) {
    let mut out = Vec::new();
    differences(a, b, "", &mut out);
    assert!(out.is_empty(), "{context}\n{}", out.join("\n"));
}

/// Converting a drawing of the previous format keeps every terminal chart, the wire list and the netlist.
/// 前の形式の図面を変換しても、端子台チャート、電線リスト、ネットの内容は変わらない。
#[test]
fn old_drawing_keeps_charts_wire_list_and_netlist() {
    let project = old();
    assert_eq!(terminal_charts_csv(&project), expected("before-terminal-strips.charts.csv"));
    assert_eq!(wire_list_csv(&project), expected("before-terminal-strips.wires.csv"));
    assert_eq!(netlist_text(&project), expected("before-terminal-strips.netlist.txt"));
}

/// The converted drawing stores terminal numbers, jumpers, accessories and sides on the strip device, not on the symbols.
/// 変換した図面は、端子番号・ジャンパ・付属品・内外の向きを、シンボルではなく端子台の機器に保存する。
#[test]
fn saved_drawing_keeps_the_strip_content_on_the_device_only() {
    let engine = Engine::new(old());
    let c = content(&engine, 1);
    assert_eq!(c.number_of("1"), "11");
    assert_eq!(c.jumpers[0], StripJumper { from: "1".into(), to: "2".into(), ..Default::default() });
    assert!(c.jumpers[1].rejected);
    assert_eq!(c.accessories.len(), 2);
    assert_eq!(c.sides, StripSides { internal: Some(PinSide::Left), swapped: vec!["3".into()] });
    // 180度回した端子台は、シンボルの右側が内部側
    assert_eq!(content(&engine, 2).sides.internal, Some(PinSide::Right));

    let text = project_text(engine.project()).unwrap();
    let saved: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(saved["format_version"], FORMAT_VERSION);
    assert!(FORMAT_VERSION >= STRIP_FORMAT);
    for n in [1, 2, 3] {
        let attrs = &saved["sheets"][0]["entities"][id(n).to_string()]["attrs"];
        for key in ["terminal_numbers", "jumpers", "accessories", "swapped", "strip_side", "strip_ties"] {
            assert!(attrs.get(key).is_none(), "{n}: {key}");
        }
    }
}

/// Saving, reopening and saving again writes the same file.
/// 保存して開き直し、もう一度保存すると同じファイルになる。
#[test]
fn saving_twice_writes_the_same_file() {
    let first = project_text(&old()).unwrap();
    let path = std::env::temp_dir().join(format!("strip-{}.mdkproj", Uuid::new_v4()));
    std::fs::write(&path, &first).unwrap();
    let again = load_project(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    assert_eq!(project_text(&again).unwrap(), first);
    assert_eq!(terminal_charts_csv(&again), expected("before-terminal-strips.charts.csv"));
}

/// Opening a drawing of the previous format tells what moved and names the jumpers that were never connected.
/// 前の形式の図面を開くと、移した内容と、接続していなかったジャンパを知らせる。
#[test]
fn opening_an_old_drawing_reports_the_change() {
    let loaded = load_project_with_notes(&fixture("before-terminal-strips.mdkproj")).unwrap();
    let text: Vec<&str> = loaded.migration_notes.iter().map(|n| n.message.as_str()).collect();
    assert!(text.iter().any(|t| t.contains("端子台のデバイス")), "{text:?}");
    assert!(text.iter().any(|t| t.contains("TB1の11-13")), "{text:?}");
}

/// Mirroring or rotating a strip symbol does not swap the inside and the outside of its terminals.
/// 端子台のシンボルを反転または回転しても、端子の内部側と外部側は入れ替わらない。
#[test]
fn mirroring_does_not_swap_inside_and_outside() {
    let (mut engine, sheet_id) = engine();
    place(&mut engine, sheet_id, 1, "TB1", (100.0, 60.0), json!({}));
    let before = sides(&chart(&engine, 1));
    assert_eq!(before[0], ("1".into(), "L1-1".into(), "R1-1".into()));
    for (mirror, rotation) in [(true, 0), (false, 180)] {
        let mut s = symbol(engine.project(), 1).clone();
        (s.mirror, s.rotation) = (mirror, rotation);
        run(&mut engine, Command::UpdateEntity { sheet_id, entity: Entity::Symbol(s) });
        // 配線は同じ位置に残るので、内部側 (シンボルの左のピン) は用紙の右の配線を表す。
        // 180度回すと端子の上下の並びも逆になる
        let wired = if mirror { "R1-1" } else { "R1-4" };
        assert_eq!(chart(&engine, 1).rows[0].internal, wired, "{mirror} {rotation}");
        assert_eq!(attr(&engine, 1, "strip_side"), Some("left"));
    }
}

/// Changing which side is internal swaps the two columns of every terminal and undo restores it.
/// 内部側にする側を変えると全端子の2つの列が入れ替わり、元に戻すと戻る。
#[test]
fn setting_the_internal_side_swaps_the_columns() {
    let (mut engine, sheet_id) = engine();
    place(&mut engine, sheet_id, 1, "TB1", (100.0, 60.0), json!({}));
    let before = state(&engine);
    let device = device(&engine, 1);
    let sides_value = StripSides { internal: Some(PinSide::Right), swapped: vec!["2".into()] };
    run(&mut engine, Command::SetStripSides { id: device, sides: sides_value });
    let c = chart(&engine, 1);
    assert_eq!(sides(&c)[0], ("1".into(), "R1-1".into(), "L1-1".into()));
    assert_eq!(sides(&c)[1], ("2".into(), "L1-2".into(), "R1-2".into()));
    assert_eq!(attr(&engine, 1, "swapped"), Some("2"));
    engine.undo().unwrap();
    assert_eq!(state(&engine), before);
    engine.redo().unwrap();
    assert_eq!(attr(&engine, 1, "strip_side"), Some("right"));
}

/// Terminal numbers set on the strip appear on the symbol and in the chart, and undo restores them exactly.
/// 端子台に指定した端子番号はシンボルとチャートに表れ、元に戻すと完全に戻る。
#[test]
fn set_strip_terminals_has_an_exact_inverse() {
    let (mut engine, sheet_id) = engine();
    place(&mut engine, sheet_id, 1, "TB1", (100.0, 60.0), json!({}));
    let before = state(&engine);
    let device = device(&engine, 1);
    let terminals = vec![StripTerminal { key: "2".into(), number: "A".into() }];
    run(&mut engine, Command::SetStripTerminals { id: device, terminals });
    assert_eq!(attr(&engine, 1, "terminal_numbers"), Some("1,A,3,4"));
    assert!(chart(&engine, 1).rows.iter().any(|r| r.terminal == "A" && r.internal == "L1-2"));
    engine.undo().unwrap();
    assert_eq!(state(&engine), before);
}

/// A duplicate or empty terminal number is refused and nothing changes.
/// 重複した端子番号と空の端子番号は拒否し、何も変えない。
#[test]
fn set_strip_terminals_refuses_bad_numbers() {
    let (mut engine, sheet_id) = engine();
    place(&mut engine, sheet_id, 1, "TB1", (100.0, 60.0), json!({}));
    let before = state(&engine);
    let device = device(&engine, 1);
    for numbers in [vec![("1", "A"), ("2", "A")], vec![("1", "")], vec![("1", "a,b")], vec![("1", "A"), ("1", "B")]] {
        let terminals =
            numbers.iter().map(|(k, n)| StripTerminal { key: k.to_string(), number: n.to_string() }).collect();
        assert!(engine.execute(Command::SetStripTerminals { id: device, terminals }).is_err(), "{numbers:?}");
    }
    assert_eq!(state(&engine), before);
}

/// A strip command on a device that is not a terminal strip, or on a missing device, is refused.
/// 端子台でないデバイスや存在しないデバイスへの端子台のコマンドは拒否する。
#[test]
fn strip_commands_refuse_other_devices() {
    let (mut engine, sheet_id) = engine();
    let entity: Entity = serde_json::from_value(json!({"kind": "symbol", "id": id(9), "symbol_id": "resistor",
        "at": {"x": 100.0, "y": 60.0}, "reference": "R1"}))
    .unwrap();
    run(&mut engine, Command::AddEntity { sheet_id, entity });
    let device = device(&engine, 9);
    assert!(engine.execute(Command::SetStripJumpers { id: device, jumpers: vec![] }).is_err());
    assert!(engine.execute(Command::SetStripJumpers { id: Uuid::new_v4(), jumpers: vec![] }).is_err());
}

/// A jumper may join terminals that are not next to each other, and the netlist joins them.
/// 隣り合わない端子どうしもジャンパで接続でき、ネットは1つになる。
#[test]
fn a_jumper_joins_any_two_terminals() {
    let (mut engine, sheet_id) = engine();
    place(&mut engine, sheet_id, 1, "TB1", (100.0, 60.0), json!({}));
    set_attr(&mut engine, 1, "jumpers", Some("1-3"));
    assert_eq!(chart(&engine, 1).jumpers, [("1".to_string(), "3".to_string())]);
    assert!(chart(&engine, 1).jumper_issues.is_empty());
    assert!(netlist_text(engine.project()).contains("000000000001.1 000000000001.3"));
}

/// Setting jumpers on the strip is undone exactly and keeps the kind of each jumper.
/// 端子台に指定したジャンパは種類を保ち、元に戻すと完全に戻る。
#[test]
fn set_strip_jumpers_has_an_exact_inverse() {
    let (mut engine, sheet_id) = engine();
    place(&mut engine, sheet_id, 1, "TB1", (100.0, 60.0), json!({}));
    let before = state(&engine);
    let device = device(&engine, 1);
    let jumpers = vec![StripJumper { from: "1".into(), to: "4".into(), kind: JumperKind::Wire, ..Default::default() }];
    run(&mut engine, Command::SetStripJumpers { id: device, jumpers: jumpers.clone() });
    assert_eq!(attr(&engine, 1, "jumpers"), Some("1-4"));
    // 端子番号を変えても、ジャンパは同じ端子を指す
    let terminals = vec![StripTerminal { key: "4".into(), number: "PE".into() }];
    run(&mut engine, Command::SetStripTerminals { id: device, terminals });
    assert_eq!(attr(&engine, 1, "jumpers"), Some("1-PE"));
    assert_eq!(content(&engine, 1).jumpers, jumpers);
    engine.undo().unwrap();
    engine.undo().unwrap();
    assert_eq!(state(&engine), before);
}

/// A jumper to a terminal the strip does not have is reported and connects nothing.
/// 端子台に無い端子を指すジャンパは指摘し、何も接続しない。
#[test]
fn a_jumper_to_an_unknown_terminal_is_reported() {
    let (mut engine, sheet_id) = engine();
    place(&mut engine, sheet_id, 1, "TB1", (100.0, 60.0), json!({}));
    let before = netlist_text(engine.project());
    let device = device(&engine, 1);
    let jumpers = vec![StripJumper { from: "1".into(), to: "9".into(), ..Default::default() }];
    run(&mut engine, Command::SetStripJumpers { id: device, jumpers });
    let codes: Vec<String> = chart(&engine, 1).jumper_issues.into_iter().map(|i| i.code).collect();
    assert_eq!(codes, ["strip.jumper_unknown_terminal"]);
    assert_eq!(netlist_text(engine.project()), before);
}

/// Accessories set on the strip appear on the symbol and in the chart, and undo restores them.
/// 端子台に指定した付属品はシンボルとチャートに表れ、元に戻すと戻る。
#[test]
fn set_strip_accessories_has_an_exact_inverse() {
    let (mut engine, sheet_id) = engine();
    place(&mut engine, sheet_id, 1, "TB1", (100.0, 60.0), json!({}));
    let before = state(&engine);
    let device = device(&engine, 1);
    let accessories = vec![StripAccessory {
        before: Some("2".into()),
        kind: Some(madake_base::terminal_chart::AccessoryKind::Partition),
        part_no: "SAMPLE-PT".into(),
        text: None,
    }];
    run(&mut engine, Command::SetStripAccessories { id: device, accessories });
    assert_eq!(attr(&engine, 1, "accessories"), Some("2:partition:SAMPLE-PT"));
    assert_eq!(chart(&engine, 1).accessories.len(), 1);
    engine.undo().unwrap();
    assert_eq!(state(&engine), before);
}

/// Two symbols with the same reference and different terminal ranges are one strip with one chart.
/// 同じ参照記号で端子の範囲が重ならない2つのシンボルは、1台の端子台と1つのチャートになる。
#[test]
fn two_symbols_draw_one_strip() {
    let (engine, _, _) = split_strip();
    assert_eq!(device(&engine, 1), device(&engine, 2));
    assert_eq!(attr(&engine, 2, "terminal_numbers"), Some("5,6,7,8"));
    for n in [1, 2] {
        let c = chart(&engine, n);
        assert_eq!(c.symbols, 2);
        let terminals: Vec<&str> = c.rows.iter().map(|r| r.terminal.as_str()).collect();
        assert_eq!(terminals, ["1", "2", "3", "4", "5", "6", "7", "8"]);
        assert_eq!(c.terminal_count, 8);
    }
    assert_eq!(terminal_block_ids(engine.project()), [id(1)]);
    let infos = terminal_block_infos(engine.project(), None);
    assert_eq!((infos.len(), infos[0].terminal_count, infos[0].poles), (1, 8, 8));
    assert_eq!(terminal_charts_csv(engine.project()).lines().count(), 9);
    let shared = madake_base::verify::verify_project(engine.project());
    assert!(!shared.iter().any(|d| d.code.contains("duplicate_reference")), "{shared:?}");
}

/// A jumper between two symbols of one strip on different sheets joins the two nets.
/// 別のシートにある同じ端子台のシンボル間のジャンパは、2つのネットを接続する。
#[test]
fn a_jumper_joins_terminals_on_different_sheets() {
    let (mut engine, _, _) = split_strip();
    let device = device(&engine, 1);
    let jumpers = vec![StripJumper { from: "1".into(), to: "7".into(), ..Default::default() }];
    let before = state(&engine);
    run(&mut engine, Command::SetStripJumpers { id: device, jumpers });
    let c = chart(&engine, 1);
    assert_eq!(c.jumpers, [("1".to_string(), "7".to_string())]);
    assert_eq!(c.rows[0].jumper, "1-7");
    assert_eq!(c.rows[6].jumper, "1-7");

    let project = engine.project();
    let joined = madake_base::netlist::extract_netlist_project(project)
        .nets
        .into_iter()
        .find(|n| n.label_names.iter().any(|l| l == "L1-1"))
        .unwrap();
    assert!(joined.label_names.iter().any(|l| l == "L2-3"), "{:?}", joined.label_names);
    assert!(joined.label_names.iter().all(|l| !l.contains('\u{1}')));
    let table = connection_table(project);
    assert!(table.connections.iter().any(|c| matches!(c.conductor, Conductor::Jumper)), "{:?}", table.connections);
    engine.undo().unwrap();
    assert_eq!(state(&engine), before);
}

/// A jumper written on one symbol may name a terminal drawn by the other symbol.
/// 一方のシンボルに指定するジャンパは、もう一方のシンボルの端子を指定できる。
#[test]
fn a_symbol_jumper_may_reach_another_symbol() {
    let (mut engine, _, _) = split_strip();
    set_attr(&mut engine, 2, "jumpers", Some("2-6"));
    assert_eq!(content(&engine, 1).jumpers, [StripJumper { from: "2".into(), to: "6".into(), ..Default::default() }]);
    assert!(attr(&engine, 1, "strip_ties").is_some());
    assert_eq!(chart(&engine, 1).jumpers, [("2".to_string(), "6".to_string())]);
}

/// Deleting one symbol of a strip drops only its terminals, and undo brings the content back.
/// 端子台のシンボルを1つ削除するとその端子の内容だけが消え、元に戻すと復元する。
#[test]
fn deleting_a_symbol_drops_only_its_content() {
    let (mut engine, _, second) = split_strip();
    set_attr(&mut engine, 2, "terminal_numbers", Some("A,B,C,D"));
    set_attr(&mut engine, 1, "jumpers", Some("1-2"));
    let before = state(&engine);
    run(&mut engine, Command::DeleteEntities { sheet_id: second, ids: vec![id(2)] });
    let c = content(&engine, 1);
    assert!(c.terminals.is_empty(), "{c:?}");
    assert_eq!(c.jumpers.len(), 1);
    assert_eq!(chart(&engine, 1).terminal_count, 4);
    engine.undo().unwrap();
    assert_eq!(state(&engine), before);
}

/// A second symbol whose terminal range overlaps the first is refused as a duplicated reference.
/// 端子の範囲が重なる2つ目のシンボルは、参照記号の重複として断る。
#[test]
fn overlapping_ranges_are_not_one_strip() {
    let (mut engine, sheet_id) = engine();
    place(&mut engine, sheet_id, 1, "TB1", (100.0, 60.0), json!({}));
    let entity: Entity = serde_json::from_value(json!({"kind": "symbol", "id": id(2),
        "symbol_id": "terminal_block_4p", "at": {"x": 200.0, "y": 60.0}, "reference": "TB1"}))
    .unwrap();
    let before = state(&engine);
    let error = engine.execute(Command::AddEntity { sheet_id, entity }).unwrap_err().to_string();
    assert!(error.contains("TB1"), "{error}");
    assert_eq!(state(&engine), before);
}

/// An edit that rewrites the old symbol attributes (MCP, Link API, CLI) changes the strip device.
/// MCP、Link API、CLIがシンボルの属性を書き換える編集は、端子台の内容を変える。
#[test]
fn writing_the_old_attributes_changes_the_device() {
    let (mut engine, sheet_id) = engine();
    place(&mut engine, sheet_id, 1, "TB1", (100.0, 60.0), json!({"jumpers": "1-2"}));
    assert_eq!(content(&engine, 1).jumpers.len(), 1);
    let before = state(&engine);
    set_attr(&mut engine, 1, "accessories", Some("end:end_bracket:SAMPLE-EB"));
    set_attr(&mut engine, 1, "jumpers", None);
    let c = content(&engine, 1);
    assert_eq!((c.jumpers.len(), c.accessories.len()), (0, 1));
    engine.undo().unwrap();
    engine.undo().unwrap();
    assert_eq!(state(&engine), before);
}

/// Renumbering one symbol of a strip renumbers the whole strip.
/// 端子台の1つのシンボルで番号を振り直すと、端子台全体の番号が変わる。
#[test]
fn renumbering_covers_the_whole_strip() {
    let (mut engine, first, _) = split_strip();
    let before = state(&engine);
    run(&mut engine, Command::RenumberTerminals { sheet_id: first, entity_id: id(1), start: 101, step: 1, prefix: String::new() });
    let terminals: Vec<String> = chart(&engine, 1).rows.iter().map(|r| r.terminal.clone()).collect();
    assert_eq!(terminals, ["101", "102", "103", "104", "105", "106", "107", "108"]);
    engine.undo().unwrap();
    assert_eq!(state(&engine), before);
}

/// Inserting spare terminals into the first symbol of a strip gives them unused terminal keys and shifts the later numbers.
/// 端子台の先頭側のシンボルに予備端子を挿入すると、未使用の端子が増えて後ろの番号がずれる。
#[test]
fn inserting_a_spare_terminal_shifts_the_later_symbols() {
    let (mut engine, first, _) = split_strip();
    let before = state(&engine);
    run(&mut engine, Command::InsertSpareTerminals {
        sheet_id: first,
        entity_id: id(1),
        after: Some("4".into()),
        count: 1,
        renumber_following: true,
    });
    assert_eq!(attr(&engine, 1, "strip_poles"), Some("1-4,9"));
    let terminals: Vec<String> = chart(&engine, 1).rows.iter().map(|r| r.terminal.clone()).collect();
    assert_eq!(terminals, ["1", "2", "3", "4", "5", "6", "7", "8", "9"]);
    engine.undo().unwrap();
    assert_eq!(state(&engine), before);
}

/// An agent's edits to strip content can be reverted as one range.
/// エージェントが端子台の内容を変えた一連の編集は、まとめて取り消せる。
#[test]
fn a_range_of_strip_edits_can_be_reverted() {
    let (mut engine, sheet_id) = engine();
    place(&mut engine, sheet_id, 1, "TB1", (100.0, 60.0), json!({}));
    let device = device(&engine, 1);
    let start = engine.undo_depth();
    let before = state(&engine);
    let jumpers = vec![StripJumper { from: "1".into(), to: "2".into(), ..Default::default() }];
    engine.execute_as(Command::SetStripJumpers { id: device, jumpers }, EditOrigin::Agent).unwrap();
    let end = engine.undo_depth();
    engine.revert_range(start, end, EditOrigin::Agent).unwrap();
    assert_eq!(state(&engine), before);
}

/// The terminal check of a split strip points at the symbol and sheet of each unconnected terminal.
/// 分割した端子台のチェックは、未結線の端子ごとに、その端子を描くシンボルとシートを指す。
#[test]
fn check_messages_point_at_the_right_symbol() {
    let (mut engine, _, second) = split_strip();
    let wires: Vec<Uuid> = [200, 201].into_iter().map(id).collect();
    run(&mut engine, Command::DeleteEntities { sheet_id: second, ids: wires });
    let wires: Vec<Uuid> = [202, 203].into_iter().map(id).collect();
    run(&mut engine, Command::DeleteEntities { sheet_id: second, ids: wires });
    let spare: Vec<_> = terminal_check_messages(engine.project())
        .into_iter()
        .filter(|m| m.terminal.as_deref() == Some("5"))
        .collect();
    assert!(spare.iter().all(|m| m.entity_id == id(2) && m.sheet_id == second), "{spare:?}");
}

/// A copy of a strip symbol under a new reference becomes its own strip with the same numbers, jumpers and accessories, and is not wired to the original.
/// 端子台のシンボルを新しい参照記号で複製すると、端子番号・ジャンパ・付属品を引き継いだ別の端子台になり、元の端子台とは接続しない。
#[test]
fn a_copy_becomes_its_own_strip() {
    let (mut engine, _, second) = split_strip();
    set_attr(&mut engine, 1, "jumpers", Some("1-2"));
    set_attr(&mut engine, 1, "accessories", Some("2:partition:SAMPLE-PT"));
    set_attr(&mut engine, 2, "jumpers", Some("1-5"));
    for reference in ["TB9", ""] {
        let mut copy = symbol(engine.project(), 1).clone();
        (copy.id, copy.device, copy.reference) = (Uuid::new_v4(), None, reference.into());
        copy.at.x += 100.0;
        let copy_id = copy.id;
        run(&mut engine, Command::AddEntity { sheet_id: second, entity: Entity::Symbol(copy) });
        let c = terminal_chart_in_project(engine.project(), copy_id).unwrap();
        assert_eq!(c.jumpers, [("1".to_string(), "2".to_string())], "{reference}");
        assert_eq!(c.accessories.len(), 1);
        let nets = madake_base::netlist::extract_netlist_project(engine.project()).nets;
        let of_copy = |n: &madake_base::xref::ProjectNet| {
            n.members.iter().any(|m| m.net.pins.iter().any(|p| p.entity_id == copy_id))
        };
        assert!(nets.iter().filter(|n| of_copy(n)).all(|n| n.label_names.is_empty()), "{reference}");
    }
}

/// Clearing the reference of one symbol takes it out of the strip, and its jumpers to the other symbols connect nothing.
/// 参照記号を削除したシンボルは端子台から外れ、ほかのシンボルへのジャンパは接続しない。
#[test]
fn a_symbol_without_a_reference_leaves_its_crossing_jumpers() {
    let (mut engine, first, _) = split_strip();
    set_attr(&mut engine, 2, "jumpers", Some("1-5"));
    let joined = |engine: &Engine| {
        madake_base::netlist::extract_netlist_project(engine.project())
            .nets
            .iter()
            .any(|n| n.label_names.iter().any(|l| l == "L1-1") && n.label_names.iter().any(|l| l == "L2-1"))
    };
    assert!(joined(&engine));
    let mut s = symbol(engine.project(), 1).clone();
    s.reference = String::new();
    run(&mut engine, Command::UpdateEntity { sheet_id: first, entity: Entity::Symbol(s) });
    assert_eq!(symbol(engine.project(), 1).device, None);
    assert!(!joined(&engine));
    engine.undo().unwrap();
    assert!(joined(&engine));
}

/// Removing a jumper attribute on one symbol leaves the jumper that reaches another symbol.
/// 1つのシンボルのジャンパ指定を削除しても、別のシンボルの端子へのジャンパは残る。
#[test]
fn clearing_a_symbol_attribute_keeps_the_crossing_jumper() {
    let (mut engine, _, _) = split_strip();
    set_attr(&mut engine, 1, "jumpers", Some("1-2,3-7"));
    set_attr(&mut engine, 1, "jumpers", None);
    let c = content(&engine, 1);
    assert_eq!(c.jumpers, [StripJumper { from: "3".into(), to: "7".into(), ..Default::default() }]);
}

/// Changing the number of levels on one symbol of a strip changes every symbol of the strip in one undo step.
/// 端子台の1つのシンボルで段数を変えると全シンボルの段数が変わり、1回の操作で元に戻る。
#[test]
fn levels_cover_the_whole_strip() {
    let (mut engine, first, _) = split_strip();
    for wire in [100, 200] {
        let ids: Vec<Uuid> = (0..8).map(|i| id(wire + i)).collect();
        let sheet_id = engine.project().sheets[(wire / 100 - 1) as usize].id;
        run(&mut engine, Command::DeleteEntities { sheet_id, ids });
    }
    let before = state(&engine);
    run(&mut engine, Command::SetTerminalLevels { sheet_id: first, entity_id: id(1), levels: 2 });
    assert_eq!(symbol(engine.project(), 2).symbol_id, "terminal_block_4p_2l");
    assert_eq!(chart(&engine, 1).rows.len(), 16);
    engine.undo().unwrap();
    assert_eq!(state(&engine), before);
}

fn jumper(from: &str, to: &str) -> StripJumper {
    StripJumper { from: from.into(), to: to.into(), ..Default::default() }
}

fn renumber(sheet_id: SheetId, n: u32, numbers: &[&str]) -> Command {
    let numbers = Some(numbers.iter().map(|s| s.to_string()).collect());
    Command::SetTerminalNumbers { sheet_id, entity_id: id(n), numbers }
}

/// 前の形式の図面 (JSONを書き換えたもの) を開く。
fn open_old(edit: impl FnOnce(&mut serde_json::Value)) -> madake_base::io::Loaded {
    let mut value: serde_json::Value = serde_json::from_str(&expected("before-terminal-strips.mdkproj")).unwrap();
    edit(&mut value);
    let path = std::env::temp_dir().join(format!("strip-{}.mdkproj", Uuid::new_v4()));
    std::fs::write(&path, value.to_string()).unwrap();
    let loaded = load_project_with_notes(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    loaded
}

/// 保存した図面を書き換えて開き直す。
fn reopen(engine: &Engine, edit: impl FnOnce(&mut serde_json::Value)) -> Engine {
    let mut value: serde_json::Value = serde_json::from_str(&project_text(engine.project()).unwrap()).unwrap();
    edit(&mut value);
    let path = std::env::temp_dir().join(format!("strip-{}.mdkproj", Uuid::new_v4()));
    std::fs::write(&path, value.to_string()).unwrap();
    let project = load_project(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    Engine::new(project)
}

/// Jumpers and terminal numbers set together in one batch are both kept, in either order, and one undo restores both.
/// ジャンパと端子番号を1回の操作でまとめて指定すると、順序によらず両方が残り、1回で元に戻る。
#[test]
fn a_batch_keeps_both_the_strip_command_and_the_symbol_command() {
    for numbers_first in [false, true] {
        let (mut engine, sheet_id) = engine();
        place(&mut engine, sheet_id, 1, "TB1", (100.0, 60.0), json!({"jumpers": "1-2"}));
        let before = state(&engine);
        let device = device(&engine, 1);
        let mut commands = vec![
            Command::SetStripJumpers { id: device, jumpers: vec![jumper("1", "4")] },
            renumber(sheet_id, 1, &["11", "12", "13", "14"]),
        ];
        if numbers_first {
            commands.reverse();
        }
        engine.execute_batch(commands, EditOrigin::User).unwrap();
        assert_eq!(content(&engine, 1).jumpers, [jumper("1", "4")], "{numbers_first}");
        assert_eq!(attr(&engine, 1, "terminal_numbers"), Some("11,12,13,14"), "{numbers_first}");
        assert_eq!(attr(&engine, 1, "jumpers"), Some("11-14"), "{numbers_first}");
        engine.undo().unwrap();
        assert_eq!(state(&engine), before);
    }
}

/// A terminal number that another terminal of the strip already shows is refused, on one symbol and across symbols.
/// 端子台のほかの端子が使っている番号は、同じシンボルでも別のシンボルでも指定できない。
#[test]
fn a_number_used_by_another_terminal_is_refused() {
    let (mut engine, _, second) = split_strip();
    let before = state(&engine);
    let device = device(&engine, 1);
    for (key, number) in [("2", "1"), ("2", "7"), ("99", "A")] {
        let terminals = vec![StripTerminal { key: key.into(), number: number.into() }];
        assert!(engine.execute(Command::SetStripTerminals { id: device, terminals }).is_err(), "{key} {number}");
    }
    let mut s = symbol(engine.project(), 2).clone();
    s.attrs.insert("terminal_numbers".into(), "1,2,3,4".into());
    assert!(engine.execute(Command::UpdateEntity { sheet_id: second, entity: Entity::Symbol(s) }).is_err());
    assert_eq!(state(&engine), before);
}

/// Changing the range a symbol draws to one that overlaps another symbol of the strip is refused.
/// シンボルが描く端子の範囲を、同じ端子台の別のシンボルと重なる範囲へ変更する編集は拒否する。
#[test]
fn a_range_that_starts_to_overlap_is_refused() {
    let (mut engine, _, second) = split_strip();
    let before = state(&engine);
    let mut s = symbol(engine.project(), 2).clone();
    s.attrs.insert("strip_poles".into(), "4-7".into());
    assert!(engine.execute(Command::UpdateEntity { sheet_id: second, entity: Entity::Symbol(s) }).is_err());
    assert_eq!(state(&engine), before);
}

/// Two old strips with the same reference stay two strips with their own jumpers, and become one strip when their ranges no longer overlap.
/// 参照記号が重複した前の版の2つの端子台は、それぞれのジャンパを持つ別の端子台のまま開き、範囲の重なりがなくなると1台になる。
#[test]
fn old_duplicates_join_when_their_ranges_stop_overlapping() {
    let loaded = open_old(|v| {
        for (n, jumpers) in [(1, "11-12"), (2, "3-4")] {
            let s = &mut v["sheets"][0]["entities"][id(n).to_string()];
            s["reference"] = json!("TB1");
            s["attrs"]["jumpers"] = json!(jumpers);
        }
    });
    let mut engine = Engine::new(loaded.project);
    assert_ne!(device(&engine, 1), device(&engine, 2));
    assert_eq!(content(&engine, 1).jumpers.len(), 1);
    assert_eq!(content(&engine, 2).jumpers.len(), 1);
    let before = state(&engine);
    set_attr(&mut engine, 2, "strip_poles", Some("21-24"));
    assert_eq!(device(&engine, 1), device(&engine, 2));
    let joined = content(&engine, 1).jumpers;
    assert_eq!(joined.len(), 2, "{joined:?}");
    let again = reopen(&engine, |_| {});
    assert_eq!(content(&again, 1), content(&engine, 1));
    engine.undo().unwrap();
    assert_eq!(state(&engine), before);
}

/// Moving a symbol to another range of terminals takes its numbers, jumpers and accessories along.
/// シンボルが描く端子の範囲を変更すると、端子番号、ジャンパ、付属品も新しい端子へ移る。
#[test]
fn changing_the_range_moves_the_content() {
    let (mut engine, _, _) = split_strip();
    set_attr(&mut engine, 2, "terminal_numbers", Some("A,B,C,D"));
    set_attr(&mut engine, 2, "jumpers", Some("A-C"));
    let before = state(&engine);
    set_attr(&mut engine, 2, "strip_poles", Some("9-12"));
    assert_eq!(attr(&engine, 2, "terminal_numbers"), Some("A,B,C,D"));
    assert_eq!(content(&engine, 1).jumpers, [jumper("9", "11")]);
    engine.undo().unwrap();
    assert_eq!(state(&engine), before);
}

/// A new spare terminal never takes over a jumper that was left behind by a deleted symbol.
/// 新しい予備端子は、削除したシンボルの端子を指したまま残るジャンパにつながらない。
#[test]
fn a_new_terminal_does_not_inherit_a_leftover_jumper() {
    let (mut engine, first, second) = split_strip();
    let device = device(&engine, 1);
    run(&mut engine, Command::SetStripJumpers { id: device, jumpers: vec![jumper("1", "5")] });
    run(&mut engine, Command::DeleteEntities { sheet_id: second, ids: vec![id(2)] });
    run(&mut engine, Command::InsertSpareTerminals {
        sheet_id: first,
        entity_id: id(1),
        after: None,
        count: 1,
        renumber_following: true,
    });
    assert_eq!(chart(&engine, 1).terminal_count, 5);
    assert!(chart(&engine, 1).jumpers.is_empty(), "{:?}", chart(&engine, 1).jumpers);
    assert!(attr(&engine, 1, "jumpers").is_none());
}

/// Accessories and side swaps on terminals that a smaller symbol no longer has are reported, not hidden.
/// 極数を減らして無くなった端子の付属品と内外の入れ替えは、隠さずに指摘する。
#[test]
fn content_of_vanished_terminals_is_reported() {
    let (mut engine, sheet_id) = engine();
    place(&mut engine, sheet_id, 1, "TB1", (100.0, 60.0), json!({"accessories": "4:partition:SAMPLE-PT", "swapped": "4"}));
    let mut s = symbol(engine.project(), 1).clone();
    s.symbol_id = "terminal_block_3p".into();
    run(&mut engine, Command::UpdateEntity { sheet_id, entity: Entity::Symbol(s) });
    let c = chart(&engine, 1);
    assert_eq!(c.accessory_issues.len(), 1, "{c:?}");
    assert_eq!(c.swap_unknown, ["4"]);
}

/// Adopting a comparison sheet keeps the accessory at the end of the strip.
/// 比較用の複製シートを採用しても、端子台の末尾の付属品は残る。
#[test]
fn adopting_a_comparison_sheet_keeps_the_end_accessory() {
    let (mut engine, sheet_id) = engine();
    place(&mut engine, sheet_id, 1, "TB1", (100.0, 60.0), json!({"accessories": "end:end_bracket:SAMPLE-EB"}));
    let original = engine.project().sheets[0].clone();
    let (copy, map) = madake_base::variants::duplicate_sheet(&original, "案A");
    let (copy_sheet, copy_id) = (copy.id, map[&id(1)]);
    run(&mut engine, Command::RestoreSheet { index: 1, sheet: Box::new(copy) });
    run(&mut engine, Command::MoveEntities { sheet_id: copy_sheet, ids: vec![copy_id], dx: 10.0, dy: 0.0 });
    let chosen = engine.project().sheets[1].clone();
    let commands = madake_base::variants::adopt_commands(&original, &chosen, &map, &[copy_sheet]);
    engine.execute_batch(commands, EditOrigin::User).unwrap();
    assert_eq!(content(&engine, 1).accessories.len(), 1);
    assert_eq!(symbol(engine.project(), 1).at.x, 110.0);
}

/// The same jumper listed twice between two symbols still appears as a jumper in the connection table.
/// 別のシンボルへのジャンパを同じ指定で2回書いても、接続表にはジャンパとして載る。
#[test]
fn a_repeated_crossing_jumper_still_connects() {
    let (mut engine, _, _) = split_strip();
    let device = device(&engine, 1);
    let jumpers = vec![jumper("1", "7"), jumper("1", "7")];
    run(&mut engine, Command::SetStripJumpers { id: device, jumpers });
    let table = connection_table(engine.project());
    assert_eq!(table.connections.iter().filter(|c| matches!(c.conductor, Conductor::Jumper)).count(), 1);
}

/// A jumper kept unconnected from the previous version stays through other jumper edits, and naming the same terminals again connects it.
/// 前の版で接続していなかったジャンパは、ほかのジャンパを編集しても残り、同じ端子を指定し直すと接続する。
#[test]
fn an_unconnected_old_jumper_stays_until_it_is_set_again() {
    let mut engine = Engine::new(old());
    assert_eq!(attr(&engine, 1, "jumpers"), Some("11-12"));
    set_attr(&mut engine, 1, "jumpers", Some("11-12,13-14"));
    let c = content(&engine, 1);
    assert_eq!(c.jumpers.iter().filter(|j| j.rejected).count(), 1, "{c:?}");
    set_attr(&mut engine, 1, "jumpers", Some("11-13"));
    assert_eq!(content(&engine, 1).jumpers, [jumper("1", "3")]);
}

/// A strip without a reference keeps an old jumper between distant terminals unconnected and reports it.
/// 参照記号の無い端子台でも、前の版で無効だった離れた端子のジャンパは接続せず、知らせる。
#[test]
fn an_old_strip_without_a_reference_gains_no_connection() {
    let loaded = open_old(|v| {
        let s = v["sheets"][0]["entities"][id(1).to_string()].as_object_mut().unwrap();
        s.insert("reference".into(), json!(""));
        s.remove("device");
    });
    assert_eq!(netlist_text(&loaded.project), expected("before-terminal-strips.netlist.txt"));
    assert!(loaded.migration_notes.iter().any(|n| n.message.contains("11-13")), "{:?}", loaded.migration_notes);
    let c = terminal_chart_in_project(&loaded.project, id(1)).unwrap();
    assert_eq!(c.jumper_issues.len(), 1);
}

/// A symbol moved to another strip keeps the kind of its jumpers.
/// シンボルを別の端子台へ移しても、ジャンパの種類は変わらない。
#[test]
fn a_symbol_moved_to_another_strip_keeps_the_jumper_kind() {
    let (mut engine, _, second) = split_strip();
    let device = device(&engine, 1);
    let wire = StripJumper { kind: JumperKind::Wire, ..jumper("5", "7") };
    run(&mut engine, Command::SetStripJumpers { id: device, jumpers: vec![wire.clone()] });
    let before = state(&engine);
    let mut s = symbol(engine.project(), 2).clone();
    s.reference = "TB2".into();
    run(&mut engine, Command::UpdateEntity { sheet_id: second, entity: Entity::Symbol(s) });
    assert_eq!(content(&engine, 2).jumpers, [wire]);
    assert!(content(&engine, 1).jumpers.is_empty());
    engine.undo().unwrap();
    assert_eq!(state(&engine), before);
}

/// Copying every symbol of a strip under a new reference copies the jumper between the symbols too.
/// 端子台の全シンボルを新しい参照記号で複製すると、シンボル間のジャンパも複製する。
#[test]
fn copying_all_symbols_copies_the_crossing_jumper() {
    let (mut engine, first, second) = split_strip();
    let device_id = device(&engine, 1);
    run(&mut engine, Command::SetStripJumpers { id: device_id, jumpers: vec![jumper("1", "7")] });
    let commands = [(1, first), (2, second)]
        .into_iter()
        .map(|(n, sheet_id)| {
            let mut copy = symbol(engine.project(), n).clone();
            (copy.id, copy.reference) = (id(n + 10), "TB9".into());
            copy.at.x += 100.0;
            Command::AddEntity { sheet_id, entity: Entity::Symbol(copy) }
        })
        .collect();
    engine.execute_batch(commands, EditOrigin::User).unwrap();
    assert_ne!(device(&engine, 11), device_id);
    assert_eq!(content(&engine, 11).jumpers, [jumper("1", "7")]);
    assert_eq!(content(&engine, 1).jumpers, [jumper("1", "7")]);
}

/// A jumper written before the symbol of its other terminal is placed connects once that symbol is placed.
/// 相手の端子を描くシンボルより先に指定したジャンパは、そのシンボルを配置すると接続する。
#[test]
fn a_jumper_connects_when_its_other_symbol_is_placed() {
    let (mut engine, sheet_id) = engine();
    place(&mut engine, sheet_id, 1, "TB1", (100.0, 60.0), json!({"jumpers": "1-7"}));
    assert_eq!(chart(&engine, 1).jumper_issues.len(), 1);
    let before = state(&engine);
    let entity: Entity = serde_json::from_value(json!({"kind": "symbol", "id": id(2), "symbol_id": "terminal_block_4p",
        "at": {"x": 200.0, "y": 60.0}, "reference": "TB1", "attrs": {"strip_poles": "5-8"}}))
    .unwrap();
    run(&mut engine, Command::AddEntity { sheet_id, entity });
    let c = chart(&engine, 1);
    assert_eq!(c.jumpers, [("1".to_string(), "7".to_string())]);
    assert!(c.jumper_issues.is_empty());
    engine.undo().unwrap();
    assert_eq!(state(&engine), before);
}

/// A file whose symbol reference was edited outside the application keeps the numbers of that symbol.
/// アプリの外でシンボルの参照記号を書き換えたファイルを開いても、そのシンボルの端子番号は残る。
#[test]
fn a_reference_edited_in_the_file_keeps_the_numbers() {
    let (mut engine, _, _) = split_strip();
    set_attr(&mut engine, 2, "terminal_numbers", Some("A,B,C,D"));
    let again = reopen(&engine, |v| v["sheets"][1]["entities"][id(2).to_string()]["reference"] = json!("TB2"));
    assert_eq!(attr(&again, 2, "terminal_numbers"), Some("A,B,C,D"));
}

/// The row order set on the listed symbol applies to the whole strip even when the first terminals are drawn on a later sheet.
/// 先頭の端子を後ろのシートに描いた端子台でも、一覧が示すシンボルに指定した並べ替えが端子台全体に反映される。
#[test]
fn the_listed_symbol_controls_the_row_order() {
    let (mut engine, first, second) = split_strip();
    set_attr(&mut engine, 1, "strip_poles", Some("11-14"));
    for sheet in [None, Some(first), Some(second)] {
        let info = &terminal_block_infos(engine.project(), sheet)[0];
        assert_eq!((info.entity_id, info.sheet_id), (id(2), second), "{sheet:?}");
    }
    set_attr(&mut engine, 2, "row_order", Some("alnum"));
    assert_eq!(chart(&engine, 1).row_order, madake_base::terminal_chart::RowOrder::Alnum);
}

/// Automatic wire numbering gives both sides of a jumper between two sheets one wire number.
/// 線番の自動採番は、別のシートへのジャンパでつながる両側の配線に同じ線番を付ける。
#[test]
fn wire_numbering_follows_a_crossing_jumper() {
    let (mut engine, _, _) = split_strip();
    let device = device(&engine, 1);
    run(&mut engine, Command::SetStripJumpers { id: device, jumpers: vec![jumper("1", "7")] });
    let json = json!({"type": "renumber_wires", "mode": "renumber", "start": 1});
    run(&mut engine, serde_json::from_value(json).unwrap());
    let net = |n: u32| {
        engine.project().sheets.iter().find_map(|s| match s.entities.get(&id(n)) {
            Some(Entity::Wire(w)) => w.net.clone(),
            _ => None,
        })
    };
    assert!(net(100).is_some());
    assert_eq!(net(100), net(208), "1番の左と7番の左");
}

/// 固定の種から同じ並びを作る乱数 (xorshift64)。
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
    fn of<'a>(&mut self, items: &[&'a str]) -> &'a str {
        items[self.below(items.len())]
    }
}

/// 端子台の編集を1つ作る (断られる指定も混ざる)。
fn random_strip_command(rng: &mut Rng, project: &Project) -> Command {
    let symbols: Vec<(SheetId, SymbolInstance)> = project
        .sheets
        .iter()
        .flat_map(|s| s.entities.values().filter_map(move |e| match e {
            Entity::Symbol(i) => Some((s.id, i.clone())),
            _ => None,
        }))
        .collect();
    const KEYS: [&str; 10] = ["1", "2", "4", "5", "7", "8", "9", "1a", "2b", "6a"];
    let new_sheet = project.sheets[rng.below(project.sheets.len())].id;
    let place = |rng: &mut Rng| {
        let attrs = match rng.below(4) {
            0 => json!({}),
            1 => json!({"strip_poles": "5-8"}),
            2 => json!({"strip_poles": "9-12", "jumpers": "9-11"}),
            _ => json!({"jumpers": "1-7,2-3", "accessories": "end:end_bracket:SAMPLE-EB", "swapped": "2"}),
        };
        let entity = serde_json::from_value(json!({"kind": "symbol", "id": id(1000 + rng.below(1_000_000) as u32),
            "symbol_id": "terminal_block_4p", "at": {"x": 100.0 + rng.below(9) as f64 * 10.0, "y": 60.0},
            "rotation": rng.below(4) * 90, "mirror": rng.below(2) == 0,
            "reference": rng.of(&["TB1", "TB1", "TB2", ""]), "attrs": attrs}))
        .unwrap();
        Command::AddEntity { sheet_id: new_sheet, entity }
    };
    if symbols.is_empty() {
        return place(rng);
    }
    let (sheet_id, mut s) = symbols[rng.below(symbols.len())].clone();
    let strip = s.device.unwrap_or_else(Uuid::nil);
    match rng.below(19) {
        0..=2 => place(rng),
        3 => Command::DeleteEntities { sheet_id, ids: vec![s.id] },
        4..=5 => {
            let jumpers = (0..rng.below(3))
                .map(|_| StripJumper {
                    kind: [JumperKind::Bar, JumperKind::Wire][rng.below(2)],
                    rejected: rng.below(4) == 0,
                    ..jumper(rng.of(&KEYS), rng.of(&KEYS))
                })
                .collect();
            Command::SetStripJumpers { id: strip, jumpers }
        }
        6 => {
            let terminals = vec![StripTerminal { key: rng.of(&KEYS).into(), number: rng.of(&["A", "B", "3", "17"]).into() }];
            Command::SetStripTerminals { id: strip, terminals }
        }
        7 => {
            let kind = Some(madake_base::terminal_chart::AccessoryKind::Partition);
            let before = (rng.below(3) > 0).then(|| rng.of(&KEYS).to_string());
            Command::SetStripAccessories { id: strip, accessories: vec![StripAccessory { before, kind, ..Default::default() }] }
        }
        8 => {
            let internal = [Some(PinSide::Left), Some(PinSide::Right)][rng.below(2)];
            Command::SetStripSides { id: strip, sides: StripSides { internal, swapped: vec![rng.of(&KEYS).into()] } }
        }
        9 => Command::SetTerminalLevels { sheet_id, entity_id: s.id, levels: 1 + rng.below(3) },
        10 => Command::RenumberTerminals { sheet_id, entity_id: s.id, start: rng.below(30) as u32, step: 1, prefix: String::new() },
        11 => Command::InsertSpareTerminals {
            sheet_id,
            entity_id: s.id,
            after: None,
            count: 1,
            renumber_following: rng.below(2) == 0,
        },
        12 => {
            s.reference = rng.of(&["TB1", "TB2", "TB3", ""]).into();
            Command::UpdateEntity { sheet_id, entity: Entity::Symbol(s) }
        }
        13 => {
            s.attrs.insert("strip_poles".into(), rng.of(&["1-4", "5-8", "9-12", "x"]).into());
            Command::UpdateEntity { sheet_id, entity: Entity::Symbol(s) }
        }
        14 => {
            let (key, value) = [
                ("jumpers", "1-2,3-8"),
                ("jumpers", ""),
                ("terminal_numbers", "21,22,23,24"),
                ("terminal_numbers", "1,1"),
                ("swapped", "3,99"),
                ("accessories", "2:partition,bad"),
            ][rng.below(6)];
            match value {
                "" => s.attrs.remove(key),
                _ => s.attrs.insert(key.into(), value.into()),
            };
            Command::UpdateEntity { sheet_id, entity: Entity::Symbol(s) }
        }
        15 => {
            (s.rotation, s.mirror) = ((rng.below(4) * 90) as _, rng.below(2) == 0);
            s.symbol_id = rng.of(&["terminal_block_4p", "terminal_block_3p", "terminal_block_4p_2l"]).into();
            Command::UpdateEntity { sheet_id, entity: Entity::Symbol(s) }
        }
        16 if project.sheets.len() > 2 => Command::RemoveSheet { sheet_id },
        16 | 17 => Command::DuplicateSheet { sheet_id, name: None },
        _ => {
            s.id = id(1000 + rng.below(1_000_000) as u32);
            s.reference = rng.of(&["TB2", "TB3", ""]).into();
            Command::AddEntity { sheet_id: new_sheet, entity: Entity::Symbol(s) }
        }
    }
}

/// A jumper connects two terminals of a multi-level strip even when the terminal numbers carry no level letter.
/// 多段端子台の端子番号に段記号がなくても、ジャンパは2つの端子を接続する。
#[test]
fn a_multilevel_strip_with_plain_numbers_connects_its_jumpers() {
    let (mut engine, sheet) = engine();
    place(&mut engine, sheet, 1, "TB1", (100.0, 60.0), json!({}));
    run(&mut engine, Command::SetTerminalLevels { sheet_id: sheet, entity_id: id(1), levels: 2 });
    set_attr(&mut engine, 1, "terminal_numbers", Some("1,2,3,4,5,6,7,8"));
    let device = device(&engine, 1);
    run(&mut engine, Command::SetStripJumpers { id: device, jumpers: vec![jumper("1a", "3a")] });
    let chart = terminal_chart_in_project(engine.project(), id(1)).unwrap();
    assert_eq!(chart.jumpers, [("1".to_string(), "5".to_string())], "{:?}", chart.jumper_issues);
}

/// Swapped sides stay on their terminal when the strip gains or loses levels.
/// 段数を増やしても減らしても、内外を入れ替えた端子は入れ替わったまま変わらない。
#[test]
fn swapped_sides_follow_a_level_change() {
    let (mut engine, sheet_id) = engine();
    let entity = serde_json::from_value(json!({"kind": "symbol", "id": id(1), "symbol_id": "terminal_block_4p",
        "at": {"x": 100.0, "y": 60.0}, "reference": "TB1", "attrs": {"swapped": "2"}}))
    .unwrap();
    run(&mut engine, Command::AddEntity { sheet_id, entity });
    run(&mut engine, Command::SetTerminalLevels { sheet_id, entity_id: id(1), levels: 2 });
    assert_eq!(attr(&engine, 1, "swapped"), Some("2a"));
    assert!(chart(&engine, 1).swap_unknown.is_empty());
    run(&mut engine, Command::SetTerminalLevels { sheet_id, entity_id: id(1), levels: 1 });
    assert_eq!(attr(&engine, 1, "swapped"), Some("2"));
}

/// Removing the sheet of one symbol drops its terminals from the strip, and undo restores them.
/// 端子台のシンボルがあるシートを削除するとその端子の内容も消え、元に戻すと復元する。
#[test]
fn removing_a_sheet_drops_the_content_of_its_symbol() {
    let (mut engine, _, second) = split_strip();
    set_attr(&mut engine, 2, "terminal_numbers", Some("A,B,C,D"));
    let before = state(&engine);
    run(&mut engine, Command::RemoveSheet { sheet_id: second });
    assert!(content(&engine, 1).terminals.is_empty(), "{:?}", content(&engine, 1));
    engine.undo().unwrap();
    assert_eq!(state(&engine), before);
}

/// Over many generated terminal strip edits, alone or in batches, a refused edit changes nothing, undo and redo are exact, a saved file opens to the same drawing, and the chart lists exactly the jumpers of the strip.
/// 自動で作った多数の端子台の編集 (単独、まとめて) で、断った編集は何も変えず、元に戻す・やり直すは完全に一致し、保存して開いた図面は同じになり、チャートは端子台のジャンパをそのまま載せる。
#[test]
fn generated_strip_edits_are_exact() {
    // 系列は互いに独立なので、8本のスレッドに分ける
    let accepted: usize = std::thread::scope(|scope| {
        let workers: Vec<_> =
            (0..8).map(|w| scope.spawn(move || (w..40).step_by(8).map(strip_edit_series).sum::<usize>())).collect();
        workers.into_iter().map(|w| w.join().unwrap()).sum()
    });
    assert!(accepted > 500, "{accepted}");
}

/// 端子台の編集を40回続けて確かめ、受け付けられた回数を返す。
fn strip_edit_series(series: u64) -> usize {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15 ^ (series + 1).wrapping_mul(0xBF58_476D_1CE4_E5B9));
    let mut accepted = 0;
    let (mut engine, _) = engine();
    run(&mut engine, Command::AddSheet { name: "2".into(), size: PaperSize::A3, orientation: Orientation::Landscape, id: None, kind: Default::default() });
    let mut states = vec![state(&engine)];
    for step in 0..40 {
        let commands: Vec<Command> =
            (0..1 + rng.below(3)).map(|_| random_strip_command(&mut rng, engine.project())).collect();
        let context = format!("series {series} step {step}: {commands:?}");
        let depth = engine.undo_depth();
        if engine.execute_batch(commands, EditOrigin::User).is_err() {
            assert_same(&state(&engine), states.last().unwrap(), &format!("refused {context}"));
            continue;
        }
        if engine.undo_depth() == depth {
            continue;
        }
        accepted += 1;
        let after = state(&engine);
        engine.undo().unwrap();
        assert_same(&state(&engine), states.last().unwrap(), &format!("undo {context}"));
        engine.redo().unwrap();
        assert_same(&state(&engine), &after, &format!("redo {context}"));
        assert_same(&state(&reopen(&engine, |_| {})), &after, &format!("reopened {context}"));
        for device in engine.project().devices.values() {
            let Some(c) = device.content.strip() else { continue };
            let Some(first) = madake_base::strip::members(engine.project(), device.id).first().map(|m| m.id) else { continue };
            let chart = terminal_chart_in_project(engine.project(), first).unwrap();
            let drawn = |key: &str| chart.rows.iter().any(|r| r.key == key);
            let wanted: std::collections::BTreeSet<_> = c
                .jumpers
                .iter()
                .filter(|j| !j.rejected && drawn(&j.from) && drawn(&j.to))
                .map(|j| {
                    let mut ends = [c.number_of(&j.from).to_string(), c.number_of(&j.to).to_string()];
                    ends.sort();
                    ends
                })
                .collect();
            let listed: std::collections::BTreeSet<_> = chart
                .jumpers
                .iter()
                .map(|(a, b)| {
                    let mut ends = [a.clone(), b.clone()];
                    ends.sort();
                    ends
                })
                .collect();
            assert_eq!(listed, wanted, "{context}");
        }
        states.push(after);
    }
    for expected in states.iter().rev().skip(1) {
        engine.undo().unwrap();
        assert_same(&state(&engine), expected, &format!("series {series}"));
    }
    accepted
}

/// 部品をネットラベルだけでつなぐ。`nets`は (ピン番号, ネット名)。
fn place_on_nets(engine: &mut Engine, sheet_id: SheetId, n: u32, part: serde_json::Value, nets: &[(&str, &str)]) {
    let mut part = part;
    part["kind"] = json!("symbol");
    part["id"] = json!(id(n));
    run(engine, Command::AddEntity { sheet_id, entity: serde_json::from_value(part).unwrap() });
    let inst = symbol(engine.project(), n).clone();
    let def = resolve_symbol(&inst.symbol_id).unwrap();
    let pins = madake_base::netlist::pin_positions(&inst, &def);
    for (i, (no, net)) in nets.iter().enumerate() {
        let at = pins.iter().find(|(p, _)| p == no).unwrap().1;
        let label = serde_json::from_value(json!({"kind": "net_label", "id": id(n * 100 + i as u32), "at": at, "name": net})).unwrap();
        run(engine, Command::AddEntity { sheet_id, entity: label });
    }
}

/// A jumper between two symbols of one strip carries current in the calculation, on one sheet and across sheets.
/// 1台の端子台の、別のシンボルへ渡るジャンパは、同じシートでもシートをまたいでも、計算で電流を流します。
#[test]
fn a_jumper_between_symbols_carries_current_in_the_calculation() {
    let Some(exe) = madake_base::ngspice::find_ngspice() else {
        eprintln!("ngspice未検出のためスキップ");
        return;
    };
    for across in [true, false] {
        let (mut engine, first, second) = split_strip();
        let mut far = "L2-1";
        let (mut lamp_sheet, mut to) = (second, "5");
        if !across {
            place(&mut engine, first, 3, "TB1", (100.0, 160.0), json!({"strip_poles": "9-12"}));
            (far, lamp_sheet, to) = ("L3-1", first, "9");
        }
        place_on_nets(&mut engine, first, 7, json!({"symbol_id": "battery", "at": {"x": 200.0, "y": 100.0}, "reference": "BT1", "value": "DC24V"}), &[("1", "L1-1"), ("2", "GND")]);
        place_on_nets(&mut engine, lamp_sheet, 8, json!({"symbol_id": "lamp", "at": {"x": 260.0, "y": 100.0}, "reference": "PL1", "attrs": {"current_a": "1"}}), &[("1", far), ("2", "GND")]);
        let amps = |engine: &Engine| {
            let r = madake_base::project_sim::simulate_project_with(&exe, engine.project(), None, &Default::default()).unwrap();
            r.components.iter().find(|c| c.reference == "PL1").and_then(|c| c.amps)
        };
        assert_eq!(amps(&engine), None, "across {across}: ジャンパの前は給電されない");
        let jumper = StripJumper { from: "1".into(), to: to.into(), ..Default::default() };
        let strip = device(&engine, 1);
        run(&mut engine, Command::SetStripJumpers { id: strip, jumpers: vec![jumper] });
        let got = amps(&engine).unwrap_or_default();
        assert!((got - 1.0).abs() < 0.01, "across {across}: {got}");
    }
}

/// The unconnected pin finding of a strip symbol names the terminals of the strip, not the pin numbers of the symbol.
/// 端子台の未接続のピンの指摘は、シンボルのピン番号ではなく、端子台の端子番号を挙げる。
#[test]
fn the_unconnected_pin_finding_names_the_terminals_of_the_strip() {
    let (mut engine, _, second) = split_strip();
    let entity = serde_json::from_value(json!({"kind": "symbol", "id": id(3), "symbol_id": "terminal_block_4p",
        "at": {"x": 200.0, "y": 60.0}, "reference": "TB1", "attrs": {"strip_poles": "9-12"}}))
    .unwrap();
    run(&mut engine, Command::AddEntity { sheet_id: second, entity });
    let messages: Vec<String> = madake_base::verify::verify_project(engine.project())
        .into_iter()
        .filter(|d| d.code == "erc.unconnected_pin")
        .map(|d| d.message.to_string())
        .collect();
    assert_eq!(messages, ["TB1: 未接続のピン: 9, 10, 11, 12"]);
}

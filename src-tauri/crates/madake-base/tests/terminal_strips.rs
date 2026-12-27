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
    assert_eq!(saved["format_version"], STRIP_FORMAT);
    assert_eq!(FORMAT_VERSION, STRIP_FORMAT);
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

/// Two symbols with the same reference whose terminal ranges overlap stay a duplicated reference.
/// 端子の範囲が重なる2つのシンボルに同じ参照記号を付けると、参照記号の重複として扱う。
#[test]
fn overlapping_ranges_are_not_one_strip() {
    let (mut engine, sheet_id) = engine();
    place(&mut engine, sheet_id, 1, "TB1", (100.0, 60.0), json!({}));
    let entity: Entity = serde_json::from_value(json!({"kind": "symbol", "id": id(2),
        "symbol_id": "terminal_block_4p", "at": {"x": 200.0, "y": 60.0}, "reference": "TB1"}))
    .unwrap();
    let result = engine.execute(Command::AddEntity { sheet_id, entity });
    if result.is_ok() {
        assert_ne!(device(&engine, 1), device(&engine, 2));
    }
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

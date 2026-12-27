//! 線番の書式: 要素の組み立て、番号を戻す単位、除外、重複の範囲、プロジェクトへの保存。

use madake_core::command::{Command, Engine};
use madake_core::model::{Entity, Project};
use madake_core::number_query::preview_numbering;
use madake_core::numbering_rule::NumberingRule;
use serde_json::{json, Value};
use uuid::Uuid;

fn id(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

fn run(engine: &mut Engine, command: Value) -> Result<(), String> {
    let command: Command = serde_json::from_value(command).unwrap();
    engine.execute(command).map(|_| ()).map_err(|e| e.to_string())
}

/// `count` 枚のシート。
fn sheets(count: usize) -> (Engine, Vec<Uuid>) {
    let mut engine = Engine::new(Project::new("t"));
    for n in 1..count {
        run(&mut engine, json!({"type": "add_sheet", "name": format!("S{}", n + 1), "size": "A3", "orientation": "Landscape"})).unwrap();
    }
    let ids = engine.project().sheets.iter().map(|s| s.id).collect();
    (engine, ids)
}

/// 高さ `y` の横向きの配線を足す (y が 20 と 30 はゾーンAの1列目)。
fn add_wire(engine: &mut Engine, sheet_id: Uuid, n: u128, y: f64) {
    let entity = json!({"kind": "wire", "id": id(n), "color": "black", "sq": 0.75,
        "points": [{"x": 20.0, "y": y}, {"x": 40.0, "y": y}]});
    run(engine, json!({"type": "add_entity", "sheet_id": sheet_id, "entity": entity})).unwrap();
}

fn number(engine: &Engine, n: u128) -> String {
    engine
        .project()
        .sheets
        .iter()
        .find_map(|s| match s.entities.get(&id(n)) {
            Some(Entity::Wire(w)) => Some(w.net.clone().unwrap_or_default()),
            _ => None,
        })
        .unwrap()
}

fn rule(format: Value, over: Value) -> Value {
    let mut rule = serde_json::to_value(NumberingRule::default()).unwrap();
    rule["format"] = format;
    for (k, v) in over.as_object().unwrap() {
        rule[k] = v.clone();
    }
    rule
}

fn set_rule(engine: &mut Engine, rule: Value) -> Result<(), String> {
    run(engine, json!({"type": "set_wire_numbering", "rule": rule}))
}

fn renumber(engine: &mut Engine) {
    run(engine, json!({"type": "renumber_wires", "mode": "append"})).unwrap();
}

fn counter(digits: u8) -> Value {
    json!({"type": "counter", "digits": digits})
}

fn sheet_and_line() -> Value {
    rule(json!([{"type": "sheet", "digits": 2}, {"type": "zone_row"}, counter(1)]), json!({"reset": "sheet"}))
}

/// Two sheets with one wire at the top and one lower on the first sheet and one wire on the second.
fn three_wires() -> Engine {
    let (mut engine, s) = sheets(2);
    add_wire(&mut engine, s[0], 1, 20.0);
    add_wire(&mut engine, s[0], 2, 30.0);
    add_wire(&mut engine, s[1], 3, 20.0);
    engine
}

fn numbers(engine: &Engine) -> Vec<String> {
    (1..=3).map(|n| number(engine, n)).collect()
}

/// A project starts with plain sequential numbers from 1.
/// 新しいプロジェクトの書式は、1から始まる連番です。
#[test]
fn a_new_project_numbers_sequentially_from_one() {
    let mut engine = three_wires();
    renumber(&mut engine);
    assert_eq!(numbers(&engine), ["1", "2", "3"]);
}

/// The sheet and line format writes the sheet number, the zone row and a counter that restarts on each sheet.
/// 「シートと行」の書式は、シート番号、行の記号、シートごとに戻る連番を並べます。
#[test]
fn sheet_and_line_restarts_the_counter_on_each_sheet() {
    let mut engine = three_wires();
    set_rule(&mut engine, sheet_and_line()).unwrap();
    renumber(&mut engine);
    assert_eq!(numbers(&engine), ["01A1", "01A2", "02A1"]);
}

/// Fixed text and a column element are written as given, and the counter is padded with zeros.
/// 固定の文字と列の要素はそのまま並び、連番は桁数まで0で埋めます。
#[test]
fn text_and_column_are_written_and_the_counter_is_padded() {
    let mut engine = three_wires();
    set_rule(&mut engine, rule(json!([{"type": "text", "text": "W"}, {"type": "zone_col"}, {"type": "text", "text": "-"}, counter(3)]), json!({}))).unwrap();
    renumber(&mut engine);
    assert_eq!(numbers(&engine), ["W1-001", "W1-002", "W1-003"]);
}

/// Numbering starts at the start number, advances by the step and jumps over excluded numbers and ranges.
/// 開始番号から増分ずつ進み、除外した番号と範囲は飛ばします。
#[test]
fn start_step_and_exclusions_are_applied() {
    let mut engine = three_wires();
    let exclude = json!([{"from": 13, "to": 13}, {"from": 15, "to": 99}]);
    set_rule(&mut engine, rule(json!([counter(1)]), json!({"start": 11, "step": 2, "exclude": exclude}))).unwrap();
    renumber(&mut engine);
    assert_eq!(numbers(&engine), ["11", "101", "103"]);
}

/// A start number given to a run is used instead of the start number of the format.
/// 採番で指定した開始番号は、書式の開始番号より優先します。
#[test]
fn a_run_can_override_the_start_number() {
    let mut engine = three_wires();
    run(&mut engine, json!({"type": "renumber_wires", "mode": "append", "start": 50})).unwrap();
    assert_eq!(numbers(&engine), ["50", "51", "52"]);
}

/// When duplicates are forbidden per sheet, two sheets may use the same number.
/// 重複の禁止をシートごとにすると、別のシートは同じ番号を使えます。
#[test]
fn per_sheet_uniqueness_lets_sheets_repeat_a_number() {
    let mut engine = three_wires();
    set_rule(&mut engine, rule(json!([counter(1)]), json!({"reset": "sheet", "unique_in": "sheet"}))).unwrap();
    renumber(&mut engine);
    assert_eq!(numbers(&engine), ["1", "2", "1"]);
    run(&mut engine, json!({"type": "set_wire_number", "anchors": [id(3)], "text": "2"})).unwrap();
    assert_eq!(numbers(&engine), ["1", "2", "2"]);
    assert!(run(&mut engine, json!({"type": "set_wire_number", "anchors": [id(2)], "text": "1"})).is_err());
}

/// With numbers unique in the project, restarting the counter on each sheet still gives no duplicate.
/// 重複の禁止がプロジェクト全体なら、シートごとに番号を戻しても同じ番号は付きません。
#[test]
fn project_uniqueness_holds_when_the_counter_restarts() {
    let mut engine = three_wires();
    set_rule(&mut engine, rule(json!([counter(1)]), json!({"reset": "sheet"}))).unwrap();
    renumber(&mut engine);
    assert_eq!(numbers(&engine), ["1", "2", "3"]);
}

/// Saving a format keeps the existing numbers, and undo restores the old format.
/// 書式を保存しても既存の線番は変わらず、元に戻すと前の書式になります。
#[test]
fn saving_a_format_keeps_numbers_and_can_be_undone() {
    let mut engine = three_wires();
    renumber(&mut engine);
    set_rule(&mut engine, sheet_and_line()).unwrap();
    assert_eq!(numbers(&engine), ["1", "2", "3"]);
    engine.undo().unwrap().unwrap();
    assert_eq!(engine.project().wire_numbering, NumberingRule::default());
    engine.redo().unwrap().unwrap();
    assert_eq!(serde_json::to_value(&engine.project().wire_numbering).unwrap(), sheet_and_line());
}

/// A format without exactly one counter, with a zero step or start, a wrong digit count, an empty text or a reversed range is refused.
/// 連番が1つでない、増分や開始番号が0、桁数が範囲外、文字が空、範囲が逆の書式は拒否します。
#[test]
fn invalid_formats_are_refused() {
    let (mut engine, _) = sheets(1);
    for bad in [
        rule(json!([{"type": "text", "text": "W"}]), json!({})),
        rule(json!([counter(1), counter(1)]), json!({})),
        rule(json!([counter(0)]), json!({})),
        rule(json!([counter(11)]), json!({})),
        rule(json!([counter(1), {"type": "text", "text": " "}]), json!({})),
        rule(json!([counter(1)]), json!({"step": 0})),
        rule(json!([counter(1)]), json!({"start": 0})),
        rule(json!([counter(1)]), json!({"exclude": [{"from": 9, "to": 3}]})),
    ] {
        assert!(set_rule(&mut engine, bad.clone()).is_err(), "{bad}");
    }
    assert_eq!(engine.project().wire_numbering, NumberingRule::default());
}

/// The preview lists up to five numbers in the order a run issues them, with the sheet and position, without changing the drawing.
/// プレビューは、採番で付く順に最大5件の番号をシートと位置と一緒に返し、図面は変えません。
#[test]
fn the_preview_shows_numbers_without_changing_the_drawing() {
    let engine = three_wires();
    let rule: NumberingRule = serde_json::from_value(sheet_and_line()).unwrap();
    let rows = preview_numbering(engine.project(), &rule);
    let shown: Vec<_> = rows.iter().map(|r| (r.sheet, r.zone.as_str(), r.number.as_str())).collect();
    assert_eq!(shown, [(1, "A1", "01A1"), (1, "A1", "01A2"), (2, "A1", "02A1")]);
    assert_eq!(numbers(&engine), ["", "", ""]);
}

/// Verification reports a number on two sheets as a duplicate only when numbers are unique in the project.
/// 2枚のシートの同じ線番は、重複の禁止がプロジェクト全体のときだけ検証のエラーになります。
#[test]
fn verification_follows_the_uniqueness_scope() {
    let mut engine = three_wires();
    set_rule(&mut engine, rule(json!([counter(1)]), json!({"reset": "sheet", "unique_in": "sheet"}))).unwrap();
    renumber(&mut engine);
    let duplicates = |engine: &Engine| {
        madake_core::verify::verify_project(engine.project()).iter().filter(|d| d.code == "wireno.duplicate_text").count()
    };
    assert_eq!(duplicates(&engine), 0);
    set_rule(&mut engine, rule(json!([counter(1)]), json!({}))).unwrap();
    assert_eq!(duplicates(&engine), 1);
}

/// A drawing saved by the previous file format opens with the sequential format and its numbers.
/// 1つ前のファイル形式の図面は、連番の書式で開き、線番は変わりません。
#[test]
fn a_drawing_of_the_previous_format_gets_the_sequential_rule() {
    let fixture = include_str!("../../madake-base/tests/fixtures/before-numbering-rule.mdkproj");
    let path = std::env::temp_dir().join(format!("madake-numbering-{}.mdkproj", Uuid::new_v4()));
    std::fs::write(&path, fixture).unwrap();
    let project = madake_core::io::load_project(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    assert_eq!(project.format_version, madake_core::numbering_rule::NUMBERING_RULE_FORMAT);
    assert_eq!(project.wire_numbering, NumberingRule::default());
    let texts: Vec<&str> = project.wire_numbers.values().map(|n| n.text.as_str()).collect();
    assert_eq!(texts, ["7"]);
}

/// With "every wire", the number is printed beside each wire of a net in SVG and DXF instead of once per sheet.
/// 図面への表示を「すべての配線」にすると、SVGとDXFは、ネットの配線ごとに線番を書きます。
#[test]
fn every_wire_prints_the_number_beside_each_wire() {
    let (mut engine, s) = sheets(1);
    add_wire(&mut engine, s[0], 1, 20.0);
    let entity = json!({"kind": "wire", "id": id(2), "color": "black", "sq": 0.75,
        "points": [{"x": 40.0, "y": 20.0}, {"x": 60.0, "y": 20.0}]});
    run(&mut engine, json!({"type": "add_entity", "sheet_id": s[0], "entity": entity})).unwrap();
    renumber(&mut engine);
    let printed = |engine: &Engine| {
        let sheet = engine.project().sheet(s[0]).unwrap();
        let defs = madake_core::symbol::sheet_symbol_defs(sheet);
        let svg = madake_core::svg::project_sheet_to_svg(engine.project(), s[0], &defs).unwrap();
        let (dxf, _) = madake_core::dxf::project_sheet_to_dxf(engine.project(), s[0], &defs).unwrap();
        let in_svg = svg.split("<text").filter(|t| t.contains("monospace") && t.contains(">1</text>")).count();
        (in_svg, dxf.matches("WIRENO").count())
    };
    let (once, dxf_once) = printed(&engine);
    set_rule(&mut engine, rule(json!([counter(1)]), json!({"show": "every_wire"}))).unwrap();
    let (each, dxf_each) = printed(&engine);
    assert_eq!((once, each), (1, 2));
    assert_eq!(dxf_each, dxf_once + 1);
}

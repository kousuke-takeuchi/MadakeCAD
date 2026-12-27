//! 電源・接地の名前を持つネット: 採番は番号を付けず、図面と帳票は番号の代わりに名前を書く。

use madake_core::command::{Command, Engine};
use madake_core::model::{Entity, Project, SheetId, Wire};
use madake_core::symbol::sheet_symbol_defs;
use madake_core::wire_number::WireNumberState;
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

fn state(engine: &Engine, n: u128) -> WireNumberState {
    engine.project().wire_numbers[&wire(engine, n).number.unwrap().id].state
}

fn renumber(engine: &mut Engine, mode: &str) {
    run(engine, json!({"type": "renumber_wires", "mode": mode}));
}

fn set_number(engine: &mut Engine, anchor: u128, text: &str, state: &str) {
    run(engine, json!({"type": "set_wire_number", "anchors": [id(anchor)], "text": text, "state": state,
        "allow_duplicate": true}));
}

/// シートの図面 (SVG) に書かれた、文字が`text`の線番の数。
fn drawn(engine: &Engine, sheet: SheetId, text: &str) -> usize {
    let s = engine.project().sheet(sheet).unwrap();
    let svg = madake_core::svg::project_sheet_to_svg(engine.project(), sheet, &sheet_symbol_defs(s)).unwrap();
    // 線番は等幅の書体で書く (図枠のゾーン番号は別の書体)
    let end = format!(">{text}</text>");
    svg.split("<text").filter(|part| part.contains("monospace") && part.contains(&end)).count()
}

/// シートのDXFの線番レイヤに書かれた、文字が`text`の数。
fn drawn_dxf(engine: &Engine, sheet: SheetId, text: &str) -> usize {
    let s = engine.project().sheet(sheet).unwrap();
    let (dxf, _) = madake_core::dxf::project_sheet_to_dxf(engine.project(), sheet, &sheet_symbol_defs(s)).unwrap();
    let lines: Vec<&str> = dxf.lines().map(str::trim_end).collect();
    let pairs: Vec<(&str, &str)> = lines.chunks(2).filter(|c| c.len() == 2).map(|c| (c[0].trim(), c[1])).collect();
    let mut count = 0;
    let mut layer = "";
    let mut entity = "";
    for (code, value) in pairs {
        match code {
            "0" => (entity, layer) = (value, ""),
            "8" => layer = value,
            "1" if entity == "TEXT" && layer.contains("WIRENO") && value == text => count += 1,
            _ => {}
        }
    }
    count
}

/// 名前 `name` のラベルが付いた配線1と、ラベルの無い配線2のある1枚の図面。
fn labelled(name: &str) -> (Engine, SheetId) {
    let (mut engine, s) = sheets(1);
    add_wire(&mut engine, s[0], 1, 20.0);
    add_wire(&mut engine, s[0], 2, 60.0);
    add_label(&mut engine, s[0], 101, 20.0, name);
    (engine, s[0])
}

/// A run in any mode gives no number to a net that a supply or ground label names, on one sheet or across sheets, while other nets are numbered.
/// 電源や接地の名前のラベルが付いたネットには、どの方式の採番でも番号を付けません (1枚でも複数シートでも)。ほかのネットには付けます。
#[test]
fn a_run_gives_no_number_to_a_supply_or_ground_net() {
    for name in [
        "P24", "N24", "PE", "FG", "GND", "0V", "24V", "+24V", "DC24V", "AC200V", "L1", "N", "V24", "p24", "gnd", "Ｐ２４",
        "２４Ｖ", "＋２４Ｖ",
    ] {
        for mode in ["append", "except_manual", "renumber"] {
            let (mut engine, s) = sheets(2);
            add_wire(&mut engine, s[0], 1, 20.0);
            add_wire(&mut engine, s[1], 2, 20.0);
            add_wire(&mut engine, s[0], 3, 60.0);
            add_label(&mut engine, s[0], 101, 20.0, name);
            add_label(&mut engine, s[1], 102, 20.0, name);
            renumber(&mut engine, mode);
            assert_eq!(numbers(&engine, &[1, 2, 3]), ["", "", "1"], "{name} {mode}");
        }
    }
}

/// A signal label that continues on another sheet is still numbered, also when it looks a little like a supply name.
/// 信号のラベルで別のシートへ続くネットには、電源の名前に似ていても、今までどおり番号を付けます。
#[test]
fn a_signal_label_across_sheets_is_still_numbered() {
    for name in ["X", "EMG", "P1", "N2", "PB1", "24VON", "RUN_P24", "S"] {
        let (mut engine, s) = sheets(2);
        add_wire(&mut engine, s[0], 1, 20.0);
        add_wire(&mut engine, s[1], 2, 20.0);
        add_label(&mut engine, s[0], 101, 20.0, name);
        add_label(&mut engine, s[1], 102, 20.0, name);
        renumber(&mut engine, "append");
        assert_eq!(numbers(&engine, &[1, 2]), ["1", "1"], "{name}");
    }
}

/// A net that carries a power rail symbol is a supply net whatever the name on the symbol.
/// 電源の印 (電源レール) が付いたネットは、印の名前が何であっても電源のネットとして、番号を付けません。
#[test]
fn a_power_mark_makes_a_supply_net() {
    let (mut engine, s) = sheets(2);
    for (n, sheet) in [(1, s[0]), (2, s[1])] {
        add_wire(&mut engine, sheet, n, 20.0);
        run(&mut engine, json!({"type": "add_entity", "sheet_id": sheet, "entity": {"kind": "symbol", "id": id(200 + n),
            "symbol_id": "power_rail", "at": {"x": 20.0, "y": 20.0}, "rotation": 0, "mirror": false,
            "reference": "", "value": "VBAT", "attrs": {}}}));
    }
    add_wire(&mut engine, s[0], 3, 60.0);
    renumber(&mut engine, "renumber");
    assert_eq!(numbers(&engine, &[1, 2, 3]), ["", "", "1"]);
    assert!(drawn(&engine, s[0], "VBAT") >= 1);
}

/// The drawing, the DXF file and the wire list print the supply name where other nets print the number, without storing a number.
/// 図面・DXF・配線表は、電源のネットには番号の代わりに名前を書きます。配線に番号は保存しません。
#[test]
fn drawings_and_reports_print_the_supply_name() {
    let (mut engine, sheet) = labelled("P24");
    renumber(&mut engine, "append");
    assert_eq!(drawn_dxf(&engine, sheet, "P24"), 1);
    assert_eq!(drawn(&engine, sheet, "P24"), 1);
    let shown = madake_core::number_table::shown(engine.project());
    let Entity::Wire(w) = &shown.sheets[0].entities[&id(1)] else { panic!() };
    assert_eq!(w.net.as_deref(), Some("P24"));
    let labels = madake_core::number_table::project_number_labels(engine.project(), &engine.project().sheets[0]);
    let supply = labels.iter().find(|l| l.number == "P24").unwrap();
    assert_eq!(supply.borrowing_wire_ids, vec![id(1)]);
    assert_eq!(numbers(&engine, &[1]), [""]);
}

/// A drawing with no wire number at all prints no supply name, so it looks as before until numbers are given.
/// 線番が1つも無い図面には電源の名前を書かず、番号を付けるまで今までと同じ見た目です。
#[test]
fn an_unnumbered_drawing_prints_no_supply_name() {
    let (mut engine, s) = sheets(1);
    add_wire(&mut engine, s[0], 1, 20.0);
    add_label(&mut engine, s[0], 101, 20.0, "P24");
    assert_eq!(drawn(&engine, s[0], "P24"), 0);
    assert_eq!(drawn_dxf(&engine, s[0], "P24"), 0);
}

/// A number a person typed on a supply net stays through every run and is printed instead of the name.
/// 電源のネットに人が入力した番号は、どの方式の採番でも残り、名前の代わりにその番号を書きます。
#[test]
fn a_typed_number_on_a_supply_net_stays_and_is_printed() {
    for mode in ["append", "except_manual", "renumber"] {
        let (mut engine, sheet) = labelled("P24");
        set_number(&mut engine, 1, "7", "manual");
        renumber(&mut engine, mode);
        assert_eq!(numbers(&engine, &[1]), ["7"], "{mode}");
        assert_eq!(drawn_dxf(&engine, sheet, "P24"), 0, "{mode}");
        assert_eq!(drawn_dxf(&engine, sheet, "7"), 1, "{mode}");
    }
}

/// A number that an older file carries on a supply net, issued automatically, also stays.
/// 古い図面の電源のネットに付いている自動の番号も、振り直しで残ります。
#[test]
fn an_automatic_number_already_on_a_supply_net_stays() {
    let (mut engine, _) = labelled("N24");
    set_number(&mut engine, 1, "55", "auto");
    renumber(&mut engine, "renumber");
    assert_eq!(numbers(&engine, &[1]), ["55"]);
}

/// The run "all" replaces typed numbers, including ones that are not digits, and never a fixed one.
/// 「すべて」の採番は、数字でないものも含めて手入力の番号を置き換え、確定の番号は変えません。
#[test]
fn renumber_all_replaces_typed_numbers_and_keeps_fixed_ones() {
    let (mut engine, s) = sheets(1);
    for (n, y) in [(1, 20.0), (2, 40.0), (3, 60.0), (4, 80.0)] {
        add_wire(&mut engine, s[0], n, y);
    }
    set_number(&mut engine, 1, "M-U", "manual");
    set_number(&mut engine, 2, "900", "manual");
    set_number(&mut engine, 3, "K9", "issued");
    renumber(&mut engine, "renumber");
    assert_eq!(numbers(&engine, &[1, 2, 3, 4]), ["1", "2", "K9", "3"]);
    assert_eq!(state(&engine, 1), WireNumberState::Auto);
    assert_eq!(state(&engine, 3), WireNumberState::Issued);
}

/// The run "all" turns every replaced number into an automatic one, also when the new number happens to equal the typed one; a number listed as kept stays manual, and one undo brings the states back.
/// 「すべて」の採番では、新しい番号がたまたま手入力の番号と同じでも、状態は「自動」になります。保持すると指定した番号は「手動」のままで、1回の「元に戻す」で状態も戻ります。
#[test]
fn renumber_all_makes_a_number_automatic_even_when_its_text_stays() {
    let (mut engine, s) = sheets(1);
    for (n, y) in [(1, 20.0), (2, 40.0), (3, 60.0)] {
        add_wire(&mut engine, s[0], n, y);
        set_number(&mut engine, n, &n.to_string(), "manual");
    }
    let command = json!({"type": "renumber_wires", "mode": "renumber", "fixed": ["3"]});
    engine.execute(serde_json::from_value(command).unwrap()).unwrap();
    assert_eq!(numbers(&engine, &[1, 2, 3]), ["1", "2", "3"]);
    assert_eq!([1, 2, 3].map(|n| state(&engine, n)), [WireNumberState::Auto, WireNumberState::Auto, WireNumberState::Manual]);
    engine.undo().unwrap();
    assert_eq!([1, 2, 3].map(|n| state(&engine, n)), [WireNumberState::Manual; 3]);
}

/// The run "all" also replaces a typed number on a labelled net that stays on one sheet.
/// 1枚で閉じるラベル付きのネットに手で入力した番号も、「すべて」の採番で置き換わります。
#[test]
fn renumber_all_replaces_a_typed_number_on_a_one_sheet_labelled_net() {
    let (mut engine, _) = labelled("EMG");
    set_number(&mut engine, 1, "M-U", "manual");
    renumber(&mut engine, "renumber");
    assert_eq!(numbers(&engine, &[1]), ["1"]);
}

/// A net with a signal label that stays on one sheet gets a number in every mode and scope, whether the whole project, its sheet or its wire is chosen.
/// 1枚で閉じる信号のラベル付きのネットには、どの方式でも、対象が図面全体・シート・選んだ配線のどれでも番号が付きます。
#[test]
fn a_one_sheet_signal_label_is_numbered_in_every_mode_and_scope() {
    for mode in ["append", "except_manual", "renumber"] {
        for scope in ["project", "sheet", "wires"] {
            let (mut engine, sheet) = labelled("EMG");
            let mut command = json!({"type": "renumber_wires", "mode": mode});
            match scope {
                "sheet" => command["sheet_id"] = json!(sheet),
                "wires" => command["wires"] = json!([id(1)]),
                _ => {}
            }
            run(&mut engine, command);
            assert_eq!(numbers(&engine, &[1]), ["1"], "{mode} {scope}");
            assert_eq!(drawn_dxf(&engine, sheet, "1"), 1, "{mode} {scope}");
            engine.undo().unwrap().unwrap();
            assert_eq!(numbers(&engine, &[1]), [""], "{mode} {scope}");
        }
    }
}

/// Numbering only what has no number leaves the numbers already on labelled nets as they are, in every state.
/// 未採番だけの採番では、ラベル付きのネットにすでにある番号は、どの状態でも変わりません。
#[test]
fn append_keeps_existing_numbers_on_labelled_nets() {
    for state in ["auto", "manual", "issued"] {
        let (mut engine, _) = labelled("EMG");
        set_number(&mut engine, 1, "77", state);
        let before = engine.project().wire_numbers[&wire(&engine, 1).number.unwrap().id].clone();
        renumber(&mut engine, "append");
        assert_eq!(numbers(&engine, &[1, 2]), ["77", "1"], "{state}");
        assert_eq!(engine.project().wire_numbers.get(&before.id), Some(&before), "{state}");
    }
}

/// A supply name is printed on every wire of its net, also behind a terminal jumper, so no wire is left with neither a number nor a name.
/// 電源の名前は、端子台のジャンパの先の配線にも書きます。番号も名前もない配線は残りません。
#[test]
fn the_supply_name_is_printed_behind_a_terminal_jumper() {
    let (mut engine, s) = sheets(1);
    let block: madake_core::model::SymbolInstance = serde_json::from_value(json!({"id": id(200), "symbol_id": "terminal_block_3p",
        "at": {"x": 100.0, "y": 50.0}, "rotation": 0, "mirror": false, "reference": "TB1", "value": "",
        "attrs": {"jumpers": "1-2"}}))
    .unwrap();
    let def = madake_core::symbol::resolve_symbol("terminal_block_3p").unwrap();
    let pins = madake_core::netlist::pin_positions(&block, &def);
    run(&mut engine, json!({"type": "add_entity", "sheet_id": s[0], "entity": Entity::Symbol(block)}));
    let mut left = Vec::new();
    for (n, pin) in [(1, "1"), (2, "2"), (3, "3")] {
        let at = pins.iter().filter(|(p, _)| p == pin).map(|(_, at)| *at).min_by(|a, b| a.x.total_cmp(&b.x)).unwrap();
        left.push(at);
        run(&mut engine, json!({"type": "add_entity", "sheet_id": s[0], "entity": {"kind": "wire", "id": id(n), "color": "red",
            "sq": 0.75, "points": [{"x": at.x - 20.0, "y": at.y}, {"x": at.x, "y": at.y}]}}));
    }
    run(&mut engine, json!({"type": "add_entity", "sheet_id": s[0], "entity": {"kind": "net_label", "id": id(101),
        "at": {"x": left[0].x - 20.0, "y": left[0].y}, "name": "P24", "rotation": 0}}));
    renumber(&mut engine, "append");
    assert_eq!(numbers(&engine, &[1, 2, 3]), ["", "", "1"]);
    let shown = madake_core::number_table::shown(engine.project());
    let text = |n: u128| match &shown.sheets[0].entities[&id(n)] {
        Entity::Wire(w) => w.net.clone().unwrap_or_default(),
        _ => panic!(),
    };
    assert_eq!([1, 2, 3].map(text), ["P24", "P24", "1"]);
    assert_eq!(drawn_dxf(&engine, s[0], "P24"), 2);
}

/// A label whose name comes from a power rail symbol on another sheet prints that name on its own sheet too.
/// 別のシートの電源の印と同じ名前のラベルが付いた配線にも、そのシートで名前を書きます。
#[test]
fn a_label_named_by_a_mark_on_another_sheet_prints_the_name() {
    let (mut engine, s) = sheets(2);
    add_wire(&mut engine, s[0], 1, 20.0);
    add_label(&mut engine, s[0], 101, 20.0, "VBAT");
    add_wire(&mut engine, s[0], 3, 60.0);
    add_wire(&mut engine, s[1], 2, 20.0);
    run(&mut engine, json!({"type": "add_entity", "sheet_id": s[1], "entity": {"kind": "symbol", "id": id(202),
        "symbol_id": "power_rail", "at": {"x": 20.0, "y": 20.0}, "rotation": 0, "mirror": false,
        "reference": "", "value": "VBAT", "attrs": {}}}));
    renumber(&mut engine, "append");
    assert_eq!(numbers(&engine, &[1, 2, 3]), ["", "", "1"]);
    assert_eq!((drawn_dxf(&engine, s[0], "VBAT"), drawn(&engine, s[0], "VBAT")), (1, 1));
}

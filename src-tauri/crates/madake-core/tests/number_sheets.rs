//! 線番の表: 同じ名前のラベルでシートをまたぐネット (プロジェクト全体で1つの番号) と、採番の方式、状態。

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

/// ラベル`X`でつながる2枚のシート (配線1と2、ラベル101と102) と、ラベルの無い配線 (1枚目の3、2枚目の4)。
fn joined() -> (Engine, SheetId, SheetId) {
    let (mut engine, s) = sheets(2);
    add_wire(&mut engine, s[0], 1, 20.0);
    add_wire(&mut engine, s[1], 2, 20.0);
    add_wire(&mut engine, s[0], 3, 60.0);
    add_wire(&mut engine, s[1], 4, 60.0);
    add_label(&mut engine, s[0], 101, 20.0, "X");
    add_label(&mut engine, s[1], 102, 20.0, "X");
    (engine, s[0], s[1])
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

/// 2枚のシートに別々の線番を付けてから、ラベルでつなぐ (配線1と2)。
fn joined_with(first: (&str, &str), second: (&str, &str)) -> (Engine, SheetId, SheetId) {
    let (mut engine, s) = sheets(2);
    add_wire(&mut engine, s[0], 1, 20.0);
    add_wire(&mut engine, s[1], 2, 20.0);
    set_number(&mut engine, 1, first.0, first.1);
    set_number(&mut engine, 2, second.0, second.1);
    add_label(&mut engine, s[0], 101, 20.0, "X");
    add_label(&mut engine, s[1], 102, 20.0, "X");
    (engine, s[0], s[1])
}

fn findings(engine: &Engine) -> Vec<(String, String)> {
    madake_core::verify::verify_project(engine.project())
        .into_iter()
        .filter(|d| d.code.starts_with("wireno."))
        .map(|d| (d.code, d.message.to_string()))
        .collect()
}

fn codes(engine: &Engine) -> Vec<String> {
    findings(engine).into_iter().map(|f| f.0).collect()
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

/// Appending numbers gives a net that continues on another sheet through a label one number on both sheets, printed once on each of them, and lists it once in the wire list.
/// ラベルで別のシートへ続くネットは、追い番で両方のシートに同じ1つの線番が付き、各シートに1回ずつ印字されます。
#[test]
fn a_net_over_two_sheets_gets_one_number_printed_once_per_sheet() {
    let (mut engine, s1, s2) = joined();
    add_wire(&mut engine, s2, 5, 20.0);
    renumber(&mut engine, "append");
    assert_eq!(numbers(&engine, &[1, 2, 5, 3, 4]), ["1", "1", "1", "2", "3"]);
    assert_eq!(wire(&engine, 1).number.unwrap().id, wire(&engine, 2).number.unwrap().id);
    assert_eq!((drawn(&engine, s1, "1"), drawn(&engine, s2, "1")), (1, 1));
    assert_eq!((drawn_dxf(&engine, s1, "1"), drawn_dxf(&engine, s2, "1")), (1, 1));
    assert!(codes(&engine).is_empty());
    engine.undo().unwrap().unwrap();
    assert_eq!(numbers(&engine, &[1, 2, 3, 4]), ["", "", "", ""]);
}

/// Renumbering the whole project gives a net that continues on two sheets one new number.
/// すべて振り直すと、2枚のシートにまたがるネットには新しい番号が1つだけ付きます。
#[test]
fn renumbering_all_gives_a_net_over_two_sheets_one_number() {
    let (mut engine, _, _) = joined();
    set_number(&mut engine, 1, "8", "manual");
    set_number(&mut engine, 3, "1", "manual");
    renumber(&mut engine, "renumber");
    assert_eq!(numbers(&engine, &[1, 2, 3, 4]), ["1", "1", "2", "3"]);
}

/// Numbering only one sheet also writes the number on the other sheet of a continuing net, avoids every number already used in the project, and matches its preview.
/// 1枚のシートだけを採番しても、別のシートへ続くネットにはそのシートにも同じ番号が付き、プロジェクトで使っている番号は避け、プレビューと一致します。
#[test]
fn numbering_one_sheet_covers_the_whole_net_and_matches_the_preview() {
    let (mut engine, s1, _) = joined();
    set_number(&mut engine, 4, "1", "manual");
    let preview = madake_core::wire_no::preview_renumber(
        engine.project(),
        Some(s1),
        madake_core::RenumberMode::Append,
        1,
        &Default::default(),
    );
    run(&mut engine, json!({"type": "renumber_wires", "sheet_id": s1, "mode": "append"}));
    assert_eq!(numbers(&engine, &[1, 2, 3, 4]), ["2", "2", "3", "1"]);
    let mut planned: Vec<(Uuid, String)> = preview.into_iter().map(|c| (c.wire_id, c.new)).collect();
    planned.sort();
    assert_eq!(planned, [(id(1), "2".to_string()), (id(2), "2".to_string()), (id(3), "3".to_string())]);
}

/// Two label stubs with the same name on one sheet print the number once on that sheet.
/// 1枚のシートの同じ名前のラベル2か所は1つのネットなので、そのシートに番号を1回だけ印字します。
#[test]
fn one_net_is_printed_once_on_a_sheet() {
    let (mut engine, _, s2) = joined();
    add_wire(&mut engine, s2, 6, 100.0);
    add_label(&mut engine, s2, 106, 100.0, "X");
    renumber(&mut engine, "append");
    assert_eq!(numbers(&engine, &[2, 6]), ["1", "1"]);
    assert_eq!(drawn(&engine, s2, "1"), 1);
}

/// Adding a label that joins two sheets with different typed numbers changes no number, and the check names both numbers and their sheets.
/// 違う番号を手で入力した2枚のシートをラベルでつないでも番号は変わらず、検証が両方の番号とシート名を知らせます。
#[test]
fn joining_two_numbers_changes_nothing_and_names_both() {
    let (mut engine, s1, s2) = joined_with(("5", "manual"), ("6", "manual"));
    assert_eq!(numbers(&engine, &[1, 2]), ["5", "6"]);
    let found = findings(&engine);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, "wireno.net_has_two");
    let first = engine.project().sheet(s1).unwrap().name.clone();
    assert!(found[0].1.contains(&format!("5 ({first})")) && found[0].1.contains("6 (S2)"), "{}", found[0].1);
    assert_eq!((drawn(&engine, s1, "5"), drawn(&engine, s2, "6"), drawn(&engine, s2, "5")), (1, 1, 0));
    for mode in ["append", "except_manual"] {
        add_wire(&mut engine, s2, 7, 100.0);
        renumber(&mut engine, mode);
        assert_eq!(numbers(&engine, &[1, 2]), ["5", "6"], "{mode}");
        engine.undo().unwrap();
        engine.undo().unwrap();
    }
}

/// An issued number is not replaced by append or except-manual numbering when another sheet of the net carries a different number.
/// ネットの別のシートに違う番号があっても、固定した番号と手入力の番号は、追い番でも手入力を除く振り直しでも変わりません。
#[test]
fn numbering_never_unifies_against_a_manual_or_issued_number() {
    let (mut engine, _, _) = joined_with(("5", "issued"), ("6", "manual"));
    for mode in ["append", "except_manual"] {
        renumber(&mut engine, mode);
        assert_eq!(numbers(&engine, &[1, 2]), ["5", "6"], "{mode}");
    }
}

/// When joining leaves two automatic numbers on one net, append numbering keeps the one issued first on every sheet, and undo restores both.
/// 自動の番号が2つあるネットは、追い番で先に発行した番号にそろい、元に戻すと2つの番号に戻ります。
#[test]
fn append_unifies_two_automatic_numbers() {
    let (mut engine, _, _) = joined_with(("9", "auto"), ("10", "auto"));
    renumber(&mut engine, "append");
    assert_eq!(numbers(&engine, &[1, 2]), ["9", "9"]);
    assert!(codes(&engine).is_empty());
    engine.undo().unwrap().unwrap();
    assert_eq!(numbers(&engine, &[1, 2]), ["9", "10"]);
}

/// A typed number wins over an automatic one when two sheets are joined, and append numbering replaces the automatic one.
/// ラベルでつないだ手入力の番号と自動の番号は手入力が勝ち、追い番で自動の番号が置き換わります。
#[test]
fn a_typed_number_wins_over_an_automatic_one() {
    let (mut engine, _, _) = joined_with(("3", "auto"), ("7", "manual"));
    renumber(&mut engine, "append");
    assert_eq!(numbers(&engine, &[1, 2]), ["7", "7"]);
}

/// Numbering except typed numbers replaces automatic numbers only, keeps typed and issued numbers, and gives no kept number to another net.
/// 手入力を除く振り直しは、自動の番号だけを振り直します。手入力と固定の番号は残り、ほかのネットには使いません。
#[test]
fn except_manual_replaces_only_automatic_numbers() {
    let (mut engine, s) = sheets(2);
    for n in 1..=3u128 {
        add_wire(&mut engine, s[0], n, 20.0 * n as f64);
    }
    add_wire(&mut engine, s[1], 4, 20.0);
    set_number(&mut engine, 1, "50", "auto");
    set_number(&mut engine, 2, "1", "manual");
    set_number(&mut engine, 3, "51", "auto");
    set_number(&mut engine, 4, "2", "issued");
    renumber(&mut engine, "except_manual");
    assert_eq!(numbers(&engine, &[1, 2, 3, 4]), ["3", "1", "4", "2"]);
    assert_eq!([1, 2, 3, 4].map(|n| state(&engine, n)), [
        WireNumberState::Auto,
        WireNumberState::Manual,
        WireNumberState::Auto,
        WireNumberState::Issued,
    ]);
    engine.undo().unwrap().unwrap();
    assert_eq!(numbers(&engine, &[1, 2, 3, 4]), ["50", "1", "51", "2"]);
}

/// The numbering modes can also be written as new, all and except_manual.
/// 採番の方式は、new (追い番)、all (すべて振り直し)、except_manual (手入力を除く) とも書けます。
#[test]
fn the_new_mode_names_are_accepted() {
    for (written, mode) in [
        ("new", madake_core::RenumberMode::Append),
        ("append", madake_core::RenumberMode::Append),
        ("all", madake_core::RenumberMode::Renumber),
        ("renumber", madake_core::RenumberMode::Renumber),
        ("except_manual", madake_core::RenumberMode::ExceptManual),
    ] {
        let parsed = command(json!({"type": "renumber_wires", "mode": written}));
        assert!(matches!(parsed, Command::RenumberWires { mode: m, .. } if m == mode), "{written}");
    }
}

/// A wire without its own number on another sheet of a net shows that number on the drawing, the netlist and the wire list, without the file storing anything new.
/// 自分の番号を持たない配線は、同じネットの別のシートの番号が図面、ネットリスト、配線表に出ます。配線のデータは変わりません。
#[test]
fn a_number_is_borrowed_from_another_sheet() {
    let (mut engine, s) = sheets(2);
    add_wire(&mut engine, s[0], 1, 20.0);
    add_label(&mut engine, s[0], 101, 20.0, "X");
    set_number(&mut engine, 1, "42", "manual");
    add_wire(&mut engine, s[1], 2, 20.0);
    add_label(&mut engine, s[1], 102, 20.0, "X");
    assert_eq!(numbers(&engine, &[1, 2]), ["42", ""]);
    assert_eq!(drawn(&engine, s[1], "42"), 1);
    assert_eq!(drawn_dxf(&engine, s[1], "42"), 1);
    let project = engine.project();
    let second = project.sheet(s[1]).unwrap();
    let nets = madake_core::device_function::named_netlist(project, second);
    assert_eq!(nets[0].wire_no.as_deref(), Some("42"));
    let labels = madake_core::number_table::project_number_labels(project, second);
    assert_eq!(labels.len(), 1);
    assert_eq!((labels[0].number.as_str(), labels[0].wire_ids.clone(), labels[0].borrowing_wire_ids.clone()), ("42", vec![id(2)], vec![id(2)]));
    let rows = madake_core::reports::wire_list_rows(project);
    assert!(!rows.is_empty() && rows.iter().all(|r| r.iter().any(|c| c == "42")), "{rows:?}");
    assert!(codes(&engine).is_empty());
}

/// A net that only shares a sheet's symbol with another net borrows nothing from a layout comparison copy.
/// 配置比較用の複製シートは、番号を貸すことも借りることもなく、プロジェクト全体の採番でも変わりません。
#[test]
fn comparison_sheets_neither_lend_nor_borrow_numbers() {
    let (mut engine, _, s2) = joined();
    let mut project = engine.project().clone();
    let first = project.sheets[0].id;
    project.sheet_mut(s2).unwrap().variant_of = Some(first);
    engine = Engine::new(project);
    set_number(&mut engine, 2, "42", "manual");
    assert_eq!(drawn(&engine, first, "42"), 0);
    renumber(&mut engine, "append");
    assert_eq!(numbers(&engine, &[2, 4]), ["42", ""]);
    // もとのシートのネットは、ラベルが付いていても採番する
    assert_eq!(numbers(&engine, &[1, 3]), ["1", "2"]);
}

/// Removing the label that joins two sheets leaves the number on both, reports it, and a new numbering run renumbers only the cut-off part.
/// シートをつなぐラベルを消すと番号は両方に残って報告され、追い番では切り離された側だけに新しい番号が付きます。
#[test]
fn a_split_across_sheets_keeps_the_first_part_and_renumbers_the_other() {
    for edit in ["delete", "rename"] {
        let (mut engine, _, s2) = joined();
        renumber(&mut engine, "append");
        assert_eq!(numbers(&engine, &[1, 2, 3, 4]), ["1", "1", "2", "3"]);
        match edit {
            "delete" => run(&mut engine, json!({"type": "delete_entities", "sheet_id": s2, "ids": [id(102)]})),
            _ => run(&mut engine, json!({"type": "update_entity", "sheet_id": s2, "entity": label_json(102, 20.0, "Y")})),
        }
        assert_eq!(numbers(&engine, &[1, 2]), ["1", "1"], "{edit}");
        assert!(codes(&engine).contains(&"wireno.shared_by_nets".to_string()), "{edit}");
        renumber(&mut engine, "append");
        assert_eq!(numbers(&engine, &[1, 2, 3, 4]), ["1", "4", "2", "3"], "{edit}");
        assert!(codes(&engine).is_empty(), "{edit}: {:?}", findings(&engine));
        engine.undo().unwrap().unwrap();
        engine.undo().unwrap().unwrap();
        assert!(codes(&engine).is_empty(), "{edit}");
    }
}

/// A typed number that is split by removing a label is never replaced by append numbering.
/// 手入力の番号は、ラベルを消してネットが分かれても、追い番では変わりません。
#[test]
fn a_split_typed_number_is_left_for_the_user() {
    let (mut engine, _, s2) = joined();
    set_number(&mut engine, 1, "7", "manual");
    run(&mut engine, json!({"type": "delete_entities", "sheet_id": s2, "ids": [id(102)]}));
    renumber(&mut engine, "append");
    assert_eq!(numbers(&engine, &[1, 2]), ["7", "7"]);
    assert_eq!(codes(&engine), ["wireno.shared_by_nets"]);
}

/// Removing a sheet keeps the number of the net on the remaining sheets, and undo brings the removed sheet back with the same number.
/// シートを削除しても残りのシートの番号は変わらず、元に戻すと削除したシートも同じ番号で戻ります。
#[test]
fn removing_a_sheet_keeps_the_number_on_the_others() {
    let (mut engine, _, s2) = joined();
    renumber(&mut engine, "append");
    run(&mut engine, json!({"type": "remove_sheet", "sheet_id": s2}));
    assert_eq!(numbers(&engine, &[1, 3]), ["1", "2"]);
    assert_eq!(engine.project().wire_numbers.len(), 2);
    engine.undo().unwrap().unwrap();
    assert_eq!(numbers(&engine, &[1, 2, 3, 4]), ["1", "1", "2", "3"]);
}

/// A duplicated sheet starts without wire numbers, shows the number of a net it continues, and takes new numbers for its other nets.
/// 複製したシートの配線には番号が無く、ラベルで続くネットは元の番号を表示し、ほかのネットは採番で新しい番号になります。
#[test]
fn a_duplicated_sheet_shows_the_continued_number() {
    let (mut engine, _, s2) = joined();
    renumber(&mut engine, "append");
    run(&mut engine, json!({"type": "duplicate_sheet", "sheet_id": s2}));
    let copy = engine.project().sheets[2].clone();
    assert_eq!(numbers(&engine, &[1, 2, 3, 4]), ["1", "1", "2", "3"]);
    assert_eq!(drawn(&engine, copy.id, "1"), 1);
    renumber(&mut engine, "append");
    let mut copied: Vec<String> = engine.project().sheets[2]
        .entities
        .values()
        .filter_map(|e| match e {
            Entity::Wire(w) => w.net.clone(),
            _ => None,
        })
        .collect();
    copied.sort();
    assert_eq!(copied, ["1", "4"]);
}

/// A wire added with the same number text on another sheet of a net points at the same number.
/// ネットの別のシートに同じ番号の文字を持つ配線を追加すると、同じ1つの番号になります。
#[test]
fn a_written_number_on_another_sheet_joins_the_same_entry() {
    let (mut engine, s1, s2) = joined();
    set_number(&mut engine, 1, "5", "manual");
    run(&mut engine, json!({"type": "delete_entities", "sheet_id": s2, "ids": [id(2)]}));
    run(&mut engine, json!({"type": "add_entity", "sheet_id": s2, "entity": wire_json(8, 20.0, Some("5"))}));
    assert_eq!(wire(&engine, 8).number.unwrap().id, wire(&engine, 1).number.unwrap().id);
    assert!(codes(&engine).is_empty());
    assert_eq!(drawn(&engine, s1, "5"), 1);
}

/// The state of chosen wire numbers can be changed together, each wire of the net follows, undo restores it, and an unknown id is refused.
/// 選んだ線番の状態をまとめて変えられます。ネットの配線すべてに反映し、元に戻せて、無いidは断ります。
#[test]
fn the_state_of_chosen_numbers_can_be_set() {
    let (mut engine, _, _) = joined();
    renumber(&mut engine, "append");
    let ids: Vec<Uuid> = [1, 3].map(|n| wire(&engine, n).number.unwrap().id).to_vec();
    run(&mut engine, json!({"type": "set_wire_number_state", "ids": ids, "state": "issued"}));
    assert_eq!([1, 2, 3, 4].map(|n| wire(&engine, n).net_fixed), [true, true, true, false]);
    renumber(&mut engine, "renumber");
    assert_eq!(numbers(&engine, &[1, 2, 3, 4]), ["1", "1", "2", "3"]);
    engine.undo().unwrap();
    assert_eq!(state(&engine, 2), WireNumberState::Auto);
    assert!(!wire(&engine, 2).net_fixed);
    let missing = command(json!({"type": "set_wire_number_state", "ids": [id(999)], "state": "manual"}));
    assert!(engine.execute(missing).is_err());
}

/// Undo takes back a numbering over two sheets in one step, and undo of adding a label takes the borrowed number away again.
/// 2枚のシートの採番は1回で元に戻り、ラベルの追加を元に戻すと、借りて表示した番号も消えます。
#[test]
fn undo_takes_back_numbering_and_joining_over_sheets() {
    let (mut engine, _, s2) = joined();
    renumber(&mut engine, "append");
    engine.undo().unwrap().unwrap();
    assert_eq!(numbers(&engine, &[1, 2, 3, 4]), ["", "", "", ""]);
    assert!(engine.project().wire_numbers.is_empty());

    run(&mut engine, json!({"type": "delete_entities", "sheet_id": s2, "ids": [id(102)]}));
    set_number(&mut engine, 1, "5", "manual");
    assert_eq!(drawn(&engine, s2, "5"), 0);
    add_label(&mut engine, s2, 102, 20.0, "X");
    assert_eq!(drawn(&engine, s2, "5"), 1);
    assert_eq!(wire(&engine, 2).net, None);
    engine.undo().unwrap().unwrap();
    assert_eq!(drawn(&engine, s2, "5"), 0);
}

/// A wire that arrives without a number, as from a paste, a macro or a drafted sheet, shows the number of the net it continues, and append numbering writes that number on it.
/// 貼り付け・回路マクロ・下書きのように線番なしで入る配線は、続くネットの番号を表示し、追い番の採番でその番号が配線に入ります。
#[test]
fn a_wire_that_arrives_without_a_number_shows_and_then_takes_the_number_of_its_net() {
    let (mut engine, _, s2) = joined();
    set_number(&mut engine, 1, "5", "manual");
    run(&mut engine, json!({"type": "delete_entities", "sheet_id": s2, "ids": [id(2)]}));
    add_wire(&mut engine, s2, 8, 20.0);
    assert_eq!(wire(&engine, 8).net, None);
    assert_eq!(drawn(&engine, s2, "5"), 1);
    renumber(&mut engine, "append");
    assert_eq!(wire(&engine, 8).number.unwrap().id, wire(&engine, 1).number.unwrap().id);
    assert_eq!(state(&engine, 8), WireNumberState::Manual);
}

/// A numbering run tells which numbers that were already there it changed, in every mode, and stays silent when it only added numbers.
/// 採番の結果は、どの方式でも、付いていた番号のうち変えたものを前後の番号で知らせます。番号を追加しただけなら何も知らせません。
#[test]
fn numbering_reports_the_numbers_it_changed() {
    let report = |engine: &mut Engine, value: Value| -> Vec<(String, String)> {
        let patch = engine.execute(command(value)).unwrap();
        patch.renumbered.into_iter().flat_map(|r| r.changed).map(|c| (c.old, c.new)).collect()
    };
    let pair = |old: &str, new: &str| (old.to_string(), new.to_string());
    let append = || json!({"type": "renumber_wires", "mode": "append"});
    let (mut engine, _, _) = joined_with(("9", "auto"), ("10", "auto"));
    assert_eq!(report(&mut engine, append()), [pair("10", "9")]);
    let (mut engine, _, s2) = joined();
    assert_eq!(report(&mut engine, append()), []);
    run(&mut engine, json!({"type": "delete_entities", "sheet_id": s2, "ids": [id(102)]}));
    assert_eq!(report(&mut engine, append()), [pair("1", "4")]);
    assert_eq!(report(&mut engine, append()), []);
    let all = json!({"type": "renumber_wires", "mode": "renumber", "start": 7});
    assert_eq!(report(&mut engine, all), [pair("1", "7"), pair("2", "8"), pair("3", "10"), pair("4", "9")]);
}

/// Numbering one sheet names the other sheets whose wires got a number because a net continues there.
/// 1枚のシートの採番は、ネットの続きとして番号を書いたほかのシートの名前を知らせます。
#[test]
fn numbering_one_sheet_names_the_other_sheets_it_wrote_on() {
    let (mut engine, s1, _) = joined();
    let numbering = |engine: &mut Engine| {
        let patch = engine.execute(command(json!({"type": "renumber_wires", "sheet_id": s1, "mode": "append"}))).unwrap();
        patch.renumbered.map(|r| r.other_sheets).unwrap_or_default()
    };
    assert_eq!(numbering(&mut engine), ["S2"]);
    assert!(numbering(&mut engine).is_empty());
    engine.undo().unwrap();
    let whole = engine.execute(command(json!({"type": "renumber_wires", "mode": "append"}))).unwrap();
    assert!(whole.renumbered.is_none());
}

/// Typing a new number on a wire that shows a number from another sheet changes that number everywhere it is written, also when the net carries a second number.
/// 別のシートの番号を表示している配線で番号を入力し直すと、ネットに別の番号があっても、表示していた番号の配線がすべて変わります。
#[test]
fn editing_a_number_shown_from_another_sheet_changes_that_number() {
    let (mut engine, s) = sheets(3);
    for (n, sheet) in s.iter().enumerate() {
        add_wire(&mut engine, *sheet, n as u128 + 1, 20.0);
    }
    set_number(&mut engine, 1, "5", "manual");
    set_number(&mut engine, 2, "6", "manual");
    for (n, sheet) in s.iter().enumerate() {
        add_label(&mut engine, *sheet, n as u128 + 101, 20.0, "X");
    }
    assert_eq!(drawn(&engine, s[2], "5"), 1);
    run(&mut engine, json!({"type": "set_wire_numbers", "sheet_id": s[2], "numbers": [{"wire_id": id(3), "number": "8"}]}));
    assert_eq!(numbers(&engine, &[1, 2, 3]), ["8", "6", "8"]);
    engine.undo().unwrap().unwrap();
    assert_eq!(numbers(&engine, &[1, 2, 3]), ["5", "6", ""]);
}

/// When all numbers are renumbered, a net with two fixed numbers or two names keeps the one that was issued first, not the one that sorts first as text.
/// すべて振り直すとき、固定した番号が2つあるネットの番号の無い配線には、文字の順ではなく先に発行した番号が付きます。
#[test]
fn renumbering_all_prefers_the_number_issued_first() {
    let (mut engine, s) = sheets(3);
    for (n, sheet) in s.iter().enumerate() {
        add_wire(&mut engine, *sheet, n as u128 + 1, 20.0);
    }
    set_number(&mut engine, 1, "9", "issued");
    set_number(&mut engine, 2, "10", "issued");
    for (n, sheet) in s.iter().enumerate() {
        add_label(&mut engine, *sheet, n as u128 + 101, 20.0, "X");
    }
    assert_eq!(drawn(&engine, s[2], "9"), 1);
    renumber(&mut engine, "renumber");
    assert_eq!(numbers(&engine, &[1, 2, 3]), ["9", "10", "9"]);
}

/// Numbering that starts at the largest possible start number gives every net its own number.
/// 開始番号に指定できる最大の値から採番しても、ネットごとに違う番号が付きます。
#[test]
fn numbering_from_the_largest_start_number_ends() {
    let (mut engine, _, _) = joined();
    run(&mut engine, json!({"type": "renumber_wires", "mode": "append", "start": u32::MAX}));
    assert_eq!(numbers(&engine, &[1, 2, 3, 4]), ["4294967295", "4294967295", "4294967296", "4294967297"]);
}

/// Deleting the sheet or the wire that carries a number leaves the number on the wires that showed it, in the same undo step.
/// 番号が書いてある配線やシートを削除しても、その番号を表示していた残りの配線には番号が残ります。1回で元に戻せます。
#[test]
fn deleting_the_wire_that_carries_a_number_keeps_it_on_the_wires_that_showed_it() {
    for sheet_too in [true, false] {
        let (mut engine, s) = sheets(3);
        for (n, sheet) in s.iter().enumerate() {
            add_wire(&mut engine, *sheet, n as u128 + 1, 20.0);
        }
        set_number(&mut engine, 1, "42", "issued");
        for (n, sheet) in s.iter().enumerate() {
            add_label(&mut engine, *sheet, n as u128 + 101, 20.0, "X");
        }
        assert_eq!((drawn(&engine, s[1], "42"), drawn(&engine, s[2], "42")), (1, 1));
        let before = serde_json::to_value(engine.project()).unwrap();
        run(&mut engine, match sheet_too {
            true => json!({"type": "remove_sheet", "sheet_id": s[0]}),
            false => json!({"type": "delete_entities", "sheet_id": s[0], "ids": [id(1), id(101)]}),
        });
        assert_eq!((drawn(&engine, s[1], "42"), drawn(&engine, s[2], "42")), (1, 1));
        assert_eq!(numbers(&engine, &[2, 3]), ["42", "42"]);
        assert_eq!(state(&engine, 2), WireNumberState::Issued);
        assert_eq!(engine.project().wire_numbers.len(), 1);
        assert!(codes(&engine).is_empty(), "{:?}", findings(&engine));
        let after = serde_json::to_value(engine.project()).unwrap();
        engine.undo().unwrap().unwrap();
        assert_eq!(serde_json::to_value(engine.project()).unwrap(), before);
        engine.redo().unwrap().unwrap();
        assert_eq!(serde_json::to_value(engine.project()).unwrap(), after);
    }
}

/// Deleting a wire writes nothing on the wires that show its number while another wire still carries it, and replacing the wire in one edit writes nothing either.
/// 同じ番号の配線がほかに残るときや、配線を1回の編集で引き直したときは、番号を表示しているだけの配線には何も書き込みません。
#[test]
fn a_shown_number_is_written_only_when_its_last_wire_goes() {
    let (mut engine, s1, s2) = joined();
    add_wire(&mut engine, s1, 5, 20.0);
    run(&mut engine, json!({"type": "delete_entities", "sheet_id": s2, "ids": [id(2)]}));
    set_number(&mut engine, 1, "42", "manual");
    add_wire(&mut engine, s2, 6, 20.0);
    run(&mut engine, json!({"type": "delete_entities", "sheet_id": s1, "ids": [id(5)]}));
    assert_eq!((numbers(&engine, &[1, 6]), drawn(&engine, s2, "42")), (vec!["42".to_string(), String::new()], 1));
    let mut moved = wire(&engine, 1).clone();
    moved.id = id(7);
    engine
        .execute_batch(
            vec![
                command(json!({"type": "delete_entities", "sheet_id": s1, "ids": [id(1)]})),
                Command::AddEntity { sheet_id: s1, entity: Entity::Wire(moved) },
            ],
            madake_core::command::EditOrigin::User,
        )
        .unwrap();
    assert_eq!((numbers(&engine, &[7, 6]), drawn(&engine, s2, "42")), (vec!["42".to_string(), String::new()], 1));
}

/// Removing a sheet that only links two others keeps the number that the other sheets show.
/// ほかの2枚をつなぐだけのシートを削除しても、残りのシートに表示している番号は消えません。
#[test]
fn removing_the_sheet_in_between_keeps_the_shown_number() {
    let (mut engine, s) = sheets(3);
    for n in 1..=3 {
        add_wire(&mut engine, s[n - 1], n as u128, 20.0);
    }
    set_number(&mut engine, 1, "42", "manual");
    for (n, sheet, name) in [(101, 0, "X"), (102, 1, "X"), (103, 1, "Y"), (104, 2, "Y")] {
        add_label(&mut engine, s[sheet], n, 20.0, name);
    }
    assert_eq!(drawn(&engine, s[2], "42"), 1);
    run(&mut engine, json!({"type": "remove_sheet", "sheet_id": s[1]}));
    assert_eq!(drawn(&engine, s[2], "42"), 1);
    assert_eq!(codes(&engine), ["wireno.shared_by_nets"]);
    engine.undo().unwrap().unwrap();
    assert_eq!(numbers(&engine, &[1, 2, 3]), ["42", "", ""]);
}

/// Opening a file of an older format names the sheets whose wires without a number now print the number of another sheet, and says nothing when there are none.
/// 古い形式のファイルを開くと、線番の無い配線にほかのシートの線番を印字するようになったシートを、番号とともに知らせます。無ければ何も知らせません。
#[test]
fn opening_an_older_file_names_the_sheets_that_print_borrowed_numbers() {
    let folder = std::env::temp_dir().join(format!("madake-notes-{}", Uuid::new_v4()));
    std::fs::create_dir(&folder).unwrap();
    let notes = |name: &str, number: Option<&str>| {
        let (engine, _, _) = joined();
        let mut file = serde_json::to_value(engine.project()).unwrap();
        file["format_version"] = json!(34);
        file["sheets"][0]["entities"][id(1).to_string()]["net"] = json!(number);
        let path = folder.join(name);
        std::fs::write(&path, file.to_string()).unwrap();
        let loaded = madake_core::io::load_project_with_notes(&path).unwrap();
        loaded.migration_notes.into_iter().map(|n| n.message.to_string()).collect::<Vec<_>>()
    };
    let found = notes("a.mdkproj", Some("42"));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("S2 (42)") && found[0].contains("保存していません"), "{}", found[0]);
    assert!(notes("b.mdkproj", None).is_empty());
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Searching for a wire number also finds the wires that show it from another wire or sheet.
/// 線番で検索すると、別の配線や別のシートの番号を表示している配線も見つかります。
#[test]
fn searching_finds_a_number_shown_from_another_sheet() {
    let (mut engine, s) = sheets(2);
    add_wire(&mut engine, s[0], 1, 20.0);
    set_number(&mut engine, 1, "42", "manual");
    add_wire(&mut engine, s[1], 2, 20.0);
    add_label(&mut engine, s[0], 101, 20.0, "X");
    add_label(&mut engine, s[1], 102, 20.0, "X");
    let hits = madake_core::search::search_project(engine.project(), "42", &[madake_core::search::SearchKind::WireNo]);
    assert_eq!(hits.iter().map(|h| (h.sheet_id, h.entity_id, h.text.as_str())).collect::<Vec<_>>(), [(s[0], id(1), "42"), (s[1], id(2), "42")]);
}

/// A connection made only by labels placed on two terminals is listed with the number of its net, not with the label name.
/// 端子に置いたラベルだけでつながる2つの端子は、電線リストにラベルの名前ではなくネットの線番が載ります。
#[test]
fn terminals_joined_only_by_labels_are_listed_with_the_number_of_the_net() {
    let (mut engine, s1, s2) = joined();
    for (n, sheet, x, y) in [(201, s1, 200.0, 20.0), (202, s2, 200.0, 20.0)] {
        run(&mut engine, json!({"type": "add_entity", "sheet_id": sheet, "entity": {"kind": "symbol", "id": id(n),
            "symbol_id": "resistor", "at": {"x": x - 7.5, "y": y}, "rotation": 0, "mirror": false, "reference": format!("R{n}"),
            "value": "", "attrs": {}}}));
        run(&mut engine, json!({"type": "add_entity", "sheet_id": sheet, "entity": {"kind": "net_label", "id": id(n + 10),
            "at": {"x": x, "y": y}, "name": "X", "rotation": 0}}));
    }
    let listed = |engine: &Engine| -> Vec<String> {
        let rows = madake_core::reports::wire_list_rows(engine.project());
        rows.into_iter().filter(|r| r[1] == "R201:2" && r[2] == "R202:2").map(|r| r[5].clone()).collect()
    };
    assert_eq!(listed(&engine), ["X"]);
    renumber(&mut engine, "append");
    assert_eq!(numbers(&engine, &[1, 2]), ["1", "1"]);
    assert_eq!(listed(&engine), ["1"]);
}

// ---- 自動で作った図面 ----

struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n
    }
}

const ROWS: usize = 3;

/// 行の部品の参照記号。左は抵抗、右は抵抗か端子台。
fn reference(row: usize, right: bool) -> String {
    format!("{}{row}", if right { "TB" } else { "R" })
}

/// `count`枚のシートと盤1枚。各シートの行は「抵抗の端子 (20, y) - 配線A - (60, y) - 配線B - 端子台の端子 (100, y)」。
/// 配線A・Bのidは `行*10+1`・`+2`、左端のラベルのidは `行*10+3` (行はシートをまたいだ通し番号)。
fn random_drawing(rng: &mut Rng, count: usize) -> Engine {
    let (mut engine, s) = sheets(count);
    let pin = |symbol: &str, right: bool| {
        let def = madake_core::symbol::resolve_symbol(symbol).unwrap();
        let ends = def.pins.iter().filter(|p| p.number.starts_with(if right { '2' } else { '1' }) || symbol != "resistor");
        let at = ends.map(|p| p.at).min_by(|a, b| (a.y, a.x).partial_cmp(&(b.y, b.x)).unwrap()).unwrap();
        (at.x, at.y)
    };
    let (left, block) = (pin("resistor", true), pin("terminal_block_2p", false));
    for (n, sheet) in s.iter().enumerate() {
        for r in 0..ROWS {
            let (row, y) = (n * ROWS + r, 40.0 + 60.0 * r as f64);
            for (right, symbol, x, pin) in [(false, "resistor", 20.0, left), (true, "terminal_block_2p", 100.0, block)] {
                run(&mut engine, json!({"type": "add_entity", "sheet_id": sheet, "entity": {"kind": "symbol",
                    "id": id((row * 10 + 5 + usize::from(right)) as u128), "symbol_id": symbol, "at": {"x": x - pin.0, "y": y - pin.1},
                    "rotation": 0, "mirror": false, "reference": reference(row, right), "value": "", "attrs": {}}}));
            }
            for part in 1..=2 {
                if rng.below(8) > 0 {
                    run(&mut engine, json!({"type": "add_entity", "sheet_id": sheet, "entity": part_json(row, part, y)}));
                }
            }
            if rng.below(3) > 0 {
                add_label(&mut engine, *sheet, (row * 10 + 3) as u128, y, ["X", "Y", "Z"][rng.below(3)]);
            }
        }
    }
    let panel = id(900_000);
    run(&mut engine, json!({"type": "add_sheet", "id": panel, "name": "P", "size": "A1", "orientation": "Landscape", "kind": "panel"}));
    for row in 0..count * ROWS {
        for right in [false, true] {
            run(&mut engine, json!({"type": "add_entity", "sheet_id": panel, "entity": {"kind": "footprint",
                "id": id((900_001 + row * 2 + usize::from(right)) as u128), "at": {"x": 20.0 + 20.0 * row as f64, "y": 50.0 + 50.0 * f64::from(u8::from(right))},
                "w": 10.0, "h": 10.0, "reference": reference(row, right)}}));
        }
    }
    engine
}

fn part_json(row: usize, part: usize, y: f64) -> Value {
    let x = 20.0 + 40.0 * (part - 1) as f64;
    json!({"kind": "wire", "id": id((row * 10 + part) as u128), "color": "red", "sq": 0.75,
        "points": [{"x": x, "y": y}, {"x": x + 40.0, "y": y}]})
}

/// 図面のネット (配線のある、行の部分ごと)。配線の位置とラベルの名前だけから求める。
fn oracle(project: &Project) -> Vec<Vec<(SheetId, Uuid)>> {
    let mut parts: Vec<(Option<String>, Vec<(SheetId, Uuid)>)> = Vec::new();
    for sheet in project.sheets.iter().filter(|s| s.kind != madake_core::model::SheetKind::Panel) {
        let mut rows: std::collections::BTreeMap<u64, [Option<Uuid>; 2]> = Default::default();
        let mut names: std::collections::BTreeMap<u64, String> = Default::default();
        for e in sheet.entities.values() {
            match e {
                Entity::Wire(w) => {
                    rows.entry(w.points[0].y as u64).or_default()[usize::from(w.points[0].x > 40.0)] = Some(w.id);
                }
                Entity::NetLabel(l) => {
                    rows.entry(l.at.y as u64).or_default();
                    names.insert(l.at.y as u64, l.name.clone());
                }
                _ => {}
            }
        }
        for (y, wires) in rows {
            let here = |w: Option<Uuid>| w.map(|w| (sheet.id, w)).into_iter().collect::<Vec<_>>();
            if wires[0].is_some() {
                parts.push((names.get(&y).cloned(), [here(wires[0]), here(wires[1])].concat()));
            } else {
                parts.push((names.get(&y).cloned(), Vec::new()));
                parts.push((None, here(wires[1])));
            }
        }
    }
    let mut nets: Vec<(Option<String>, Vec<(SheetId, Uuid)>)> = Vec::new();
    for (name, wires) in parts {
        match nets.iter_mut().find(|n| name.is_some() && n.0 == name) {
            Some(net) => net.1.extend(wires),
            None => nets.push((name, wires)),
        }
    }
    nets.into_iter().map(|n| n.1).filter(|w| !w.is_empty()).collect()
}

type Printed = std::collections::BTreeMap<(SheetId, Uuid), String>;

/// 画面に描く線番: 配線ごとの文字 (番号の無い配線は載らない)。
fn on_screen(project: &Project) -> Printed {
    let mut out = Printed::new();
    for sheet in &project.sheets {
        for label in madake_core::number_table::project_number_labels(project, sheet) {
            for wire in label.wire_ids.iter().chain(&label.borrowing_wire_ids) {
                let old = out.insert((sheet.id, *wire), label.number.clone());
                assert!(old.is_none_or(|old| old == label.number));
            }
        }
    }
    out
}

/// すべての出力が、画面と同じ番号を同じ配線に出しているか。
fn assert_outputs_agree(engine: &Engine, context: &str) {
    use std::collections::{BTreeMap, BTreeSet};
    let project = engine.project();
    let screen = on_screen(project);
    // 部品の参照記号 → その端子につながる配線の番号
    let mut expected: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut of_sheet: BTreeMap<SheetId, BTreeSet<String>> = BTreeMap::new();
    for sheet in &project.sheets {
        for e in sheet.entities.values() {
            let Entity::Wire(w) = e else { continue };
            let Some(number) = screen.get(&(sheet.id, w.id)) else { continue };
            of_sheet.entry(sheet.id).or_default().insert(number.clone());
            let (row_y, right) = (w.points[0].y, w.points[0].x > 40.0);
            for s in sheet.entities.values() {
                let Entity::Symbol(s) = s else { continue };
                if (s.at.y - row_y).abs() < 20.0 && (s.reference.starts_with("TB") == right) {
                    expected.entry(s.reference.clone()).or_default().insert(number.clone());
                }
            }
        }
    }
    let texts = |cell: &str| cell.split('/').map(str::to_string).filter(|t| !t.is_empty()).collect::<BTreeSet<_>>();
    // 印刷とDXF
    for sheet in project.sheets.iter().filter(|s| s.kind != madake_core::model::SheetKind::Panel) {
        let labels = madake_core::number_table::project_number_labels(project, sheet);
        for number in of_sheet.get(&sheet.id).into_iter().flatten() {
            let count = labels.iter().filter(|l| l.number == *number).count();
            assert_eq!(drawn(engine, sheet.id, number), count, "SVG {number}: {context}");
            assert_eq!(drawn_dxf(engine, sheet.id, number), count, "DXF {number}: {context}");
        }
        // AIと検証・シミュレーションが読むネットリスト
        for net in madake_core::device_function::named_netlist(project, sheet) {
            let on_net: BTreeSet<&String> = net.wire_ids.iter().filter_map(|w| screen.get(&(sheet.id, *w))).collect();
            assert_eq!(net.wire_no.is_some(), !on_net.is_empty(), "netlist: {context}");
            assert!(net.wire_no.iter().all(|n| on_net.contains(n)), "netlist: {context}");
        }
    }
    // 端子台チャートと盤内配線図
    for sheet in &project.sheets {
        for e in sheet.entities.values() {
            let Entity::Symbol(s) = e else { continue };
            if s.reference.starts_with("TB") {
                let chart = madake_core::terminal_chart::terminal_chart_in_project(project, s.id).unwrap();
                let found: BTreeSet<String> = chart.rows.iter().flat_map(|r| texts(&r.wire_no)).collect();
                let wanted = expected.get(&s.reference).cloned().unwrap_or_default();
                assert!(wanted.is_subset(&found), "chart {}: {found:?} {wanted:?} {context}", s.reference);
            }
        }
    }
    for device in madake_core::panel_wiring::panel_wiring(project) {
        let wanted = expected.get(&device.reference).cloned().unwrap_or_default();
        let found: BTreeSet<String> = device.rows.iter().flat_map(|r| texts(&r.wire_no)).collect();
        if !device.rows.is_empty() {
            assert!(wanted.is_subset(&found), "panel {}: {found:?} {wanted:?} {context}", device.reference);
        }
    }
    // 電線リスト: 行の番号は、両端の部品につながる配線の番号
    for row in madake_core::reports::wire_list_rows(project) {
        let ends: Vec<&str> = [&row[1], &row[2]].iter().filter_map(|t| t.split([':', '.']).next()).collect();
        let near: BTreeSet<String> = ends.iter().filter_map(|r| expected.get(*r)).flatten().cloned().collect();
        let known = ends.iter().any(|r| r.starts_with('R') || r.starts_with("TB"));
        if known && !near.is_empty() {
            assert!(!texts(&row[5]).is_disjoint(&near), "wire list {row:?} {near:?} {context}");
        }
    }
    // 相互参照表: 図面に出ている番号がすべて載り、ほかの番号は載らない
    let listed: BTreeSet<String> = madake_core::xref::xref_table_rows(project)
        .iter()
        .flat_map(|r| r[1].split(", ").map(str::to_string).collect::<Vec<_>>())
        .filter(|t| !t.is_empty())
        .collect();
    let all: BTreeSet<String> = screen.values().cloned().collect();
    assert!(listed.is_subset(&all), "xref {listed:?} {all:?} {context}");
    // 検証: 2種類の番号があるネットと、2つのネットにある番号
    let nets = oracle(project);
    let wire_text = |key: &(SheetId, Uuid)| match &project.sheet(key.0).unwrap().entities[&key.1] {
        Entity::Wire(w) => w.net.clone(),
        _ => None,
    };
    let written: Vec<BTreeSet<String>> = nets.iter().map(|n| n.iter().filter_map(wire_text).collect()).collect();
    let found = codes(engine);
    let two = written.iter().filter(|t| t.len() > 1).count();
    assert_eq!(found.iter().filter(|c| *c == "wireno.net_has_two").count(), two, "{found:?} {context}");
    let repeated = written.iter().flatten().filter(|t| written.iter().filter(|w| w.contains(*t)).count() > 1);
    let reported = found.iter().filter(|c| *c == "wireno.shared_by_nets" || *c == "wireno.duplicate_text").count();
    // 1つの番号が分かれたことと、別の番号に同じ文字があることは、それぞれ知らせる
    let repeated = repeated.collect::<BTreeSet<_>>().len();
    assert!((repeated..=2 * repeated).contains(&reported), "{found:?} {context}");
}

/// Over many generated edits of drawings whose nets run over several sheets, the screen, the drawing, DXF, the netlist, the wire list, the terminal charts, the panel wiring and the check always agree on the number of each wire, and an edit changes no number of a net it does not touch.
/// 複数のシートにまたがるネットを持つ図面を自動で編集し続けても、画面、図面、DXF、ネットリスト、電線リスト、端子台チャート、盤内配線図、検証の線番は常に一致し、編集していないネットの番号は変わりません。
#[test]
fn every_output_shows_the_same_number_and_untouched_nets_keep_theirs() {
    let mut rng = Rng(0x2545_F491_4F6C_DD1D);
    let mut renumbered = 0;
    for series in 0..8 {
        let mut engine = random_drawing(&mut rng, 4);
        let start = serde_json::to_value(engine.project()).unwrap();
        let depth = engine.undo_depth();
        assert_outputs_agree(&engine, "start");
        for step in 0..20 {
            let before = engine.project().clone();
            let printed = on_screen(&before);
            let nets = oracle(&before);
            let wires: Vec<(SheetId, Uuid)> = nets.iter().flatten().copied().collect();
            let schematic: Vec<SheetId> =
                before.sheets.iter().filter(|s| s.kind != madake_core::model::SheetKind::Panel).map(|s| s.id).collect();
            let sheet = schematic[rng.below(schematic.len())];
            let Some(&anchor) = (!wires.is_empty()).then(|| &wires[rng.below(wires.len())]) else { break };
            let text = ["1", "2", "7", "P24", ""][rng.below(5)];
            let state = ["auto", "manual", "issued"][rng.below(3)];
            let mode = ["append", "except_manual", "renumber"][rng.below(3)];
            let labels: Vec<Value> = before.sheet(sheet).unwrap().entities.values()
                .filter(|e| matches!(e, Entity::NetLabel(_)))
                .map(|e| serde_json::to_value(e).unwrap())
                .collect();
            let kind = rng.below(14);
            let value = match kind {
                0..=2 => json!({"type": "set_wire_number", "anchors": [anchor.1], "text": text,
                    "state": if text.is_empty() { "manual" } else { state }, "allow_duplicate": true, "change_issued": true}),
                3..=4 => json!({"type": "set_wire_numbers", "sheet_id": anchor.0, "numbers": [{"wire_id": anchor.1, "number": text}]}),
                5 if !before.wire_numbers.is_empty() => json!({"type": "set_wire_number_state",
                    "ids": [before.wire_numbers.keys().nth(rng.below(before.wire_numbers.len()))], "state": state}),
                6..=8 => json!({"type": "renumber_wires", "mode": mode, "sheet_id": (rng.below(2) == 0).then_some(sheet)}),
                9 => json!({"type": "delete_entities", "sheet_id": anchor.0, "ids": [anchor.1]}),
                10 if !labels.is_empty() => {
                    let mut label = labels[rng.below(labels.len())].clone();
                    label["name"] = json!(["X", "Y", "Z"][rng.below(3)]);
                    json!({"type": "update_entity", "sheet_id": sheet, "entity": label})
                }
                11 if !labels.is_empty() => json!({"type": "delete_entities", "sheet_id": sheet, "ids": [labels[0]["id"]]}),
                12 if schematic.len() > 2 => json!({"type": "remove_sheet", "sheet_id": sheet}),
                _ => json!({"type": "move_sheet", "sheet_id": sheet, "index": rng.below(before.sheets.len())}),
            };
            let context = format!("series {series} step {step}: {value}");
            engine.execute(command(value)).unwrap_or_else(|e| panic!("{e}: {context}"));
            let after = engine.project().clone();
            let now = on_screen(&after);
            let here = |k: &(SheetId, Uuid)| after.sheet(k.0).is_some_and(|s| s.entities.contains_key(&k.1));
            let entry = |k: &(SheetId, Uuid)| match &before.sheet(k.0).unwrap().entities[&k.1] {
                Entity::Wire(w) => w.number.map(|r| (before.wire_numbers[&r.id].state, r.id)),
                _ => None,
            };
            for net in &nets {
                let numbers: std::collections::BTreeSet<Uuid> = net.iter().filter_map(entry).map(|e| e.1).collect();
                let shared = |id: &Uuid| nets.iter().filter(|n| n.iter().filter_map(entry).any(|e| e.1 == *id)).count() > 1;
                for key in net.iter().filter(|k| here(k)) {
                    let own = entry(key);
                    let same = match kind {
                        // 指定したネットのほかは変わらない
                        0..=4 => !net.contains(&anchor),
                        // 書いてある番号は変わらない
                        5 | 9 | 13 => kind != 5 || own.is_some(),
                        6..=8 => {
                            renumbered += 1;
                            let state = own.map(|o| o.0);
                            match mode {
                                "append" => own.is_some_and(|o| {
                                    o.0 != WireNumberState::Auto || numbers.len() == 1 && !shared(&o.1)
                                }),
                                "except_manual" => state.is_some_and(|s| s != WireNumberState::Auto),
                                _ => state == Some(WireNumberState::Issued),
                            }
                        }
                        // ラベルの編集は、書いてある番号を変えない
                        10 | 11 => own.is_some(),
                        // シートの削除は、残りのシートの番号を変えない
                        _ => true,
                    };
                    // 番号を書いた配線が残っていて、つながりだけが切れた配線は、その番号を表示しなくなる
                    let lent = |w: &(SheetId, Uuid)| {
                        *w != anchor && matches!(entry(w), Some(o) if Some(&before.wire_numbers[&o.1].text) == printed.get(key))
                    };
                    let cut = kind == 9 && own.is_none() && net.iter().any(lent);
                    if same && !cut && printed.contains_key(key) {
                        assert_eq!(now.get(key), printed.get(key), "{key:?} {context}");
                    }
                }
            }
            assert_outputs_agree(&engine, &context);
        }
        let end = serde_json::to_value(engine.project()).unwrap();
        while engine.undo_depth() > depth {
            engine.undo().unwrap().unwrap();
        }
        assert_eq!(serde_json::to_value(engine.project()).unwrap(), start, "series {series}");
        while engine.can_redo() {
            engine.redo().unwrap().unwrap();
        }
        assert_eq!(serde_json::to_value(engine.project()).unwrap(), end, "series {series}");
        let mut opened = Engine::new(Project::new("other"));
        opened.replace_project(serde_json::from_value(end).unwrap());
        assert_eq!(on_screen(opened.project()), on_screen(engine.project()), "series {series}");
    }
    assert!(renumbered > 100, "{renumbered}");
}

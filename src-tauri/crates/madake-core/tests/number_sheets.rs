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
        .map(|d| (d.code, d.message))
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
    // 1枚に閉じたラベル付きのネットには、今までどおり番号を付けない
    assert_eq!(numbers(&engine, &[1, 3]), ["", "1"]);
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

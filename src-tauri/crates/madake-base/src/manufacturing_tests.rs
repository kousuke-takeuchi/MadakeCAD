use uuid::Uuid;

use super::*;
use crate::cable::test_support::{core, insert, pin_end, run_cable, wire};
use crate::connection_data::{EndKind, EndTreatment, TerminationRule};
use crate::geometry::Point;
use crate::model::*;

fn resistor(reference: &str, x: f64, y: f64) -> Entity {
    Entity::Symbol(SymbolInstance {
        device: None,
        function: None,
        id: Uuid::new_v4(),
        symbol_id: "resistor".into(),
        at: Point::new(x, y),
        rotation: 0,
        mirror: false,
        reference: reference.into(),
        value: String::new(),
        attrs: Default::default(),
    })
}

fn wired(points: &[(f64, f64)], change: impl FnOnce(&mut Wire)) -> Entity {
    let mut w = wire(points);
    change(&mut w);
    Entity::Wire(w)
}

fn label(name: &str, x: f64, y: f64) -> Entity {
    Entity::NetLabel(NetLabel { id: Uuid::new_v4(), at: Point::new(x, y), name: name.into(), rotation: 0, attrs: Default::default() })
}

fn boundary(name: &str, from: (f64, f64), to: (f64, f64)) -> Entity {
    let points = [(from.0, from.1), (to.0, from.1), (to.0, to.1), (from.0, to.1)];
    Entity::Harness(Harness {
        id: Uuid::new_v4(),
        points: points.iter().map(|&(x, y)| Point::new(x, y)).collect(),
        name: name.into(),
        note: String::new(),
    })
}

fn project(sheets: Vec<Vec<Entity>>) -> Project {
    let mut p = Project::new("t");
    while p.sheets.len() < sheets.len() {
        p.sheets.push(Sheet::new("2", PaperSize::A3, Orientation::Landscape));
    }
    for (i, entities) in sheets.into_iter().enumerate() {
        for e in entities {
            insert(&mut p.sheets[i], e);
        }
    }
    p
}

/// 行`y`に`left`と`right`の抵抗を置き、向かい合う端子を1本の配線でつないだもの。
fn pair(left: &str, right: &str, y: f64, change: impl FnOnce(&mut Wire)) -> Vec<Entity> {
    vec![resistor(left, 20.0, y), resistor(right, 60.0, y), wired(&[(27.5, y), (52.5, y)], change)]
}

fn column<'a>(table: &'a ManufacturingTable, name: &str) -> Vec<&'a str> {
    let i = table.columns.iter().position(|c| *c == name).unwrap_or_else(|| panic!("列がない: {name}"));
    table.rows.iter().map(|r| r[i].as_str()).collect()
}

fn ferrules(p: &mut Project) {
    p.termination_rules = vec![TerminationRule {
        treatment: EndTreatment { kind: EndKind::Ferrule, part_no: "F-1".into(), strip_mm: None },
        ..Default::default()
    }];
}

/// A row of the wire cut list carries the part number, size, Japanese colour name, length and both terminations of one connection.
/// 電線切断リストの1行は、接続1件の電線品番、線径、日本語の線色名、長さ、両端の端末処理を持つ。
#[test]
fn a_cut_row_has_part_size_colour_length_and_both_terminations() {
    let mut p = project(vec![pair("R1", "R2", 50.0, |w| {
        w.color = "red".into();
        w.sq = 0.75;
        w.part_no = Some("IV-0.75".into());
        w.length_m = Some(1.5);
        w.net = Some("101".into());
    })]);
    ferrules(&mut p);
    let t = wire_cut_list(&p);
    assert_eq!(t.columns, WIRE_CUT_COLUMNS);
    assert_eq!(t.rows, vec![vec![
        "101", "R1:2", "R2:1", "IV-0.75", "赤", "0.75", "1.5", "棒端子 F-1", "棒端子 F-1", &p.sheets[0].name,
    ]]);
    assert!(t.notes.is_empty(), "{:?}", t.notes);
}

/// A connection without a length leaves the length blank, never 0, and the list says how many are missing.
/// 長さのない接続は長さを空欄にし (0は書かない)、未入力の件数を示す。
#[test]
fn a_missing_length_stays_blank_and_is_counted() {
    let mut entities = pair("R1", "R2", 50.0, |_| {});
    entities.extend(pair("R3", "R4", 70.0, |w| w.length_m = Some(0.0)));
    entities.extend(pair("R5", "R6", 90.0, |w| w.length_m = Some(2.0)));
    let t = wire_cut_list(&project(vec![entities]));
    assert_eq!(column(&t, "長さm"), ["", "", "2"]);
    assert_eq!(t.notes, ["長さ未入力: 2件"]);
}

/// Cable cores and terminal strip jumpers are not cut as single wires, so the cut list leaves them out.
/// ケーブルの芯と端子台の渡りは単独の電線として切断しないので、電線切断リストに出さない。
#[test]
fn the_cut_list_leaves_out_cable_cores_and_jumpers() {
    let (r1, r2) = (resistor("R1", 20.0, 50.0), resistor("R2", 60.0, 50.0));
    let cable = run_cable("W1", 0.5, vec![core("1", "red", pin_end(r1.id(), "2"), pin_end(r2.id(), "1"))]);
    let mut tb = resistor("TB1", 100.0, 100.0);
    if let Entity::Symbol(s) = &mut tb {
        s.symbol_id = "terminal_block_2p".into();
        s.attrs.insert("jumpers".into(), "1-2".into());
    }
    let t = wire_cut_list(&project(vec![vec![r1, r2, cable, tb]]));
    assert!(t.rows.is_empty(), "{:?}", t.rows);
    assert!(t.notes.is_empty(), "{:?}", t.notes);
}

/// A drawn wire that a cable definition line turns into a cable core is not cut as a single wire, while a wire outside the cable is.
/// ケーブルの定義線で芯に割り当てた配線は、単独の電線として切断しないので電線切断リストに出さない。ケーブルの外の配線は出す。
#[test]
fn the_cut_list_leaves_out_wires_assigned_to_a_cable() {
    let text = include_str!("../../../../manual/samples/04-motor-starter.mdkproj");
    let p: Project = serde_json::from_str(text).unwrap();
    let t = wire_cut_list(&p);
    let ends: Vec<String> = t.rows.iter().map(|r| format!("{}-{}", r[1], r[2])).collect();
    for core in ["PE2:1-X1:4", "M1:U-X1:1", "M1:V-X1:2", "M1:W-X1:3"] {
        assert!(!ends.iter().any(|e| e == core), "{core}: {ends:?}");
    }
    assert!(ends.iter().any(|e| e.contains("K1:2")), "{ends:?}");
}

/// Wires on two sheets joined by a net label are one wire to cut, not one per sheet.
/// 2枚のシートの配線がネットラベルでつながる接続は、シートごとではなく1本の電線として出す。
#[test]
fn a_connection_across_sheets_is_one_wire() {
    let p = project(vec![
        vec![resistor("R1", 20.0, 50.0), wired(&[(27.5, 50.0), (40.0, 50.0)], |_| {}), label("IN1", 40.0, 50.0)],
        vec![resistor("R2", 60.0, 50.0), wired(&[(40.0, 50.0), (52.5, 50.0)], |_| {}), label("IN1", 40.0, 50.0)],
    ]);
    let t = wire_cut_list(&p);
    assert_eq!(column(&t, "From"), ["R1:2"]);
    assert_eq!(column(&t, "To"), ["R2:1"]);
}

/// A wire of a supply or ground net shows the net name in place of a number, and a wire with neither stays blank.
/// 電源や接地のネットの配線は線番の代わりにネット名を書き、どちらもない配線は空欄にする。
#[test]
fn supply_names_stand_in_for_numbers() {
    let mut entities = pair("R1", "R2", 50.0, |_| {});
    entities.push(label("P24", 40.0, 50.0));
    entities.extend(pair("R3", "R4", 70.0, |_| {}));
    let t = wire_cut_list(&project(vec![entities]));
    assert_eq!(column(&t, "線番"), ["P24", ""]);
}

/// Rows are sorted by wire number as numbers (2 before 10), and rows without a number come last.
/// 行は線番の番号の順に並び (2は10より前)、線番のない行は最後になる。
#[test]
fn cut_rows_are_sorted_by_wire_number() {
    let mut entities = pair("R1", "R2", 30.0, |_| {});
    entities.extend(pair("R3", "R4", 50.0, |w| w.net = Some("10".into())));
    entities.extend(pair("R5", "R6", 70.0, |w| w.net = Some("2".into())));
    let t = wire_cut_list(&project(vec![entities]));
    assert_eq!(column(&t, "線番"), ["2", "10", ""]);
}

/// The sheets made to compare panel layouts are copies and do not add wires to the manufacturing outputs.
/// 配置比較用の複製シートの配線は、製造用の帳票に重ねて出ない。
#[test]
fn check_variant_sheets_are_left_out() {
    let mut p = project(vec![pair("R1", "R2", 50.0, |_| {})]);
    crate::cable::test_support::add_layout_copy(&mut p, 0);
    assert_eq!(wire_cut_list(&p).rows.len(), 1);
    assert_eq!(mark_tube_data(&p).rows.len(), 2);
}

/// A wire that makes no connection (a loose end) is not listed, and the list says how many there are.
/// 接続になっていない配線 (片端が空いた配線) は行にせず、その本数を示す。
#[test]
fn a_loose_wire_is_counted_not_listed() {
    let mut entities = pair("R1", "R2", 50.0, |w| w.length_m = Some(1.0));
    entities.push(wired(&[(100.0, 100.0), (120.0, 100.0)], |_| {}));
    let t = wire_cut_list(&project(vec![entities]));
    assert_eq!(t.rows.len(), 1);
    assert_eq!(t.notes, ["接続になっていない配線: 1本 (この表に含みません)"]);
}

/// The harness table lists the connections of each harness with ends, length and terminations, in natural order of the harness names (H2 before H10).
/// ハーネス表は、ハーネスごとの接続の両端、長さ、端末処理を、ハーネス名の番号の順 (H2はH10より前) で出す。
#[test]
fn the_harness_table_lists_connections_by_harness() {
    let mut entities = pair("R1", "R2", 50.0, |w| w.length_m = Some(1.0));
    entities.push(boundary("H10", (25.0, 45.0), (55.0, 55.0)));
    entities.extend(pair("R3", "R4", 70.0, |_| {}));
    entities.push(boundary("H2", (25.0, 65.0), (55.0, 75.0)));
    let mut p = project(vec![entities]);
    ferrules(&mut p);
    let t = harness_table(&p);
    assert_eq!(t.columns, HARNESS_COLUMNS);
    assert_eq!(column(&t, "ハーネス"), ["H2", "H10"]);
    assert_eq!(column(&t, "From"), ["R3:2", "R1:2"]);
    assert_eq!(column(&t, "To"), ["R4:1", "R2:1"]);
    assert_eq!(column(&t, "長さm"), ["", "1"]);
    assert_eq!(column(&t, "To端末処理"), ["棒端子 F-1", "棒端子 F-1"]);
    assert_eq!(t.notes, ["長さ未入力: 1件"]);
}

/// Boundaries with the same name, also on different sheets, are one harness.
/// 同じ名前の囲みは、別のシートにあっても1つのハーネスとしてまとめる。
#[test]
fn harnesses_with_one_name_are_one_group() {
    let sheet = |left: &str, right: &str, name: &str| {
        let mut e = pair(left, right, 50.0, |w| w.length_m = Some(1.0));
        e.push(boundary(name, (25.0, 45.0), (55.0, 55.0)));
        e
    };
    let p = project(vec![sheet("R1", "R2", "H1"), sheet("R3", "R4", "H0"), sheet("R5", "R6", "H1")]);
    let t = harness_table(&p);
    assert_eq!(column(&t, "ハーネス"), ["H0", "H1", "H1"]);
    assert_eq!(column(&t, "From"), ["R3:2", "R1:2", "R5:2"]);
}

/// Connections outside every harness are not listed in the harness table, and their number is shown.
/// どのハーネスにも入らない接続はハーネス表に出さず、その件数を示す。
#[test]
fn connections_in_no_harness_are_counted() {
    let mut entities = pair("R1", "R2", 50.0, |w| w.length_m = Some(1.0));
    entities.push(boundary("H1", (25.0, 45.0), (55.0, 55.0)));
    entities.extend(pair("R3", "R4", 70.0, |_| {}));
    let t = harness_table(&project(vec![entities]));
    assert_eq!(t.rows.len(), 1);
    assert_eq!(t.notes, ["ハーネスに入っていない接続: 1件 (この表に含みません)"]);
}

/// A cable reference is not a harness: a core is listed in the harness table only when a harness boundary encloses its drawn wire.
/// ケーブルの参照記号はハーネスではない。芯は、描いた配線が囲みに入るときだけハーネス表に出る。
#[test]
fn a_cable_reference_is_not_a_harness() {
    let (r1, r2) = (resistor("R1", 20.0, 50.0), resistor("R2", 60.0, 50.0));
    let cable = run_cable("W1", 0.5, vec![core("1", "red", pin_end(r1.id(), "2"), pin_end(r2.id(), "1"))]);
    let bare = harness_table(&project(vec![vec![r1, r2, cable]]));
    assert!(bare.rows.is_empty(), "{:?}", bare.rows);

    let drawn = wire(&[(27.5, 50.0), (52.5, 50.0)]);
    let definition = Entity::Cable(Cable {
        id: Uuid::new_v4(),
        reference: "W1".into(),
        part_no: String::new(),
        core_count: 1,
        sq: 0.5,
        points: vec![Point::new(40.0, 40.0), Point::new(40.0, 60.0)],
        cores: vec![CableCore { core: "1".into(), color: "red".into(), wire: Some(drawn.id), end_a: None, end_b: None, sq: None }],
        shield: None,
        length_m: None,
        run: Vec::new(),
        device: None,
    });
    let mut entities = vec![resistor("R1", 20.0, 50.0), resistor("R2", 60.0, 50.0), Entity::Wire(drawn), definition];
    entities.push(boundary("H1", (25.0, 45.0), (55.0, 55.0)));
    let t = harness_table(&project(vec![entities]));
    assert_eq!(column(&t, "ハーネス"), ["H1"]);
    assert_eq!(column(&t, "ケーブル芯"), ["W1/1"]);
}

/// The mark tube data has one row for each end of a connection, with the wire number, the terminal, the far end and a quantity of 1.
/// マークチューブデータは接続の端ごとに1行で、線番、端子、行き先、個数1を持つ。
#[test]
fn mark_tubes_have_one_row_per_connection_end() {
    let p = project(vec![pair("R1", "R2", 50.0, |w| {
        w.net = Some("101".into());
        w.color = "blue".into();
    })]);
    let t = mark_tube_data(&p);
    assert_eq!(t.columns, MARK_TUBE_COLUMNS);
    let sheet = p.sheets[0].name.as_str();
    assert_eq!(t.rows, vec![
        vec!["101", "R1:2", "R2:1", sheet, "青", "0.3", "", "1"],
        vec!["101", "R2:1", "R1:2", sheet, "青", "0.3", "", "1"],
    ]);
    assert!(t.notes.is_empty());
}

/// Both ends of a cable core get a mark tube row with the core name, and a jumper gets none.
/// ケーブルの芯の両端はケーブル芯の名前付きでマークチューブの行になり、渡りは行にならない。
#[test]
fn mark_tubes_cover_cores_but_not_jumpers() {
    let (r1, r2) = (resistor("R1", 20.0, 50.0), resistor("R2", 60.0, 50.0));
    let cable = run_cable("W1", 0.5, vec![core("1", "red", pin_end(r1.id(), "2"), pin_end(r2.id(), "1"))]);
    let mut tb = resistor("TB1", 100.0, 100.0);
    if let Entity::Symbol(s) = &mut tb {
        s.symbol_id = "terminal_block_2p".into();
        s.attrs.insert("jumpers".into(), "1-2".into());
    }
    let t = mark_tube_data(&project(vec![vec![r1, r2, cable, tb]]));
    assert_eq!(column(&t, "端子"), ["R1:2", "R2:1"]);
    assert_eq!(column(&t, "ケーブル芯"), ["W1/1", "W1/1"]);
    assert_eq!(t.notes, ["線番なし: 2件"]);
}

/// The CSV writes the notes after the rows, and protects a value that a spreadsheet would run as a formula while keeping +24V as typed.
/// CSVは行の後ろに注記を書き、表計算ソフトが数式として実行する値を無効にし、+24Vはそのまま書く。
#[test]
fn the_csv_protects_formulas_and_ends_with_the_notes() {
    let mut entities = pair("R1", "R2", 30.0, |w| w.net = Some("=1+1".into()));
    entities.extend(pair("R3", "R4", 50.0, |w| w.net = Some("+24V".into())));
    let csv = wire_cut_list(&project(vec![entities])).csv();
    let lines: Vec<&str> = csv.lines().collect();
    assert_eq!(lines[0], "線番,From,To,電線品番,線色,線径sq,長さm,From端末処理,To端末処理,シート");
    assert!(lines[1].starts_with("+24V,R3:2,"), "{csv}");
    assert!(lines[2].starts_with("'=1+1,R1:2,"), "{csv}");
    assert_eq!(lines[3], "長さ未入力: 2件,,,,,,,,,");
    assert_eq!(lines.len(), 4);
}

/// A drawing without connections gives the three outputs with headings only.
/// 接続のない図面では、3つの帳票は見出しだけになる。
#[test]
fn an_empty_drawing_gives_headings_only() {
    let p = Project::new("t");
    for t in [harness_table(&p), mark_tube_data(&p), wire_cut_list(&p)] {
        assert!(t.rows.is_empty() && t.notes.is_empty());
        assert_eq!(t.csv().lines().count(), 1);
    }
}

/// A connection whose wires run through two harnesses is one row naming both, so its length is not counted twice.
/// 配線が2つのハーネスを通る接続は、両方の名前を並べた1行にする (長さを2回数えない)。
#[test]
fn a_connection_through_two_harnesses_is_one_row() {
    let p = project(vec![vec![
        resistor("R1", 20.0, 50.0),
        resistor("R2", 60.0, 50.0),
        wired(&[(27.5, 50.0), (40.0, 50.0)], |_| {}),
        wired(&[(40.0, 50.0), (52.5, 50.0)], |_| {}),
        boundary("H2", (25.0, 45.0), (40.0, 55.0)),
        boundary("H1", (40.0, 45.0), (55.0, 55.0)),
    ]]);
    assert_eq!(column(&harness_table(&p), "ハーネス"), ["H1, H2"]);
}

/// A wire inside a harness that makes no connection is counted in the harness table's notes.
/// ハーネスの中の接続になっていない配線は、ハーネス表の注記で本数を示す。
#[test]
fn a_loose_wire_inside_a_harness_is_counted() {
    let p = project(vec![vec![wired(&[(30.0, 50.0), (40.0, 50.0)], |_| {}), boundary("H1", (25.0, 45.0), (55.0, 55.0))]]);
    assert_eq!(harness_table(&p).notes, ["ハーネス内の接続になっていない配線: 1本 (この表に含みません)"]);
}

/// A wire inside a harness counts for every connection that runs through it, also when a branch shares it with another connection.
/// ハーネスの中の配線を通る接続は、分岐で配線を共有する接続も含めて、すべてハーネス表に出る。
#[test]
fn every_connection_through_a_harness_wire_is_listed() {
    let p = project(vec![vec![
        resistor("R1", 20.0, 50.0),
        resistor("R2", 80.0, 50.0),
        resistor("R3", 80.0, 70.0),
        wired(&[(27.5, 50.0), (50.0, 50.0)], |w| w.length_m = Some(1.0)),
        wired(&[(50.0, 50.0), (72.5, 50.0)], |_| {}),
        wired(&[(50.0, 50.0), (50.0, 70.0), (72.5, 70.0)], |_| {}),
        boundary("H1", (49.0, 45.0), (75.0, 55.0)),
    ]]);
    let t = harness_table(&p);
    assert_eq!(column(&t, "From"), ["R1:2", "R2:1"]);
    assert_eq!(column(&t, "To"), ["R2:1", "R3:1"]);
    assert_eq!(t.notes, ["長さ未入力: 2件"]);
}

/// A connection in a harness without a name is listed last as (名前なし), not counted as being outside every harness.
/// 名前のないハーネスの接続は「(名前なし)」として最後に出し、ハーネスに入っていない接続には数えない。
#[test]
fn a_harness_without_a_name_is_visible() {
    let mut entities = pair("R1", "R2", 50.0, |w| w.length_m = Some(1.0));
    entities.push(boundary(" ", (25.0, 45.0), (55.0, 55.0)));
    entities.extend(pair("R3", "R4", 70.0, |w| w.length_m = Some(1.0)));
    entities.push(boundary("H1", (25.0, 65.0), (55.0, 75.0)));
    let t = harness_table(&project(vec![entities]));
    assert_eq!(column(&t, "ハーネス"), ["H1", "(名前なし)"]);
    assert!(t.notes.is_empty(), "{:?}", t.notes);
}

/// A wire that only crosses a harness boundary, with a part of it outside, does not belong to the harness, and nested boundaries give the inner name.
/// ハーネスの囲みを横切るだけで一部が外に出る配線はハーネスに入らず、入れ子の囲みでは内側の名前になる。
#[test]
fn a_crossing_wire_is_outside_and_the_inner_boundary_wins() {
    let mut entities = pair("R1", "R2", 50.0, |w| w.length_m = Some(1.0));
    entities.push(boundary("H1", (35.0, 45.0), (45.0, 55.0)));
    entities.extend(pair("R3", "R4", 70.0, |w| w.length_m = Some(1.0)));
    entities.push(boundary("OUT", (10.0, 60.0), (70.0, 80.0)));
    entities.push(boundary("IN", (25.0, 65.0), (55.0, 75.0)));
    let t = harness_table(&project(vec![entities]));
    assert_eq!(column(&t, "ハーネス"), ["IN"]);
    assert_eq!(t.notes, ["ハーネスに入っていない接続: 1件 (この表に含みません)"]);
}

/// A cable core without a wire of its own takes the wire number of its net, also from a wire on another sheet.
/// 配線のないケーブルの芯のマークチューブには、同じネットの線番を書く (別のシートの配線の線番も使う)。
#[test]
fn a_cable_core_takes_the_wire_number_of_its_net() {
    let (r1, r2) = (resistor("R1", 20.0, 50.0), resistor("R2", 60.0, 50.0));
    let cable = run_cable("W1", 0.5, vec![core("1", "red", pin_end(r1.id(), "2"), pin_end(r2.id(), "1"))]);
    let p = project(vec![
        vec![r1, r2, cable, label("IN1", 52.5, 50.0)],
        vec![resistor("R3", 60.0, 50.0), wired(&[(40.0, 50.0), (52.5, 50.0)], |w| w.net = Some("101".into())), label("IN1", 40.0, 50.0)],
    ]);
    let t = mark_tube_data(&p);
    assert_eq!(column(&t, "線番"), ["101"; 4]);
    assert_eq!(column(&t, "ケーブル芯"), ["W1/1", "W1/1", "", ""]);
    assert!(t.notes.is_empty(), "{:?}", t.notes);
}

/// A second wire between the same two terminals is a wire to cut and mark too, with its own length and the termination of the rules.
/// 同じ2つの端子をつなぐ2本目の配線も、切断とマークチューブの行になる。長さはその配線のもの、端末処理はルールのもの。
#[test]
fn a_parallel_wire_has_its_own_rows() {
    let mut entities = pair("R1", "R2", 50.0, |w| {
        w.net = Some("5".into());
        w.length_m = Some(1.0);
    });
    entities.push(wired(&[(27.5, 50.0), (27.5, 60.0), (52.5, 60.0), (52.5, 50.0)], |w| w.length_m = Some(1.2)));
    entities.push(boundary("H1", (25.0, 45.0), (55.0, 65.0)));
    let mut p = project(vec![entities]);
    ferrules(&mut p);
    let cut = wire_cut_list(&p);
    assert_eq!(column(&cut, "線番"), ["5", "5"]);
    assert_eq!(column(&cut, "長さm"), ["1", "1.2"]);
    assert_eq!(column(&cut, "To端末処理"), ["棒端子 F-1", "棒端子 F-1"]);
    let tubes = mark_tube_data(&p);
    assert_eq!(column(&tubes, "端子"), ["R1:2", "R1:2", "R2:1", "R2:1"]);
    let harness = harness_table(&p);
    assert_eq!(column(&harness, "長さm"), ["1", "1.2"]);
    for t in [cut, tubes, harness] {
        assert!(t.notes.is_empty(), "{:?}", t.notes);
    }
}

/// The length of a wire that two connections share is printed once, for the connection that uses all of it; the other one needs a length recorded on the connection.
/// 2つの接続が共有する配線の長さは、配線全体を使う接続の行に1回だけ書く。もう一方の接続には、接続に記録した長さを書く。
#[test]
fn the_length_of_a_shared_wire_is_printed_once() {
    use crate::connection_data::{end_ref, ConnectionData, ConnectionDataEntry, ConnectionKey};
    let (r1, r2, r3) = (resistor("R1", 20.0, 50.0), resistor("R2", 80.0, 50.0), resistor("R3", 80.0, 70.0));
    let key = ConnectionKey { a: end_ref(r2.id(), "1", None, None), b: end_ref(r3.id(), "1", None, None) };
    let mut p = project(vec![vec![
        r1,
        r2,
        r3,
        wired(&[(27.5, 50.0), (72.5, 50.0)], |w| w.length_m = Some(9.0)),
        wired(&[(50.0, 50.0), (50.0, 70.0), (72.5, 70.0)], |w| w.length_m = Some(8.0)),
        Entity::Junction(Junction { id: Uuid::new_v4(), at: Point::new(50.0, 50.0) }),
    ]]);
    p.connection_data = vec![ConnectionDataEntry { key, data: ConnectionData { length_m: Some(2.5), ..Default::default() } }];
    crate::connection_data::normalize(&mut p);
    let t = wire_cut_list(&p);
    assert_eq!(column(&t, "To"), ["R2:1", "R3:1"]);
    assert_eq!(column(&t, "長さm"), ["9", "2.5"]);
    p.connection_data.clear();
    assert_eq!(column(&wire_cut_list(&p), "長さm"), ["9", ""]);
}

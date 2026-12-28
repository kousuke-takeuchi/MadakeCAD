//! 機能シートの下書きの、上向き・下向きのピンの札と、端子台・コネクタの接点のテスト。元の図は、この中で組み立てる作り物。
use super::look_tests::{open, pin_pt, request, unit_of, wires_of};
use super::*;
use crate::draft_check::check_sheet;
use crate::route::RouteOptions;
use madake_base::command::{Command, Engine};
use uuid::Uuid;

// ---- the source drawings, built in code

fn part(reference: &str, symbol_id: &str, rotation: u16, x: f64) -> SymbolInstance {
    SymbolInstance {
        device: None,
        function: None,
        id: Uuid::new_v4(),
        symbol_id: symbol_id.into(),
        at: Point::new(x, 100.0),
        rotation,
        mirror: false,
        reference: reference.into(),
        value: "SAMPLE-1".into(),
        attrs: BTreeMap::new(),
    }
}

fn box_part(reference: &str, pins: usize, x: f64) -> SymbolInstance {
    let rows: Vec<String> = (1..=pins).map(|n| format!(r#"{{"no":"{n}"}}"#)).collect();
    let Entity::Symbol(mut s) = madake_base::block::test_block(reference, "", x, 100.0, &format!(r#"{{"left":[{}]}}"#, rows.join(","))) else { unreachable!() };
    s.attrs.remove(block::BLOCK_SIZE_ATTR);
    s
}

/// A source drawing: a net label stands on every listed pin, so pins with the same label are one net.
fn drawing(parts: Vec<SymbolInstance>, nets: &[(&str, &[(&str, &str)])]) -> Project {
    let mut project = Project::new("vertical");
    let mut placed = Sheet::new("placed", PaperSize::A3, Orientation::Landscape);
    placed.entities.extend(parts.iter().map(|p| (p.id, Entity::Symbol(p.clone()))));
    let defs = sheet_symbol_defs(&placed);
    let index = DefIndex::new(&defs);
    for (name, pins) in nets {
        for (reference, key) in pins.iter() {
            let inst = parts.iter().find(|p| p.reference == *reference).expect("the part is listed");
            let def = index.get(inst).expect("the part has a definition");
            let at = pin_positions(inst, &def).into_iter().find(|(k, _)| k == key).expect("the pin exists").1;
            let label = NetLabel { id: Uuid::new_v4(), at, name: name.to_string(), rotation: 0, attrs: BTreeMap::new() };
            project.sheets[0].entities.insert(label.id, Entity::NetLabel(label));
        }
    }
    for p in parts {
        project.sheets[0].entities.insert(p.id, Entity::Symbol(p));
    }
    project
}

/// A three-pole breaker whose six pins (5 mm apart, three up and three down) all go to the box B.
fn breaker_source(rotation: u16) -> Project {
    drawing(
        vec![part("CB1", "breaker_3p", rotation, 60.0), box_part("B", 6, 160.0)],
        &[
            ("LINE-A", &[("CB1", "1"), ("B", "1")]),
            ("LINE-B", &[("CB1", "3"), ("B", "3")]),
            ("LINE-C", &[("CB1", "5"), ("B", "5")]),
            ("LOAD-A", &[("CB1", "2"), ("B", "2")]),
            ("LOAD-B", &[("CB1", "4"), ("B", "4")]),
            ("LOAD-C", &[("CB1", "6"), ("B", "6")]),
        ],
    )
}

/// A strip X1 between the boxes A and B: N1, N2 and N3 go to its terminals 1, 2 and 3; N1 and N2 also to B.
pub(super) fn strip_source(symbol_id: &str, rotation: u16, jumpers: &str) -> Project {
    let mut strip = part("X1", symbol_id, rotation, 160.0);
    if !jumpers.is_empty() {
        strip.attrs.insert("jumpers".into(), jumpers.into());
    }
    drawing(
        vec![box_part("A", 3, 60.0), strip, box_part("B", 3, 260.0)],
        &[
            ("N1", &[("A", "1"), ("X1", "1"), ("B", "1")]),
            ("N2", &[("A", "2"), ("X1", "2"), ("B", "2")]),
            ("N3", &[("A", "3"), ("X1", "3")]),
        ],
    )
}

/// Adds a connector contact (connector `reference`, pole `pole`) that stands alone at `x`.
pub(super) fn add_contact(project: &mut Project, reference: &str, pole: &str, x: f64) {
    let mut contact = part(reference, "connector_contact", 0, x);
    contact.value = pole.into();
    project.sheets[0].entities.insert(contact.id, Entity::Symbol(contact));
}

// ---- helpers

fn ask(columns: &[&[&str]], power: &[&str], ground: &[&str]) -> DraftRequest {
    let mut r = request(columns);
    r.power_nets = power.iter().map(|n| n.to_string()).collect();
    r.ground_nets = Some(ground.iter().map(|n| n.to_string()).collect());
    r
}

fn drafted(source: &Project, req: &DraftRequest) -> Sheet {
    plan_function_sheet(source, &open(), req).expect("the plan is made").sheet
}

/// Adds the sheet to an open project as the app does and compares it with the source.
fn assert_same_connections(source: &Project, sheet: &Sheet, name: &str) -> Project {
    let mut engine = Engine::new(open());
    engine.execute(Command::RestoreSheet { index: 1, sheet: Box::new(sheet.clone()) }).expect("the sheet is added");
    let check = check_sheet(source, engine.project(), sheet.id).expect("the sheet exists").check;
    assert!(check.ok && check.layout_ok, "{name}: {check:?}");
    engine.project().clone()
}

fn flags_of(sheet: &Sheet) -> Vec<(String, Rect)> {
    let font = madake_base::svg::LABEL_FONT * sheet.annotation_scale();
    super::look_tests::labels_of(sheet).iter().map(|l| (l.name.clone(), flag_rect(l, font, sheet.xref_style, "").expect("the label is a tag"))).collect()
}

/// The pairs that lie on each other: flags with flags, wires (more than touching the edge) and symbols.
fn overlaps(sheet: &Sheet) -> Vec<String> {
    let flags = flags_of(sheet);
    let defs = sheet_symbol_defs(sheet);
    let index = DefIndex::new(&defs);
    let mut out = Vec::new();
    for (i, (a, r)) in flags.iter().enumerate() {
        out.extend(flags[i + 1..].iter().filter(|(_, q)| closer(r, q, 0.0)).map(|(b, _)| format!("{a} on {b}")));
        for w in wires_of(sheet) {
            out.extend(w.points.windows(2).filter(|s| closer(r, &line_rect(s), -0.01)).map(|s| format!("{a} on wire {s:?}")));
        }
        for e in sheet.entities.values() {
            let Entity::Symbol(s) = e else { continue };
            let body = symbol_bounds(s, &index.get(s).unwrap()).unwrap();
            if closer(r, &body, 0.0) {
                out.push(format!("{a} on {}", s.reference));
            }
        }
    }
    out
}

/// The points of the line that starts at `at`.
fn line_from(sheet: &Sheet, at: Point) -> Vec<Point> {
    wires_of(sheet).into_iter().map(|w| w.points).find(|p| p[0].distance_to(&at) < 1e-6).expect("a line leaves the pin")
}

// ---- tags of pins that point up or down

/// The names at the pins of a three-pole breaker (pins 5 mm apart, pointing up and down) can all be read: no flag lies on another flag, a wire or a symbol, on A3 and A4, at both pitches and in every rotation.
/// 3極の遮断器 (間隔5mmの上向きと下向きのピン) の名前は、全て読める。A3とA4、2つのピン間隔、どの向きでも、旗はほかの旗・配線・シンボルに重ならない。
#[test]
fn flags_of_close_vertical_pins_never_overlap() {
    for rotation in [0, 90, 180, 270] {
        let source = breaker_source(rotation);
        for paper in [DraftPaper::A3, DraftPaper::A4] {
            for pitch in [5.0, 2.5] {
                let mut req = ask(&[&["CB1"]], &[], &[]);
                (req.paper, req.pitch_mm) = (paper, pitch);
                let sheet = drafted(&source, &req);
                let name = format!("{rotation} {paper:?} {pitch}");
                assert_eq!(flags_of(&sheet).len(), 6, "{name}");
                assert_eq!(overlaps(&sheet), Vec::<String>::new(), "{name}");
                assert_same_connections(&source, &sheet, &name);
            }
        }
    }
}

/// The lines of close pins end at stepped heights: the rightmost is 5 mm long and each one to its left is one step longer, then turns right to its flag.
/// 間隔の狭いピンの線は、段をつけた高さで終わる。いちばん右は5mmで、左へ行くほど1段ずつ長く、先は右へ曲がって旗につながる。
#[test]
fn lines_of_close_vertical_pins_are_stepped() {
    let sheet = drafted(&breaker_source(0), &ask(&[&["CB1"]], &[], &[]));
    for (keys, up) in [(["1", "3", "5"], true), (["2", "4", "6"], false)] {
        let lengths: Vec<f64> = keys
            .iter()
            .map(|k| {
                let pin = pin_pt(&sheet, "CB1", k);
                let end = line_from(&sheet, pin)[1];
                assert_eq!(end.x, pin.x);
                assert_eq!(end.y < pin.y, up);
                let turn = line_from(&sheet, end);
                assert_eq!((turn[1].x - end.x, turn[1].y), (TAG_TURN_MM, end.y));
                (end.y - pin.y).abs()
            })
            .collect();
        assert_eq!(lengths, [15.0, 10.0, 5.0], "{keys:?}");
    }
}

/// A single pin that points up or down keeps the short 5 mm line, because no other flag is in the way.
/// 上向き・下向きのピンが1本だけなら、線は短い5mmのまま。ほかの旗が邪魔をしないため。
#[test]
fn a_lone_vertical_pin_keeps_the_short_line() {
    let source = drawing(vec![part("CB1", "breaker_3p", 0, 60.0), box_part("B", 2, 160.0)], &[("TOP", &[("CB1", "5"), ("B", "1")]), ("LOW", &[("CB1", "6"), ("B", "2")])]);
    let sheet = drafted(&source, &ask(&[&["CB1"]], &[], &[]));
    for key in ["5", "6"] {
        let pin = pin_pt(&sheet, "CB1", key);
        assert_eq!(line_from(&sheet, pin)[1].distance_to(&pin), STUB_MM, "{key}");
    }
    assert_eq!(overlaps(&sheet), Vec::<String>::new());
}

/// When the pins are wired on the same sheet and one name also continues elsewhere, the wires and the flags still keep apart.
/// ピンを同じシートの中で配線し、そのうえ名前がほかのシートへ続くときも、配線と旗は重ならない。
#[test]
fn wired_vertical_pins_keep_clear_of_the_flags() {
    let mut nets: Vec<(&str, Vec<(&str, &str)>)> = vec![
        ("A", vec![("CB1", "2"), ("CB2", "1"), ("B", "1")]),
        ("B", vec![("CB1", "4"), ("CB2", "3"), ("B", "2")]),
        ("C", vec![("CB1", "6"), ("CB2", "5")]),
    ];
    nets.push(("D", vec![("CB1", "1"), ("B", "3")]));
    let refs: Vec<(&str, &[(&str, &str)])> = nets.iter().map(|(n, m)| (*n, m.as_slice())).collect();
    let source = drawing(vec![part("CB1", "breaker_3p", 0, 60.0), part("CB2", "breaker_3p", 0, 110.0), box_part("B", 3, 160.0)], &refs);
    for columns in [vec![vec!["CB1"], vec!["CB2"]], vec![vec!["CB1", "CB2"]]] {
        let columns: Vec<&[&str]> = columns.iter().map(|c| c.as_slice()).collect();
        let sheet = drafted(&source, &ask(&columns, &[], &[]));
        assert_eq!(overlaps(&sheet), Vec::<String>::new(), "{columns:?}");
        assert_same_connections(&source, &sheet, &format!("{columns:?}"));
    }
}

/// When no wire can be routed, every vertical pin gets its name instead, and those names do not lie on each other either.
/// 配線を引けないときは、上下のピンそれぞれに名前が付く。その名前どうしも重ならない。
#[test]
fn names_used_instead_of_wires_do_not_overlap() {
    let source = drawing(
        vec![part("CB1", "breaker_3p", 0, 60.0), part("CB2", "breaker_3p", 0, 110.0)],
        &[("A", &[("CB1", "2"), ("CB2", "1")]), ("B", &[("CB1", "4"), ("CB2", "3")]), ("C", &[("CB1", "6"), ("CB2", "5")])],
    );
    let opts = RouteOptions { frame_margin_mm: 100.0, ..RouteOptions::default() };
    let plan = plan_with_options(&source, &open(), &ask(&[&["CB1"], &["CB2"]], &[], &[]), &opts).expect("the plan is made");
    assert_eq!(plan.labelled, ["A", "B", "C"]);
    assert_eq!(flags_of(&plan.sheet).len(), 6);
    assert_eq!(overlaps(&plan.sheet), Vec::<String>::new());
    assert_same_connections(&source, &plan.sheet, "fallback");
}

/// Power and ground marks between the flags of close vertical pins join no other net and lie on no flag.
/// 間隔の狭い上下のピンに電源と接地の印が混ざっても、ほかのネットとつながらず、旗とも重ならない。
#[test]
fn marks_on_vertical_pins_join_no_other_net() {
    let source = breaker_source(0);
    let nets = ["LINE-A", "LINE-B", "LINE-C", "LOAD-A", "LOAD-B", "LOAD-C"];
    for power in nets {
        for ground in nets.iter().filter(|n| **n != power) {
            for pitch in [5.0, 2.5] {
                let mut req = ask(&[&["CB1"], &["B"]], &[power], &[ground]);
                req.pitch_mm = pitch;
                let sheet = drafted(&source, &req);
                let name = format!("{power} {ground} {pitch}");
                assert_eq!(overlaps(&sheet), Vec::<String>::new(), "{name}");
                assert_same_connections(&source, &sheet, &name);
            }
        }
    }
}

// ---- terminal strips

/// A strip is drawn whole, with its reference and every terminal, and its connections equal the source in every rotation.
/// 端子台は、参照記号と全ての端子を持ったまま1つで描かれる。どの向きでも、つながりは元の図と同じになる。
#[test]
fn a_terminal_strip_is_drafted_with_the_same_connections() {
    for rotation in [0, 90, 180, 270] {
        for pitch in [5.0, 2.5] {
            let source = strip_source("terminal_block_4p", rotation, "");
            let mut req = ask(&[&["A"], &["X1"], &["B"]], &[], &[]);
            req.pitch_mm = pitch;
            let sheet = drafted(&source, &req);
            let name = format!("{rotation} {pitch}");
            let strip = unit_of(&sheet, "X1");
            assert_eq!((strip.symbol_id.as_str(), strip.rotation), ("terminal_block_4p", rotation), "{name}");
            assert_eq!(overlaps(&sheet), Vec::<String>::new(), "{name}");
            assert_same_connections(&source, &sheet, &name);
        }
    }
}

/// The line of a terminal leaves the strip on the side of its partners and never runs through the strip itself.
/// 端子の線は、相手のある側から端子台の外へ出る。端子台の中は通らない。
#[test]
fn the_line_of_a_terminal_leaves_on_the_side_of_its_partners() {
    let source = strip_source("terminal_block_3p", 0, "");
    for (columns, east) in [(vec!["X1", "A"], true), (vec!["A", "X1"], false)] {
        let sheet = drafted(&source, &ask(&[&[columns[0]], &[columns[1]]], &[], &[]));
        let strip = unit_of(&sheet, "X1");
        let defs = sheet_symbol_defs(&sheet);
        let body = symbol_bounds(&strip, &DefIndex::new(&defs).get(&strip).unwrap()).unwrap();
        for w in wires_of(&sheet) {
            assert!(w.points.windows(2).all(|s| !closer(&line_rect(s), &body, -0.01)), "{columns:?}: {:?} runs through the strip", w.points);
        }
        let ends: Vec<Point> = pin_points(&sheet, &defs).into_iter().filter(|p| p.reference == "X1").map(|p| p.pos).collect();
        let used: Vec<&Point> = ends.iter().filter(|p| wires_of(&sheet).iter().any(|w| w.points[0].distance_to(p) < 1e-6)).collect();
        assert_eq!(used.len(), 3, "{columns:?}");
        assert!(used.iter().all(|p| (p.x > strip.at.x) == east), "{columns:?}");
    }
}

/// The jumpers and the changed terminal numbers of a strip move to the new sheet, and terminals joined by a jumper get one line, not a second connection beside the jumper.
/// 端子台のジャンパと変更した端子番号は、新しいシートに移る。ジャンパでつないだ端子の線は1本で、ジャンパと並ぶ余分な配線は引かれない。
#[test]
fn jumpers_and_terminal_numbers_are_kept() {
    let mut source = strip_source("terminal_block_4p", 0, "11-12");
    for e in source.sheets[0].entities.values_mut() {
        if let Entity::Symbol(s) = e {
            if s.reference == "X1" {
                s.attrs.insert("terminal_numbers".into(), "11,12,13,14".into());
            }
        }
    }
    let sheet = drafted(&source, &ask(&[&["X1"], &["A", "B"]], &[], &[]));
    let project = assert_same_connections(&source, &sheet, "jumpers");
    let strip = unit_of(project.sheet(sheet.id).unwrap(), "X1");
    assert_eq!(strip.attrs.get("jumpers").map(String::as_str), Some("11-12"));
    assert_eq!(strip.attrs.get("terminal_numbers").map(String::as_str), Some("11,12,13,14"));
    let content = project.devices[&strip.device.expect("the strip is a device")].content.strip().expect("a strip").clone();
    assert_eq!(content.jumpers.len(), 1);
    let defs = sheet_symbol_defs(&sheet);
    let lines = |key: &str| {
        let ends: Vec<Point> = pin_points(&sheet, &defs).into_iter().filter(|p| p.reference == "X1" && p.number == key).map(|p| p.pos).collect();
        wires_of(&sheet).iter().filter(|w| ends.iter().any(|e| w.points[0].distance_to(e) < 1e-6)).count()
    };
    assert_eq!((lines("1"), lines("2"), lines("3")), (1, 0, 1));
}

/// Terminals that only a jumper connects need no line at all, and the check still finds them connected.
/// ジャンパだけでつながる端子には線を引かない。それでも照合では、つながっていると判定される。
#[test]
fn terminals_joined_only_by_a_jumper_get_no_line() {
    let mut strip = part("X1", "terminal_block_4p", 0, 60.0);
    strip.attrs.insert("jumpers".into(), "3-4".into());
    let source = drawing(vec![strip, box_part("A", 1, 160.0)], &[("N1", &[("X1", "1"), ("A", "1")])]);
    let sheet = drafted(&source, &ask(&[&["X1"], &["A"]], &[], &[]));
    let ends: Vec<Point> = {
        let defs = sheet_symbol_defs(&sheet);
        pin_points(&sheet, &defs).into_iter().filter(|p| p.reference == "X1" && p.number != "1").map(|p| p.pos).collect()
    };
    assert!(wires_of(&sheet).iter().all(|w| w.points.iter().all(|p| ends.iter().all(|e| e.distance_to(p) > 1e-6))));
    assert_same_connections(&source, &sheet, "jumper only");
}

/// Power and ground on neighbouring terminals of a strip stay separate nets: a mark whose line would touch the next terminal is moved outward.
/// 端子台の隣り合う端子が電源と接地でも、別のネットのまま。印の線が隣の端子に触れるときは、印を外側へ離す。
#[test]
fn power_and_ground_on_neighbouring_terminals_stay_apart() {
    let nets = ["N1", "N2", "N3"];
    for rotation in [0, 90, 180, 270] {
        let source = strip_source("terminal_block_3p", rotation, "");
        for power in nets {
            for ground in nets.iter().filter(|n| **n != power) {
                for pitch in [5.0, 2.5] {
                    let mut req = ask(&[&["A"], &["X1"], &["B"]], &[power], &[ground]);
                    req.pitch_mm = pitch;
                    let sheet = drafted(&source, &req);
                    let name = format!("{rotation} {power} {ground} {pitch}");
                    assert_eq!(overlaps(&sheet), Vec::<String>::new(), "{name}");
                    assert_same_connections(&source, &sheet, &name);
                }
            }
        }
    }
}

/// A connector with ground on pin 1 and power on pin 2, 5 mm apart, gets both marks level with the pins, because leads that turn toward each other could never pass.
/// 1番が接地、2番が電源のコネクタ (間隔5mm) では、2つの印をピンと同じ高さに置く。互いの行へ曲げた線は、すれ違えないため。
#[test]
fn ground_above_power_on_a_connector_gets_level_marks() {
    for rotation in [0, 180] {
        let source = drawing(
            vec![part("J1", "connector_4p", rotation, 60.0), box_part("A", 4, 160.0)],
            &[("G", &[("J1", "1"), ("A", "1")]), ("P", &[("J1", "2"), ("A", "2")]), ("S", &[("J1", "3"), ("A", "3")]), ("T", &[("J1", "4"), ("A", "4")])],
        );
        for (power, ground) in [("P", "G"), ("G", "P")] {
            for columns in [vec![vec!["J1"]], vec![vec!["J1"], vec!["A"]]] {
                let columns: Vec<&[&str]> = columns.iter().map(|c| c.as_slice()).collect();
                let sheet = drafted(&source, &ask(&columns, &[power], &[ground]));
                let name = format!("{rotation} {power} {columns:?}");
                assert_eq!(overlaps(&sheet), Vec::<String>::new(), "{name}");
                assert_same_connections(&source, &sheet, &name);
            }
        }
    }
}

/// The ground mark of a proximity switch, whose pins are 5 mm apart on one side, does not touch the next pin.
/// 片側に5mm間隔でピンが並ぶ近接スイッチの接地の印は、隣のピンに触れない。
#[test]
fn a_ground_mark_does_not_touch_the_next_pin_of_a_sensor() {
    let source = drawing(
        vec![part("PX1", "proximity_pnp", 0, 60.0), box_part("A", 3, 160.0)],
        &[("G", &[("PX1", "1"), ("A", "1")]), ("S", &[("PX1", "4"), ("A", "2")]), ("M", &[("PX1", "3"), ("A", "3")])],
    );
    let sheet = drafted(&source, &ask(&[&["PX1"], &["A"]], &[], &["G"]));
    assert_same_connections(&source, &sheet, "sensor");
}

/// A strip that the source draws as two symbols is refused like any device drawn with several symbols.
/// 元の図で2つのシンボルに分けて描いた端子台は、複数のシンボルで描いたほかの機器と同じように断る。
#[test]
fn a_strip_drawn_as_two_symbols_is_refused() {
    let mut source = strip_source("terminal_block_3p", 0, "");
    let second = part("X1", "terminal_block_3p", 0, 300.0);
    source.sheets[0].entities.insert(second.id, Entity::Symbol(second));
    let message = plan_function_sheet(&source, &open(), &ask(&[&["X1"]], &[], &[])).expect_err("the strip is refused");
    assert!(message.contains("X1") && message.contains("2 symbols"), "{message}");
}

/// A connector contact named in the columns is refused with a message that says it is part of a wire.
/// 列にコネクタの接点を指定すると、配線の一部であることを伝える文で断る。
#[test]
fn a_connector_contact_cannot_be_placed() {
    let mut source = strip_source("terminal_block_3p", 0, "");
    add_contact(&mut source, "J7", "1", 200.0);
    let message = plan_function_sheet(&source, &open(), &ask(&[&["J7"]], &[], &[])).expect_err("the contact is refused");
    assert!(message.contains("J7") && message.contains("contact drawn on a wire"), "{message}");
}

/// Two devices joined through a connector contact stay joined on the drafted sheet, which has no contact.
/// コネクタの接点を通ってつながる2つの機器は、下書きしたシートでもつながる。シートに接点は描かれない。
#[test]
fn a_connection_through_a_contact_is_kept_without_the_contact() {
    let mut source = drawing(vec![box_part("A", 1, 60.0), box_part("B", 1, 160.0)], &[("LEFT", &[("A", "1")]), ("RIGHT", &[("B", "1")])]);
    add_contact(&mut source, "J7", "1", 110.0);
    for (x, name) in [(107.5, "LEFT"), (112.5, "RIGHT")] {
        let label = NetLabel { id: Uuid::new_v4(), at: Point::new(x, 100.0), name: name.into(), rotation: 0, attrs: BTreeMap::new() };
        source.sheets[0].entities.insert(label.id, Entity::NetLabel(label));
    }
    let plan = plan_function_sheet(&source, &open(), &ask(&[&["A"], &["B"]], &[], &[])).expect("the plan is made");
    assert_eq!(plan.wired.len(), 1);
    assert!(plan.sheet.entities.values().all(|e| !matches!(e, Entity::Symbol(s) if s.reference == "J7")));
    assert_same_connections(&source, &plan.sheet, "contact");
}

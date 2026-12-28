//! 文字の置き場所の規則 (`label_place`)。共通の見本 `fixtures/label_place_cases.json` は、
//! 画面側の `src/canvas/labelPlacement.test.ts` も同じ値と突き合わせる。

use std::collections::BTreeMap;

use madake_base::geometry::Point;
use madake_base::label_place::{label_places, Drawn, LabelPlaces, TextPlace, WireText};
use madake_base::model::{Entity, EntityId, Project, Sheet, TextAnchor};
use madake_base::svg::project_sheet_to_svg;
use madake_base::symbol::sheet_symbol_defs;
use madake_base::tidy::Rect;
use serde_json::{json, Value};

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/label_place_cases.json");

struct Case {
    name: String,
    project: Project,
    drawn: Drawn,
    expected: Value,
}

impl Case {
    fn sheet(&self) -> &Sheet {
        &self.project.sheets[0]
    }

    fn places(&self) -> LabelPlaces {
        label_places(self.sheet(), &sheet_symbol_defs(self.sheet()), &self.drawn)
    }

    fn svg(&self) -> String {
        project_sheet_to_svg(&self.project, self.sheet().id, &sheet_symbol_defs(self.sheet())).unwrap()
    }

    fn by_reference(&self, reference: &str) -> EntityId {
        let found = self.sheet().entities.values().find_map(|e| match e {
            Entity::Symbol(s) if s.reference == reference => Some(s.id),
            _ => None,
        });
        found.unwrap()
    }

    fn edit(&mut self, change: impl Fn(&mut Entity)) {
        self.project.sheets[0].entities.values_mut().for_each(change);
    }
}

fn fixture() -> Value {
    serde_json::from_str(&std::fs::read_to_string(FIXTURE).unwrap()).unwrap()
}

fn case_of(all: &Value, case: &Value) -> Case {
    let mut sheet = all["sheet"].clone();
    sheet["name"] = case["name"].clone();
    for (key, value) in case["sheet"].as_object().unwrap() {
        sheet[key] = value.clone();
    }
    let entities = case["entities"].as_array().unwrap();
    sheet["entities"] = entities.iter().map(|e| (e["id"].as_str().unwrap().to_string(), e.clone())).collect::<serde_json::Map<_, _>>().into();
    let mut project = Project::new("labels");
    project.sheets = vec![serde_json::from_value(sheet).unwrap()];
    let mut drawn = Drawn::of_project(&project, project.sheets[0].id);
    let xrefs: BTreeMap<EntityId, String> = serde_json::from_value(case["device_xrefs"].clone()).unwrap();
    drawn.device_xrefs.extend(xrefs);
    Case { name: case["name"].as_str().unwrap().to_string(), project, drawn, expected: case["expected"].clone() }
}

fn cases() -> Vec<Case> {
    let all = fixture();
    all["cases"].as_array().unwrap().iter().map(|c| case_of(&all, c)).collect()
}

fn case(name: &str) -> Case {
    cases().into_iter().find(|c| c.name == name).unwrap_or_else(|| panic!("見本が無い: {name}"))
}

fn round(v: f64) -> Value {
    let r = (v * 1000.0).round() / 1000.0;
    json!(if r == 0.0 { 0.0 } else { r })
}

fn point(p: Point) -> Value {
    json!([round(p.x), round(p.y)])
}

fn summary(places: &LabelPlaces) -> Value {
    let text = |t: &WireText| {
        json!({
            "wire": t.wire_id, "text": t.text, "at": point(t.place.at), "anchor": t.place.anchor,
            "turned": t.place.turned, "moved": t.moved,
        })
    };
    let captions: serde_json::Map<String, Value> = places
        .captions
        .iter()
        .map(|(id, c)| {
            let value = json!({
                "anchor": c.anchor, "reference": c.reference.map(point), "value": c.value.map(point),
                "function": c.function.map(point), "device_xref": c.device_xref.map(point),
            });
            (id.to_string(), value)
        })
        .collect();
    json!({
        "captions": captions,
        "numbers": places.numbers.iter().map(text).collect::<Vec<_>>(),
        "notes": places.notes.iter().map(text).collect::<Vec<_>>(),
    })
}

/// 線分 (縦か横) が矩形の内側を通るか。
fn crosses(a: Point, b: Point, r: &Rect) -> bool {
    a.x.min(b.x) < r.max.x - 0.01 && a.x.max(b.x) > r.min.x + 0.01 && a.y.min(b.y) < r.max.y - 0.01 && a.y.max(b.y) > r.min.y + 0.01
}

fn wire_crosses(sheet: &Sheet, r: &Rect) -> bool {
    sheet.entities.values().any(|e| matches!(e, Entity::Wire(w) if w.points.windows(2).any(|p| crosses(p[0], p[1], r))))
}

/// Every sample circuit, from a motor starter to a sheet with no free room, gets exactly the text places recorded in the file that the canvas is also checked against (rewrite it with MADAKE_UPDATE_GOLDEN=1).
/// 電動機の始動回路から空きのない図面まで、全ての見本の文字は、画面側も突き合わせる記録のとおりの場所に置かれる (MADAKE_UPDATE_GOLDEN=1 で書き直す)。
#[test]
fn every_sample_matches_the_places_shared_with_the_canvas() {
    if std::env::var("MADAKE_UPDATE_GOLDEN").as_deref() == Ok("1") {
        let mut all = fixture();
        let found: Vec<Case> = cases();
        let mut symbols = BTreeMap::new();
        for (i, c) in found.iter().enumerate() {
            all["cases"][i]["expected"] = summary(&c.places());
            for e in c.sheet().entities.values() {
                if let Entity::Symbol(s) = e {
                    // ブロックは表に無い (画面側も属性から形を作る)
                    if let Some(def) = madake_base::symbol::builtin_symbols().into_iter().find(|d| d.id == s.symbol_id) {
                        symbols.insert(s.symbol_id.clone(), serde_json::to_value(def).unwrap());
                    }
                }
            }
        }
        all["symbols"] = symbols.into_values().collect();
        std::fs::write(FIXTURE, serde_json::to_string(&all).unwrap() + "\n").unwrap();
    }
    for c in cases() {
        assert_eq!(summary(&c.places()), c.expected, "{}", c.name);
    }
}

/// A text that was moved never lies on a wire or on another moved text.
/// 動かした文字は、配線にも、動かしたほかの文字にも重ならない。
#[test]
fn a_moved_text_is_free_of_wires_and_of_other_moved_texts() {
    for c in cases() {
        let places = c.places();
        let mut rects: Vec<(String, Rect)> = places.captions.iter().map(|(id, m)| (id.to_string(), m.rect)).collect();
        rects.extend(places.numbers.iter().chain(&places.notes).filter(|t| t.moved).map(|t| (t.text.clone(), t.rect)));
        for (i, (name, r)) in rects.iter().enumerate() {
            assert!(!wire_crosses(c.sheet(), r), "{}: {name} が配線に重なる", c.name);
            for (other, q) in &rects[i + 1..] {
                assert!(!r.overlaps(q), "{}: {name} と {other} が重なる", c.name);
            }
        }
    }
}

/// In a motor starter and a star-delta main circuit with wires 5 mm apart, no wire note and no wire number is left on a wire.
/// 5mm間隔の三相の配線で描いた電動機の始動回路とスターデルタ始動の主回路では、配線に重なったままの線番と配線注記が残らない。
#[test]
fn main_circuits_have_no_wire_text_left_on_a_wire() {
    for name in ["motor starter", "motor starter with wire numbers", "star-delta", "terminal strip", "single and two-pole parts"] {
        let c = case(name);
        let places = c.places();
        for t in places.numbers.iter().chain(&places.notes) {
            assert!(!wire_crosses(c.sheet(), &t.rect), "{name}: {} が配線に重なる", t.text);
        }
    }
}

/// The reference, the part number and the function label of a contactor on vertical wires move together to its left, one below the other in the same order.
/// 縦の配線の途中にある電磁接触器の参照記号・型番・機能ラベルは、まとまりごと左へ移り、同じ順で1行ずつ下へ並ぶ。
#[test]
fn the_text_block_of_a_vertical_part_moves_to_the_left_in_order() {
    let c = case("motor starter");
    let moved = &c.places().captions[&c.by_reference("K1")];
    let (reference, value, function) = (moved.reference.unwrap(), moved.value.unwrap(), moved.function.unwrap());
    assert_eq!(moved.anchor, TextAnchor::End);
    assert!(moved.rect.max.x < 95.0);
    assert_eq!((reference.x, value.x), (value.x, function.x));
    assert_eq!((value.y - reference.y, function.y - value.y), (3.5, 3.5));
}

/// When a wire runs down the left side of the part, its text block goes to the right side instead.
/// 部品の左側にも配線が通っているときは、文字のまとまりは右側へ移る。
#[test]
fn the_text_block_goes_to_the_right_when_the_left_is_taken() {
    let mut c = case("motor starter");
    let mut wire = c.sheet().entities.values().find(|e| matches!(e, Entity::Wire(_))).unwrap().clone();
    if let Entity::Wire(w) = &mut wire {
        w.id = EntityId::new_v4();
        w.points = vec![Point::new(87.5, 30.0), Point::new(87.5, 160.0)];
        c.project.sheets[0].entities.insert(w.id, wire);
    }
    assert_eq!(c.places().captions[&c.by_reference("K1")].anchor, TextAnchor::Start);
}

/// A part on horizontal wires keeps its text above, whichever way it is mirrored.
/// 横の配線の途中にある部品の文字は、反転していても、これまでどおり上に置かれる。
#[test]
fn parts_on_horizontal_wires_keep_their_text_above() {
    let c = case("rotated and mirrored symbols");
    let places = c.places();
    for (reference, moved) in [("K1", true), ("K2", true), ("K3", false), ("K4", false), ("K5", true), ("K6", true), ("K7", false), ("K8", false)] {
        assert_eq!(places.captions.contains_key(&c.by_reference(reference)), moved, "{reference}");
    }
}

/// A text position set by the user, and a name written inside the outline, stay where they are even when a wire crosses them.
/// 利用者が決めた文字の位置と、外形の中に書く設定の名前は、配線が横切っていても動かない。
#[test]
fn positions_set_by_the_user_always_win() {
    let c = case("positions set by the user or by the symbol");
    let places = c.places();
    assert!(!places.captions.contains_key(&c.by_reference("CB1")));
    assert!(places.captions.get(&c.by_reference("U1")).is_none_or(|m| m.reference.is_none() && m.value.is_none()));
    let hidden = &places.captions[&c.by_reference("CB2")];
    assert!(hidden.reference.is_some() && hidden.value.is_none());
}

/// A drawing without crossed texts keeps every text where it was.
/// 文字に重なるもののない図面では、全ての文字がこれまでの場所のまま変わらない。
#[test]
fn a_drawing_without_crossed_texts_does_not_change() {
    let places = case("free drawing keeps every place").places();
    assert!(places.captions.is_empty());
    assert!(places.numbers.iter().chain(&places.notes).all(|t| !t.moved));
    assert_eq!((places.numbers.len(), places.notes.len()), (2, 2));
}

/// A text that has no free place anywhere is still drawn, at its usual place.
/// どこにも空いた場所のない文字も省かれず、いつもの場所に描かれる。
#[test]
fn a_text_without_a_free_place_is_still_drawn() {
    let c = case("no room keeps today's place");
    let places = c.places();
    let number = &places.numbers[0];
    assert!(!number.moved);
    assert_eq!(number.place, TextPlace { at: Point::new(52.5, 47.5), anchor: TextAnchor::Middle, turned: false });
    assert!(c.svg().contains(">LONG-NUMBER</text>"));
}

/// The places do not depend on the internal ids or on the direction in which a wire was drawn.
/// 文字の場所は、内部の識別番号にも、配線を引いた向きにもよらない。
#[test]
fn the_places_do_not_depend_on_ids_or_drawing_direction() {
    for name in ["motor starter with wire numbers", "star-delta", "dense parallel wires"] {
        let c = case(name);
        let mut other = case(name);
        let n = other.sheet().entities.len() as u128;
        let entities = std::mem::take(&mut other.project.sheets[0].entities);
        for (i, mut e) in entities.into_values().enumerate() {
            let id = EntityId::from_u128(n - i as u128);
            match &mut e {
                Entity::Wire(w) => {
                    w.id = id;
                    w.points.reverse();
                }
                Entity::Symbol(s) => s.id = id,
                Entity::NetLabel(l) => l.id = id,
                Entity::Junction(j) => j.id = id,
                _ => unreachable!(),
            }
            other.project.sheets[0].entities.insert(id, e);
        }
        let keys = |p: LabelPlaces| {
            let mut all: Vec<String> = p.numbers.iter().chain(&p.notes).map(|t| format!("{} {:?}", t.text, t.place)).collect();
            all.extend(p.captions.values().map(|m| format!("{m:?}")));
            all.sort();
            all
        };
        assert_eq!(keys(c.places()), keys(other.places()), "{name}");
    }
}

/// Between vertical wires 5 mm apart, the number and the note are turned to run along their own wire: the number on its left, the note on its right.
/// 5mm間隔の縦の配線の間では、線番と配線注記は自分の配線に沿う向きに回り、線番は左、配線注記は右に付く。
#[test]
fn texts_between_close_vertical_wires_run_along_their_wire() {
    let c = case("dense parallel wires");
    let places = c.places();
    let number = places.numbers.iter().find(|t| t.text == "W2").unwrap();
    assert!(number.place.turned && number.place.at.x < 60.0);
    let note = places.notes.iter().find(|t| t.segment.0.x == 60.0).unwrap();
    assert!(note.place.turned && note.place.at.x > 60.0);
    let svg = c.svg();
    let line = svg.lines().find(|l| l.contains(">W2</text>") || l.contains("rotate(270 59.350 ")).unwrap();
    assert!(line.contains("rotate(270 59.350 "), "{line}");
}

/// Between three vertical wires 5 mm apart with one-character wire numbers, every wire note finds a place off the wires, for sizes from 0.75 to 100 mm², and every text that was moved lies nearer to its own wire than to any other wire.
/// 5mm間隔の3本の縦の配線に1文字の線番が付いているとき、0.75sqから100sqまでのどの配線注記も配線に重ならない場所に置かれ、移した文字はどれも、ほかの配線より自分の配線の近くにある。
#[test]
fn notes_beside_one_character_numbers_find_a_place_near_their_own_wire() {
    let case = case("one-character numbers between the wires of three phases");
    let places = case.places();
    assert_eq!((places.numbers.len(), places.notes.len()), (27, 27));
    let gap = |a: Point, b: Point, r: &Rect| {
        let x = (r.min.x - a.x).max(a.x - r.max.x).max(0.0);
        let y = (r.min.y - a.y.max(b.y)).max(a.y.min(b.y) - r.max.y).max(0.0);
        x.hypot(y)
    };
    for t in places.numbers.iter().chain(&places.notes) {
        assert!(!wire_crosses(case.sheet(), &t.rect), "{} at {:?}", t.text, t.place);
        if !t.moved {
            continue;
        }
        let own = gap(t.on_segment.0, t.on_segment.1, &t.rect);
        for e in case.sheet().entities.values() {
            let Entity::Wire(w) = e else { continue };
            if w.points[0] != t.on_segment.0 {
                assert!(own < gap(w.points[0], w.points[1], &t.rect), "{} at {:?}", t.text, t.place);
            }
        }
    }
}

/// Wires 2.5 mm apart have no room for texts of the default height, but a smaller annotation text height of the sheet makes them fit.
/// 2.5mm間隔の配線の間には既定の高さの文字は入らないが、シートの注記文字高を小さくすると入る。
#[test]
fn a_smaller_annotation_text_height_fits_narrower_gaps() {
    let mut c = case("smaller annotation text fits narrow lines");
    let free = |c: &Case| c.places().notes.iter().filter(|t| !wire_crosses(c.sheet(), &t.rect)).count();
    assert_eq!(free(&c), 6);
    c.project.sheets[0].annotation_text_mm = None;
    assert!(free(&c) < 6);
}

/// A sheet that hides wire numbers and wire notes places none, and they take no room from other texts.
/// 線番と配線注記を表示しないシートでは、どちらも置かれず、ほかの文字の場所も塞がない。
#[test]
fn hidden_numbers_and_notes_are_not_placed() {
    let places = case("hidden wire numbers and notes take no room").places();
    assert!(places.numbers.is_empty() && places.notes.is_empty());
    assert_eq!(places.captions.len(), 1);
}

/// Inside a harness outline that leaves no room beside the part, the text block still moves off the wires, across the outline.
/// 部品の脇に余裕のないハーネスの囲みの中でも、文字のまとまりは囲みの線をまたいで、配線のない場所へ移る。
#[test]
fn a_harness_outline_does_not_keep_the_text_on_the_wires() {
    let c = case("cable line and harness only limit the new place");
    let moved = &c.places().captions[&c.by_reference("CB1")];
    assert!(!wire_crosses(c.sheet(), &moved.rect));
}

/// When the note of a short wire has no free place and stays over the number of a long wire beside it, the number moves along its own wire, so the two are not printed on top of each other.
/// 短い配線の注記に空いた場所がなく、隣の長い配線の線番に重なったままになるときは、線番のほうが自分の配線に沿って移り、2つの文字は重なって印刷されない。
#[test]
fn a_number_moves_away_from_a_note_that_has_to_stay() {
    let places = case("a number steps aside for a note that found no room").places();
    let note = places.notes.iter().find(|t| t.text.starts_with("0.75sq")).unwrap();
    assert!(!note.moved);
    let number = places.numbers.iter().find(|t| t.text == "N0").unwrap();
    assert!(number.moved && !number.rect.overlaps(&note.rect), "{number:?}");
    assert_eq!((number.on.x, number.place.at.x), (70.0, 67.5));
}

/// A moved text does not land in the title block, the revision table or the wire legend, nor on the name of a harness or a cable or on the destination of a net tag.
/// 移した文字は、表題欄・改訂欄・電線品番の凡例の中にも、ハーネスとケーブルの名前や、ネットの旗の行き先の文字の上にも置かれない。
#[test]
fn moved_texts_keep_off_tables_and_names_on_the_page() {
    let c = case("title block, revisions, wire legend and names of cables and harnesses");
    let places = c.places();
    let taken = [
        ("改訂欄と表題欄", Rect::from_corners(Point::new(290.0, 223.0), Point::new(410.0, 287.0))),
        ("凡例", Rect::from_corners(Point::new(250.0, 60.0), Point::new(340.0, 85.0))),
        ("ハーネス名", Rect::from_corners(Point::new(56.0, 78.2), Point::new(73.0, 80.0))),
        ("ケーブル名", Rect::from_corners(Point::new(131.5, 51.8), Point::new(140.0, 53.4))),
    ];
    let texts: Vec<&WireText> = places.numbers.iter().chain(&places.notes).filter(|t| t.moved).collect();
    assert!(texts.len() >= 10);
    for t in texts {
        for (name, r) in &taken {
            assert!(!t.rect.overlaps(r), "{} が{name}に重なる: {:?}", t.text, t.rect);
        }
    }
    // 空きのある文字は、これまでの場所が名前や表に塞がれていれば移る
    for number in ["V0", "V1", "C1", "L4"] {
        assert!(places.numbers.iter().any(|t| t.text == number && t.moved), "{number}");
    }
}

/// Wire numbers and wire notes that a cable line, a drawn shape or the page frame runs through move to a free place.
/// ケーブルの線・図形・図枠の線が通る線番と配線注記は、空いている場所へ移る。
#[test]
fn a_cable_line_or_a_shape_through_a_wire_text_moves_it() {
    let places = case("a cable line, a shape and a frame line through a text at home").places();
    let texts: Vec<&WireText> = places.numbers.iter().chain(&places.notes).collect();
    let lines = [
        (Point::new(130.0, 55.0), Point::new(130.0, 90.0)),
        (Point::new(90.0, 130.0), Point::new(90.0, 160.0)),
        (Point::new(10.0, 10.0), Point::new(410.0, 10.0)),
    ];
    for t in &texts {
        assert!(lines.iter().all(|(a, b)| !crosses(*a, *b, &t.rect)), "{}: {:?}", t.text, t.rect);
    }
    assert!(["100", "105", "200", "E0"].iter().all(|no| texts.iter().any(|t| t.text == *no && t.moved)));
}

/// When the project's stroke font draws the letters wider than the usual estimate, the wire number is measured with the drawn width and moves off the wire that it would touch.
/// プロジェクトの書体で字が見積もりより広く描かれるときは、線番は描かれる幅で測られ、触れてしまう配線をよけて移る。
#[test]
fn a_text_is_measured_with_the_font_it_is_drawn_with() {
    let mut c = case("free drawing keeps every place");
    let wire = |id: u128, points: [(f64, f64); 2], net: &str| {
        let points: Vec<Value> = points.iter().map(|(x, y)| json!({ "x": x, "y": y })).collect();
        serde_json::from_value::<Entity>(json!({ "kind": "wire", "id": EntityId::from_u128(id), "points": points, "net": net })).unwrap()
    };
    let sheet = &mut c.project.sheets[0];
    sheet.entities.clear();
    for e in [wire(1, [(50.0, 100.0), (150.0, 100.0)], "AB"), wire(2, [(102.0, 80.0), (102.0, 99.0)], "")] {
        sheet.entities.insert(e.id(), e);
    }
    let moved = |c: &Case| c.places().numbers.iter().find(|t| t.text == "AB").unwrap().moved;
    assert!(!moved(&c));
    let font = serde_json::from_value(json!({ "id": "kst32b", "stretch": 2.0 })).unwrap();
    let _font = madake_base::svg::text_font_scope(Some(&font));
    assert!(moved(&c));
}

/// A sheet without wires keeps every text in place, and an empty sheet has nothing to place.
/// 配線のないシートでは全ての文字がそのままで、空のシートでは置くものがない。
#[test]
fn a_sheet_without_wires_changes_nothing() {
    let mut c = case("motor starter");
    c.project.sheets[0].entities.retain(|_, e| !matches!(e, Entity::Wire(_)));
    assert_eq!(c.places(), LabelPlaces::default());
    c.project.sheets[0].entities.clear();
    assert_eq!(c.places(), LabelPlaces::default());
}

/// A wire with a single point or with all its points in one place does not stop the drawing.
/// 点が1つだけの配線や、全ての点が同じ場所にある配線があっても、図面は描かれる。
#[test]
fn a_degenerate_wire_is_harmless() {
    let mut c = case("free drawing keeps every place");
    c.edit(|e| {
        if let Entity::Wire(w) = e {
            w.points = if w.net.as_deref() == Some("1") { vec![w.points[0]] } else { vec![w.points[0]; 2] };
        }
    });
    assert_eq!(c.places().notes.len(), 1);
    assert!(c.svg().starts_with("<svg"));
}

/// The contact table of a coil moves up under the outline when its function label has moved to the side, and the reference to another sheet stays beside the reference.
/// 機能ラベルが横へ移ったコイルでは、接点の表が外形のすぐ下に付き、ほかのシートの所在は参照記号の隣に付いたままになる。
#[test]
fn the_contact_table_and_the_sheet_reference_follow_the_moved_block() {
    let c = case("coil with a contact table on a vertical line");
    let coil = c.sheet().entities.values().find_map(|e| match e {
        Entity::Symbol(s) if s.symbol_id == "relay_coil" => Some(s),
        _ => None,
    });
    let coil = coil.unwrap();
    let moved = &c.places().captions[&coil.id];
    assert_eq!(moved.device_xref.unwrap().y, moved.reference.unwrap().y);
    assert!(moved.device_xref.unwrap().x < moved.reference.unwrap().x);
    let defs = sheet_symbol_defs(c.sheet());
    let def = madake_base::symbol::DefIndex::new(&defs).get(coil).unwrap();
    let home = madake_base::relay_xref::contact_map_origin_in(coil, &def, None);
    assert!(madake_base::relay_xref::contact_map_origin_in(coil, &def, Some(moved)).y < home.y);
}

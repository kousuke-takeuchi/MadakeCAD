//! [`super`] (部品の移動・回転・反転と配線の追従) の仕様。
//! 前半は画面側 `src/tools/connectedTransform.test.ts` と同じ内容で、両者の結果を揃える。

use std::borrow::Cow;
use std::collections::BTreeMap;

use serde_json::json;
use uuid::Uuid;

use super::*;
use crate::model::{PaperSize, Orientation, Project, Sheet, SheetKind};
use crate::netlist::transform_local;
use crate::{Command, CoreError, Engine};

fn pt(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn pts(xy: &[(f64, f64)]) -> Vec<Point> {
    xy.iter().map(|&(x, y)| pt(x, y)).collect()
}

fn id(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

fn entity(value: serde_json::Value) -> Entity {
    serde_json::from_value(value).expect("entity")
}

// 画面側テストの部品: ピンは (-5,0) と (5,0)
fn def() -> SymbolDef {
    let mut d = crate::symbol::builtin_symbols().into_iter().find(|d| d.id == "resistor").expect("resistor");
    d.pins[0].at = pt(-5.0, 0.0);
    d.pins[1].at = pt(5.0, 0.0);
    d
}

fn part(n: u128, x: f64, y: f64, rotation: u16, mirror: bool) -> Entity {
    entity(json!({"kind":"symbol","id":id(n),"symbol_id":"resistor","at":{"x":x,"y":y},
        "rotation":rotation,"mirror":mirror,"reference":format!("R{n}")}))
}

fn sym(n: u128, x: f64, y: f64) -> Entity {
    part(n, x, y, 0, false)
}

fn wire(n: u128, xy: &[(f64, f64)]) -> Entity {
    entity(json!({"kind":"wire","id":id(n),"points":pts(xy),"color":"red","sq":0.75,"net":"N1"}))
}

fn junction(n: u128, x: f64, y: f64) -> Entity {
    entity(json!({"kind":"junction","id":id(n),"at":{"x":x,"y":y}}))
}

fn label(n: u128, x: f64, y: f64, rotation: u16) -> Entity {
    entity(json!({"kind":"net_label","id":id(n),"at":{"x":x,"y":y},"name":"P24","rotation":rotation}))
}

fn sheet_of(entities: Vec<Entity>) -> Sheet {
    let mut sheet = Sheet::new_kind("s", PaperSize::A3, Orientation::Landscape, SheetKind::Schematic);
    for e in entities {
        sheet.entities.insert(e.id(), e);
    }
    sheet
}

fn plan_with(sheet: &Sheet, ids: &[u128], t: Transform, follow: bool) -> TransformPlan {
    let d = def();
    let ids: Vec<Uuid> = ids.iter().map(|&n| id(n)).collect();
    plan_transform(sheet, &[], &|_| Some(Cow::Borrowed(&d)), &ids, &t, follow).expect("plan")
}

fn plan(sheet: &Sheet, ids: &[u128], t: Transform) -> TransformPlan {
    plan_with(sheet, ids, t, true)
}

fn moved(dx: f64, dy: f64) -> Transform {
    Transform::Translate { dx, dy }
}

fn rotate(x: f64, y: f64) -> Transform {
    Transform::Rotate { pivot: Some(pt(x, y)) }
}

fn mirror_x(x: f64, y: f64) -> Transform {
    Transform::MirrorX { pivot: Some(pt(x, y)) }
}

fn mirror_y(x: f64, y: f64) -> Transform {
    Transform::MirrorY { pivot: Some(pt(x, y)) }
}

fn updated<'a>(plan: &'a TransformPlan, n: u128) -> Option<&'a Entity> {
    plan.updates.iter().find(|e| e.id() == id(n))
}

fn points(plan: &TransformPlan, n: u128) -> Vec<Point> {
    match updated(plan, n) {
        Some(Entity::Wire(w)) => w.points.clone(),
        other => panic!("wire {n} was not updated: {other:?}"),
    }
}

fn orthogonal(ps: &[Point]) -> bool {
    ps.windows(2).all(|s| s[0].x == s[1].x || s[0].y == s[1].y)
}

/// `q` が水平か垂直の区間の上にあるか。
fn on(ps: &[Point], q: Point) -> bool {
    ps.windows(2).any(|s| {
        let (a, b) = (s[0], s[1]);
        let in_x = q.x >= a.x.min(b.x) - 1e-6 && q.x <= a.x.max(b.x) + 1e-6;
        let in_y = q.y >= a.y.min(b.y) - 1e-6 && q.y <= a.y.max(b.y) + 1e-6;
        in_x && in_y && ((a.x - b.x).abs() < 1e-6 || (a.y - b.y).abs() < 1e-6)
    })
}

/// Moving shifts a point by the given amount.
/// 移動は点を指定した量だけずらす。
#[test]
fn translating_shifts_a_point() {
    assert_eq!(transform_point(pt(1.0, 2.0), &moved(2.5, -5.0)), pt(3.5, -3.0));
}

/// Rotating turns a point by 90 degrees around the pivot, in the same direction a part's rotation grows.
/// 回転は基準点を中心に、部品の回転角を90度増やすのと同じ向きに点を回す。
#[test]
fn rotating_turns_a_point_around_the_pivot() {
    assert_eq!(transform_point(pt(15.0, 10.0), &rotate(10.0, 10.0)), pt(10.0, 15.0));
}

/// Mirroring left-right moves X, and mirroring up-down moves Y, to the other side of the pivot.
/// 左右反転はXを、上下反転はYを基準点の反対側へ移す。
#[test]
fn mirroring_reflects_a_point_across_the_pivot() {
    assert_eq!(transform_point(pt(15.0, 12.0), &mirror_x(10.0, 10.0)), pt(5.0, 12.0));
    assert_eq!(transform_point(pt(15.0, 12.0), &mirror_y(10.0, 10.0)), pt(15.0, 8.0));
}

/// Rotating or mirroring a part in any orientation puts every pin exactly where the old pin position is carried to.
/// どの向きと反転の部品を回転・反転しても、すべてのピンは元のピン位置を同じように変換した位置に来る。
#[test]
fn every_pin_follows_the_transform_of_its_old_position() {
    for rotation in [0u16, 90, 180, 270] {
        for mirror in [false, true] {
            for t in [rotate(30.0, 20.0), mirror_x(30.0, 20.0), mirror_y(30.0, 20.0)] {
                let before = part(1, 40.0, 25.0, rotation, mirror);
                let after = transform_entity(&before, &t, None).unwrap();
                let (Entity::Symbol(b), Entity::Symbol(a)) = (&before, &after) else { panic!() };
                for local in [pt(-5.0, 0.0), pt(5.0, 0.0), pt(2.5, 7.5)] {
                    let want = transform_point(transform_local(local, b), &t);
                    assert!(transform_local(local, a).distance_to(&want) < 1e-9, "{rotation} {mirror} {t:?}");
                }
                assert!([0, 90, 180, 270].contains(&a.rotation));
            }
        }
    }
}

fn label_rotation(e: &Entity, t: Transform) -> u16 {
    let Entity::NetLabel(l) = transform_entity(e, &t, None).unwrap() else { panic!() };
    l.rotation
}

/// A net label turns by 90 degrees when rotated, and mirroring swaps the direction it points to.
/// ネットラベルは回転すると向きが90度増え、反転すると指す向きが入れ替わる。
#[test]
fn a_net_label_changes_its_direction() {
    let flat = label(1, 5.0, 0.0, 0);
    assert_eq!(label_rotation(&flat, rotate(0.0, 0.0)), 90);
    assert_eq!(label_rotation(&flat, mirror_x(0.0, 0.0)), 180);
    assert_eq!(label_rotation(&flat, mirror_y(0.0, 0.0)), 0);
    assert_eq!(label_rotation(&label(1, 5.0, 0.0, 90), mirror_y(0.0, 0.0)), 270);
}

/// Rotating a text moves only its place; the letters keep their direction.
/// テキストは回転しても位置だけが変わり、文字の向きは変わらない。
#[test]
fn a_text_only_moves_its_place() {
    let text = entity(json!({"kind":"text","id":id(1),"at":{"x":5.0,"y":0.0},"text":"a","height":3.0}));
    let Entity::Text(t) = transform_entity(&text, &rotate(0.0, 0.0), None).unwrap() else { panic!() };
    assert_eq!((t.at, t.rotation), (pt(0.0, 5.0), 0));
}

/// Shapes, harness boundaries and cables are rotated and mirrored point by point.
/// 図形・ハーネス境界・ケーブルは、すべての点が回転・反転される。
#[test]
fn shapes_harnesses_and_cables_turn_with_all_their_points() {
    let shape = entity(json!({"kind":"shape","id":id(1),"shape":"line","points":pts(&[(0.0, 0.0), (5.0, 10.0)]),"arrow_end":true}));
    let Entity::Shape(s) = transform_entity(&shape, &rotate(0.0, 0.0), None).unwrap() else { panic!() };
    assert_eq!(s.points, pts(&[(0.0, 0.0), (-10.0, 5.0)]));
    assert!(s.arrow_end);
    let harness = entity(json!({"kind":"harness","id":id(2),"points":pts(&[(0.0, 0.0), (5.0, 0.0), (5.0, 5.0)]),"name":"W1"}));
    let Entity::Harness(h) = transform_entity(&harness, &mirror_x(10.0, 0.0), None).unwrap() else { panic!() };
    assert_eq!(h.points, pts(&[(20.0, 0.0), (15.0, 0.0), (15.0, 5.0)]));
    let cable = entity(json!({"kind":"cable","id":id(3),"reference":"W2","core_count":1,
        "points":pts(&[(0.0, 0.0), (5.0, 5.0)]),"run":pts(&[(0.0, 0.0), (10.0, 0.0)])}));
    let Entity::Cable(c) = transform_entity(&cable, &mirror_y(0.0, 10.0), None).unwrap() else { panic!() };
    assert_eq!(c.points, pts(&[(0.0, 20.0), (5.0, 15.0)]));
    assert_eq!(c.run, pts(&[(0.0, 20.0), (10.0, 20.0)]));
}

/// Rotating a duct or a panel outline swaps its width and height and keeps its centre where the rotation carries it.
/// ダクトと盤の外形は回転すると幅と高さが入れ替わり、中心は回転先に来る。
#[test]
fn boxes_swap_width_and_height_when_rotated() {
    for kind in ["duct", "panel_outline"] {
        let e = entity(json!({"kind":kind,"id":id(1),"at":{"x":10.0,"y":20.0},"w":40.0,"h":10.0}));
        let turned = transform_entity(&e, &rotate(30.0, 25.0), None).unwrap();
        let v = serde_json::to_value(&turned).unwrap();
        assert_eq!((v["at"]["x"].as_f64(), v["at"]["y"].as_f64()), (Some(25.0), Some(5.0)), "{kind}");
        assert_eq!((v["w"].as_f64(), v["h"].as_f64()), (Some(10.0), Some(40.0)), "{kind}");
    }
}

/// Rotating a footprint switches it between 0 and 90 degrees around its centre, and mirroring only moves it.
/// フットプリントは回転すると中心のまわりで0度と90度が入れ替わり、反転では位置だけが変わる。
#[test]
fn a_footprint_toggles_its_rotation() {
    let fp = entity(json!({"kind":"footprint","id":id(1),"at":{"x":0.0,"y":0.0},"w":40.0,"h":10.0}));
    let Entity::Footprint(a) = transform_entity(&fp, &rotate(20.0, 5.0), None).unwrap() else { panic!() };
    assert_eq!((a.at, a.rotation, a.w, a.h), (pt(15.0, -15.0), 90, 40.0, 10.0));
    let Entity::Footprint(b) = transform_entity(&Entity::Footprint(a), &rotate(20.0, 5.0), None).unwrap() else { panic!() };
    assert_eq!((b.at, b.rotation), (pt(0.0, 0.0), 0));
    let Entity::Footprint(m) = transform_entity(&fp, &mirror_x(50.0, 0.0), None).unwrap() else { panic!() };
    assert_eq!((m.at, m.rotation), (pt(60.0, 0.0), 0));
}

/// A table block (parts legend or wire part legend) keeps its upright form and moves as a whole box.
/// 表 (凡例表と電線品番の凡例) は向きを保ったまま、表全体が移動先へ動く。
#[test]
fn a_table_block_keeps_its_upright_form() {
    for kind in ["panel_legend", "wire_legend"] {
        let e = entity(json!({"kind":kind,"id":id(1),"at":{"x":10.0,"y":0.0}}));
        let turned = transform_entity(&e, &mirror_x(50.0, 0.0), Some((30.0, 8.0))).unwrap();
        let v = serde_json::to_value(&turned).unwrap();
        assert_eq!(v["at"]["x"].as_f64(), Some(60.0), "{kind}");
    }
}

/// A rail-bound nameplate is left as it is (it follows its footprint), and a free one moves with its centre.
/// 部品に結び付いた銘板は部品に付いて動くので変えず、単独の銘板は中心が移動先へ動く。
#[test]
fn a_nameplate_moves_only_when_it_stands_alone() {
    let free = entity(json!({"kind":"nameplate","id":id(1),"at":{"x":0.0,"y":0.0},"w":20.0,"h":10.0,"text_mm":3.0}));
    let Entity::Nameplate(n) = transform_entity(&free, &rotate(0.0, 0.0), None).unwrap() else { panic!() };
    assert_eq!((n.at, n.w, n.h), (pt(-15.0, 5.0), 20.0, 10.0));
    let bound = entity(json!({"kind":"nameplate","id":id(2),"footprint":id(9),"w":20.0,"h":10.0,"text_mm":3.0}));
    let Entity::Nameplate(n) = transform_entity(&bound, &rotate(5.0, 5.0), None).unwrap() else { panic!() };
    assert_eq!(n.at, pt(0.0, 0.0));
}

/// Rotating a dimension line swaps the direction it measures and carries its points and its line along.
/// 寸法線は回転すると測る向きが入れ替わり、端の点と寸法線の位置も一緒に回る。
#[test]
fn a_dimension_swaps_its_axis_when_rotated() {
    let d = entity(json!({"kind":"dimension","id":id(1),"axis":"horizontal","at":30.0,
        "a":{"kind":"point","at":{"x":0.0,"y":0.0}},"b":{"kind":"point","at":{"x":20.0,"y":0.0}}}));
    let v = serde_json::to_value(transform_entity(&d, &rotate(0.0, 0.0), None).unwrap()).unwrap();
    assert_eq!(v["axis"], "vertical");
    assert_eq!(v["at"].as_f64(), Some(-30.0));
    assert_eq!(v["b"]["at"]["y"].as_f64(), Some(20.0));
    let v = serde_json::to_value(transform_entity(&d, &mirror_y(0.0, 10.0), None).unwrap()).unwrap();
    assert_eq!((v["axis"].as_str(), v["at"].as_f64()), (Some("horizontal"), Some(-10.0)));
}

/// A DIN rail can be mirrored but not rotated, because rails are only horizontal.
/// DINレールは反転できるが、水平しか無いので回転はできない。
#[test]
fn a_din_rail_cannot_be_rotated() {
    let rail = entity(json!({"kind":"din_rail","id":id(1),"y":10.0,"x1":0.0,"x2":40.0}));
    let v = serde_json::to_value(transform_entity(&rail, &mirror_x(50.0, 0.0), None).unwrap()).unwrap();
    assert_eq!((v["x1"].as_f64(), v["x2"].as_f64()), (Some(100.0), Some(60.0)));
    let error = transform_entity(&rail, &rotate(0.0, 0.0), None).unwrap_err().to_string();
    assert!(error.contains("din_rail"), "{error}");
}

/// When only one part is selected, its placement point is the centre of the rotation.
/// 部品を1つだけ選んだときは、その部品の配置点が回転の中心になる。
#[test]
fn the_pivot_of_one_part_is_its_place() {
    let sheet = sheet_of(vec![sym(1, 11.0, 13.0)]);
    assert_eq!(selection_pivot(&sheet, &[], &[id(1)]), pt(11.0, 13.0));
}

/// When several things are selected, the grid-snapped centre of everything is the pivot.
/// 複数を選んだときは、全体を囲む四角の中心をグリッドに合わせた点が中心になる。
#[test]
fn the_pivot_of_many_things_is_their_snapped_centre() {
    let sheet = sheet_of(vec![sym(1, 10.0, 10.0), wire(2, &[(20.0, 10.0), (22.5, 25.0)])]);
    assert_eq!(selection_pivot(&sheet, &[], &[id(1), id(2)]), pt(17.5, 17.5));
}

/// With nothing selected the pivot is the origin.
/// 何も選んでいないときは原点を返す。
#[test]
fn the_pivot_of_nothing_is_the_origin() {
    assert_eq!(selection_pivot(&sheet_of(vec![]), &[], &[]), pt(0.0, 0.0));
}

/// A selection of shapes only turns around its own centre instead of the sheet corner.
/// 図形だけを選んだときは、用紙の角ではなく図形の中心のまわりを回る。
#[test]
fn the_pivot_of_shapes_is_their_centre() {
    let circle = entity(json!({"kind":"shape","id":id(1),"shape":"circle","points":pts(&[(50.0, 50.0), (60.0, 50.0)])}));
    let sheet = sheet_of(vec![circle]);
    assert_eq!(selection_pivot(&sheet, &[], &[id(1)]), pt(50.0, 50.0));
}

/// Moving a part along its wire keeps a two-point wire and only changes its length.
/// 配線に沿って部品を動かすと、水平な配線は2点のまま長さが変わる。
#[test]
fn a_straight_wire_changes_length() {
    let sheet = sheet_of(vec![sym(1, 20.0, 20.0), wire(2, &[(25.0, 20.0), (40.0, 20.0)])]);
    let p = plan(&sheet, &[1], moved(-5.0, 0.0));
    assert_eq!(points(&p, 2), pts(&[(20.0, 20.0), (40.0, 20.0)]));
}

/// Moving a part across its wire bends the wire into a Z shape with horizontal ends, and the far end stays.
/// 配線と直角に部品を動かすと、両端が水平に出るZ形に折れ、反対側の端は動かない。
#[test]
fn a_straight_wire_bends_into_a_z_shape() {
    let sheet = sheet_of(vec![sym(1, 20.0, 20.0), wire(2, &[(40.0, 20.0), (25.0, 20.0)])]);
    let p = plan(&sheet, &[1], moved(0.0, 10.0));
    let ps = points(&p, 2);
    assert_eq!(ps, pts(&[(40.0, 20.0), (32.5, 20.0), (32.5, 30.0), (25.0, 30.0)]));
    assert!(orthogonal(&ps));
}

/// The corner of an L-shaped wire slides so the wire stays three points long.
/// L字の配線は、部品を動かすと曲がり角が滑って3点のまま追従する。
#[test]
fn an_l_shaped_wire_slides_its_corner() {
    let sheet = sheet_of(vec![sym(1, 20.0, 20.0), wire(2, &[(40.0, 40.0), (40.0, 20.0), (25.0, 20.0)])]);
    let p = plan(&sheet, &[1], moved(0.0, 5.0));
    assert_eq!(points(&p, 2), pts(&[(40.0, 40.0), (40.0, 25.0), (25.0, 25.0)]));
}

/// A wire ending in a vertical segment bends into a Z shape with vertical exits.
/// 縦の区間で終わる配線を横に動かすと、縦に出るZ形になる。
#[test]
fn a_vertical_wire_bends_with_vertical_exits() {
    let sheet = sheet_of(vec![sym(1, 20.0, 20.0), wire(2, &[(25.0, 40.0), (25.0, 20.0)])]);
    let p = plan(&sheet, &[1], moved(5.0, 0.0));
    assert_eq!(points(&p, 2), pts(&[(25.0, 40.0), (25.0, 30.0), (30.0, 30.0), (30.0, 20.0)]));
}

/// A wire attached by its first point keeps the order of its points.
/// 始点がピンにつながる配線は、点の並び順を保ったまま追従する。
#[test]
fn a_wire_attached_by_its_first_point_keeps_its_direction() {
    let sheet = sheet_of(vec![sym(1, 20.0, 20.0), wire(2, &[(25.0, 20.0), (40.0, 20.0)])]);
    let p = plan(&sheet, &[1], moved(0.0, 10.0));
    let want = pts(&[(25.0, 30.0), (32.5, 30.0), (32.5, 20.0), (40.0, 20.0)]);
    assert_eq!(points(&p, 2), want);
    assert_eq!(p.changed_wires, vec![(id(2), want)]);
}

/// A following wire keeps its colour, size and net name.
/// 追従する配線は色や線径などの属性を保つ。
#[test]
fn a_following_wire_keeps_its_other_fields() {
    let sheet = sheet_of(vec![sym(1, 20.0, 20.0), wire(2, &[(25.0, 20.0), (40.0, 20.0)])]);
    let p = plan(&sheet, &[1], moved(5.0, 0.0));
    let Some(Entity::Wire(w)) = updated(&p, 2) else { panic!() };
    assert_eq!((w.color.as_str(), w.sq, w.net.as_deref()), ("red", 0.75, Some("N1")));
}

/// A wire ending in a slanted segment just moves its end to the new pin place.
/// 斜めの区間で終わる配線は、端の点を新しいピン位置に差し替える。
#[test]
fn a_slanted_wire_moves_its_end_straight() {
    let sheet = sheet_of(vec![sym(1, 20.0, 20.0), wire(2, &[(40.0, 30.0), (25.0, 20.0)])]);
    let p = plan(&sheet, &[1], moved(0.0, -5.0));
    assert_eq!(points(&p, 2), pts(&[(40.0, 30.0), (25.0, 15.0)]));
}

/// When the moved end lands on the far end, the wire keeps two points.
/// 端が反対側の端に重なる移動では、配線は2点のまま残る。
#[test]
fn a_collapsed_wire_keeps_two_points() {
    let sheet = sheet_of(vec![sym(1, 20.0, 20.0), wire(2, &[(25.0, 20.0), (40.0, 20.0)])]);
    let p = plan(&sheet, &[1], moved(15.0, 0.0));
    assert_eq!(points(&p, 2), pts(&[(40.0, 20.0), (40.0, 20.0)]));
}

/// A wire between two selected parts moves as it is.
/// 両端が選んだ部品につながる配線は、形を変えずにまとめて移動する。
#[test]
fn a_wire_between_two_selected_parts_moves_rigidly() {
    let sheet = sheet_of(vec![sym(1, 20.0, 20.0), sym(2, 50.0, 20.0), wire(3, &[(25.0, 20.0), (45.0, 20.0)])]);
    let p = plan(&sheet, &[1, 2], moved(0.0, 5.0));
    assert_eq!(p.rigid_ids, vec![id(1), id(2), id(3)]);
    assert!(p.updates.is_empty());
    assert_eq!(p.changed_wires, vec![(id(3), pts(&[(25.0, 25.0), (45.0, 25.0)]))]);
}

/// A selected wire is simply part of the things that move.
/// 選んだ配線は移動対象にそのまま含まれる。
#[test]
fn a_selected_wire_moves_with_the_selection() {
    let sheet = sheet_of(vec![sym(1, 20.0, 20.0), wire(2, &[(25.0, 20.0), (40.0, 20.0)])]);
    let p = plan(&sheet, &[1, 2], moved(5.0, 5.0));
    assert_eq!(p.rigid_ids, vec![id(1), id(2)]);
    assert_eq!(p.changed_wires, vec![(id(2), pts(&[(30.0, 25.0), (45.0, 25.0)]))]);
    assert!(p.updates.is_empty());
}

/// With following turned off, wires that are not selected do not change.
/// 追従を切ると、選んでいない配線は変わらない。
#[test]
fn wires_stay_when_following_is_off() {
    let sheet = sheet_of(vec![sym(1, 20.0, 20.0), wire(2, &[(25.0, 20.0), (40.0, 20.0)])]);
    let p = plan_with(&sheet, &[1], moved(0.0, 10.0), false);
    assert!(p.updates.is_empty() && p.changed_wires.is_empty());
}

/// A wire that is not on a pin does not change.
/// ピンにつながっていない配線は変わらない。
#[test]
fn an_unconnected_wire_is_not_touched() {
    let sheet = sheet_of(vec![sym(1, 20.0, 20.0), wire(2, &[(25.0, 22.5), (40.0, 22.5)])]);
    let p = plan(&sheet, &[1], moved(0.0, 10.0));
    assert!(p.updates.is_empty() && p.changed_wires.is_empty());
}

/// A movement of zero rewrites no wire.
/// 動きがゼロのときは配線を書き換えない。
#[test]
fn a_zero_movement_changes_no_wire() {
    let sheet = sheet_of(vec![sym(1, 20.0, 20.0), wire(2, &[(25.0, 20.0), (40.0, 20.0)])]);
    assert!(plan(&sheet, &[1], moved(0.0, 0.0)).changed_wires.is_empty());
}

/// When two wires meet on the moved pin, one of them grows to the pin and passes the old meeting place, so they stay joined.
/// 部品のピンに配線が2本つながっているときは、片方が元の接続位置を通ったままピンまで伸び、配線どうしの接続が切れない。
#[test]
fn two_wires_meeting_on_a_moved_pin_stay_joined() {
    let sheet = sheet_of(vec![
        sym(1, 20.0, 20.0),
        wire(2, &[(25.0, 20.0), (40.0, 20.0)]),
        wire(3, &[(25.0, 20.0), (25.0, 40.0)]),
    ]);
    let p = plan(&sheet, &[1], moved(0.0, -10.0));
    let grown: Vec<_> = [2, 3].into_iter().filter(|&n| updated(&p, n).is_some()).collect();
    assert_eq!(grown.len(), 1);
    let ps = points(&p, grown[0]);
    assert!(ps.contains(&pt(25.0, 20.0)));
    assert!(ps[0] == pt(25.0, 10.0) || ps[ps.len() - 1] == pt(25.0, 10.0));
    assert!(orthogonal(&ps));
}

/// A wire stays on a junction that sits on the moved pin.
/// ピンの位置に接続点があるときも、配線は元の接続位置を通ったままピンまで伸びる。
#[test]
fn a_wire_keeps_passing_a_junction_on_the_moved_pin() {
    let sheet = sheet_of(vec![
        sym(1, 20.0, 20.0),
        wire(2, &[(25.0, 20.0), (40.0, 20.0)]),
        wire(3, &[(25.0, 0.0), (25.0, 40.0)]),
        junction(4, 25.0, 20.0),
    ]);
    let p = plan(&sheet, &[1], moved(-10.0, 0.0));
    assert_eq!(points(&p, 2), pts(&[(15.0, 20.0), (40.0, 20.0)]));
}

/// After rotating a part its wire ends on the new pin and uses only horizontal and vertical segments.
/// 部品を回転すると配線の端は回転後のピンに乗り、すべての区間は水平か垂直のままになる。
#[test]
fn a_wire_follows_a_rotated_part_at_right_angles() {
    let sheet = sheet_of(vec![sym(1, 20.0, 20.0), wire(2, &[(25.0, 20.0), (40.0, 20.0)])]);
    let p = plan(&sheet, &[1], rotate(20.0, 20.0));
    let ps = points(&p, 2);
    assert_eq!((ps[0], ps[ps.len() - 1]), (pt(20.0, 25.0), pt(40.0, 20.0)));
    assert!(orthogonal(&ps) && p.rigid_ids.is_empty());
    let Some(Entity::Symbol(s)) = updated(&p, 1) else { panic!() };
    assert_eq!(s.rotation, 90);
}

/// After mirroring a part its wire ends on the mirrored pin and uses only horizontal and vertical segments.
/// 部品を左右反転すると配線の端は反転後のピンに乗り、すべての区間は水平か垂直のままになる。
#[test]
fn a_wire_follows_a_mirrored_part_at_right_angles() {
    let sheet = sheet_of(vec![sym(1, 20.0, 20.0), wire(2, &[(25.0, 20.0), (40.0, 20.0), (40.0, 30.0)])]);
    let p = plan(&sheet, &[1], mirror_x(20.0, 20.0));
    let ps = points(&p, 2);
    assert_eq!((ps[0], ps[ps.len() - 1]), (pt(15.0, 20.0), pt(40.0, 30.0)));
    assert!(orthogonal(&ps));
}

/// A wire with both ends on the selected part rotates together with the part.
/// 両端が同じ部品につながる配線は、部品と一緒に回転する。
#[test]
fn a_loop_wire_rotates_with_its_part() {
    let sheet = sheet_of(vec![sym(1, 20.0, 20.0), wire(2, &[(15.0, 20.0), (15.0, 10.0), (25.0, 10.0), (25.0, 20.0)])]);
    let p = plan(&sheet, &[1], rotate(20.0, 20.0));
    assert_eq!(points(&p, 2), pts(&[(20.0, 15.0), (30.0, 15.0), (30.0, 25.0), (20.0, 25.0)]));
}

/// When mirroring moves a pin to the far side, the wire goes around the part without touching the other pin.
/// 部品を左右に反転すると、配線はもう一方のピンに触れずに部品をよけて反対側へ回り込む。
#[test]
fn a_wire_goes_around_a_mirrored_part() {
    let sheet = sheet_of(vec![sym(1, 20.0, 20.0), wire(2, &[(0.0, 20.0), (15.0, 20.0)])]);
    let p = plan(&sheet, &[1], mirror_x(20.0, 20.0));
    let ps = points(&p, 2);
    assert_eq!((ps[0], ps[ps.len() - 1]), (pt(0.0, 20.0), pt(25.0, 20.0)));
    assert!(!on(&ps, pt(15.0, 20.0)));
    assert!(orthogonal(&ps));
}

/// After a quarter turn the following wire does not touch the other pin.
/// 部品を90度回しても、追従した配線はもう一方のピンに触れない。
#[test]
fn a_following_wire_avoids_the_other_pin_after_a_turn() {
    let sheet = sheet_of(vec![sym(1, 20.0, 20.0), wire(2, &[(20.0, 0.0), (15.0, 0.0), (15.0, 20.0)])]);
    let p = plan(&sheet, &[1], rotate(20.0, 20.0));
    let ps = points(&p, 2);
    assert_eq!(ps[ps.len() - 1], pt(20.0, 15.0));
    assert!(!on(&ps, pt(20.0, 25.0)));
    assert!(orthogonal(&ps));
}

/// With nothing in the way, the wire keeps the shortest shape.
/// ほかのピンが邪魔にならない移動では、回り込まずに最短の形のまま追従する。
#[test]
fn the_shortest_shape_is_kept_when_nothing_is_in_the_way() {
    let sheet = sheet_of(vec![sym(1, 20.0, 20.0), wire(2, &[(0.0, 20.0), (15.0, 20.0)])]);
    let p = plan(&sheet, &[1], moved(5.0, 0.0));
    assert_eq!(points(&p, 2), pts(&[(0.0, 20.0), (20.0, 20.0)]));
}

/// A following wire still passes through a junction on its middle, so the branch does not come off.
/// 配線の途中の接続点は、部品を動かしたあとも追従した配線が通るので、分岐が外れない。
#[test]
fn a_following_wire_keeps_a_junction_on_its_middle() {
    let sheet = sheet_of(vec![
        sym(1, 45.0, 20.0),
        wire(2, &[(0.0, 0.0), (0.0, 20.0), (40.0, 20.0)]),
        wire(3, &[(20.0, 40.0), (20.0, 20.0)]),
        junction(4, 20.0, 20.0),
    ]);
    let ps = points(&plan(&sheet, &[1], moved(0.0, 2.5)), 2);
    assert_eq!(ps[ps.len() - 1], pt(40.0, 22.5));
    assert!(on(&ps, pt(20.0, 20.0)) && orthogonal(&ps));
}

/// A net label placed on the middle of a wire stays on it, so the net name is not lost.
/// 配線の途中のネットラベルは、部品を動かしたあとも配線の上に残り、ネット名が消えない。
#[test]
fn a_following_wire_keeps_a_net_label_on_its_middle() {
    let sheet = sheet_of(vec![sym(1, 45.0, 20.0), wire(2, &[(0.0, 0.0), (0.0, 20.0), (40.0, 20.0)]), label(3, 20.0, 20.0, 0)]);
    let ps = points(&plan(&sheet, &[1], moved(0.0, 2.5)), 2);
    assert_eq!(ps[ps.len() - 1], pt(40.0, 22.5));
    assert!(on(&ps, pt(20.0, 20.0)));
}

/// A following wire does not run over a pin of a neighbouring part.
/// 追従した配線は、近くにある別の部品のピンの上を通らない。
#[test]
fn a_following_wire_avoids_neighbouring_pins() {
    let sheet = sheet_of(vec![sym(1, 45.0, 20.0), sym(2, 30.0, 22.5), wire(3, &[(30.0, 20.0), (40.0, 20.0)])]);
    let ps = points(&plan(&sheet, &[1], moved(0.0, 2.5)), 3);
    assert_eq!((ps[0], ps[ps.len() - 1]), (pt(30.0, 20.0), pt(40.0, 22.5)));
    assert!(!on(&ps, pt(35.0, 22.5)) && !on(&ps, pt(25.0, 22.5)));
}

/// A wire between two moved parts is carried along together with the junction and the branch on it.
/// 選んだ2つの部品の間の配線は形を変えずに一緒に動き、分岐した配線と接続点も付いていく。
#[test]
fn a_carried_wire_takes_its_junction_and_branch() {
    let sheet = sheet_of(vec![
        sym(1, 20.0, 20.0),
        sym(2, 40.0, 20.0),
        wire(3, &[(25.0, 20.0), (35.0, 20.0)]),
        wire(4, &[(30.0, 20.0), (30.0, 40.0)]),
        junction(5, 30.0, 20.0),
    ]);
    let p = plan(&sheet, &[1, 2], moved(0.0, 5.0));
    let mut rigid = p.rigid_ids.clone();
    rigid.sort();
    assert_eq!(rigid, vec![id(1), id(2), id(3), id(5)]);
    assert_eq!(points(&p, 4), pts(&[(30.0, 25.0), (30.0, 40.0)]));
}

/// A wire of zero length between two touching pins stretches again when one part moves away.
/// ピン同士が重なった位置の長さの無い配線は、片方の部品を離すとその間をつなぐ配線に戻る。
#[test]
fn a_zero_length_wire_stretches_between_parting_pins() {
    let sheet = sheet_of(vec![sym(1, 20.0, 20.0), sym(2, 30.0, 20.0), wire(3, &[(25.0, 20.0), (25.0, 20.0)])]);
    let p = plan(&sheet, &[2], moved(5.0, 0.0));
    assert_eq!(p.rigid_ids, vec![id(2)]);
    assert_eq!(points(&p, 3), pts(&[(25.0, 20.0), (30.0, 20.0)]));
}

/// The pin places after the edit include both the moved and the unmoved parts.
/// 変更後のピン位置には、動いた部品と動かない部品の両方のピンが含まれる。
#[test]
fn the_plan_reports_every_pin_after_the_edit() {
    let sheet = sheet_of(vec![sym(1, 20.0, 20.0), sym(2, 60.0, 20.0)]);
    let p = plan(&sheet, &[1], moved(0.0, 10.0));
    assert_eq!(p.pins_after, pts(&[(15.0, 30.0), (25.0, 30.0), (55.0, 20.0), (65.0, 20.0)]));
}

/// Pins of a part with an unknown definition are not counted.
/// 定義が見つからない部品のピンは数えない。
#[test]
fn a_part_without_a_definition_has_no_pins() {
    let sheet = sheet_of(vec![sym(1, 20.0, 20.0)]);
    let p = plan_transform(&sheet, &[], &|_| None, &[id(1)], &moved(0.0, 10.0), true).unwrap();
    assert!(p.pins_after.is_empty());
}

// ---- ここから下は `transform_entities` コマンド ----

fn engine_with(kind: SheetKind, entities: Vec<Entity>) -> (Engine, Uuid) {
    let mut project = Project::new("t");
    project.sheets = vec![sheet_of(entities)];
    project.sheets[0].kind = kind;
    let sheet_id = project.sheets[0].id;
    (Engine::new(project), sheet_id)
}

fn command(sheet_id: Uuid, ids: &[u128], transform: Transform, follow_wires: bool) -> Command {
    Command::TransformEntities { sheet_id, ids: ids.iter().map(|&n| id(n)).collect(), transform, follow_wires }
}

fn snapshot(engine: &Engine) -> BTreeMap<Uuid, serde_json::Value> {
    engine.project().sheets[0].entities.iter().map(|(k, v)| (*k, serde_json::to_value(v).unwrap())).collect()
}

fn wire_points(engine: &Engine, n: u128) -> Vec<Point> {
    let Entity::Wire(w) = &engine.project().sheets[0].entities[&id(n)] else { panic!() };
    w.points.clone()
}

/// Moving a part with the transform command drags its wire, and one undo restores everything.
/// 変形コマンドで部品を動かすと配線も付いてきて、元に戻す1回で全部戻る。
#[test]
fn moving_a_part_drags_its_wire_in_one_undo_step() {
    // 組み込みの抵抗器のピンは中心から ±7.5mm
    let (mut engine, sheet) = engine_with(SheetKind::Schematic, vec![sym(1, 20.0, 20.0), wire(2, &[(27.5, 20.0), (40.0, 20.0)])]);
    let before = snapshot(&engine);
    engine.execute(command(sheet, &[1], moved(0.0, 10.0), true)).unwrap();
    assert_eq!(wire_points(&engine, 2)[0], pt(27.5, 30.0));
    let after = snapshot(&engine);
    assert_eq!(engine.undo_depth(), 1);
    engine.undo().unwrap().unwrap();
    assert_eq!(snapshot(&engine), before);
    engine.redo().unwrap().unwrap();
    assert_eq!(snapshot(&engine), after);
}

/// The wires are dragged by default when the command does not say otherwise, and a missing pivot is chosen from the selection.
/// 指定が無ければ配線は付いてきて、回転の中心は選んだものから決まる。
#[test]
fn following_is_the_default_and_the_pivot_is_optional() {
    let (mut engine, sheet) = engine_with(SheetKind::Schematic, vec![sym(1, 20.0, 20.0), wire(2, &[(27.5, 20.0), (40.0, 20.0)])]);
    let cmd: Command = serde_json::from_value(json!({
        "type":"transform_entities","sheet_id":sheet,"ids":[id(1)],"transform":{"kind":"rotate"}
    }))
    .unwrap();
    engine.execute(cmd).unwrap();
    assert_eq!(wire_points(&engine, 2)[0], pt(20.0, 27.5));
}

/// With following turned off the part moves alone.
/// 追従を切ると部品だけが動く。
#[test]
fn following_can_be_turned_off() {
    let (mut engine, sheet) = engine_with(SheetKind::Schematic, vec![sym(1, 20.0, 20.0), wire(2, &[(27.5, 20.0), (40.0, 20.0)])]);
    engine.execute(command(sheet, &[1], moved(0.0, 10.0), false)).unwrap();
    assert_eq!(wire_points(&engine, 2), pts(&[(27.5, 20.0), (40.0, 20.0)]));
}

fn junctions(engine: &Engine) -> Vec<(Uuid, Point)> {
    engine.project().sheets[0]
        .entities
        .values()
        .filter_map(|e| match e {
            Entity::Junction(j) => Some((j.id, j.at)),
            _ => None,
        })
        .collect()
}

/// When a moved wire end lands on the middle of another wire a junction is added; undo removes it and redo brings back the same one.
/// 動かした配線の端がほかの配線の途中に乗ると接続点が足され、元に戻すと消え、やり直すと同じ接続点が戻る。
#[test]
fn a_junction_is_added_where_a_moved_end_lands_on_a_wire() {
    let (mut engine, sheet) = engine_with(
        SheetKind::Schematic,
        vec![wire(2, &[(30.0, 10.0), (30.0, 20.0)]), wire(3, &[(20.0, 30.0), (50.0, 30.0)])],
    );
    engine.execute(command(sheet, &[2], moved(0.0, 10.0), true)).unwrap();
    let added = junctions(&engine);
    assert_eq!(added.len(), 1, "{added:?}");
    assert_eq!(added[0].1, pt(30.0, 30.0));
    engine.undo().unwrap().unwrap();
    assert!(junctions(&engine).is_empty());
    engine.redo().unwrap().unwrap();
    assert_eq!(junctions(&engine), added);
}

/// A dragged wire that shrinks to nothing is removed, and undo restores it.
/// 追従して長さが無くなった配線は削除され、元に戻すと戻る。
#[test]
fn a_wire_dragged_down_to_nothing_is_removed() {
    let (mut engine, sheet) = engine_with(SheetKind::Schematic, vec![sym(1, 20.0, 20.0), wire(2, &[(27.5, 20.0), (40.0, 20.0)])]);
    let before = snapshot(&engine);
    engine.execute(command(sheet, &[1], moved(12.5, 0.0), true)).unwrap();
    assert!(!engine.project().sheets[0].entities.contains_key(&id(2)));
    engine.undo().unwrap().unwrap();
    assert_eq!(snapshot(&engine), before);
}

/// A wire between a pin and a net label is kept when the pin reaches the label, so the net name stays; the next step takes the label along.
/// 配線の端のネットラベルまでピンを寄せても、配線は消えずにネット名が残る。続けて動かすとラベルも一緒に動く。
#[test]
fn a_wire_to_a_net_label_is_kept_when_the_pin_reaches_the_label() {
    let (mut engine, sheet) =
        engine_with(SheetKind::Schematic, vec![sym(1, 20.0, 20.0), wire(2, &[(27.5, 20.0), (30.0, 20.0)]), label(3, 30.0, 20.0, 0)]);
    for _ in 0..2 {
        engine.execute(command(sheet, &[1], moved(2.5, 0.0), true)).unwrap();
    }
    assert_eq!(wire_points(&engine, 2), pts(&[(32.5, 20.0), (32.5, 20.0)]));
    let Entity::NetLabel(l) = &engine.project().sheets[0].entities[&id(3)] else { panic!() };
    assert_eq!(l.at, pt(32.5, 20.0));
}

/// An unknown id or sheet is refused and the drawing stays as it was.
/// 無いidや無いシートを指定すると拒否され、図面は変わらない。
#[test]
fn unknown_ids_and_sheets_are_refused() {
    let (mut engine, sheet) = engine_with(SheetKind::Schematic, vec![sym(1, 20.0, 20.0)]);
    let before = snapshot(&engine);
    let error = engine.execute(command(sheet, &[1, 9], moved(5.0, 0.0), true)).unwrap_err();
    assert!(matches!(error, CoreError::EntityNotFound(x) if x == id(9)), "{error}");
    let error = engine.execute(command(id(77), &[1], moved(5.0, 0.0), true)).unwrap_err();
    assert!(matches!(error, CoreError::SheetNotFound(_)), "{error}");
    assert_eq!(snapshot(&engine), before);
    assert_eq!(engine.undo_depth(), 0);
}

/// A movement of zero or an empty selection is not an edit, so no undo step appears.
/// 動きがゼロのときや何も選ばないときは編集にならず、元に戻す段は増えない。
#[test]
fn doing_nothing_adds_no_undo_step() {
    let (mut engine, sheet) = engine_with(SheetKind::Schematic, vec![sym(1, 20.0, 20.0)]);
    engine.execute(command(sheet, &[1], moved(0.0, 0.0), true)).unwrap();
    engine.execute(command(sheet, &[], rotate(0.0, 0.0), true)).unwrap();
    assert_eq!(engine.undo_depth(), 0);
}

/// Rotating a selection that contains a DIN rail is refused as a whole, naming the rail.
/// DINレールを含む選択の回転は全体が拒否され、理由にレールの種類が示される。
#[test]
fn a_selection_with_a_rail_is_not_rotated_partially() {
    let rail = entity(json!({"kind":"din_rail","id":id(1),"y":10.0,"x1":0.0,"x2":40.0}));
    let duct = entity(json!({"kind":"duct","id":id(2),"at":{"x":0.0,"y":20.0},"w":40.0,"h":10.0}));
    let (mut engine, sheet) = engine_with(SheetKind::Panel, vec![rail, duct]);
    let before = snapshot(&engine);
    let error = engine.execute(command(sheet, &[2, 1], rotate(0.0, 0.0), true)).unwrap_err();
    assert!(error.to_string().contains("din_rail"), "{error}");
    assert_eq!(snapshot(&engine), before);
}

/// A dimension that measures parts cannot be rotated without them, but turns together with them.
/// 部品を測る寸法線は部品を含めずに回転できず、部品と一緒なら回転できる。
#[test]
fn a_dimension_rotates_only_with_the_parts_it_measures() {
    let fp = |n: u128, x: f64| entity(json!({"kind":"footprint","id":id(n),"at":{"x":x,"y":0.0},"w":10.0,"h":10.0}));
    let dimension = entity(json!({"kind":"dimension","id":id(3),"axis":"horizontal","at":30.0,
        "a":{"kind":"footprint","id":id(1)},"b":{"kind":"footprint","id":id(2)}}));
    let (mut engine, sheet) = engine_with(SheetKind::Panel, vec![fp(1, 0.0), fp(2, 40.0), dimension]);
    let error = engine.execute(command(sheet, &[3], rotate(0.0, 0.0), true)).unwrap_err();
    assert!(error.to_string().contains("dimension"), "{error}");
    engine.execute(command(sheet, &[1, 2, 3], rotate(0.0, 0.0), true)).unwrap();
    let v = serde_json::to_value(&engine.project().sheets[0].entities[&id(3)]).unwrap();
    assert_eq!(v["axis"], "vertical");
}

/// Four quarter turns of a drawing with every kind of schematic drawing element return it to where it was.
/// 作図要素をまとめて90度ずつ4回回転すると、元の形に戻る。
#[test]
fn four_turns_bring_drawing_elements_back() {
    let entities = vec![
        entity(json!({"kind":"shape","id":id(1),"shape":"rect","points":pts(&[(10.0, 10.0), (30.0, 20.0)])})),
        entity(json!({"kind":"harness","id":id(2),"points":pts(&[(10.0, 30.0), (20.0, 30.0), (20.0, 40.0), (10.0, 40.0)]),"name":"W1"})),
        entity(json!({"kind":"text","id":id(3),"at":{"x":15.0,"y":15.0},"text":"a","height":3.0})),
        entity(json!({"kind":"wire_legend","id":id(4),"at":{"x":50.0,"y":50.0}})),
    ];
    let (mut engine, sheet) = engine_with(SheetKind::Schematic, entities);
    let before = snapshot(&engine);
    for _ in 0..4 {
        engine.execute(command(sheet, &[1, 2, 3, 4], rotate(100.0, 100.0), true)).unwrap();
    }
    let after = snapshot(&engine);
    for (key, value) in before {
        let text = |v: &serde_json::Value| v.to_string();
        assert_eq!(text(&after[&key]), text(&value));
    }
}

/// ネットごとのピン (「参照記号:ピン番号」) の組。
fn nets(engine: &Engine) -> std::collections::BTreeSet<Vec<String>> {
    let sheet = &engine.project().sheets[0];
    crate::netlist::extract_netlist(sheet, &crate::symbol::sheet_symbol_defs(sheet))
        .iter()
        .map(|n| {
            let mut pins: Vec<String> = n.pins.iter().map(|p| format!("{}:{}", p.reference, p.pin)).collect();
            pins.sort();
            pins
        })
        .filter(|pins| !pins.is_empty())
        .collect()
}

/// 前から図面にあったもの以外の配線。
fn new_wires(engine: &Engine, before: &BTreeMap<Uuid, serde_json::Value>) -> Vec<crate::model::Wire> {
    engine.project().sheets[0]
        .entities
        .values()
        .filter_map(|e| match e {
            Entity::Wire(w) if !before.contains_key(&w.id) => Some(w.clone()),
            _ => None,
        })
        .collect()
}

/// 抵抗器 R1 の右のピン (57.5, 50) が、R3 と R4 をつなぐ配線の角に載っている図面。
fn pin_on_a_corner() -> Vec<Entity> {
    vec![
        sym(1, 50.0, 50.0),
        entity(json!({"kind":"wire","id":id(2),"points":pts(&[(57.5, 40.0), (57.5, 50.0), (85.0, 50.0)]),
            "color":"red","sq":0.75,"net":"5","net_fixed":true,"length_m":1.5})),
        sym(3, 92.5, 50.0),
        part(4, 57.5, 32.5, 90, false),
    ]
}

/// Moving a part whose pin sits on the corner of a wire leaves that wire alone and adds a wire from the corner to the pin, so the connections stay the same; one undo removes it and redo brings back the same wire.
/// 配線の角に載っているピンの部品を動かすと、その配線は動かず、角からピンまでの配線が足されてつながりが保たれる。1回のundoで消え、やり直すと同じ配線が戻る。
#[test]
fn a_part_on_a_wire_corner_stays_connected_when_moved() {
    let (mut engine, sheet) = engine_with(SheetKind::Schematic, pin_on_a_corner());
    let (before, connected) = (snapshot(&engine), nets(&engine));
    engine.execute(command(sheet, &[1], moved(0.0, 10.0), true)).unwrap();
    assert_eq!(nets(&engine), connected);
    assert_eq!(wire_points(&engine, 2), pts(&[(57.5, 40.0), (57.5, 50.0), (85.0, 50.0)]));
    let added = new_wires(&engine, &before);
    assert_eq!(added.len(), 1, "{added:?}");
    assert_eq!(added[0].points, pts(&[(57.5, 50.0), (57.5, 60.0)]));
    assert_eq!((added[0].color.as_str(), added[0].sq, added[0].net.as_deref(), added[0].net_fixed), ("red", 0.75, Some("5"), true));
    assert_eq!(added[0].length_m, None, "長さは元の配線だけが持つ");
    assert_eq!(junctions(&engine).iter().map(|j| j.1).collect::<Vec<_>>(), pts(&[(57.5, 50.0)]));
    let after = snapshot(&engine);
    assert_eq!(engine.undo_depth(), 1);
    engine.undo().unwrap().unwrap();
    assert_eq!(snapshot(&engine), before);
    engine.redo().unwrap().unwrap();
    assert_eq!(snapshot(&engine), after);
}

/// Rotating or mirroring a part whose pin sits on a wire corner also keeps the connections, and the added wire goes around the part's other pin.
/// 配線の角に載っているピンの部品を回転・反転しても、つながりは保たれる。足される配線は、部品のほかのピンを避けて通る。
#[test]
fn a_part_on_a_wire_corner_stays_connected_when_turned() {
    for t in [rotate(50.0, 50.0), mirror_y(50.0, 60.0), mirror_x(40.0, 50.0)] {
        let (mut engine, sheet) = engine_with(SheetKind::Schematic, pin_on_a_corner());
        let (before, connected) = (snapshot(&engine), nets(&engine));
        engine.execute(command(sheet, &[1], t, true)).unwrap();
        assert_eq!(nets(&engine), connected, "{t:?}");
        let added = new_wires(&engine, &before);
        assert_eq!(added.len(), 1, "{t:?} {added:?}");
        assert!(orthogonal(&added[0].points), "{t:?} {added:?}");
        let after = snapshot(&engine);
        engine.undo().unwrap().unwrap();
        assert_eq!(snapshot(&engine), before);
        engine.redo().unwrap().unwrap();
        assert_eq!(snapshot(&engine), after);
    }
}

/// A pin on the middle of a straight wire gets a wire when it moves off the wire, and nothing is added while it only slides along the wire.
/// まっすぐな配線の途中に載っているピンは、配線から離れると配線が足される。配線に沿って動くだけなら何も足されない。
#[test]
fn a_part_on_the_middle_of_a_wire_stays_connected() {
    for (dx, dy, count) in [(10.0, 0.0, 1), (-20.0, 10.0, 1), (0.0, 10.0, 0)] {
        let (mut engine, sheet) = engine_with(
            SheetKind::Schematic,
            vec![sym(1, 50.0, 50.0), wire(2, &[(57.5, 20.0), (57.5, 90.0)]), part(3, 57.5, 12.5, 90, false), part(4, 57.5, 97.5, 90, false)],
        );
        let (before, connected) = (snapshot(&engine), nets(&engine));
        engine.execute(command(sheet, &[1], moved(dx, dy), true)).unwrap();
        assert_eq!(nets(&engine), connected, "{dx} {dy}");
        assert_eq!(new_wires(&engine, &before).len(), count, "{dx} {dy}");
    }
}

/// When a wire ends on a pin in the middle of another wire, moving the part stretches the ending wire and keeps all three connected with a junction.
/// 別の配線の途中にあるピンで終わる配線は、部品を動かすと伸び、元の位置に接続点が足されて3つともつながったままになる。
#[test]
fn a_tee_on_a_moved_pin_stays_connected() {
    let (mut engine, sheet) = engine_with(
        SheetKind::Schematic,
        vec![
            sym(1, 50.0, 50.0),
            wire(2, &[(57.5, 20.0), (57.5, 90.0)]),
            part(3, 57.5, 12.5, 90, false),
            wire(5, &[(85.0, 50.0), (57.5, 50.0)]),
            sym(6, 92.5, 50.0),
        ],
    );
    let (before, connected) = (snapshot(&engine), nets(&engine));
    engine.execute(command(sheet, &[1], moved(10.0, 10.0), true)).unwrap();
    assert_eq!(nets(&engine), connected);
    assert!(new_wires(&engine, &before).is_empty(), "伸びた配線でつながるので足さない");
    assert_eq!(junctions(&engine).iter().map(|j| j.1).collect::<Vec<_>>(), pts(&[(57.5, 50.0)]));
}

/// A wire that ends on one moved pin and passes another moved pin on the way keeps both pins connected.
/// 動かす部品のピンで終わり、途中で別の動かす部品のピンを通る配線は、両方のピンにつながったままになる。
#[test]
fn a_wire_ending_on_one_moved_pin_and_passing_another_keeps_both() {
    for (dx, dy) in [(10.0, 0.0), (-20.0, 10.0), (0.0, 10.0), (0.0, -5.0), (15.0, -10.0)] {
        let (mut engine, sheet) = engine_with(
            SheetKind::Schematic,
            vec![sym(1, 50.0, 50.0), sym(7, 50.0, 60.0), part(3, 57.5, 12.5, 90, false), wire(2, &[(57.5, 20.0), (57.5, 60.0)])],
        );
        let (before, connected) = (snapshot(&engine), nets(&engine));
        assert!(connected.contains(&vec!["R1:2".to_string(), "R3:2".to_string(), "R7:2".to_string()]), "{connected:?}");
        engine.execute(command(sheet, &[1, 7], moved(dx, dy), true)).unwrap();
        assert_eq!(nets(&engine), connected, "{dx} {dy}");
        engine.undo().unwrap().unwrap();
        assert_eq!(snapshot(&engine), before);
    }
}

// ---- 束になった配線 (`crate::wire_lanes`) ----

/// 部品の`side`側に、5mm間隔で`count`本のピンが並ぶ部品。基準位置からピンまで10mm。
fn comb(count: usize, side: PinDir) -> SymbolDef {
    let mut d = def();
    let pin = d.pins[0].clone();
    d.pins = (0..count)
        .map(|i| {
            let along = i as f64 * 5.0;
            let at = match side {
                PinDir::Down => pt(along, 10.0),
                PinDir::Up => pt(along, -10.0),
                PinDir::Right => pt(10.0, along),
                PinDir::Left => pt(-10.0, along),
            };
            PinDef { number: i.to_string(), at, dir: side, ..pin.clone() }
        })
        .collect();
    d
}

/// ピンから部品の外へ向かう、単位の向き。
fn away(side: PinDir) -> Point {
    match side {
        PinDir::Down => pt(0.0, 1.0),
        PinDir::Up => pt(0.0, -1.0),
        PinDir::Right => pt(1.0, 0.0),
        PinDir::Left => pt(-1.0, 0.0),
    }
}

/// (100,100) に置いた`comb`と、ピンから外へ`length`だけ伸びる配線の束。配線のidは`first`から`step`ずつ。
fn bundle(d: &SymbolDef, length: f64, first: u128, step: i128) -> Sheet {
    let mut all = vec![sym(1, 100.0, 100.0)];
    for (i, pin) in d.pins.iter().enumerate() {
        let (a, out) = (pt(100.0 + pin.at.x, 100.0 + pin.at.y), away(pin.dir));
        let id = (first as i128 + step * i as i128) as u128;
        all.push(wire(id, &[(a.x, a.y), (a.x + out.x * length, a.y + out.y * length)]));
    }
    sheet_of(all)
}

fn plan_def(d: &SymbolDef, sheet: &Sheet, ids: &[u128], t: Transform) -> TransformPlan {
    let ids: Vec<Uuid> = ids.iter().map(|&n| id(n)).collect();
    plan_transform(sheet, &[], &|_| Some(Cow::Borrowed(d)), &ids, &t, true).expect("plan")
}

/// 計画を当てたあとの図面 (次の操作の元にする)。
fn planned(d: &SymbolDef, sheet: &Sheet, ids: &[u128], t: Transform) -> Sheet {
    let plan = plan_def(d, sheet, ids, t);
    let mut after = sheet.clone();
    let Transform::Translate { dx, dy } = t else { panic!("平行移動だけ") };
    for id in &plan.rigid_ids {
        after.entities.get_mut(id).unwrap().translate(dx, dy);
    }
    for e in plan.updates {
        after.entities.insert(e.id(), e);
    }
    for id in &plan.stale {
        after.entities.remove(id);
    }
    after
}

fn shapes(sheet: &Sheet) -> Vec<Vec<Point>> {
    sheet.entities.values().filter_map(|e| if let Entity::Wire(w) = e { Some(w.points.clone()) } else { None }).collect()
}

/// 2つの形の区間どうしの関係: 重なっている長さがあるか、近すぎる (グリッド1つ分より近く並ぶ) か、交差するか。
fn relation(a: &[Point], b: &[Point]) -> (bool, bool, bool) {
    let (mut on, mut close, mut cross) = (false, false, false);
    for s in a.windows(2) {
        for t in b.windows(2) {
            let flat = |s: &[Point]| (s[0].y - s[1].y).abs() < 1e-6;
            let span = |s: &[Point], x: bool| {
                let (p, q) = if x { (s[0].x, s[1].x) } else { (s[0].y, s[1].y) };
                (p.min(q), p.max(q))
            };
            if flat(s) == flat(t) {
                let (p, q) = (span(s, flat(s)), span(t, flat(s)));
                let gap = if flat(s) { (s[0].y - t[0].y).abs() } else { (s[0].x - t[0].x).abs() };
                if p.1.min(q.1) - p.0.max(q.0) > 0.01 {
                    on |= gap < 0.01;
                    close |= gap < 2.49;
                }
            } else {
                let (h, v) = if flat(s) { (s, t) } else { (t, s) };
                let (x, y) = (v[0].x, h[0].y);
                let (r, c) = (span(h, true), span(v, false));
                cross |= x > r.0 - 0.01 && x < r.1 + 0.01 && y > c.0 - 0.01 && y < c.1 + 0.01;
            }
        }
    }
    (on, close, cross)
}

/// すべての組が、重ならず、グリッド1つ分以上離れ、交差も接触もしない。
fn apart(paths: &[Vec<Point>]) {
    for (i, a) in paths.iter().enumerate() {
        assert!(orthogonal(a), "{a:?}");
        for b in &paths[i + 1..] {
            assert_eq!(relation(a, b), (false, false, false), "{a:?}\n{b:?}");
        }
    }
}

/// Wires that leave a part side by side stay apart when the part is moved sideways: each one turns at its own height, at least one grid pitch from the next, and none of them cross. This holds for wires on all four sides, for both directions of the move and for any order in which the wires were drawn.
/// 部品から並んで出ている配線は、部品を横へ動かしても離れたままになる。1本ずつ違う高さで曲がり、間隔はグリッド1つ分以上で、交差もしない。部品の上下左右のどの側の配線でも、どちらへ動かしても、配線をどの順に描いても同じ。
#[test]
fn a_bundle_turns_as_a_staircase_in_all_directions() {
    for side in [PinDir::Down, PinDir::Up, PinDir::Right, PinDir::Left] {
        let d = comb(3, side);
        for (first, step) in [(10, 1), (12, -1)] {
            let sheet = bundle(&d, 60.0, first, step);
            for by in [22.5, -22.5, 5.0, -5.0, 10.0, -7.5] {
                for along in [0.0, 5.0, -5.0] {
                    let out = away(side);
                    let t = moved(out.y.abs() * by + out.x * along, out.x.abs() * by + out.y * along);
                    let after = planned(&d, &sheet, &[1], t);
                    let paths = shapes(&after);
                    apart(&paths);
                    assert!(paths.iter().all(|p| p.len() == 4), "{side:?} {t:?} {paths:?}");
                }
            }
        }
    }
}

/// A bundle of forty wires still finds a separate place for every wire when there is room.
/// 40本の束でも、場所があれば1本ずつ別の通り道になる。
#[test]
fn a_bundle_of_forty_wires_stays_apart() {
    let d = comb(40, PinDir::Down);
    let sheet = bundle(&d, 150.0, 10, 1);
    apart(&shapes(&planned(&d, &sheet, &[1], moved(-30.0, 0.0))));
}

/// A bundle returns to straight wires when the part is moved away and back, and moving in several steps leaves no more bends than moving once.
/// 部品を動かして元の位置へ戻すと、束はまっすぐな配線に戻る。何回かに分けて動かしても、1回で動かしたときより曲がりは増えない。
#[test]
fn a_bundle_comes_back_and_does_not_collect_bends() {
    let d = comb(3, PinDir::Down);
    let sheet = bundle(&d, 60.0, 10, 1);
    let start = shapes(&sheet);
    let away = planned(&d, &sheet, &[1], moved(22.5, 5.0));
    assert_eq!(shapes(&planned(&d, &away, &[1], moved(-22.5, -5.0))), start);
    let mut steps = sheet.clone();
    for _ in 0..9 {
        steps = planned(&d, &steps, &[1], moved(2.5, 0.0));
        apart(&shapes(&steps));
    }
    assert!(shapes(&steps).iter().all(|p| p.len() == 4), "{:?}", shapes(&steps));
    for _ in 0..9 {
        steps = planned(&d, &steps, &[1], moved(-2.5, 0.0));
    }
    assert_eq!(shapes(&steps), start);
}

/// Wires that already have bends keep them and slide their corners; only a wire that would lie on another one gets a new place.
/// すでに曲がっている配線は、その曲がりを保ったまま角が動く。ほかの配線に重なる配線だけが別の場所を通る。
#[test]
fn a_bundle_with_bends_keeps_its_bends() {
    let d = comb(3, PinDir::Down);
    // 入れ子のL字2本と、まっすぐな1本
    let sheet = sheet_of(vec![
        sym(1, 100.0, 100.0),
        wire(10, &[(100.0, 110.0), (100.0, 170.0)]),
        wire(11, &[(105.0, 110.0), (105.0, 140.0), (160.0, 140.0)]),
        wire(12, &[(110.0, 110.0), (110.0, 130.0), (160.0, 130.0)]),
    ]);
    let after = planned(&d, &sheet, &[1], moved(15.0, 0.0));
    let paths = shapes(&after);
    assert_eq!(paths[1], pts(&[(120.0, 110.0), (120.0, 140.0), (160.0, 140.0)]));
    assert_eq!(paths[2], pts(&[(125.0, 110.0), (125.0, 130.0), (160.0, 130.0)]));
    for (i, a) in paths.iter().enumerate() {
        for b in &paths[i + 1..] {
            let (on, close, _) = relation(a, b);
            assert!(!on && !close, "{paths:?}");
        }
    }
}

/// Followed wires keep passing under the dots of their branches, so the branches stay connected.
/// 途中に分岐の接続点がある配線は、追従しても接続点の下を通り続け、分岐はつながったままになる。
#[test]
fn a_bundle_keeps_its_branch_dots() {
    let d = comb(3, PinDir::Down);
    let mut sheet = bundle(&d, 60.0, 10, 1);
    for (i, x) in [100.0, 105.0, 110.0].into_iter().enumerate() {
        let (n, y) = (i as u128, 150.0 + 5.0 * i as f64);
        for e in [junction(20 + n, x, y), wire(30 + n, &[(x, y), (170.0, y)])] {
            sheet.entities.insert(e.id(), e);
        }
    }
    for t in [moved(22.5, 0.0), moved(-22.5, 0.0), moved(10.0, 5.0)] {
        let after = planned(&d, &sheet, &[1], t);
        for (n, x) in [100.0, 105.0, 110.0].into_iter().enumerate() {
            let n = n as u128;
            let Entity::Junction(dot) = &after.entities[&id(20 + n)] else { panic!() };
            assert_eq!(dot.at, pt(x, 150.0 + 5.0 * n as f64));
            let Entity::Wire(w) = &after.entities[&id(10 + n)] else { panic!() };
            assert!(on_path(dot.at, &w.points), "{:?}", w.points);
        }
        let paths = shapes(&after);
        apart(&paths[..3]);
    }
}

/// A followed wire does not lie on, or run closer than one grid pitch beside, a wire that stays where it is, and it does not touch the end of that wire.
/// 追従する配線は、動かない配線の上に重ならず、グリッド1つ分より近くにも並ばず、その端にも触れない。
#[test]
fn a_bundle_avoids_wires_that_stay() {
    let d = comb(3, PinDir::Down);
    let mut sheet = bundle(&d, 60.0, 10, 1);
    // 曲がりの高さ (y=140) に、動かない配線が2本ある。片方は束の行き先の手前で終わる
    for e in [wire(20, &[(115.0, 140.0), (180.0, 140.0)]), wire(21, &[(112.5, 137.5), (112.5, 130.0)])] {
        sheet.entities.insert(e.id(), e);
    }
    let after = planned(&d, &sheet, &[1], moved(22.5, 0.0));
    let paths = shapes(&after);
    for a in &paths[..3] {
        for b in &paths[3..] {
            let (on, close, _) = relation(a, b);
            assert!(!on && !close, "{a:?} {b:?}");
        }
        for end in [pt(115.0, 140.0), pt(112.5, 137.5), pt(112.5, 130.0)] {
            assert!(!on_path(end, a), "{a:?}");
        }
    }
    apart(&paths[..3]);
}

/// When there is no room for every wire, wires may stay on top of each other, but none of them touches a pin or an end of another wire, so nothing gets connected.
/// 全部の配線を分ける場所が無いときは、配線が重なったままになることがある。その場合も、ほかの配線のピンや端には触れないので、つながることはない。
#[test]
fn without_room_wires_overlap_but_never_connect() {
    let d = comb(3, PinDir::Down);
    // 配線の長さは5mm。曲がれる高さは途中の1つだけ
    let mut sheet = bundle(&d, 5.0, 10, 1);
    // まわりを、別のネットの配線の端で囲む
    for (i, x) in (0..=24).map(|i| (i, 80.0 + 2.5 * i as f64)) {
        for (k, y) in [105.0, 120.0].into_iter().enumerate() {
            if y < 110.0 && (87.5..=122.5).contains(&x) {
                continue;
            }
            let out = if y < 110.0 { -40.0 } else { 40.0 };
            let e = wire(100 + i + 100 * k as u128, &[(x, y), (x, y + out)]);
            sheet.entities.insert(e.id(), e);
        }
    }
    let after = planned(&d, &sheet, &[1], moved(10.0, 0.0));
    let foreign: Vec<Point> = after
        .entities
        .iter()
        .filter(|(&w, _)| w >= id(100))
        .filter_map(|(_, e)| if let Entity::Wire(w) = e { Some([w.points[0], w.points[1]]) } else { None })
        .flatten()
        .collect();
    for n in 0..3 {
        let Entity::Wire(w) = &after.entities[&id(10 + n)] else { panic!() };
        assert_eq!(w.points[0], pt(110.0 + 5.0 * n as f64, 110.0));
        assert_eq!(*w.points.last().unwrap(), pt(100.0 + 5.0 * n as f64, 115.0));
        assert!(foreign.iter().all(|&p| !on_path(p, &w.points)), "{:?}", w.points);
        // 束の中でも、ほかの配線のピンと端には触れない
        for m in (0..3).filter(|&m| m != n) {
            for p in [pt(110.0 + 5.0 * m as f64, 110.0), pt(100.0 + 5.0 * m as f64, 115.0)] {
                assert!(!on_path(p, &w.points), "{:?} {p:?}", w.points);
            }
        }
    }
}

/// When a part is turned over, its wires go around the part instead of running back through it.
/// 部品を上下に反転すると、配線は部品の図形の上を通らず、部品の外側を回ってピンに入る。
#[test]
fn wires_go_around_a_part_that_was_turned_over() {
    let mut d = comb(3, PinDir::Down);
    let top: Vec<PinDef> = comb(3, PinDir::Up).pins;
    d.pins.extend(top);
    // 下側のピンからの配線だけがある
    let sheet = bundle(&comb(3, PinDir::Down), 60.0, 10, 1);
    let plan = plan_def(&d, &sheet, &[1], Transform::MirrorY { pivot: None });
    for (_, points) in &plan.changed_wires {
        let last = points[0];
        assert!((last.y - 90.0).abs() < 1e-6, "{points:?}");
        assert!(points[1].y <= 90.0, "上のピンには上から入る: {points:?}");
        // 部品の範囲 (x 100〜110、y 90〜110) の中を通らない
        for s in points.windows(2) {
            let mid = pt((s[0].x + s[1].x) / 2.0, (s[0].y + s[1].y) / 2.0);
            assert!(!(mid.x > 100.0 && mid.x < 110.0 && mid.y > 90.0 && mid.y < 110.0), "{points:?}");
        }
    }
}

/// Following wires keep their wire number, length, color, size and terminations, and undo restores the drawing exactly.
/// 追従した配線は、線番・長さ・線色・線径・端末処理を保つ。元に戻すと、図面は完全に元どおりになる。
#[test]
fn a_followed_bundle_keeps_its_data_and_undoes_exactly() {
    let mut sheet = sheet_of(vec![
        entity(json!({"kind":"symbol","id":id(1),"symbol_id":"contactor_3p","at":{"x":100.0,"y":100.0},"rotation":0,"mirror":false,"reference":"K1"})),
    ]);
    let defs = crate::symbol::builtin_symbols();
    let contactor = defs.iter().find(|d| d.id == "contactor_3p").expect("contactor");
    for (i, pin) in contactor.pins.iter().filter(|p| p.dir == PinDir::Down).enumerate() {
        let (x, y) = (100.0 + pin.at.x, 100.0 + pin.at.y);
        let e = entity(json!({"kind":"wire","id":id(10 + i as u128),"points":pts(&[(x, y), (x, y + 60.0)]),"color":"black","sq":5.5,
            "length_m":1.5,"net":format!("U{i}"),"part_no":"SAMPLE-W"}));
        sheet.entities.insert(e.id(), e);
    }
    let mut project = Project::new("p");
    let sheet_id = sheet.id;
    project.sheets.push(sheet);
    let mut engine = Engine::new(project);
    let before = serde_json::to_value(engine.project().sheet(sheet_id).unwrap()).unwrap();
    engine
        .execute(Command::TransformEntities { sheet_id, ids: vec![id(1)], transform: moved(22.5, 0.0), follow_wires: true })
        .expect("transform");
    let after = engine.project().sheet(sheet_id).unwrap();
    apart(&shapes(after));
    for n in 10..13 {
        let (Entity::Wire(w), old) = (&after.entities[&id(n)], &before["entities"][id(n).to_string()]) else { panic!() };
        let mut new = serde_json::to_value(Entity::Wire(w.clone())).unwrap();
        assert_ne!(new["points"], old["points"]);
        new["points"] = old["points"].clone();
        assert_eq!(&new, old);
    }
    engine.undo().unwrap();
    assert_eq!(serde_json::to_value(engine.project().sheet(sheet_id).unwrap()).unwrap(), before);
}

/// `p` が折れ線の上 (端を含む) にあるか。
fn passes(ps: &[Point], x: f64, y: f64) -> bool {
    ps.windows(2).any(|s| {
        let (a, b) = (s[0], s[1]);
        (a.x == b.x && x == a.x && (y - a.y) * (y - b.y) <= 0.0) || (a.y == b.y && y == a.y && (x - a.x) * (x - b.x) <= 0.0)
    })
}

/// 計画のあとの配線の形 (変わらない配線は元の形)。
fn shape(sheet: &Sheet, plan: &TransformPlan, n: u128) -> Vec<Point> {
    plan.changed_wires.iter().find(|w| w.0 == id(n)).map(|w| w.1.clone()).unwrap_or_else(|| match &sheet.entities[&id(n)] {
        Entity::Wire(w) => w.points.clone(),
        _ => unreachable!(),
    })
}

/// 部品1と2のピンだけを (30, 40) で結ぶスターの分かれ目 (配線3, 4, 5と接続点6)。
fn star(more: Vec<Entity>) -> Sheet {
    let mut all = vec![
        sym(1, 20.0, 20.0),
        sym(2, 40.0, 20.0),
        wire(3, &[(25.0, 20.0), (25.0, 40.0), (30.0, 40.0)]),
        wire(4, &[(35.0, 20.0), (35.0, 40.0), (30.0, 40.0)]),
        wire(5, &[(45.0, 20.0), (45.0, 50.0), (30.0, 50.0), (30.0, 40.0)]),
        junction(6, 30.0, 40.0),
    ];
    all.extend(more);
    sheet_of(all)
}

/// A star point that joins only pins of the moved parts moves with them, together with its wires and its junction.
/// 動かす部品のピンだけを結ぶ分かれ目 (スター結線の中性点など) は、配線と接続点ごと一緒に動く。
#[test]
fn a_star_point_of_the_moved_parts_moves_with_them() {
    let p = plan(&star(vec![]), &[1, 2], moved(20.0, 0.0));
    let mut ids = p.rigid_ids.clone();
    ids.sort();
    assert_eq!(ids, (1..=6).map(id).collect::<Vec<_>>());
    assert!(p.updates.is_empty());
}

/// A star point stays where it is when a part that stays is joined to it, or when moving it would touch another net.
/// 分かれ目に動かさない部品もつながっているときと、一緒に動かすと別のネットに触れるときは、分かれ目は元の位置に残る。
#[test]
fn a_star_point_shared_with_other_things_stays() {
    let joined = star(vec![sym(7, 35.0, 60.0), wire(8, &[(30.0, 60.0), (30.0, 50.0)]), junction(9, 30.0, 50.0)]);
    let p = plan(&joined, &[1, 2], moved(20.0, 0.0));
    assert_eq!(p.rigid_ids, [id(1), id(2)]);
    assert!((3..=5).all(|n| passes(&shape(&joined, &p, n), 30.0, 40.0)));

    let blocked = star(vec![wire(7, &[(50.0, 40.0), (80.0, 40.0)])]);
    let p = plan(&blocked, &[1, 2], moved(20.0, 0.0));
    assert_eq!(p.rigid_ids, [id(1), id(2)]);
    assert!((3..=5).all(|n| !passes(&shape(&blocked, &p, n), 50.0, 40.0)));
}

/// A wire between two moved parts bends around a pin of a part that stays instead of touching it.
/// 動かす2つの部品の間の配線は、動いた先にある動かない部品のピンを避けて曲がる。
#[test]
fn a_wire_between_moved_parts_avoids_other_pins() {
    let sheet = sheet_of(vec![
        sym(1, 20.0, 20.0),
        sym(2, 80.0, 20.0),
        wire(3, &[(25.0, 20.0), (75.0, 20.0)]),
        sym(4, 55.0, 40.0),
        wire(5, &[(60.0, 40.0), (60.0, 60.0)]),
    ]);
    let path = shape(&sheet, &plan(&sheet, &[1, 2], moved(0.0, 20.0)), 3);
    assert_eq!([path[0], path[path.len() - 1]], [pt(25.0, 40.0), pt(75.0, 40.0)]);
    assert!(orthogonal(&path) && !passes(&path, 50.0, 40.0) && !passes(&path, 60.0, 40.0), "{path:?}");
}

/// A wire selected with a part stays on the pin of a part that is not moved; without following, or alone, it moves as it is.
/// 部品と一緒に選んだ配線は、動かない部品のピンから外れない。配線を追従させないときと、配線だけを選んだときは、そのままの形で動く。
#[test]
fn a_selected_wire_stays_on_a_part_that_stays() {
    let sheet = sheet_of(vec![sym(1, 20.0, 20.0), sym(2, 80.0, 20.0), wire(3, &[(25.0, 20.0), (75.0, 20.0)])]);
    let p = plan(&sheet, &[1, 3], moved(0.0, 10.0));
    assert_eq!(p.rigid_ids, [id(1)]);
    assert_eq!(p.changed_wires, plan(&sheet, &[1], moved(0.0, 10.0)).changed_wires);
    let path = shape(&sheet, &p, 3);
    assert_eq!([path[0], path[path.len() - 1]], [pt(25.0, 30.0), pt(75.0, 20.0)]);
    assert_eq!(plan_with(&sheet, &[1, 3], moved(0.0, 10.0), false).rigid_ids, [id(1), id(3)]);
    assert_eq!(plan(&sheet, &[3], moved(0.0, 10.0)).rigid_ids, [id(3)]);
}

/// A pin that stays on the middle of a wire between two moved parts (a connector contact) keeps its connection.
/// 動かす2つの部品の間の配線の途中に載っている、動かない部品のピン (コネクタの接点など) は、つながったまま残る。
#[test]
fn a_staying_pin_on_the_middle_of_a_wire_stays_connected() {
    let sheet = sheet_of(vec![sym(1, 20.0, 20.0), sym(2, 80.0, 20.0), wire(3, &[(25.0, 20.0), (75.0, 20.0)]), sym(4, 55.0, 20.0)]);
    let path = shape(&sheet, &plan(&sheet, &[1, 2], moved(0.0, 10.0)), 3);
    assert!(passes(&path, 50.0, 20.0), "{path:?}");
    assert_eq!([path[0], path[path.len() - 1]], [pt(25.0, 30.0), pt(75.0, 30.0)]);
}

/// A net label placed directly on a pin moves with the part; with a wire on the same pin, the label stays on the wire.
/// ピンに直接置いたネットラベルは、部品と一緒に動く。同じピンに配線もあるときは、ラベルは配線の上に残る。
#[test]
fn a_label_on_a_pin_moves_with_the_part() {
    let alone = sheet_of(vec![sym(1, 20.0, 20.0), label(2, 25.0, 20.0, 0)]);
    assert_eq!(plan(&alone, &[1], moved(10.0, 0.0)).rigid_ids, [id(1), id(2)]);
    assert_eq!(plan_with(&alone, &[1], moved(10.0, 0.0), false).rigid_ids, [id(1)]);
    let wired = sheet_of(vec![sym(1, 20.0, 20.0), label(2, 25.0, 20.0, 0), wire(3, &[(25.0, 20.0), (25.0, 60.0)])]);
    let p = plan(&wired, &[1], moved(10.0, 0.0));
    assert_eq!(p.rigid_ids, [id(1)]);
    assert!(passes(&shape(&wired, &p, 3), 25.0, 20.0));
}

fn connections(engine: &Engine) -> Vec<Vec<Uuid>> {
    let sheet = &engine.project().sheets[0];
    let mut nets: Vec<Vec<Uuid>> = crate::netlist::extract_netlist(sheet, &crate::symbol::sheet_symbol_defs(sheet))
        .into_iter()
        .map(|n| n.wire_ids)
        .collect();
    nets.iter_mut().for_each(|n| n.sort());
    nets.sort();
    nets
}

/// Turning or flipping a selection is refused when it would join separate nets, and nothing changes.
/// 選んだものを回転・反転すると別々の接続がつながる場合は、操作を断り、図面を変えない。
#[test]
fn turning_a_selection_never_changes_the_net_list() {
    // 回転: (0,0)-(20,0) は中心 (10,0) で縦になり、下の端が右の配線の途中に載る
    // 反転: (0,0)-(10,0) は x=15 で折り返すと (30,0)-(20,0) になり、端が縦の配線の途中に載る
    let cases = [
        (vec![wire(1, &[(0.0, 0.0), (20.0, 0.0)]), wire(2, &[(0.0, 10.0), (20.0, 10.0)])], rotate(10.0, 0.0)),
        (vec![wire(1, &[(0.0, 0.0), (10.0, 0.0)]), wire(2, &[(30.0, -5.0), (30.0, 5.0)])], mirror_x(15.0, 0.0)),
        (vec![wire(1, &[(0.0, 0.0), (0.0, 10.0)]), wire(2, &[(-5.0, 30.0), (5.0, 30.0)])], mirror_y(0.0, 20.0)),
        // 接続点が別の接続の配線の途中に載る
        (vec![wire(1, &[(0.0, 0.0), (10.0, 0.0)]), junction(3, 0.0, 0.0), wire(2, &[(30.0, -5.0), (30.0, 5.0)])], mirror_x(15.0, 0.0)),
    ];
    for (entities, t) in cases {
        let ids: Vec<u128> = entities.iter().map(|e| e.id().as_u128()).filter(|&n| n != 2).collect();
        let (mut engine, sheet) = engine_with(SheetKind::Schematic, entities);
        let (before, nets) = (snapshot(&engine), connections(&engine));
        let result = engine.execute(command(sheet, &ids, t, true));
        let error = result.expect_err(&format!("{t:?}: {nets:?} -> {:?}", connections(&engine))).to_string();
        assert!(error.contains("接続が変わる"), "{error}");
        assert_eq!(snapshot(&engine), before);
        assert_eq!(engine.undo_depth(), 0);
    }
}

/// A definition line of a cable follows the terminal strip its wires are on when the strip is moved, so it still crosses every core; one undo restores it.
/// 端子台を動かすと、その配線にかかるケーブルの定義線が付いてきて、全部の芯を横切ったままになる。元に戻す1回で元の位置に戻る。
#[test]
fn a_cable_definition_line_follows_the_moved_terminal_strip() {
    for (dx, dy) in [(0.0, 30.0), (30.0, 0.0), (0.0, -20.0)] {
        // 抵抗器のピンは中心から ±7.5mm。右のピンから出る2本の配線を定義線が横切る
        let entities = vec![
            sym(1, 20.0, 40.0),
            sym(2, 20.0, 50.0),
            wire(3, &[(27.5, 40.0), (100.0, 40.0)]),
            wire(4, &[(27.5, 50.0), (100.0, 50.0)]),
        ];
        let (mut engine, sheet) = engine_with(SheetKind::Schematic, entities);
        let cable = json!({"id": id(9), "reference": "W1", "core_count": 0, "points": [pt(35.0, 35.0), pt(45.0, 55.0)]});
        engine.execute(Command::AddCable { sheet_id: sheet, cable: serde_json::from_value(cable).unwrap() }).unwrap();
        let before = snapshot(&engine);
        engine.execute(command(sheet, &[1, 2], moved(dx, dy), true)).unwrap();
        let Entity::Cable(c) = &engine.project().sheets[0].entities[&id(9)] else { panic!() };
        let crossed = crate::cable::crossed_wires(&engine.project().sheets[0], c.points[0], c.points[1]);
        assert_eq!(crossed.iter().map(|w| w.0).collect::<Vec<_>>(), [id(3), id(4)], "{dx},{dy}: {:?}", c.points);
        engine.undo().unwrap().unwrap();
        assert_eq!(snapshot(&engine), before);
    }
}

/// Turning a selection is still refused for a wire end that joins another net when a part in the selection only swaps its own two pins.
/// 選んだ部品の2つのピンが入れ替わるだけのときも、一緒に選んだ配線の端がほかの接続につながる反転は断る。
#[test]
fn a_part_that_swaps_its_pins_does_not_excuse_a_joining_wire() {
    for follows in [true, false] {
        // 部品は x=20 で左右が入れ替わる。配線5の端は (35,50) に移り、縦の配線6の途中に載る
        let entities = vec![
            sym(1, 20.0, 40.0),
            wire(3, &[(27.5, 40.0), (60.0, 40.0)]),
            wire(4, &[(12.5, 40.0), (0.0, 40.0)]),
            wire(5, &[(0.0, 50.0), (5.0, 50.0)]),
            wire(6, &[(35.0, 45.0), (35.0, 55.0)]),
        ];
        let (mut engine, sheet) = engine_with(SheetKind::Schematic, entities);
        let ids: &[u128] = if follows { &[1, 5] } else { &[1, 3, 4, 5] };
        let result = engine.execute(command(sheet, ids, mirror_x(20.0, 40.0), true));
        assert!(result.is_err_and(|e| e.to_string().contains("接続が変わる")), "{ids:?}: {:?}", connections(&engine));
    }
}

/// Turning a wire away from the wire it branched from is allowed, because it joins nothing.
/// 枝分かれしていた配線を回転して離すだけなら、何もつながらないので実行する。
#[test]
fn turning_a_branch_away_from_its_wire_is_allowed() {
    let entities = vec![
        wire(1, &[(0.0, 0.0), (20.0, 0.0)]),
        wire(2, &[(10.0, 0.0), (10.0, 20.0)]),
        junction(3, 10.0, 0.0),
    ];
    let (mut engine, sheet) = engine_with(SheetKind::Schematic, entities);
    let before = snapshot(&engine);
    engine.execute(command(sheet, &[2], rotate(10.0, 10.0), true)).unwrap();
    assert_eq!(connections(&engine), [vec![id(1)], vec![id(2)]]);
    engine.undo().unwrap().unwrap();
    assert_eq!(snapshot(&engine), before);
}

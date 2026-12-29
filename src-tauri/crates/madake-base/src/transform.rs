//! 部品・図形の移動・90度回転・反転と、部品のピンにつながった配線の追従。
//!
//! 画面側 `src/tools/connectedTransform.ts` (計画) と `src/tools/controller.ts` の
//! `commitPlan` (長さの無くなった配線の削除・接続点の追加と削除) と同じ結果になるようにしてある
//! (madake-coreの`tests/fixtures/wire_follow_cases.json` を両方のテストが読んで確かめる)。片方だけを変えないこと。
//! 配線どうしが重ならないように通り道を分ける規則は [`crate::wire_lanes`]。
//! 図面は書き換えず、[`crate::command::Command::TransformEntities`] が流すコマンド列を作る
//! ([`transform_commands`])。座標は用紙mm (左上原点、Y下向き)。

use std::borrow::Cow;
use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::hash::{Hash, Hasher};

use serde::{Deserialize, Serialize};

use crate::command::Command;
use crate::geometry::{rotate_local, Point};
use crate::model::{Cable, DimAnchor, DimAxis, Entity, EntityId, Junction, ShapeKind, Sheet, SymbolInstance, Wire, WirePart};
use crate::netlist::transform_local;
use crate::symbol::{through_pin_key, PinDef, PinDir, SymbolDef};
use crate::wire_lanes::{self, Body, Lane, Mark, Marks, Wall};
use crate::{CoreError, Result};

/// 変形の種類。`pivot` (回転・反転の基準点) を省くと [`selection_pivot`] で決める。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Transform {
    /// 平行移動 (mm)。
    Translate { dx: f64, dy: f64 },
    /// +90度回転 (`SymbolInstance.rotation` を90増やすのと同じ向き)。
    Rotate {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pivot: Option<Point>,
    },
    /// 左右反転 (基準点を通る縦線で折り返す)。
    MirrorX {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pivot: Option<Point>,
    },
    /// 上下反転 (基準点を通る横線で折り返す)。
    MirrorY {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pivot: Option<Point>,
    },
}

/// 変形の計画 (`planTransform` の結果と同じ)。
#[derive(Debug, Default)]
pub struct TransformPlan {
    /// 1つの `move_entities` で動かすid (移動のみ。回転・反転では空)。
    pub rigid_ids: Vec<EntityId>,
    /// `update_entity` で書き込む変換後のエンティティ。
    pub updates: Vec<Entity>,
    /// 形が変わる全配線の編集後の点列。
    pub changed_wires: Vec<(EntityId, Vec<Point>)>,
    /// 編集後のシート上の全ピン位置。
    pub pins_after: Vec<Point>,
    /// 配線の途中や角に載っていたピンへ、元の位置から足す配線。idは仮のもの (写した配線のid) で、
    /// [`transform_commands`] が決める。
    pub links: Vec<Wire>,
    /// 足す接続点の位置 (ピンが離れた元の位置で配線どうしをつなぐ所と、追従した線が自分から枝分かれする所)。
    pub ties: Vec<Point>,
    /// 枝分かれが無くなって要らなくなった接続点。
    pub stale: Vec<EntityId>,
}

const GRID: f64 = 2.5;
/// 接続とみなす距離 (ネットリストと同じ)。
const CONNECT_EPS: f64 = crate::netlist::CONNECT_EPS;
/// 水平・垂直の判定誤差。
const AXIS_EPS: f64 = 1e-9;
/// 回り込むときに試すずらし量 (mm)。小さい順・両側。
const DETOUR_OFFSETS: [f64; 8] = [5.0, -5.0, 10.0, -10.0, 15.0, -15.0, 20.0, -20.0];

fn same(a: Point, b: Point) -> bool {
    a.distance_to(&b) <= CONNECT_EPS
}

/// グリッドへの丸め (画面側の `Math.round` と同じく、ちょうど半分は大きい方へ)。
fn snap(v: f64) -> f64 {
    (v / GRID + 0.5).floor() * GRID
}

/// 変形を点に当てる。基準点を省いた回転・反転は原点が基準。
pub fn transform_point(p: Point, t: &Transform) -> Point {
    match *t {
        Transform::Translate { dx, dy } => p.translated(dx, dy),
        Transform::Rotate { pivot } => {
            let c = pivot.unwrap_or_default();
            Point::new(c.x - (p.y - c.y), c.y + (p.x - c.x))
        }
        Transform::MirrorX { pivot } => Point::new(2.0 * pivot.unwrap_or_default().x - p.x, p.y),
        Transform::MirrorY { pivot } => Point::new(p.x, 2.0 * pivot.unwrap_or_default().y - p.y),
    }
}

/// 左上角と寸法で持つ矩形を変形する (回転で幅と高さが入れ替わる)。戻り値は (左上角, 幅, 高さ)。
fn transform_box(at: Point, w: f64, h: f64, t: &Transform) -> (Point, f64, f64) {
    let centre = transform_point(Point::new(at.x + w / 2.0, at.y + h / 2.0), t);
    let (w, h) = if matches!(t, Transform::Rotate { .. }) { (h, w) } else { (w, h) };
    (Point::new(centre.x - w / 2.0, centre.y - h / 2.0), w, h)
}

/// 向きを変えられない箱 (表・銘板) の左上角: 中心だけを移し、縦横はそのまま。
fn transform_upright(at: Point, w: f64, h: f64, t: &Transform) -> Point {
    let centre = transform_point(Point::new(at.x + w / 2.0, at.y + h / 2.0), t);
    Point::new(centre.x - w / 2.0, centre.y - h / 2.0)
}

/// 変換後のエンティティ。`table` は表 (凡例表・電線品番凡例) の現在の幅と高さ
/// (分からなければ左上の点だけを移す)。正しく変換できない種類は理由つきで断る。
///
/// - 文字は位置だけを移し、向きは変えない (画面側と同じ)
/// - 部品に結び付いた銘板は部品に付いて動くので、回転・反転では変えない
/// - フットプリントの回転は0度と90度の行き来 (矩形なので180度は0度と同じ)
pub fn transform_entity(e: &Entity, t: &Transform, table: Option<(f64, f64)>) -> Result<Entity> {
    let mut next = e.clone();
    if let Transform::Translate { dx, dy } = *t {
        next.translate(dx, dy);
        return Ok(next);
    }
    let rotating = matches!(t, Transform::Rotate { .. });
    let move_all = |points: &mut Vec<Point>| {
        for p in points {
            *p = transform_point(*p, t);
        }
    };
    match &mut next {
        Entity::Symbol(s) => {
            s.at = transform_point(s.at, t);
            if rotating {
                s.rotation = (s.rotation + 90) % 360;
            } else {
                // 反転は「ローカルXの反転 → 回転」の順で表すため、回転角も裏返る
                let base = if matches!(t, Transform::MirrorX { .. }) { 360 } else { 540 };
                s.rotation = (base - i32::from(s.rotation)).rem_euclid(360) as u16;
                s.mirror = !s.mirror;
            }
        }
        Entity::Wire(w) => move_all(&mut w.points),
        Entity::Harness(h) => move_all(&mut h.points),
        Entity::Shape(s) => move_all(&mut s.points),
        Entity::Cable(c) => {
            move_all(&mut c.points);
            move_all(&mut c.run);
        }
        Entity::Junction(j) => j.at = transform_point(j.at, t),
        Entity::Text(x) => x.at = transform_point(x.at, t),
        Entity::NetLabel(l) => {
            l.at = transform_point(l.at, t);
            let flips = match t {
                Transform::MirrorX { .. } => l.rotation % 180 == 0,
                Transform::MirrorY { .. } => l.rotation % 180 == 90,
                _ => false,
            };
            if rotating {
                l.rotation = (l.rotation + 90) % 360;
            } else if flips {
                l.rotation = (l.rotation + 180) % 360;
            }
        }
        Entity::PanelOutline(o) => (o.at, o.w, o.h) = transform_box(o.at, o.w, o.h, t),
        Entity::Duct(d) => (d.at, d.w, d.h) = transform_box(d.at, d.w, d.h, t),
        Entity::Footprint(f) => {
            let (w, h) = crate::panel::footprint_size(f);
            f.at = transform_box(f.at, w, h, t).0;
            if rotating {
                f.rotation = if f.rotation % 180 == 90 { 0 } else { 90 };
            }
        }
        Entity::PanelLegend(l) => {
            let (w, h) = table.unwrap_or_default();
            l.at = transform_upright(l.at, w, h, t);
        }
        Entity::WireLegend(l) => {
            let (w, h) = table.unwrap_or_default();
            l.at = transform_upright(l.at, w, h, t);
        }
        Entity::Nameplate(n) => {
            if n.footprint.is_none() {
                n.at = transform_upright(n.at, n.w, n.h, t);
            }
        }
        Entity::DinRail(r) => {
            if rotating {
                return Err(CoreError::InvalidCommand(format!(
                    "din_rail は回転できません (DINレールは水平だけ): {}",
                    r.id
                )));
            }
            r.x1 = transform_point(Point::new(r.x1, r.y), t).x;
            r.x2 = transform_point(Point::new(r.x2, r.y), t).x;
            r.y = transform_point(Point::new(r.x1, r.y), t).y;
        }
        Entity::Dimension(d) => {
            for anchor in [&mut d.a, &mut d.b] {
                if let DimAnchor::Point { at } = anchor {
                    *at = transform_point(*at, t);
                }
            }
            // 寸法線の位置は、線の上の1点を変換して向きに合う座標を取り出す
            let on_line = match d.axis {
                DimAxis::Horizontal => Point::new(0.0, d.at),
                DimAxis::Vertical => Point::new(d.at, 0.0),
            };
            let moved = transform_point(on_line, t);
            if rotating {
                d.axis = match d.axis {
                    DimAxis::Horizontal => DimAxis::Vertical,
                    DimAxis::Vertical => DimAxis::Horizontal,
                };
            }
            d.at = match d.axis {
                DimAxis::Horizontal => moved.y,
                DimAxis::Vertical => moved.x,
            };
        }
    }
    Ok(next)
}

/// 表の現在の幅と高さ (表でなければ None)。
fn table_size(sheet: &Sheet, wire_parts: &[WirePart], e: &Entity) -> Option<(f64, f64)> {
    let (min, max) = match e {
        Entity::PanelLegend(l) => crate::panel::legend_rect(sheet, l),
        Entity::WireLegend(l) => crate::wire_legend::legend_rect_with(sheet, wire_parts, l),
        _ => return None,
    };
    Some((max.x - min.x, max.y - min.y))
}

/// 基準点を決めるときに、画面側が数えない種類 (図形・盤の要素など) が占める範囲の点。
fn extent_points(sheet: &Sheet, wire_parts: &[WirePart], e: &Entity) -> Vec<Point> {
    let rect = |min: Point, max: Point| vec![min, max];
    let sized = |at: Point, w: f64, h: f64| vec![at, at.translated(w, h)];
    match e {
        Entity::Shape(s) => match (s.shape, s.points.as_slice()) {
            (ShapeKind::Circle, [c, edge]) => {
                let r = c.distance_to(edge);
                rect(c.translated(-r, -r), c.translated(r, r))
            }
            _ => s.points.clone(),
        },
        Entity::Harness(h) => h.points.clone(),
        Entity::Cable(c) => c.points.iter().chain(&c.run).copied().collect(),
        Entity::PanelOutline(o) => sized(o.at, o.w, o.h),
        Entity::Duct(d) => sized(d.at, d.w, d.h),
        Entity::Footprint(f) => {
            let (min, max) = crate::panel::footprint_rect(f);
            rect(min, max)
        }
        Entity::PanelLegend(_) | Entity::WireLegend(_) => {
            let at = match e {
                Entity::PanelLegend(l) => l.at,
                Entity::WireLegend(l) => l.at,
                _ => unreachable!("表だけがここへ来る"),
            };
            let (w, h) = table_size(sheet, wire_parts, e).unwrap_or_default();
            sized(at, w, h)
        }
        Entity::Nameplate(n) => crate::panel::nameplate_rect(sheet, n).map(|(a, b)| rect(a, b)).unwrap_or_default(),
        Entity::DinRail(r) => rect(Point::new(r.x1, r.y), Point::new(r.x2, r.y)),
        Entity::Dimension(d) => [&d.a, &d.b]
            .into_iter()
            .filter_map(|a| crate::panel::dim_anchor_point(sheet, a))
            .map(|p| match d.axis {
                DimAxis::Horizontal => Point::new(p.x, d.at),
                DimAxis::Vertical => Point::new(d.at, p.y),
            })
            .collect(),
        Entity::Symbol(_) | Entity::Wire(_) | Entity::Junction(_) | Entity::NetLabel(_) | Entity::Text(_) => Vec::new(),
    }
}

/// 選択を回転・反転するときの基準点 (画面側の `selectionPivot` と同じ)。
///
/// 部品1つだけならその配置点。そうでなければ部品・接続点・ネットラベル・文字・配線の点を囲む
/// 四角の中心をグリッドに合わせる。それらが1つも無い (図形や盤の要素だけ) ときは、選んだもの全体の
/// 範囲の中心 (画面側は回転できない種類なので原点を返す)。
pub fn selection_pivot(sheet: &Sheet, wire_parts: &[WirePart], ids: &[EntityId]) -> Point {
    let selected: Vec<&Entity> = ids.iter().filter_map(|id| sheet.entities.get(id)).collect();
    if let [Entity::Symbol(s)] = selected.as_slice() {
        return s.at;
    }
    let mut anchors: Vec<Point> = selected
        .iter()
        .flat_map(|e| match e {
            Entity::Symbol(s) => vec![s.at],
            Entity::Junction(j) => vec![j.at],
            Entity::NetLabel(l) => vec![l.at],
            Entity::Text(x) => vec![x.at],
            Entity::Wire(w) => w.points.clone(),
            _ => Vec::new(),
        })
        .collect();
    if anchors.is_empty() {
        anchors = selected.iter().flat_map(|e| extent_points(sheet, wire_parts, e)).collect();
    }
    if anchors.is_empty() {
        return Point::default();
    }
    let middle = |values: Vec<f64>| {
        let min = values.iter().copied().fold(f64::INFINITY, f64::min);
        let max = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        snap((min + max) / 2.0)
    };
    Point::new(middle(anchors.iter().map(|p| p.x).collect()), middle(anchors.iter().map(|p| p.y).collect()))
}

/// 基準点を省いた回転・反転に、選択から決めた基準点を入れる。
fn with_pivot(sheet: &Sheet, wire_parts: &[WirePart], ids: &[EntityId], t: &Transform) -> Transform {
    let pick = |pivot: Option<Point>| Some(pivot.unwrap_or_else(|| selection_pivot(sheet, wire_parts, ids)));
    match *t {
        Transform::Translate { .. } => *t,
        Transform::Rotate { pivot } => Transform::Rotate { pivot: pick(pivot) },
        Transform::MirrorX { pivot } => Transform::MirrorX { pivot: pick(pivot) },
        Transform::MirrorY { pivot } => Transform::MirrorY { pivot: pick(pivot) },
    }
}

/// 末尾の区間 N-E を、端が to に移るように組み直す (N-E が水平の場合の形)。
/// 垂直の場合は呼び出し側がX/Yを入れ替えて同じ処理を使う。
fn reroute_horizontal(points: &[Point], to: Point) -> Vec<Point> {
    let head = &points[..points.len() - 1];
    let n = head[head.len() - 1];
    let mut out = head.to_vec();
    // 手前が垂直なら、曲がり角を滑らせる
    if head.len() >= 2 && (head[head.len() - 2].x - n.x).abs() <= AXIS_EPS {
        out.pop();
        out.extend([Point::new(n.x, to.y), to]);
        return out;
    }
    if (to.y - n.y).abs() <= AXIS_EPS || (to.x - n.x).abs() <= AXIS_EPS {
        out.push(to);
        return out;
    }
    let mx = snap((n.x + to.x) / 2.0);
    out.extend([Point::new(mx, n.y), Point::new(mx, to.y), to]);
    out
}

fn swap_xy(p: Point) -> Point {
    Point::new(p.y, p.x)
}

/// `p` が線分 ab の上にあるか (長さの無い線分は何も乗せない)。
fn on_segment(p: Point, a: Point, b: Point) -> bool {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len2 = dx * dx + dy * dy;
    if len2 == 0.0 {
        return false;
    }
    let u = ((p.x - a.x) * dx + (p.y - a.y) * dy) / len2;
    (0.0..=1.0).contains(&u) && same(p, Point::new(a.x + u * dx, a.y + u * dy))
}

/// `p` が折れ線の頂点か区間の上にあるか。
fn on_path(p: Point, points: &[Point]) -> bool {
    points.iter().enumerate().any(|(i, &b)| same(b, p) || (i > 0 && on_segment(p, points[i - 1], b)))
}

/// 重なる点と、前後の点を結ぶ線分上にある中間点を取り除く。両端の点は動かさない。
fn simplify(points: Vec<Point>) -> Vec<Point> {
    let mut out = vec![points[0]];
    for i in 1..points.len() {
        let q = points[i];
        if same(out[out.len() - 1], q) {
            // 終点は正確な値を残す
            if i == points.len() - 1 && out.len() > 1 {
                *out.last_mut().expect("out は空にならない") = q;
            }
            continue;
        }
        while out.len() > 1 && on_segment(out[out.len() - 1], out[out.len() - 2], q) {
            out.pop();
        }
        out.push(q);
    }
    // 1点に潰れる場合は、反対側の端と移動した端の2点を残す
    if out.len() < 2 {
        vec![points[0], points[points.len() - 1]]
    } else {
        out
    }
}

/// 末尾の端を to へ引き伸ばした点列。先頭の端は動かさない。
fn rubber_band(points: &[Point], to: Point) -> Vec<Point> {
    let e = points[points.len() - 1];
    let n = points[points.len() - 2];
    let next = if (n.y - e.y).abs() <= AXIS_EPS {
        reroute_horizontal(points, to)
    } else if (n.x - e.x).abs() <= AXIS_EPS {
        let swapped: Vec<Point> = points.iter().copied().map(swap_xy).collect();
        reroute_horizontal(&swapped, swap_xy(to)).into_iter().map(swap_xy).collect()
    } else {
        let mut out = points[..points.len() - 1].to_vec();
        out.push(to);
        out
    };
    simplify(next)
}

/// 末尾の端はそのまま残し、そこから to まで直角に線を足した点列 (元の線の上へ折り返さない向きに出る)。
fn extend(points: &[Point], to: Point) -> Vec<Point> {
    let e = points[points.len() - 1];
    let n = points[points.len() - 2];
    let horizontal = (n.y - e.y).abs() <= AXIS_EPS;
    let corner = if horizontal { Point::new(e.x, to.y) } else { Point::new(to.x, e.y) };
    let mut out = points.to_vec();
    out.extend([corner, to]);
    simplify(out)
}

/// `base` の末尾から、ピン `to` へ**部品の外側から**入る経路の候補。
/// ピンから外向きにグリッド1つ分出た点を経由し、まず直角の2通り、だめなら横へずらして回り込む。
fn detours(base: &[Point], to: Point, centre: Option<Point>) -> Vec<Vec<Point>> {
    let n = base[base.len() - 1];
    let (dx, dy) = centre.map_or((0.0, 0.0), |c| (to.x - c.x, to.y - c.y));
    if dx.abs() <= AXIS_EPS && dy.abs() <= AXIS_EPS {
        return Vec::new();
    }
    let horizontal = dx.abs() >= dy.abs();
    let stub = if horizontal {
        Point::new(to.x + GRID.copysign(dx), to.y)
    } else {
        Point::new(to.x, to.y + GRID.copysign(dy))
    };
    let with = |tail: &[Point]| {
        let mut out = base.to_vec();
        out.extend_from_slice(tail);
        out
    };
    let mut out = vec![
        with(&[Point::new(stub.x, n.y), stub, to]),
        with(&[Point::new(n.x, stub.y), stub, to]),
    ];
    for o in DETOUR_OFFSETS {
        out.push(if horizontal {
            with(&[Point::new(n.x, stub.y + o), Point::new(stub.x, stub.y + o), stub, to])
        } else {
            with(&[Point::new(stub.x + o, n.y), Point::new(stub.x + o, stub.y), stub, to])
        });
    }
    out.into_iter().map(simplify).collect()
}

/// ピンの元の位置、部品の外へ出る向き (動く前、動いた後)、動いた後の部品の範囲。
type PinSide = (Point, Option<Point>, Option<Point>, Option<Body>);

/// ピンから部品の外へ出る向き (用紙の座標)。ピンの向きが部品の基準位置の側を向いているときは、分からないとする。
fn outward(pin: &PinDef, inst: &SymbolInstance) -> Option<Point> {
    let (x, y) = match pin.dir {
        PinDir::Up => (0.0, -1.0),
        PinDir::Down => (0.0, 1.0),
        PinDir::Left => (-1.0, 0.0),
        PinDir::Right => (1.0, 0.0),
    };
    (pin.at.x * x + pin.at.y * y > 0.0).then(|| rotate_local(Point::new(x, y), inst.rotation, inst.mirror))
}

/// 追従を考える配線 (選んでいない、2点以上の配線)。
struct Follower<'a> {
    id: EntityId,
    points: &'a [Point],
}

/// `p` が点列の端ではない場所 (途中の曲がり角を含む) にあるか ([`same`] の許容差で見る)。
fn on_middle_path(p: Point, points: &[Point]) -> bool {
    !same(points[0], p) && !same(points[points.len() - 1], p) && on_path(p, points)
}

/// ピンを除いてつながっている配線の集まりのうち、動くピンだけに2か所以上で触れるもの (`wires` の番号)。
/// 動かないピンに触れるものと、何にもつながらない端を持つものは含まない。ピンに1か所だけ触れるもの
/// (ラベルへの引き出し線など) は、部品との距離を変えられるように引き伸ばす。`marks` は接続点とネットラベル。
fn islands(wires: &[Follower], marks: &[(EntityId, Point)], old_pins: &[Point], staying_pins: &[Point]) -> Vec<Vec<usize>> {
    let at_pin = |p: Point| old_pins.iter().any(|&o| same(o, p));
    let ends = |i: usize| [wires[i].points[0], wires[i].points[wires[i].points.len() - 1]];
    // どの配線から調べ始めたか (0 = まだ)
    let mut seen = vec![0usize; wires.len()];
    let mut found = Vec::new();
    'start: for n in 0..wires.len() {
        if seen[n] != 0 || !ends(n).into_iter().any(at_pin) {
            continue;
        }
        seen[n] = n + 1;
        let mut members = vec![n];
        let mut touched: Vec<Point> = Vec::new();
        let mut i = 0;
        while i < members.len() {
            let m = members[i];
            let path = wires[m].points;
            if staying_pins.iter().any(|&p| on_path(p, path)) {
                continue 'start;
            }
            for &o in old_pins.iter().filter(|&&o| on_path(o, path)) {
                if !touched.iter().any(|&q| same(q, o)) {
                    touched.push(o);
                }
            }
            let on: Vec<Point> = marks.iter().map(|k| k.1).filter(|&p| on_path(p, path) && !at_pin(p)).collect();
            let tips: Vec<Point> = ends(m).into_iter().filter(|&p| !at_pin(p)).collect();
            // ピンにも接続点にもラベルにもつながっていない端 (ほかの配線に触れていれば外す)
            let mut loose: Vec<Point> = tips.iter().copied().filter(|&p| !on.iter().any(|&q| same(p, q))).collect();
            for (k, other) in wires.iter().enumerate() {
                if k == m {
                    continue;
                }
                loose.retain(|&p| !on_path(p, other.points));
                if seen[k] == n + 1 {
                    continue;
                }
                let meets = tips.iter().chain(&on).any(|&p| on_path(p, other.points))
                    || ends(k).into_iter().any(|p| on_path(p, path) && !at_pin(p));
                if !meets {
                    continue;
                }
                // 先に調べて、運べないと分かった集まりの続き
                if seen[k] != 0 {
                    continue 'start;
                }
                seen[k] = n + 1;
                members.push(k);
            }
            if !loose.is_empty() {
                continue 'start;
            }
            i += 1;
        }
        if touched.len() >= 2 {
            found.push(members);
        }
    }
    found
}

/// 選んだ配線・接続点・ネットラベルのうち、動かないものにつながっているもののid。
///
/// 配線は、端が動かないピンや、選んでいない配線 (その端か途中) に載っていれば当てはまる。途中では、動かないピンと、
/// 動かない配線の途中でもある接続点・ラベルに載っているときに当てはまる (選んでいない配線の端が途中に載っている
/// だけなら、その端が付いてくるので当てはまらない)。当てはまった配線は、途中につながるものを動かさない側になる。
fn held_back(
    wires: &[Follower],
    marks: &[(EntityId, Point)],
    selected: &BTreeSet<EntityId>,
    taken: &HashSet<EntityId>,
    old_pins: &[Point],
    staying_pins: &[Point],
) -> HashSet<EntityId> {
    let mut held: HashSet<EntityId> = HashSet::new();
    let picked: Vec<(EntityId, Point)> = marks.iter().copied().filter(|(id, _)| selected.contains(id)).collect();
    let held_at = |held: &HashSet<EntityId>, p: Point, end: bool| {
        if old_pins.iter().any(|&o| same(o, p)) {
            return false;
        }
        if staying_pins.iter().any(|&q| same(q, p)) {
            return true;
        }
        let tip = end && !picked.iter().any(|m| same(m.1, p));
        wires.iter().any(|w| {
            let released = held.contains(&w.id);
            let still = released || !(selected.contains(&w.id) || taken.contains(&w.id));
            let ends = [w.points[0], w.points[w.points.len() - 1]];
            still && (on_middle_path(p, w.points) || (tip && !released && ends.iter().any(|&q| same(q, p))))
        })
    };
    let mut grew = true;
    while grew {
        grew = false;
        for w in wires {
            if !selected.contains(&w.id) || taken.contains(&w.id) || held.contains(&w.id) {
                continue;
            }
            let stays = held_at(&held, w.points[0], true)
                || held_at(&held, w.points[w.points.len() - 1], true)
                || staying_pins.iter().any(|&q| on_middle_path(q, w.points))
                || marks.iter().any(|m| on_middle_path(m.1, w.points) && held_at(&held, m.1, false));
            if stays {
                held.insert(w.id);
                grew = true;
            }
        }
        for &(id, at) in &picked {
            if !held.contains(&id) && held_at(&held, at, false) {
                held.insert(id);
                grew = true;
            }
        }
    }
    held
}

/// 集まりを丸ごと動かすと、ピンの無い分かれ目や端が、動かないピン・接続点・ラベル・ほかの配線の上に載るか。
fn lands_on_others(
    members: &[usize],
    t: &Transform,
    wires: &[Follower],
    marks: &[(EntityId, Point)],
    old_pins: &[Point],
    staying_pins: &[Point],
) -> bool {
    let on_members = |p: Point| members.iter().any(|&i| on_path(p, wires[i].points));
    let (own, others): (Vec<Point>, Vec<Point>) = marks.iter().map(|m| m.1).partition(|&p| on_members(p));
    own.iter()
        .copied()
        .chain(members.iter().flat_map(|&i| [wires[i].points[0], wires[i].points[wires[i].points.len() - 1]]))
        .filter(|&p| !old_pins.iter().any(|&o| same(o, p)))
        .map(|p| transform_point(p, t))
        .any(|p| {
            staying_pins.iter().chain(&others).any(|&q| same(p, q))
                || wires.iter().enumerate().any(|(i, w)| !members.contains(&i) && on_path(p, w.points))
        })
}

/// 変形の計画を立てる (画面側の `planTransform` と同じ手順)。図面は書き換えない。
///
/// 無いidは [`CoreError::EntityNotFound`]、正しく変換できない種類は
/// [`CoreError::InvalidCommand`] で、どちらも何もせずに断る。
pub fn plan_transform<'a>(
    sheet: &Sheet,
    wire_parts: &[WirePart],
    resolve: &dyn Fn(&SymbolInstance) -> Option<Cow<'a, SymbolDef>>,
    ids: &[EntityId],
    t: &Transform,
    follow: bool,
) -> Result<TransformPlan> {
    let mut selected = BTreeSet::new();
    let mut order = Vec::new();
    for &id in ids {
        if !sheet.entities.contains_key(&id) {
            return Err(CoreError::EntityNotFound(id));
        }
        if selected.insert(id) {
            order.push(id);
        }
    }
    let t = with_pivot(sheet, wire_parts, &order, t);
    let translating = matches!(t, Transform::Translate { .. });
    // 部品を含めずに寸法線だけを回すと、測る向きが変わって別の寸法になる
    if matches!(t, Transform::Rotate { .. }) {
        for id in &order {
            if let Entity::Dimension(d) = &sheet.entities[id] {
                if [&d.a, &d.b].into_iter().filter_map(DimAnchor::entity).any(|f| !selected.contains(&f)) {
                    return Err(CoreError::InvalidCommand(format!(
                        "dimension は測っている部品と一緒に選んだときだけ回転できます: {id}"
                    )));
                }
            }
        }
    }

    let mut plan = TransformPlan::default();
    let mut old_pins = Vec::new();
    // 編集後の各ピンと、そのピンを持つ部品の位置 (ピンから外へ出る向きを決めるのに使う)
    let mut after_pins: Vec<(Point, Point)> = Vec::new();
    let mut staying_pins = Vec::new();
    // すべてのピンの元の位置 (`plan.pins_after` と同じ並び)
    let mut pins_before = Vec::new();
    // 部品の中でつながっているピンの組 (端子台の左右など)。`pins_before` の番号
    let mut pin_links: Vec<(usize, usize)> = Vec::new();
    // 動かすピン: 元の位置、動いた後の位置、動いた後の部品の位置
    let mut moving_pins: Vec<(Point, Point, Point)> = Vec::new();
    // ピンの元の位置と、部品の外へ出る向き (動く前、動いた後)、動いた後の部品の範囲。動かすピンと動かないピン
    let mut outwards: Vec<PinSide> = Vec::new();
    let mut staying_outwards: Vec<PinSide> = Vec::new();
    // 部品の範囲 (動く前、動いた後)
    let mut bodies: (Vec<Body>, Vec<Body>) = Default::default();
    for (id, e) in &sheet.entities {
        let Entity::Symbol(inst) = e else { continue };
        let Some(def) = resolve(inst) else { continue };
        let moved = selected.contains(id);
        let after = match (moved, transform_entity(e, &t, None)?) {
            (true, Entity::Symbol(s)) => s,
            _ => inst.clone(),
        };
        let body = |s: &SymbolInstance| {
            Body::of(&def.pins.iter().map(|pin| transform_local(pin.at, s)).collect::<Vec<_>>())
        };
        let body_after = body(&after);
        bodies.0.extend(body(inst));
        bodies.1.extend(body_after);
        let mut through: HashMap<String, usize> = HashMap::new();
        for pin in &def.pins {
            let n = pins_before.len();
            let first = *through.entry(through_pin_key(inst, &def, &pin.number)).or_insert(n);
            if first != n {
                pin_links.push((first, n));
            }
            if moved {
                old_pins.push(transform_local(pin.at, inst));
            } else {
                staying_pins.push(transform_local(pin.at, inst));
            }
            let side = (transform_local(pin.at, inst), outward(pin, inst), outward(pin, &after), body_after);
            if moved { &mut outwards } else { &mut staying_outwards }.push(side);
            let at = transform_local(pin.at, &after);
            if moved {
                moving_pins.push((transform_local(pin.at, inst), at, after.at));
            }
            pins_before.push(transform_local(pin.at, inst));
            plan.pins_after.push(at);
            after_pins.push((at, after.at));
        }
    }
    if !follow {
        for &id in &order {
            apply_rigid(sheet, wire_parts, &t, translating, id, &mut plan)?;
        }
        return Ok(plan);
    }

    let every_wire: Vec<Follower> = sheet
        .entities
        .iter()
        .filter_map(|(&id, e)| match e {
            Entity::Wire(w) if w.points.len() >= 2 => Some(Follower { id, points: &w.points }),
            _ => None,
        })
        .collect();
    let is_dot = |w: &Follower| w.points.iter().all(|&p| same(p, w.points[0]));
    // 接続点とネットラベル
    let marks_of: Vec<(EntityId, Point)> = sheet
        .entities
        .iter()
        .filter_map(|(&id, e)| match e {
            Entity::Junction(j) => Some((id, j.at)),
            Entity::NetLabel(l) => Some((id, l.at)),
            _ => None,
        })
        .collect();

    // 1) 両端とも動くものにつながった配線は、形を変えずに一緒に運ぶ。運ぶ配線の上に端がある配線も同じ
    //    (長さの無い配線が動かないピンの上にある場合は、ピン同士をつないでいた配線なので引き伸ばす側に回す。
    //    途中に動かないピンが載っている配線も、運ぶとそのピンから離れるので引き伸ばす)。
    let mut taken: HashSet<EntityId> = HashSet::new();
    // 運ぶと決めた順 (選んだ配線も含む)
    let mut taken_order: Vec<EntityId> = Vec::new();
    // 部品と一緒に選んで動かす接続点とネットラベル
    let mut moving_dots: Vec<Point> = Vec::new();
    let rides = |taken: &HashSet<EntityId>, moving_dots: &[Point], p: Point| {
        old_pins.iter().chain(moving_dots).any(|&pin| same(pin, p))
            || every_wire.iter().any(|w| taken.contains(&w.id) && on_path(p, w.points))
    };
    let carry_all = |taken: &mut HashSet<EntityId>, taken_order: &mut Vec<EntityId>, moving_dots: &[Point]| {
        let mut grew = true;
        while grew {
            grew = false;
            for w in &every_wire {
                if taken.contains(&w.id) {
                    continue;
                }
                if !rides(taken, moving_dots, w.points[0]) || !rides(taken, moving_dots, w.points[w.points.len() - 1]) {
                    continue;
                }
                if staying_pins.iter().any(|&q| on_middle_path(q, w.points)) {
                    continue;
                }
                if is_dot(w) && staying_pins.iter().any(|&q| same(q, w.points[0])) {
                    continue;
                }
                taken.insert(w.id);
                taken_order.push(w.id);
                grew = true;
            }
        }
    };
    carry_all(&mut taken, &mut taken_order, &moving_dots);
    // 動く部品のピンだけを結ぶ配線の集まり (スターの中性点など) は、ピンの無い分かれ目も含めて丸ごと運ぶ
    for members in islands(&every_wire, &marks_of, &old_pins, &staying_pins) {
        if !lands_on_others(&members, &t, &every_wire, &marks_of, &old_pins, &staying_pins) {
            for &i in &members {
                if taken.insert(every_wire[i].id) {
                    taken_order.push(every_wire[i].id);
                }
            }
        }
    }
    // 部品と一緒に選んだ配線・接続点・ラベルのうち、動かないものにつながっているものは、選んでいないときと同じに
    // 扱う (動く側の端だけが付いてくる)。残りは選んだとおりに動かし、つながっている配線の端を連れていく
    if !old_pins.is_empty() {
        for id in held_back(&every_wire, &marks_of, &selected, &taken, &old_pins, &staying_pins) {
            // その場で向きだけを変えるラベルは、つながりが変わらない
            let turns_in_place = marks_of.iter().any(|&(m, at)| m == id && same(transform_point(at, &t), at));
            if !turns_in_place {
                selected.remove(&id);
            }
        }
        for w in every_wire.iter().filter(|w| selected.contains(&w.id)) {
            if taken.insert(w.id) {
                taken_order.push(w.id);
            }
        }
        moving_dots.extend(marks_of.iter().filter(|(id, _)| selected.contains(id)).map(|m| m.1));
        carry_all(&mut taken, &mut taken_order, &moving_dots);
    }
    let riding = |p: Point| rides(&taken, &moving_dots, p);
    let wires: Vec<Follower> =
        every_wire.iter().filter(|w| !selected.contains(&w.id)).map(|w| Follower { ..*w }).collect();
    for &id in order.iter().filter(|&id| selected.contains(id)) {
        apply_rigid(sheet, wire_parts, &t, translating, id, &mut plan)?;
    }
    let carried_order: Vec<EntityId> = taken_order.into_iter().filter(|id| !selected.contains(id)).collect();
    let mut carried: HashSet<EntityId> = carried_order.iter().copied().collect();
    for &id in &carried_order {
        apply_rigid(sheet, wire_parts, &t, translating, id, &mut plan)?;
    }
    // 運ぶ配線の上の接続点とネットラベルも一緒に運ぶ。ピンに直接置いたネットラベルも、ほかにつながるものが
    // 無ければ運ぶ (残すとピンの線番や行き先が無くなる)
    let only_on_pin = |id: EntityId, at: Point| {
        matches!(sheet.entities.get(&id), Some(Entity::NetLabel(_)))
            && old_pins.iter().any(|&o| same(o, at))
            && !staying_pins.iter().any(|&q| same(q, at))
            && !every_wire.iter().any(|w| !taken.contains(&w.id) && on_path(at, w.points))
    };
    for &(id, at) in &marks_of {
        if selected.contains(&id) {
            continue;
        }
        if every_wire.iter().any(|w| taken.contains(&w.id) && on_path(at, w.points)) || only_on_pin(id, at) {
            carried.insert(id);
            apply_rigid(sheet, wire_parts, &t, translating, id, &mut plan)?;
        }
    }

    // 2) 動かない側のもの (接続点・ネットラベル・ほかの配線の端・動かない部品のピン)
    let mut fixed_marks = staying_pins.clone();
    fixed_marks.extend(marks_of.iter().filter(|(id, _)| !selected.contains(id) && !carried.contains(id)).map(|m| m.1));
    // 動かない配線の端 (持ち主の配線、位置)
    let resting_ends: Vec<(EntityId, Point)> = wires
        .iter()
        .filter(|w| !carried.contains(&w.id))
        .flat_map(|w| [(w.id, w.points[0]), (w.id, w.points[w.points.len() - 1])])
        .filter(|&(_, p)| !riding(p))
        .collect();
    let joints = Joints::new(sheet, &t, &plan, &selected, &carried, &pins_before, &pin_links)?;
    // 追従する配線が触れてはいけない印: 編集後のピン、動かないもの、一緒に運んだもの
    // (動かしたピンと一緒に運んだものは、元から同じつながりなら触れてもつながりは変わらない)
    let marks = Marks::new(
        &fixed_marks
            .iter()
            .copied()
            .chain(resting_ends.iter().map(|&(_, p)| p))
            .map(|at| Mark { at, net: None })
            .chain(plan.pins_after.iter().zip(&joints.pins).map(|(&at, &net)| Mark { at, net: Some(net) }))
            .chain(joints.moved.iter().map(|&(at, net)| Mark { at, net: Some(net) }))
            .collect::<Vec<_>>(),
    );

    // 形を変える配線と、逆向きに計算したか
    let mut lanes: Vec<Lane> = Vec::new();
    let mut lane_wires: Vec<(EntityId, bool)> = Vec::new();
    // 一緒に運ぶ配線が、動いた先で別のネットのピンや接続点の上を通るなら、両端はそのままで形だけを変える
    let strangers = Marks::new(
        &plan
            .pins_after
            .iter()
            .zip(&joints.pins)
            .map(|(&at, &net)| (at, net))
            .chain(joints.still.iter().copied())
            .chain(resting_ends.iter().map(|&(id, at)| (at, joints.wire(id))))
            .map(|(at, net)| Mark { at, net: Some(net) })
            .collect::<Vec<_>>(),
    );
    for w in every_wire.iter().filter(|w| taken.contains(&w.id)) {
        let path: Vec<Point> = w.points.iter().map(|&p| transform_point(p, &t)).collect();
        let ends = [path[0], path[path.len() - 1]];
        if strangers.touched(&path, Some(joints.wire(w.id)), &ends) == 0 {
            continue;
        }
        // 途中でつながっているもの (動く先で必ず通る場所)
        let riders: Vec<Point> = marks_of
            .iter()
            .map(|m| m.1)
            .chain(moving_pins.iter().map(|m| m.0))
            .chain(every_wire.iter().filter(|o| o.id != w.id).flat_map(|o| [o.points[0], o.points[o.points.len() - 1]]))
            .filter(|&p| on_middle_path(p, w.points))
            .map(|p| transform_point(p, &t))
            .collect();
        let out_of = |end: Point, next: Point| {
            outwards.iter().find(|o| same(o.0, end)).filter(|o| !o.1.is_some_and(|old| wire_lanes::from_inside(next, end, old)))
        };
        let last = w.points.len() - 1;
        let owner = out_of(w.points[last], w.points[last - 1]);
        lanes.push(Lane {
            net: joints.wire(w.id),
            must: riders.iter().map(|&p| vec![p]).collect(),
            free: ends.iter().chain(&riders).copied().collect(),
            before: w.points.to_vec(),
            outward: owner.and_then(|o| o.2),
            far_outward: out_of(w.points[0], w.points[1]).and_then(|o| o.2),
            body: owner.and_then(|o| o.3),
            over_before: wire_lanes::over(w.points, &bodies.0),
            options: vec![path],
        });
        lane_wires.push((w.id, false));
    }
    if !lanes.is_empty() {
        let bent: HashSet<EntityId> = lane_wires.iter().map(|l| l.0).collect();
        plan.rigid_ids.retain(|id| !bent.contains(id));
        plan.updates.retain(|e| !bent.contains(&e.id()));
        plan.changed_wires.retain(|(id, _)| !bent.contains(id));
    }

    // 共有された位置から、すでに線を足した配線があるか (足すのは1本だけ)
    let mut extended_from: Vec<Point> = Vec::new();
    // 配線 `w` の末尾の端を動かすときの、形の候補と条件 (動かさなければ `None`)。
    // `path` は末尾が動く端になる向きの点列で、`pulled` なら反対側の端はすでに引いてある
    let mut lane_of = |w: &Follower, path: Vec<Point>, pulled: bool| -> Option<Lane> {
        let end = path[path.len() - 1];
        let to = transform_point(end, &t);
        if same(to, end) {
            return None;
        }
        let others = || wires.iter().filter(|o| o.id != w.id && !carried.contains(&o.id));
        // 元の配線に乗っていたもの
        let on_it: Vec<Point> = fixed_marks
            .iter()
            .copied()
            .chain(resting_ends.iter().filter(|(owner, _)| *owner != w.id).map(|&(_, p)| p))
            .filter(|&q| on_path(q, &path))
            .collect();
        // 動く端と同じ位置でつながっていれば端を引き剥がさず、元の位置を通ったままピンまで線を足す
        let shared = !is_dot(w) && (on_it.iter().any(|&q| same(q, end)) || others().any(|o| on_path(end, o.points)));
        if shared {
            // ピンが、ここでつながっている配線 (形の変わらないもの) の上を滑っただけなら、線を足さなくてもつながっている
            let rests = |o: &Follower| {
                [o.points[0], o.points[o.points.len() - 1]].iter().all(|&p| same(p, end) || !riding(p))
            };
            let slid = wires
                .iter()
                .any(|o| !carried.contains(&o.id) && rests(o) && on_path(end, o.points) && on_path(to, o.points));
            let done = extended_from.iter().any(|&q| same(q, end));
            if slid || !done {
                extended_from.push(end);
            }
            if slid || done {
                return None;
            }
        }
        // 追従後の経路も必ず通す場所 (つながりを切らない)。途中に載っていた動くピンは、その元の位置か
        // 動いた後の位置を通せばよい (元の位置を通るなら `attach_middle_pins` がそこからピンまでつなぐ)
        let mut must: Vec<Vec<Point>> = on_it.iter().filter(|&&q| !same(q, end)).map(|&q| vec![q]).collect();
        must.extend(moving_pins.iter().filter(|m| on_middle_path(m.0, &path)).map(|m| vec![m.0, m.1]));
        if shared {
            must.push(vec![end]);
        }
        // 新しく触れてはいけないもの: 元の配線に乗っていなかった印 (`marks` のうち `free` でないもの)
        let mut free = vec![to, path[0]];
        free.extend(&on_it);
        let centre = after_pins.iter().find(|&&(at, _)| same(at, to)).map(|&(_, c)| c);
        let mut candidates = vec![if shared { extend(&path, to) } else { rubber_band(&path, to) }];
        if !shared {
            candidates.extend(detours(&path[..path.len() - 1], to, centre));
        }
        candidates.push(extend(&path, to));
        candidates.extend(detours(&path, to, centre));
        let keeps = |c: &[Point]| must.iter().all(|group| group.iter().any(|&p| on_path(p, c)));
        let (clear, blocked): (Vec<_>, Vec<_>) = candidates
            .into_iter()
            .map(|c| wire_lanes::untangle(c, &must))
            .filter(|c| keeps(c))
            .partition(|c| marks.touched(c, None, &free) == 0);
        let mut options: Vec<Vec<Point>> = clear.into_iter().chain(blocked).collect();
        if options.is_empty() {
            options.push(extend(&path, to));
        }
        // 元から部品の内側へ入っていた配線は、そのままにする
        let inward = |&(at, old, _, _): &PinSide, next: Point| old.is_some_and(|o| wire_lanes::from_inside(next, at, o));
        let owner = outwards.iter().find(|o| same(o.0, end));
        let far = if pulled {
            outwards.iter().zip(&moving_pins).find(|(_, m)| same(m.1, path[0])).map(|(o, _)| o)
        } else {
            staying_outwards.iter().find(|o| same(o.0, path[0]))
        };
        Some(Lane {
            net: joints.wire(w.id),
            options,
            must,
            free,
            outward: owner.filter(|o| !inward(o, path[path.len() - 2])).and_then(|o| o.2),
            far_outward: far.filter(|o| pulled || !inward(o, path[1])).and_then(|o| o.2),
            body: owner.and_then(|o| o.3),
            over_before: wire_lanes::over(w.points, &bodies.0),
            before: path,
        })
    };
    for w in wires.iter().filter(|w| !carried.contains(&w.id)) {
        let last = riding(w.points[w.points.len() - 1]);
        // 長さの無い配線は片方の端だけを引く
        let first = riding(w.points[0]) && !(is_dot(w) && last);
        let tail = if last { lane_of(w, w.points.to_vec(), false) } else { None };
        // 追従する端が末尾になる向きで計算し、元の向きに戻す
        let head = if first {
            let mut path = tail.as_ref().map_or_else(|| w.points.to_vec(), |l| l.options[0].clone());
            path.reverse();
            lane_of(w, path, last)
        } else {
            None
        };
        let reversed = head.is_some();
        let lane = match (head, tail) {
            (Some(mut head), Some(tail)) => {
                head.must.extend(tail.must);
                head.free.extend(tail.free);
                head.before = w.points.to_vec();
                let kept: Vec<Vec<Point>> = head
                    .options
                    .iter()
                    .filter(|c| head.must.iter().all(|group| group.iter().any(|&p| on_path(p, c))))
                    .cloned()
                    .collect();
                if !kept.is_empty() {
                    head.options = kept;
                }
                head
            }
            (Some(lane), None) | (None, Some(lane)) => lane,
            (None, None) => continue,
        };
        lanes.push(lane);
        lane_wires.push((w.id, reversed));
    }
    let following: HashSet<EntityId> = lane_wires.iter().map(|&(id, _)| id).collect();
    let mut walls: Vec<Wall> = joints.walls(&following);
    for ((&(id, reversed), mut points), lane) in
        lane_wires.iter().zip(wire_lanes::assign(&lanes, &walls, &marks, &bodies.1)).zip(&lanes)
    {
        let Some(Entity::Wire(original)) = sheet.entities.get(&id) else { continue };
        plan.ties.extend(wire_lanes::forks(&points));
        walls.push(Wall { net: lane.net, points: points.clone() });
        if reversed {
            points.reverse();
        }
        plan.changed_wires.push((id, points.clone()));
        plan.updates.push(Entity::Wire(Wire { points, ..original.clone() }));
    }
    let resting: Vec<EntityId> = wires.iter().map(|w| w.id).filter(|id| !carried.contains(id)).collect();
    attach_middle_pins(sheet, &resting, &moving_pins, &fixed_marks, &joints, walls, &marks, &bodies.1, &mut plan);
    plan.stale = spent_dots(sheet, &selected, &carried, &plan);
    follow_cable_lines(sheet, &t, &selected, &mut plan);
    Ok(plan)
}

/// 選んでいない定義線ケーブルで、横切っていた芯の配線が定義線から外れるものは、定義線も同じ変形で動かす
/// (動かした先で全部の芯を横切るときだけ。そうでなければそのままにする)。
fn follow_cable_lines(sheet: &Sheet, t: &Transform, selected: &BTreeSet<EntityId>, plan: &mut TransformPlan) {
    let changed: HashMap<EntityId, &[Point]> =
        plan.changed_wires.iter().map(|(id, p)| (*id, p.as_slice())).collect();
    let mut lines = Vec::new();
    for (id, e) in &sheet.entities {
        let Entity::Cable(c) = e else { continue };
        let [a, b] = c.points[..] else { continue };
        if c.is_run() || selected.contains(id) {
            continue;
        }
        let crossed: Vec<(EntityId, &[Point])> = c
            .cores
            .iter()
            .filter_map(|k| match sheet.entities.get(&k.wire?) {
                Some(Entity::Wire(w)) if crate::cable::crosses(a, b, &w.points) => Some((w.id, w.points.as_slice())),
                _ => None,
            })
            .collect();
        let crosses_all = |a: Point, b: Point| {
            crossed.iter().all(|&(w, old)| crate::cable::crosses(a, b, changed.get(&w).copied().unwrap_or(old)))
        };
        if crosses_all(a, b) {
            continue;
        }
        let (a, b) = (transform_point(a, t), transform_point(b, t));
        if crosses_all(a, b) {
            lines.push(Entity::Cable(Cable { points: vec![a, b], ..c.clone() }));
        }
    }
    plan.updates.extend(lines);
}

/// ネットに入っているもの: 部品のピン (とポートの接点)、配線、ネットラベル。
type NetItems = BTreeSet<(EntityId, String)>;

/// シートのネットごとの中身。`wires` に無い配線は数えない。
fn net_items(sheet: &Sheet, defs: &[SymbolDef], wires: &HashSet<EntityId>) -> Vec<NetItems> {
    crate::netlist::sheet_netlist(sheet, defs, true)
        .named()
        .map(|(net, names)| {
            let pins = net.pins.iter().map(|p| (p.entity_id, format!("{}\0{}", p.pin, p.contact.as_deref().unwrap_or_default())));
            let drawn = net.wire_ids.iter().filter(|id| wires.contains(id)).map(|&id| (id, String::new()));
            let labels = names.label_ids.iter().map(|&id| (id, "\0label".to_string()));
            pins.chain(drawn).chain(labels).collect()
        })
        .collect()
}

/// 動かした部品のピンが、編集前は別のネットだったピンや配線の上に落ちたか (部品を重ねてつなぐ操作)。
/// 一緒に動いた配線の、動く前の位置は数えない。
fn pin_lands(before: &Sheet, after: &Sheet, defs: &[SymbolDef], moved: &[EntityId]) -> bool {
    let nets = crate::netlist::extract_netlist(before, defs);
    let by_id = crate::symbol::DefIndex::new(defs);
    let pins = |sheet: &Sheet, inside: bool| -> Vec<(EntityId, String, Point)> {
        sheet
            .entities
            .values()
            .filter_map(|e| if let Entity::Symbol(s) = e { Some(s) } else { None })
            .filter(|s| moved.contains(&s.id) == inside)
            .filter_map(|s| by_id.get(s).map(|def| (s.id, crate::netlist::pin_positions(s, &def))))
            .flat_map(|(id, pins)| pins.into_iter().map(move |(no, at)| (id, no, at)))
            .collect()
    };
    let others = pins(before, false);
    let has = |net: &crate::netlist::Net, id: EntityId, no: &str| net.pins.iter().any(|p| p.entity_id == id && p.pin == no);
    pins(after, true).iter().any(|(id, no, p)| {
        others.iter().any(|(other, q_no, q)| same(*p, *q) && !nets.iter().any(|n| has(n, *id, no) && has(n, *other, q_no)))
            || before.entities.values().any(|e| {
                let (Entity::Wire(w), Some(Entity::Wire(now))) = (e, after.entities.get(&e.id())) else { return false };
                w.points.len() >= 2
                    && on_path(*p, &w.points)
                    && on_path(*p, &now.points)
                    && !nets.iter().any(|n| has(n, *id, no) && n.wire_ids.contains(&w.id))
            })
    })
}

/// 編集で、別々だったネットがつながるか (離れるだけなら`false`。足した配線と消した配線は比べない)。
fn joins_nets(before: &Sheet, after: &Sheet, defs: &[SymbolDef]) -> bool {
    let wires: HashSet<EntityId> = before
        .entities
        .iter()
        .filter(|(id, e)| matches!(e, Entity::Wire(_)) && after.entities.contains_key(id))
        .map(|(&id, _)| id)
        .collect();
    let old = net_items(before, defs, &wires);
    net_items(after, defs, &wires).iter().any(|now| now.len() >= 2 && !old.iter().any(|net| now.is_subset(net)))
}

/// 編集前の図面のつながりと、編集後の配線の位置。
struct Joints {
    /// 配線の番号 (つながりが同じなら同じ番号) と、追従する配線を除いた編集後の形。
    wires: Vec<(EntityId, usize, Vec<Point>)>,
    /// 選んだもの・一緒に運んだものの、編集後の接続点・ラベル・配線の端と、つながりの番号。
    moved: Vec<(Point, usize)>,
    /// 動かない接続点・ラベルと、つながりの番号。
    still: Vec<(Point, usize)>,
    /// すべてのピンのつながりの番号 (`TransformPlan::pins_after` と同じ並び)。
    pins: Vec<usize>,
}

impl Joints {
    #[allow(clippy::too_many_arguments)]
    fn new(
        sheet: &Sheet,
        t: &Transform,
        plan: &TransformPlan,
        selected: &BTreeSet<EntityId>,
        carried: &HashSet<EntityId>,
        pins_before: &[Point],
        pin_links: &[(usize, usize)],
    ) -> Result<Self> {
        let all: Vec<&Wire> = sheet
            .entities
            .values()
            .filter_map(|e| match e {
                Entity::Wire(w) if w.points.len() >= 2 => Some(w),
                _ => None,
            })
            .collect();
        let dots: Vec<(EntityId, Point)> = sheet
            .entities
            .iter()
            .filter_map(|(&id, e)| match e {
                Entity::Junction(j) => Some((id, j.at)),
                Entity::NetLabel(l) => Some((id, l.at)),
                _ => None,
            })
            .collect();
        let paths: Vec<&[Point]> = all.iter().map(|w| w.points.as_slice()).collect();
        let points: Vec<Point> =
            dots.iter().map(|d| d.1).chain(pins_before.iter().copied()).collect();
        let (wire_nets, point_nets) = wire_lanes::groups(
            &paths,
            &points,
            &pin_links.iter().map(|&(a, b)| (dots.len() + a, dots.len() + b)).collect::<Vec<_>>(),
        );
        let moves = |id: &EntityId| selected.contains(id) || carried.contains(id);
        let mut moved: Vec<(Point, usize)> = dots
            .iter()
            .zip(&point_nets)
            .filter(|((id, _), _)| moves(id))
            .map(|(&(_, at), &net)| (transform_point(at, t), net))
            .collect();
        let still = dots.iter().zip(&point_nets).filter(|((id, _), _)| !moves(id)).map(|(&(_, at), &net)| (at, net)).collect();
        let changed: HashMap<EntityId, &Vec<Point>> = plan.changed_wires.iter().map(|(id, p)| (*id, p)).collect();
        let wires: Vec<(EntityId, usize, Vec<Point>)> = all
            .iter()
            .zip(&wire_nets)
            .map(|(w, &net)| (w.id, net, changed.get(&w.id).map_or_else(|| w.points.clone(), |p| (*p).clone())))
            .collect();
        for (_, net, p) in wires.iter().filter(|(id, _, _)| moves(id)) {
            moved.extend([(p[0], *net), (p[p.len() - 1], *net)]);
        }
        Ok(Self { wires, moved, still, pins: point_nets[dots.len()..].to_vec() })
    }

    fn wire(&self, id: EntityId) -> usize {
        self.wires.iter().find(|w| w.0 == id).map_or(usize::MAX, |w| w.1)
    }

    /// 追従する配線を除いた、編集後の配線。
    fn walls(&self, following: &HashSet<EntityId>) -> Vec<Wall> {
        self.wires
            .iter()
            .filter(|(id, _, _)| !following.contains(id))
            .map(|(_, net, points)| Wall { net: *net, points: points.clone() })
            .collect()
    }
}

/// 枝分かれの印だった接続点のうち、編集後は枝分かれでなくなり、無くてもつながりが変わらないもの。
fn spent_dots(
    sheet: &Sheet,
    selected: &BTreeSet<EntityId>,
    carried: &HashSet<EntityId>,
    plan: &TransformPlan,
) -> Vec<EntityId> {
    let changed: HashMap<EntityId, &[Point]> =
        plan.changed_wires.iter().map(|(id, p)| (*id, p.as_slice())).collect();
    let before: Vec<(EntityId, &[Point])> = sheet
        .entities
        .iter()
        .filter_map(|(&id, e)| match e {
            Entity::Wire(w) if w.points.len() >= 2 => Some((id, w.points.as_slice())),
            _ => None,
        })
        .collect();
    let mut spent = Vec::new();
    for (&id, e) in &sheet.entities {
        let Entity::Junction(j) = e else { continue };
        if selected.contains(&id) || carried.contains(&id) || plan.ties.iter().any(|&p| same(p, j.at)) {
            continue;
        }
        let old: Vec<(EntityId, &[Point])> = before.iter().copied().filter(|(_, p)| on_path(j.at, p)).collect();
        if !old.iter().any(|(id, _)| changed.contains_key(id)) {
            continue;
        }
        let paths = |wires: &[(EntityId, &[Point])]| -> usize {
            wire_lanes::ways(j.at, wires.iter().map(|(_, p)| *p))
        };
        let new: Vec<(EntityId, &[Point])> = before
            .iter()
            .map(|&(id, p)| (id, changed.get(&id).copied().unwrap_or(p)))
            .chain(plan.links.iter().map(|w| (w.id, w.points.as_slice())))
            .filter(|(_, p)| on_path(j.at, p))
            .collect();
        let ends_here = |p: &[Point]| same(p[0], j.at) || same(p[p.len() - 1], j.at);
        let joined = new.len() == 1 || (new.len() == 2 && new.iter().all(|(_, p)| ends_here(p)));
        if !new.is_empty() && joined && paths(&old) >= 3 && paths(&new) <= 2 {
            spent.push(id);
        }
    }
    spent
}

/// 動かしたピンが配線の途中や角に載っていたとき (ネットリストではつながっている)、離れたピンを
/// 元の位置からつなぎ直す。`resting` は一緒には運ばない配線、`fixed_marks` は動かないピン・接続点・ラベル。
///
/// - 途中に載っていた配線がすべて動いた後のピンの上も通るなら、何もしない (配線に沿って動いただけ)
/// - 元の位置とピンの両方を通る配線があれば (その位置に端がある配線が伸びた場合)、元の位置で
///   交わる配線どうしを接続点でつなぐ
/// - どちらでもなければ、元の位置からピンまで直角の配線を足す。曲がりは1か所まで。それではほかの
///   ピンや配線の端に触れるときだけ、部品の外側から回り込む ([`detours`])
#[allow(clippy::too_many_arguments)]
fn attach_middle_pins(
    sheet: &Sheet,
    resting: &[EntityId],
    moving_pins: &[(Point, Point, Point)],
    fixed_marks: &[Point],
    joints: &Joints,
    walls: Vec<Wall>,
    marks: &Marks,
    bodies: &[Body],
    plan: &mut TransformPlan,
) {
    let wire_of = |id: &EntityId| match sheet.entities.get(id) {
        Some(Entity::Wire(w)) => Some(w),
        _ => None,
    };
    let olds: Vec<&Wire> = resting.iter().filter_map(wire_of).collect();
    // 編集後の点列 (`olds` と同じ並び。後ろに足した配線が続く)
    let mut paths: Vec<Vec<Point>> = olds
        .iter()
        .map(|w| plan.changed_wires.iter().find(|(id, _)| *id == w.id).map_or_else(|| w.points.clone(), |(_, p)| p.clone()))
        .collect();
    // 足す配線と、その形の候補
    let mut lanes: Vec<Lane> = Vec::new();
    let mut models: Vec<&Wire> = Vec::new();
    let mut done: Vec<Point> = Vec::new();
    for &(from, to, centre) in moving_pins {
        if same(from, to) || done.iter().any(|&p| same(p, from)) {
            continue;
        }
        done.push(from);
        let through: Vec<usize> = (0..olds.len()).filter(|&i| on_middle(from, &olds[i].points)).collect();
        if through.iter().all(|&i| on_path(to, &paths[i])) {
            continue;
        }
        if paths.iter().any(|p| on_path(from, p) && on_path(to, p)) {
            if paths.iter().filter(|p| on_path(from, p)).count() >= 2 {
                plan.ties.push(from);
            }
            // 足した配線を頼りにするなら、その配線は形を変えてもここを通す
            for (lane, path) in lanes.iter_mut().zip(&paths[olds.len()..]) {
                if on_path(from, path) && on_path(to, path) {
                    lane.must.extend([vec![from], vec![to]]);
                }
            }
            continue;
        }
        // 触れてはいけないもの: 載っていた配線の上にないピン・接続点・ラベル・配線の端
        let own = |q: Point| through.iter().any(|&i| on_path(q, &olds[i].points) || on_path(q, &paths[i]));
        // 同じ配線に載っていたピンの行き先は同じネットなので、触れてもよい
        let partner = |q: Point| moving_pins.iter().any(|m| same(m.1, q) && own(m.0));
        let avoid: Vec<Point> = plan
            .pins_after
            .iter()
            .chain(fixed_marks)
            .copied()
            .chain(paths.iter().flat_map(|p| [p[0], p[p.len() - 1]]))
            .filter(|&q| !same(q, to) && !same(q, from) && !own(q) && !partner(q))
            .collect();
        let clear = |c: &[Point]| !avoid.iter().any(|&q| on_path(q, c));
        // 載っていた配線に重ねて引かない
        let apart = |c: &[Point]| {
            let half = Point::new((c[0].x + c[1].x) / 2.0, (c[0].y + c[1].y) / 2.0);
            !through.iter().any(|&i| on_path(half, &paths[i]))
        };
        let mut candidates: Vec<Vec<Point>> = [Point::new(from.x, to.y), Point::new(to.x, from.y)]
            .into_iter()
            .map(|corner| simplify(vec![from, corner, to]))
            .collect();
        candidates.extend(detours(&[from], to, Some(centre)));
        let first = candidates
            .iter()
            .position(|c| clear(c) && apart(c))
            .or_else(|| candidates.iter().position(|c| clear(c)))
            .unwrap_or(0);
        let points = candidates.remove(first);
        candidates.insert(0, points.clone());
        let mut free = vec![from, to];
        free.extend(marks.all().filter(|&q| own(q) || partner(q)));
        paths.push(points);
        let model = olds[through[0]];
        lanes.push(Lane { net: joints.wire(model.id), options: candidates, must: vec![vec![from]], free, before: vec![from], outward: None, far_outward: None, body: None, over_before: 0 });
        models.push(model);
    }
    let shapes = wire_lanes::assign(&lanes, &walls, marks, bodies);
    for ((mut points, lane), model) in shapes.into_iter().zip(&lanes).zip(models) {
        // 載っていた配線をなぞって出る分は引かず、離れる所から始める (接続点は後で打つ)
        while points.len() > 2 && lane.must.len() == 1 {
            let half = Point::new((points[0].x + points[1].x) / 2.0, (points[0].y + points[1].y) / 2.0);
            let traced = |i: usize| [points[0], half, points[1]].iter().all(|&q| on_path(q, &paths[i]));
            if !(0..olds.len()).any(|i| joints.wire(olds[i].id) == lane.net && traced(i)) {
                break;
            }
            points.remove(0);
        }
        // 長さは写さない (元の配線が持つ。写すと部品表と電線リストで2回数えられる)
        plan.links.push(Wire { points, length_m: None, length_source: Default::default(), ..model.clone() });
    }
}

/// 形を変えずにエンティティ全体を変換して計画へ入れる。
fn apply_rigid(
    sheet: &Sheet,
    wire_parts: &[WirePart],
    t: &Transform,
    translating: bool,
    id: EntityId,
    plan: &mut TransformPlan,
) -> Result<()> {
    let e = &sheet.entities[&id];
    let next = transform_entity(e, t, table_size(sheet, wire_parts, e))?;
    if let Entity::Wire(w) = &next {
        plan.changed_wires.push((id, w.points.clone()));
    }
    if translating {
        plan.rigid_ids.push(id);
    } else {
        plan.updates.push(next);
    }
    Ok(())
}

// ---- 接続点 (画面側 `src/tools/junctions.ts` と同じ) ----

fn same_point(a: Point, b: Point) -> bool {
    a.distance_to(&b) < CONNECT_EPS
}

/// `p` が配線の端ではない場所 (途中の曲がり角を含む) に乗っているか。
fn on_middle(p: Point, points: &[Point]) -> bool {
    if same_point(points[0], p) || same_point(points[points.len() - 1], p) {
        return false;
    }
    points.windows(2).any(|s| {
        let (a, b) = (s[0], s[1]);
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let len2 = dx * dx + dy * dy;
        let u = if len2 == 0.0 { 0.0 } else { (((p.x - a.x) * dx + (p.y - a.y) * dy) / len2).clamp(0.0, 1.0) };
        same_point(p, Point::new(a.x + dx * u, a.y + dy * u))
    })
}

/// 足すべき接続点の位置 (重複なし)。`sheet` は編集後のシート、`changed` は形を変えた配線、
/// `pins` は編集後のすべてのシンボルピンの位置。
fn missing_junctions(sheet: &Sheet, changed: &[(EntityId, Vec<Point>)], pins: &[Point]) -> Vec<Point> {
    let changed_ids: HashSet<EntityId> = changed.iter().map(|(id, _)| *id).collect();
    let mut others: Vec<(EntityId, &[Point])> = Vec::new();
    let mut existing = pins.to_vec();
    for (&id, e) in &sheet.entities {
        match e {
            Entity::Junction(j) => existing.push(j.at),
            Entity::Wire(w) if !changed_ids.contains(&id) && w.points.len() >= 2 => others.push((id, &w.points)),
            _ => {}
        }
    }
    let edited: Vec<(EntityId, &[Point])> =
        changed.iter().filter(|(_, p)| p.len() >= 2).map(|(id, p)| (*id, p.as_slice())).collect();
    let mut all = others.clone();
    all.extend(edited.iter().copied());

    let mut result: Vec<Point> = Vec::new();
    for (from, onto) in [(&edited, &all), (&others, &edited)] {
        for &(id, points) in from {
            for p in [points[0], points[points.len() - 1]] {
                if existing.iter().chain(&result).any(|&q| same_point(p, q)) {
                    continue;
                }
                if onto.iter().any(|&(other, target)| other != id && on_middle(p, target)) {
                    result.push(p);
                }
            }
        }
    }
    result
}

/// 足す接続点のid ([`derived_id`])。
fn junction_id(sheet: &Sheet, at: Point) -> EntityId {
    derived_id(sheet, (at.x.to_bits(), at.y.to_bits()))
}

/// 足す配線のid ([`derived_id`])。両端の位置から決める。
fn link_id(sheet: &Sheet, points: &[Point]) -> EntityId {
    let (a, b) = (points[0], points[points.len() - 1]);
    derived_id(sheet, ("wire", a.x.to_bits(), a.y.to_bits(), b.x.to_bits(), b.y.to_bits()))
}

/// 足すもののid。やり直し (redo) で同じidになるよう、シートと位置 (`key`) から決める
/// (後の編集がこのidを指していても、やり直しで迷子にならない)。
fn derived_id(sheet: &Sheet, key: impl Hash) -> EntityId {
    for salt in 0u32.. {
        let half = |part: u8| {
            let mut h = DefaultHasher::new();
            (sheet.id, &key, salt, part).hash(&mut h);
            h.finish().to_le_bytes()
        };
        let mut bytes = [0u8; 16];
        bytes[..8].copy_from_slice(&half(0));
        bytes[8..].copy_from_slice(&half(1));
        let id = uuid::Builder::from_random_bytes(bytes).into_uuid();
        if !sheet.entities.contains_key(&id) {
            return id;
        }
    }
    unreachable!("salt は使い切れない")
}

/// 変形を1回の編集にするコマンド列 (画面側の `commitTransformNow` と同じ中身)。
/// 何も変わらないときは空。
pub fn transform_commands(
    sheet: &Sheet,
    wire_parts: &[WirePart],
    ids: &[EntityId],
    t: &Transform,
    follow: bool,
) -> Result<Vec<Command>> {
    let symbols = crate::symbol::sheet_symbol_defs(sheet);
    let defs = crate::symbol::DefIndex::new(&symbols);
    let plan = plan_transform(sheet, wire_parts, &|inst| defs.get(inst), ids, t, follow)?;
    let sheet_id = sheet.id;

    // 追従した端が反対側の端に重なって長さが無くなった配線は、残さず消す。
    // ただし、配線を消すとつながりが無くなる位置なら残す: 2つのピンが重なった位置と、ほかの配線が通らない
    // ネットラベルの位置
    let labels: Vec<Point> = sheet
        .entities
        .values()
        .filter_map(|e| match e {
            Entity::NetLabel(l) => Some(match plan.updates.iter().find(|u| u.id() == l.id) {
                Some(Entity::NetLabel(moved)) => moved.at,
                _ if plan.rigid_ids.contains(&l.id) => transform_point(l.at, t),
                _ => l.at,
            }),
            _ => None,
        })
        .collect();
    let only_label = |p: Point| {
        let passes = |id: &EntityId, points: &[Point]| {
            let points = plan.changed_wires.iter().find(|w| w.0 == *id).map_or(points, |w| &w.1);
            !points.iter().all(|&q| same_point(q, points[0])) && on_path(p, points)
        };
        labels.iter().any(|&l| same_point(l, p))
            && !sheet.entities.iter().any(|(id, e)| matches!(e, Entity::Wire(w) if w.points.len() >= 2 && passes(id, &w.points)))
    };
    let joins_pins = |p: Point| plan.pins_after.iter().filter(|&&q| same_point(q, p)).count() >= 2 || only_label(p);
    let dead: Vec<EntityId> = plan
        .updates
        .iter()
        .filter_map(|e| match e {
            Entity::Wire(w)
                if w.points.iter().all(|&p| same_point(p, w.points[0]))
                    && w.points.first().is_some_and(|&p| !joins_pins(p)) =>
            {
                Some(w.id)
            }
            _ => None,
        })
        .collect();

    let mut commands = Vec::new();
    // 編集後のシート (接続点の過不足を調べるのに使う)
    let mut after = sheet.clone();
    match *t {
        Transform::Translate { dx, dy } if !plan.rigid_ids.is_empty() && (dx != 0.0 || dy != 0.0) => {
            for id in &plan.rigid_ids {
                if let Some(e) = after.entities.get_mut(id) {
                    e.translate(dx, dy);
                }
            }
            commands.push(Command::MoveEntities { sheet_id, ids: plan.rigid_ids.clone(), dx, dy });
        }
        _ => {}
    }
    for e in &plan.updates {
        let id = e.id();
        after.entities.insert(id, e.clone());
        if dead.contains(&id) {
            continue;
        }
        // 変わらないものは書き込まない (何も変わらない操作で元に戻す段を作らない)
        if serde_json::to_value(e)? != serde_json::to_value(&sheet.entities[&id])? {
            commands.push(Command::UpdateEntity { sheet_id, entity: e.clone() });
        }
    }
    if !dead.is_empty() {
        for id in &dead {
            after.entities.remove(id);
        }
        commands.push(Command::DeleteEntities { sheet_id, ids: dead.clone() });
    }
    if commands.is_empty() {
        return Ok(commands);
    }
    if !plan.stale.is_empty() {
        for id in &plan.stale {
            after.entities.remove(id);
        }
        commands.push(Command::DeleteEntities { sheet_id, ids: plan.stale.clone() });
    }
    let mut changed: Vec<(EntityId, Vec<Point>)> =
        plan.changed_wires.iter().filter(|(id, _)| !dead.contains(id)).cloned().collect();
    for link in &plan.links {
        let id = link_id(&after, &link.points);
        let entity = Entity::Wire(Wire { id, ..link.clone() });
        changed.push((id, link.points.clone()));
        after.entities.insert(id, entity.clone());
        commands.push(Command::AddEntity { sheet_id, entity });
    }
    let mut spots = missing_junctions(&after, &changed, &plan.pins_after);
    for &at in &plan.ties {
        let marked = after.entities.values().any(|e| matches!(e, Entity::Junction(j) if same_point(j.at, at)));
        if !marked && !plan.pins_after.iter().chain(&spots).any(|&q| same_point(q, at)) {
            spots.push(at);
        }
    }
    for at in spots {
        let id = junction_id(&after, at);
        let entity = Entity::Junction(Junction { id, at });
        after.entities.insert(id, entity.clone());
        commands.push(Command::AddEntity { sheet_id, entity });
    }
    // 回転と反転で、接続点や配線の端がほかのネットに重なってつながる場合は断る (離れるだけなら断らない)。部品のピンを重ねるのは
    // つなぐ操作。平行移動は、配線の端をほかの配線へ重ねてつなぐ操作にも使う
    if follow
        && !matches!(t, Transform::Translate { .. })
        && joins_nets(sheet, &after, &symbols)
        && !pin_lands(sheet, &after, &symbols, ids)
    {
        let verb = if matches!(t, Transform::Rotate { .. }) { "回転" } else { "反転" };
        return Err(CoreError::InvalidCommand(format!(
            "{verb}すると接続が変わるため、{verb}できません。ほかの配線やピンに重ならないように、位置を移動してから操作してください"
        )));
    }
    Ok(commands)
}

#[cfg(test)]
#[path = "transform_tests.rs"]
mod tests;

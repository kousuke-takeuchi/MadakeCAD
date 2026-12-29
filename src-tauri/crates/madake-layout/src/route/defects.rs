//! 配線の欠陥: 部品を突き抜ける、別のネットの配線に重なる、別のネットに触れて見える所。
//!
//! 引き直しは、曲がりや交差を減らすことより先に、これを減らす。どれも接続は変わらないが、図面を読み違える。

use std::collections::HashMap;

use super::*;

/// 触れて見える距離 (mm)。[`CONNECT_EPS`] より近ければネットリストの上でもつながっているので、欠陥ではない。
const LOOKS_JOINED_MM: f64 = 0.3;

/// シートの欠陥の数と、配線ごとの数。
pub(super) struct Defects {
    pub total: usize,
    pub by_wire: HashMap<EntityId, usize>,
}

/// 配線の線分1本。
struct Seg {
    wire: EntityId,
    net: usize,
    a: Point,
    b: Point,
}

/// 平行で、同じ線の上で重なっているか (端で触れるだけは数えない)。
fn overlap(a: (Point, Point), b: (Point, Point)) -> bool {
    let len = a.0.distance_to(&a.1);
    if len < CONNECT_EPS {
        return false;
    }
    let (ux, uy) = ((a.1.x - a.0.x) / len, (a.1.y - a.0.y) / len);
    let along = |q: Point| (q.x - a.0.x) * ux + (q.y - a.0.y) * uy;
    let aside = |q: Point| ((q.x - a.0.x) * uy - (q.y - a.0.y) * ux).abs();
    if aside(b.0) > CONNECT_EPS || aside(b.1) > CONNECT_EPS {
        return false;
    }
    let (t0, t1) = (along(b.0).min(along(b.1)), along(b.0).max(along(b.1)));
    t1.min(len) - t0.max(0.0) > CONNECT_EPS
}

/// ネットの線の角・端・分岐 (真っすぐ通り抜けるだけの点を除いた頂点)。
fn knots(segs: &[&Seg]) -> Vec<Point> {
    let mut near: HashMap<(i64, i64), Vec<(Point, Point)>> = HashMap::new();
    for s in segs.iter().filter(|s| !same(s.a, s.b)) {
        near.entry(quant(s.a)).or_default().push((s.a, s.b));
        near.entry(quant(s.b)).or_default().push((s.b, s.a));
    }
    let straight = |v: &[(Point, Point)]| {
        let &[(p, q), (_, r)] = v else { return false };
        let ((ax, ay), (bx, by)) = ((q.x - p.x, q.y - p.y), (r.x - p.x, r.y - p.y));
        ax * bx + ay * by < 0.0 && (ax * by - ay * bx).abs() < CONNECT_EPS * ax.hypot(ay).max(bx.hypot(by))
    };
    near.values().filter(|v| !straight(v)).map(|v| v[0].0).collect()
}

/// 線分のうち矩形の内側にある部分 (縁に触れるだけならNone)。
fn inside(r: &Rect, a: Point, b: Point) -> Option<(Point, Point)> {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let (mut t0, mut t1) = (0.0_f64, 1.0_f64);
    for (d, v, lo, hi) in [(dx, a.x, r.min.x, r.max.x), (dy, a.y, r.min.y, r.max.y)] {
        if d.abs() < 1e-9 {
            if v <= lo || v >= hi {
                return None;
            }
        } else {
            let (p, q) = ((lo - v) / d, (hi - v) / d);
            (t0, t1) = (t0.max(p.min(q)), t1.min(p.max(q)));
        }
    }
    let at = |t: f64| Point::new(a.x + dx * t, a.y + dy * t);
    ((t1 - t0) * dx.hypot(dy) > CONNECT_EPS).then(|| (at(t0), at(t1)))
}

/// シートの配線の欠陥を数える。
pub(super) fn find(sheet: &Sheet, defs: &[SymbolDef]) -> Defects {
    let mut net_of: HashMap<EntityId, usize> = HashMap::new();
    for (i, net) in extract_netlist(sheet, defs).iter().enumerate() {
        net_of.extend(net.wire_ids.iter().map(|id| (*id, i)));
    }
    let mut segs: Vec<Seg> = Vec::new();
    for e in sheet.entities.values() {
        // どのネットにも入らない配線は、それだけで1つのネットと見る
        let Entity::Wire(w) = e else { continue };
        let net = net_of.get(&w.id).copied().unwrap_or(net_of.len() + segs.len());
        segs.extend(w.points.windows(2).map(|s| Seg { wire: w.id, net, a: s[0], b: s[1] }));
    }
    let mut out = Defects { total: 0, by_wire: HashMap::new() };
    let mut add = |ids: &[EntityId]| {
        out.total += 1;
        ids.iter().for_each(|id| *out.by_wire.entry(*id).or_insert(0) += 1);
    };

    // 部品を突き抜ける所。ピンから外へ真っすぐ出ていく部分は、外形の内側でもよい
    let pins = pin_points(sheet, defs);
    let idx = DefIndex::new(defs);
    for e in sheet.entities.values() {
        let Entity::Symbol(s) = e else { continue };
        let Some(r) = idx.get(s).and_then(|d| symbol_bounds(s, &d)) else { continue };
        let r = inflate(&r, -LOOKS_JOINED_MM);
        let own: Vec<&PinPt> = pins.iter().filter(|q| q.entity == s.id).collect();
        for seg in &segs {
            let Some((a, b)) = inside(&r, seg.a, seg.b) else { continue };
            let leads_out = own.iter().any(|q| {
                let (dx, dy) = q.dir.delta();
                [a, b].iter().all(|p| {
                    let (x, y) = (p.x - q.pos.x, p.y - q.pos.y);
                    let (along, aside) = (x * dx as f64 + y * dy as f64, x * dy as f64 - y * dx as f64);
                    along > -CONNECT_EPS && aside.abs() < CONNECT_EPS
                })
            });
            if !leads_out {
                add(&[seg.wire]);
            }
        }
    }

    // 別のネットの配線に重なる所と、角や端が触れる所
    for (i, a) in segs.iter().enumerate() {
        for b in segs[i + 1..].iter().filter(|b| b.net != a.net) {
            if overlap((a.a, a.b), (b.a, b.b)) {
                add(&[a.wire, b.wire]);
            }
        }
    }
    let mut by_net: HashMap<usize, Vec<&Seg>> = HashMap::new();
    segs.iter().for_each(|s| by_net.entry(s.net).or_default().push(s));
    let on = |s: &Seg, q: &Point| madake_base::netlist::segment_distance(q, &s.a, &s.b);
    for (net, own) in &by_net {
        for q in knots(own) {
            let mut hit: Vec<EntityId> = segs.iter().filter(|s| s.net != *net && on(s, &q) < CONNECT_EPS).map(|s| s.wire).collect();
            if !hit.is_empty() {
                hit.extend(own.iter().filter(|s| on(s, &q) < CONNECT_EPS).map(|s| s.wire));
                hit.sort();
                hit.dedup();
                add(&hit);
            }
        }
    }

    // つながっていないのに、触れて見えるピンとジャンクション
    let dots = sheet.entities.values().filter_map(|e| if let Entity::Junction(j) = e { Some(j.at) } else { None });
    for q in pins.iter().map(|p| p.pos).chain(dots) {
        let mut near: HashMap<EntityId, f64> = HashMap::new();
        for s in &segs {
            let d = near.entry(s.wire).or_insert(f64::MAX);
            *d = d.min(on(s, &q));
        }
        let joined: Vec<usize> = segs.iter().filter(|s| near[&s.wire] < CONNECT_EPS).map(|s| s.net).collect();
        let mut hit: Vec<EntityId> =
            segs.iter().filter(|s| near[&s.wire] < LOOKS_JOINED_MM && !joined.contains(&s.net)).map(|s| s.wire).collect();
        hit.sort();
        hit.dedup();
        hit.iter().for_each(|id| add(&[*id]));
    }
    out
}

/// `sheet`の配線 `gone` の代わりに `lines` を置いたときの、`lines`とほかの配線の交差の数。
pub(super) fn crossed_by(sheet: &Sheet, gone: &[EntityId], lines: &[&[Point]]) -> usize {
    let others: Vec<&Wire> = sheet
        .entities
        .values()
        .filter_map(|e| if let Entity::Wire(w) = e { Some(w) } else { None })
        .filter(|w| !gone.contains(&w.id))
        .collect();
    let mut spots = std::collections::BTreeSet::new();
    for s in lines.iter().flat_map(|l| l.windows(2)) {
        for w in &others {
            for (i, t) in w.points.windows(2).enumerate() {
                if seg_seg_distance(s[0], s[1], t[0], t[1]) < CONNECT_EPS {
                    spots.insert((quant(s[0]), quant(s[1]), w.id, i));
                }
            }
        }
    }
    spots.len()
}

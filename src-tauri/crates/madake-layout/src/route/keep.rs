//! 引き直しで、今の経路を残すかどうかの判断。
//!
//! 経路探索は毎回、何も引いていない所から引くので、同じ費用の経路が2つあると今と違う方を選ぶことがある。
//! 今の経路が探索と同じ規則で引ける形で、費用が新しい経路以下なら、今の経路を残す。
//! 判断は単位の順 (端子の位置で決まる) に行うので、結果をもう一度引き直しても同じ判断になる。

use std::collections::{BTreeSet, HashMap};

use super::*;

/// 格子の線で切った1辺 (両端の座標、小さい方が先)。
type Edge = ((i64, i64), (i64, i64));

/// 軸に平行な線分を格子の線で切る。斜めの線分ならNone。
fn cut(grid: &RouteGrid, a: Point, b: Point) -> Option<Vec<(Point, Point)>> {
    let g = grid.opts.grid_mm;
    let level = (a.y - b.y).abs() < 1e-9;
    if !level && (a.x - b.x).abs() >= 1e-9 {
        return None;
    }
    let (from, to) = if level { (a.x, b.x) } else { (a.y, b.y) };
    let (lo, hi) = (from.min(to), from.max(to));
    let at = |v: f64| if level { Point::new(v, a.y) } else { Point::new(a.x, v) };
    let mut stops = vec![lo];
    let mut k = (lo / g).floor() + 1.0;
    while k * g < hi - 1e-6 {
        if k * g > lo + 1e-6 {
            stops.push(k * g);
        }
        k += 1.0;
    }
    stops.push(hi);
    Some(stops.windows(2).filter(|w| w[1] - w[0] > 1e-9).map(|w| (at(w[0]), at(w[1]))).collect())
}

fn edge(a: Point, b: Point) -> Edge {
    let (a, b) = (quant(a), quant(b));
    (a.min(b), a.max(b))
}

/// 線分の集まりを、格子の線で切った辺の集合にする。斜めの線分か、重なった線分があればNone。
fn edges(grid: &RouteGrid, segs: &[(Point, Point)]) -> Option<BTreeSet<Edge>> {
    let mut out = BTreeSet::new();
    for &(a, b) in segs {
        for (p, q) in cut(grid, a, b)? {
            if !out.insert(edge(p, q)) {
                return None;
            }
        }
    }
    Some(out)
}

/// 1本の木か (輪がなく、全体がつながり、4方向の点がない)。
fn is_tree(edges: &BTreeSet<Edge>) -> bool {
    let mut near: HashMap<(i64, i64), Vec<(i64, i64)>> = HashMap::new();
    for &(a, b) in edges {
        near.entry(a).or_default().push(b);
        near.entry(b).or_default().push(a);
    }
    if near.len() != edges.len() + 1 || near.values().any(|v| v.len() > 3) {
        return false;
    }
    let Some(&start) = near.keys().next() else { return false };
    let mut seen = BTreeSet::from([start]);
    let mut stack = vec![start];
    while let Some(p) = stack.pop() {
        for &q in &near[&p] {
            if seen.insert(q) {
                stack.push(q);
            }
        }
    }
    seen.len() == near.len()
}

/// 今の経路。探索と同じ形 (引き出し線と、格子の上の木) でなければNone。
struct Current {
    edges: BTreeSet<Edge>,
    nodes: HashMap<usize, u8>,
}

fn current(grid: &RouteGrid, unit: &RouteUnit) -> Option<Current> {
    let segs: Vec<(Point, Point)> = unit.old_lines.iter().flat_map(|l| l.windows(2).map(|w| (w[0], w[1]))).collect();
    let all = edges(grid, &segs)?;
    if !is_tree(&all) {
        return None;
    }
    let mut lead_edges = BTreeSet::new();
    let mut nodes: HashMap<usize, u8> = HashMap::new();
    for lead in &unit.leads {
        for w in lead.points.windows(2) {
            lead_edges.extend(cut(grid, w[0], w[1])?.into_iter().map(|(p, q)| edge(p, q)));
        }
        *nodes.entry(lead.node).or_insert(0) |= lead.back().map_or(0, Dir::bit);
    }
    if !lead_edges.is_subset(&all) {
        return None;
    }
    let ends: Vec<usize> = unit.leads.iter().map(|l| l.node).collect();
    for &(a, b) in all.difference(&lead_edges) {
        let point = |q: (i64, i64)| Point::new(q.0 as f64 / 1000.0, q.1 as f64 / 1000.0);
        let (na, nb) = (grid.node_at(point(a))?, grid.node_at(point(b))?);
        let d = grid.dir_between(na, nb);
        if grid.step(na, d) != Some(nb) || grid.edge_blocked(na, d) {
            return None;
        }
        *nodes.entry(na).or_insert(0) |= d.bit();
        *nodes.entry(nb).or_insert(0) |= d.opp().bit();
    }
    if nodes.keys().any(|&n| !ends.contains(&n) && (grid.blocked[n] || grid.pin_blocked[n])) {
        return None;
    }
    // 引き出し線の途中の格子点は、木が通っていないこと (探索はそこへ接続しない)
    for lead in &unit.leads {
        for &q in lead.points.iter().skip(1) {
            if let Some(n) = grid.node_at(q).filter(|n| !ends.contains(n)) {
                if nodes.insert(n, 0).is_some() {
                    return None;
                }
            }
        }
    }
    Some(Current { edges: all, nodes })
}

/// ほかの配線の占有の中で、この経路を引けるか。
fn fits(occ: &Occ, me: usize, unit: &RouteUnit, nodes: &HashMap<usize, u8>) -> bool {
    nodes.iter().all(|(&n, &mine)| {
        let theirs = occ.mask[n];
        let crossing = (mine == NS && theirs == EW) || (mine == EW && theirs == NS);
        let own_end = unit.leads.iter().any(|l| l.node == n);
        let taken = occ.reserved[n] != NONE && occ.reserved[n] != me as u32;
        (theirs == 0 || crossing) && !taken && (own_end || !occ.dyn_block[n])
    })
}

/// 経路の費用 (長さ、曲がり、横切り、ほかの配線の隣)。重みは探索と同じ。
fn cost(grid: &RouteGrid, occ: &Occ, nodes: &HashMap<usize, u8>) -> i64 {
    let milli = |v: f64| (v * 1000.0).round() as i64;
    let o = &grid.opts;
    let (step, bend, cross, near) = (milli(o.grid_mm), milli(o.bend_cost), milli(o.cross_cost), milli(o.near_cost));
    nodes
        .iter()
        .map(|(&n, &m)| {
            let mut c = step * i64::from(m.count_ones());
            if m.count_ones() == 2 && m != NS && m != EW {
                c += 2 * bend;
            }
            if occ.mask[n] != 0 {
                c += 2 * cross;
            } else {
                for (along, sides) in [(EW, [Dir::N, Dir::S]), (NS, [Dir::E, Dir::W])] {
                    if m & along != 0 && sides.iter().any(|&d| grid.step(n, d).is_some_and(|q| occ.mask[q] != 0)) {
                        c += 2 * near;
                    }
                }
            }
            c
        })
        .sum()
}

fn put(occ: &mut Occ, nodes: &HashMap<usize, u8>) {
    for (&n, &m) in nodes {
        occ.mask[n] |= m;
    }
}

fn take(occ: &mut Occ, nodes: &HashMap<usize, u8>) {
    for (&n, &m) in nodes {
        occ.mask[n] &= !m;
    }
}

/// 単位ごとに、今の経路を残すか。`results`は [`route_units`] の結果、`lines`/`spots`は動かない配線とジャンクション。
pub(super) fn keep_current(
    grid: &RouteGrid,
    units: &[RouteUnit],
    results: &[Result<UnitRoute, &'static str>],
    lines: &[Vec<Point>],
    spots: &[Point],
) -> Vec<bool> {
    let mut occ = Occ::new(grid);
    let mut fixed = |lines: &[Vec<Point>], spots: &[Point]| {
        lines.iter().for_each(|l| apply_raster(&mut occ, &rasterize(grid, l)));
        spots.iter().for_each(|&q| apply_raster(&mut occ, &block_point(grid, q)));
    };
    fixed(lines, spots);
    for (unit, _) in units.iter().zip(results).filter(|(_, r)| r.is_err()) {
        fixed(&unit.old_lines, &unit.old_junctions);
    }
    let routed: Vec<(usize, &UnitRoute)> = results.iter().enumerate().filter_map(|(i, r)| Some((i, r.as_ref().ok()?))).collect();
    for &(i, _) in &routed {
        for lead in &units[i].leads {
            occ.reserved[lead.node] = i as u32;
        }
    }
    let mut keep = vec![false; units.len()];
    let olds: Vec<Option<Current>> = routed
        .iter()
        .map(|&(i, _)| {
            let old = current(grid, &units[i])?;
            let clear = routed.iter().filter(|(j, _)| *j != i).all(|&(j, _)| {
                units[j].leads.iter().all(|l| !lead_touches(&l.points, &units[i].old_lines, &units[i].old_junctions))
            });
            (clear && fits(&occ, i, &units[i], &old.nodes)).then_some(old)
        })
        .collect();

    // 今の経路どうしが共に引けて、全体の費用が増えないなら、全て残す (1本ずつ比べると、
    // ほかの配線が新しい経路のままなので残せないことがある)
    if let Some(all) = olds.iter().map(Option::as_ref).collect::<Option<Vec<_>>>() {
        let mut now = occ.mask.clone();
        let joint = routed.iter().zip(&all).all(|(&(i, _), old)| {
            let ok = fits(&occ, i, &units[i], &old.nodes);
            put(&mut occ, &old.nodes);
            ok
        });
        let total = |occ: &mut Occ, routes: &[&HashMap<usize, u8>]| -> i64 {
            routes
                .iter()
                .map(|r| {
                    take(occ, r);
                    let c = cost(grid, occ, r);
                    put(occ, r);
                    c
                })
                .sum()
        };
        let old_cost = joint.then(|| total(&mut occ, &all.iter().map(|o| &o.nodes).collect::<Vec<_>>()));
        std::mem::swap(&mut occ.mask, &mut now);
        if let Some(old_cost) = old_cost {
            let before = occ.mask.clone();
            routed.iter().for_each(|(_, r)| put(&mut occ, &r.nodes));
            let new_cost = total(&mut occ, &routed.iter().map(|(_, r)| &r.nodes).collect::<Vec<_>>());
            occ.mask = before;
            if old_cost <= new_cost {
                routed.iter().for_each(|&(i, _)| keep[i] = true);
                return keep;
            }
        }
    }

    routed.iter().for_each(|(_, r)| put(&mut occ, &r.nodes));
    for (&(i, new), old) in routed.iter().zip(&olds) {
        let Some(old) = old else { continue };
        if edges(grid, &new.segs).is_some_and(|e| e == old.edges) {
            keep[i] = true;
            continue;
        }
        take(&mut occ, &new.nodes);
        keep[i] = fits(&occ, i, &units[i], &old.nodes) && cost(grid, &occ, &old.nodes) <= cost(grid, &occ, &new.nodes);
        put(&mut occ, if keep[i] { &old.nodes } else { &new.nodes });
    }
    keep
}

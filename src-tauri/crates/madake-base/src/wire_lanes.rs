//! 部品に追従して形を変える配線に、互いに重ならない通り道を割り当てる。
//!
//! 画面側 `src/tools/wireLanes.ts` と**同じ手順・同じ数値**で、結果も同じになる
//! (madake-coreの`tests/fixtures/wire_follow_cases.json` を両方のテストが読んで確かめる)。片方だけを変えないこと。
//!
//! 規則 (docs/internal/research/2026-12-28-wire-follow.md):
//! 1. 追従した形 (第1候補) が、別のつながりの線・ピン・接続点・端に触れず、束の中で新しく交差もせず、
//!    部品の内側からピンに入ることもなければ、そのまま使う。すでにある曲がりは動かさない。
//! 2. だめなら、途中の区間をグリッド単位で平行にずらした形、それでもだめなら端の近くで横へよける形を試し、
//!    [`Score::cost`] が最も小さいものを選ぶ。束は外側へ向かって順に選ぶので、階段状に並ぶ。
//! 3. 場所が足りなければ、最も害の少ない形を使う。触れること (つながってしまう) を最も重く、次に重なりを
//!    重く数えるので、つなぎ替わるくらいなら重なったまま残す。重なりは検証 `erc.wire_overlap` が知らせる。
//!    直角の線では必ず何かに触れるときだけ、斜めの線にする。

use std::cell::Cell;
use std::collections::HashMap;

use crate::geometry::Point;

const GRID: f64 = 2.5;
/// 同じ位置とみなす距離 (ネットリストと同じ)。
const EPS: f64 = crate::netlist::CONNECT_EPS;
/// 1つの区間をずらして試す範囲 (グリッドの数)。
const REACH: i64 = 30;
/// 途中の区間を、前後の区間の外側へ出す範囲 (グリッドの数)。
const OUTWARD: i64 = 16;
/// 端の近くで横へよける量と、端からの距離 (グリッドの数)。
const ASIDE: i64 = 8;
const STUBS: i64 = 12;
/// 重なりを避けるために、第1候補より長くしてよい量 (mm)。部品の縦横の和を足す。これより遠回りなら、
/// 場所が無いとみなす。
const DETOUR: f64 = 30.0;
/// 部品の範囲が分からないときの、縦横の和 (mm)。
const UNKNOWN_BODY: f64 = 20.0;
/// 両端が固定の1本の線でよけるときの、端からの距離 (グリッドの数)。
const SHORT_STUBS: i64 = 4;

/// 1回の操作で試す形の数の目安。ここまで試したら、ほかの順番や回り込みは試さず、それまでの一番よい形にする
/// (別のピンなどに触れてしまう配線だけは最後まで探す)。数で決めるので、結果は計算の速さに左右されない。
const ENOUGH: usize = 40000;

/// 形を決める配線1本。
pub(crate) struct Lane {
    /// つながりの番号 ([`crate::transform`] が編集前の図面から決める)。
    pub net: usize,
    /// 使ってよい形。先頭が第1候補。最後の点が動く端。
    pub options: Vec<Vec<Point>>,
    /// 通らなければならない場所。1組につき、どれか1点を通ればよい。
    pub must: Vec<Vec<Point>>,
    /// 触れてよい印の位置 (元からこの配線の上にあったものと、両端)。
    pub free: Vec<Point>,
    /// 編集前の形 (元から交差していた配線どうしは、交差を数えない)。
    pub before: Vec<Point>,
    /// 動く端のピンから部品の外へ出る向き。部品の内側から入る形を避ける (分からなければ避けない)。
    pub outward: Option<Point>,
    /// 動かない端のピンから外へ出る向き。
    pub far_outward: Option<Point>,
    /// 動く端のピンを持つ部品の範囲。
    pub body: Option<Body>,
    /// 編集前に部品の上を通っていた区間の数 (増えなければ、そのままでよい)。
    pub over_before: usize,
}

/// 部品の範囲 (ピンを囲む矩形)。線がこの内側を通ると、部品の図形に重なる。
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Body {
    min: Point,
    max: Point,
}

impl Body {
    /// ピンが2つ以上ある部品の範囲。ピンが一列なら、列の両側へグリッド1つ分広げる。
    pub(crate) fn of(pins: &[Point]) -> Option<Self> {
        if pins.len() < 2 {
            return None;
        }
        let (mut min, mut max) = (pins[0], pins[0]);
        for p in pins {
            min = Point::new(min.x.min(p.x), min.y.min(p.y));
            max = Point::new(max.x.max(p.x), max.y.max(p.y));
        }
        if max.x - min.x < GRID {
            (min.x, max.x) = (min.x - GRID, max.x + GRID);
        }
        if max.y - min.y < GRID {
            (min.y, max.y) = (min.y - GRID, max.y + GRID);
        }
        Some(Self { min, max })
    }

    fn crossed_by(&self, a: Point, b: Point) -> bool {
        a.x.max(b.x) > self.min.x + EPS
            && a.x.min(b.x) < self.max.x - EPS
            && a.y.max(b.y) > self.min.y + EPS
            && a.y.min(b.y) < self.max.y - EPS
    }
}

/// 部品の上を通る区間の数。
pub(crate) fn over(points: &[Point], bodies: &[Body]) -> usize {
    points.windows(2).map(|s| bodies.iter().filter(|b| b.crossed_by(s[0], s[1])).count()).sum()
}

/// 端`end`へ`p`から来る区間が、部品の内側 (`outward`の反対側) から入るか。
pub(crate) fn from_inside(p: Point, end: Point, outward: Point) -> bool {
    (p.x - end.x) * outward.x + (p.y - end.y) * outward.y < -EPS
}

/// 触れるとつながってしまう場所 (ピン・接続点・ラベル・配線の端)。
pub(crate) struct Mark {
    pub at: Point,
    /// 同じつながりなら触れてもよい場合の、つながりの番号。
    pub net: Option<usize>,
}

/// 形の決まっている配線。
pub(crate) struct Wall {
    pub net: usize,
    pub points: Vec<Point>,
}

fn same(a: Point, b: Point) -> bool {
    a.distance_to(&b) <= EPS
}

/// 軸に平行な区間。`c`は動かない方の座標、`lo`..`hi`は動く方の範囲。
#[derive(Clone, Copy)]
struct Seg {
    c: f64,
    lo: f64,
    hi: f64,
    net: usize,
}

/// 斜めの区間。
#[derive(Clone, Copy)]
struct Slant {
    a: Point,
    b: Point,
    net: usize,
}

/// 区間を向きごとに並べたもの。`h`はy、`v`はxの順。
#[derive(Default)]
struct Segs {
    h: Vec<Seg>,
    v: Vec<Seg>,
    slant: Vec<Slant>,
}

impl Segs {
    fn add(&mut self, points: &[Point], net: usize) {
        for s in points.windows(2) {
            let (a, b) = (s[0], s[1]);
            if same(a, b) {
                continue;
            }
            if (a.y - b.y).abs() <= EPS {
                self.h.push(Seg { c: a.y, lo: a.x.min(b.x), hi: a.x.max(b.x), net });
            } else if (a.x - b.x).abs() <= EPS {
                self.v.push(Seg { c: a.x, lo: a.y.min(b.y), hi: a.y.max(b.y), net });
            } else {
                self.slant.push(Slant { a, b, net });
            }
        }
    }

    fn sort(&mut self) {
        self.h.sort_by(|a, b| a.c.total_cmp(&b.c));
        self.v.sort_by(|a, b| a.c.total_cmp(&b.c));
    }
}

/// つながりの番号を決める。配線は端どうし、`points` (ピン・接続点・ラベル) は配線の途中も含めて、
/// 位置が合えば同じつながり。`links`は部品の中でつながっている`points`の組 (端子台の左右など)。
/// 同じ名前のラベルどうしのつながりは見ない。返すのは配線の番号と`points`の番号。
pub(crate) fn groups(wires: &[&[Point]], points: &[Point], links: &[(usize, usize)]) -> (Vec<usize>, Vec<usize>) {
    let mut parent: Vec<usize> = (0..wires.len() + points.len()).collect();
    fn find(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let mut join = |a: usize, b: usize| {
        let (a, b) = (find(&mut parent, a), find(&mut parent, b));
        parent[a.max(b)] = a.min(b);
    };
    for &(a, b) in links {
        join(wires.len() + a, wires.len() + b);
    }
    // 位置が同じもの: 許容差の2倍のます目で、まわりの9ますを見る
    let cell = |p: Point| ((p.x / (2.0 * EPS)).round() as i64, (p.y / (2.0 * EPS)).round() as i64);
    let mut cells: HashMap<(i64, i64), Vec<(usize, Point)>> = HashMap::new();
    let ends = wires.iter().enumerate().flat_map(|(i, w)| [(i, w[0]), (i, w[w.len() - 1])]);
    for (i, p) in ends.chain(points.iter().enumerate().map(|(i, &p)| (wires.len() + i, p))) {
        let (cx, cy) = cell(p);
        for x in cx - 1..=cx + 1 {
            for y in cy - 1..=cy + 1 {
                for &(j, q) in cells.get(&(x, y)).into_iter().flatten() {
                    if same(p, q) {
                        join(i, j);
                    }
                }
            }
        }
        cells.entry((cx, cy)).or_default().push((i, p));
    }
    let mut segs = Segs::default();
    for (i, w) in wires.iter().enumerate() {
        segs.add(w, i);
    }
    segs.sort();
    for (i, &p) in points.iter().enumerate() {
        let row = between(&segs.h, p.y - EPS, p.y + EPS).iter().filter(|s| p.x >= s.lo - EPS && p.x <= s.hi + EPS);
        let column = between(&segs.v, p.x - EPS, p.x + EPS).iter().filter(|s| p.y >= s.lo - EPS && p.y <= s.hi + EPS);
        let slant = segs.slant.iter().filter(|s| near_line(p, s.a, s.b));
        for wire in row.chain(column).map(|s| s.net).chain(slant.map(|s| s.net)) {
            join(wires.len() + i, wire);
        }
    }
    let all: Vec<usize> = (0..wires.len() + points.len()).map(|i| find(&mut parent, i)).collect();
    (all[..wires.len()].to_vec(), all[wires.len()..].to_vec())
}

/// 点`at`から線が出ていく向きの数 (同じ向きに重なる線は1つに数える)。
pub(crate) fn ways<'a>(at: Point, paths: impl Iterator<Item = &'a [Point]>) -> usize {
    let mut found: Vec<(i8, i8)> = Vec::new();
    for s in paths.flat_map(|p| p.windows(2)) {
        if !near_line(at, s[0], s[1]) {
            continue;
        }
        for q in s {
            let sign = |d: f64| if d.abs() <= EPS { 0 } else { d.signum() as i8 };
            let way = (sign(q.x - at.x), sign(q.y - at.y));
            if way != (0, 0) && !found.contains(&way) {
                found.push(way);
            }
        }
    }
    found.len()
}

/// 自分の線から枝分かれする場所 (なぞって戻った線が離れる角)。点を打たないと、枝分かれに見えない。
pub(crate) fn forks(points: &[Point]) -> Vec<Point> {
    let mut out: Vec<Point> = Vec::new();
    for &v in points.iter().take(points.len() - 1).skip(1) {
        if ways(v, std::iter::once(points)) >= 3 && !out.iter().any(|&p| same(p, v)) {
            out.push(v);
        }
    }
    out
}

/// 自分の線へ戻ってくる輪と、行って戻るだけの出っ張りを取り除く (`must`の場所を通らなくなる場合は残す)。
pub(crate) fn untangle(points: Vec<Point>, must: &[Vec<Point>]) -> Vec<Point> {
    let keeps = |p: &[Point]| p.len() >= 2 && must.iter().all(|group| group.iter().any(|&q| passes(q, p)));
    let shorter = |path: &[Point]| {
        for j in 2..path.len() {
            for i in 1..j {
                // 頂点jが、それより前の区間 (i-1, i) の上にある: 間の寄り道を飛ばす
                if near_line(path[j], path[i - 1], path[i]) {
                    let next = tidy([&path[..i], &path[j..]].concat());
                    if keeps(&next) {
                        return Some(next);
                    }
                }
            }
            for i in 0..j - 1 {
                // 頂点iが、それより後の区間 (j-1, j) の上にある
                if near_line(path[i], path[j - 1], path[j]) {
                    let next = tidy([&path[..=i], &path[j..]].concat());
                    if keeps(&next) {
                        return Some(next);
                    }
                }
            }
        }
        None
    };
    let mut path = points;
    while let Some(next) = shorter(&path) {
        if next.len() >= path.len() {
            break;
        }
        path = next;
    }
    path
}

/// `c`が`from`以上`to`以下の区間。
fn between(sorted: &[Seg], from: f64, to: f64) -> &[Seg] {
    let start = sorted.partition_point(|s| s.c < from);
    let end = start + sorted[start..].partition_point(|s| s.c <= to);
    &sorted[start..end]
}

/// 印を x の順と y の順に並べたもの。
pub(crate) struct Marks {
    by_x: Vec<(Point, Option<usize>)>,
    by_y: Vec<(Point, Option<usize>)>,
}

impl Marks {
    pub(crate) fn new(marks: &[Mark]) -> Self {
        let mut by_x: Vec<(Point, Option<usize>)> = marks.iter().map(|m| (m.at, m.net)).collect();
        let mut by_y = by_x.clone();
        by_x.sort_by(|a, b| a.0.x.total_cmp(&b.0.x));
        by_y.sort_by(|a, b| a.0.y.total_cmp(&b.0.y));
        Self { by_x, by_y }
    }

    /// すべての印の位置。
    pub(crate) fn all(&self) -> impl Iterator<Item = Point> + '_ {
        self.by_x.iter().map(|m| m.0)
    }

    /// 形が触れてはいけない印に触れる数。
    pub(crate) fn touched(&self, points: &[Point], net: Option<usize>, free: &[Point]) -> usize {
        let bad = |m: &&(Point, Option<usize>)| (m.1.is_none() || m.1 != net) && !free.iter().any(|&f| same(f, m.0));
        let mut count = 0;
        for s in points.windows(2) {
            let (a, b) = (s[0], s[1]);
            if (a.y - b.y).abs() <= EPS {
                let start = self.by_y.partition_point(|m| m.0.y < a.y - EPS);
                let (lo, hi) = (a.x.min(b.x) - EPS, a.x.max(b.x) + EPS);
                let row = self.by_y[start..].iter().take_while(|m| m.0.y <= a.y + EPS);
                count += row.filter(|m| m.0.x >= lo && m.0.x <= hi).filter(bad).count();
            } else if (a.x - b.x).abs() <= EPS {
                let start = self.by_x.partition_point(|m| m.0.x < a.x - EPS);
                let (lo, hi) = (a.y.min(b.y) - EPS, a.y.max(b.y) + EPS);
                let column = self.by_x[start..].iter().take_while(|m| m.0.x <= a.x + EPS);
                count += column.filter(|m| m.0.y >= lo && m.0.y <= hi).filter(bad).count();
            } else {
                count += self.by_x.iter().filter(|m| near_line(m.0, a, b)).filter(bad).count();
            }
        }
        count
    }
}

/// `p`が線分abの上にあるか (両端を含む)。
fn near_line(p: Point, a: Point, b: Point) -> bool {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len2 = dx * dx + dy * dy;
    if len2 == 0.0 {
        return same(p, a);
    }
    let u = (((p.x - a.x) * dx + (p.y - a.y) * dy) / len2).clamp(0.0, 1.0);
    same(p, Point::new(a.x + u * dx, a.y + u * dy))
}

fn passes(p: Point, points: &[Point]) -> bool {
    points.windows(2).any(|s| near_line(p, s[0], s[1]))
}

/// 1つの形の良し悪し。
#[derive(Default, Clone, Copy)]
struct Score {
    /// 触れてはいけない印に触れる数 (つながってしまう)。
    touch: usize,
    /// 別のつながりの線に重なる区間の数。
    overlap: usize,
    /// 別のつながりの線に、角や端で触れる数 (つながって見える)。
    corner: usize,
    /// 別のつながりの平行な線と、グリッド1つ分より近い区間の数。
    tight: usize,
    /// 束の中で新しくできる交差。
    tangle: usize,
    /// そのほかの配線との交差。
    cross: usize,
    /// 部品の内側からピンに入る (部品の図形の上を通る)。
    inside: usize,
    /// 新しく部品の上を通る区間の数。
    over: usize,
    /// 同じつながりのほかの線に重なる区間の数。
    along: usize,
    /// 自分の線をなぞって戻る区間の数。
    retrace: usize,
    bends: usize,
    length: f64,
}

impl Score {
    fn clean(&self) -> bool {
        self.touch + self.overlap + self.corner + self.tight + self.tangle + self.inside + self.over == 0
    }

    fn cost(&self) -> f64 {
        self.touch as f64 * 1e9
            + self.overlap as f64 * 1e6
            + self.corner as f64 * 1e5
            + self.tight as f64 * 2000.0
            + self.tangle as f64 * 1000.0
            + self.inside as f64 * 2500.0
            + self.over as f64 * 2500.0
            + self.along as f64 * 150.0
            + self.retrace as f64 * 200.0
            + self.cross as f64 * 30.0
            + self.bends as f64 * 20.0
            + self.length * 0.1
    }
}

/// 区間`s`と、向きが同じ区間・直交する区間との関係を数える。`tips`は自分の両端 (端での接触は数えない)。
fn compare(s: Seg, horizontal: bool, own: usize, tips: [Point; 2], other: &Segs, sorted: bool, score: &mut Score) -> usize {
    let (parallel, square) = if horizontal { (&other.h, &other.v) } else { (&other.v, &other.h) };
    let near = if sorted { between(parallel, s.c - GRID, s.c + GRID) } else { &parallel[..] };
    for o in near {
        let gap = (o.c - s.c).abs();
        if gap >= GRID - EPS || s.hi.min(o.hi) - s.lo.max(o.lo) <= EPS {
            continue;
        }
        if o.net == own {
            score.along += usize::from(gap <= EPS);
        } else if gap <= EPS {
            score.overlap += 1;
        } else {
            score.tight += 1;
        }
    }
    let mut crossings = 0;
    let across = if sorted { between(square, s.lo - EPS, s.hi + EPS) } else { &square[..] };
    for o in across {
        if o.net == own || o.c < s.lo - EPS || o.c > s.hi + EPS || s.c < o.lo - EPS || s.c > o.hi + EPS {
            continue;
        }
        let through = o.c > s.lo + EPS && o.c < s.hi - EPS && s.c > o.lo + EPS && s.c < o.hi - EPS;
        if through {
            crossings += 1;
            continue;
        }
        let at = if horizontal { Point::new(o.c, s.c) } else { Point::new(s.c, o.c) };
        if !tips.iter().any(|&t| same(t, at)) {
            score.corner += 1;
        }
    }
    crossings
}

/// 斜めの線を含む2つの区間の関係。交差していれば1を返し、触れていれば`corner`、重なっていれば`overlap`を増やす。
fn compare_slant(a: Point, b: Point, c: Point, d: Point, tips: [Point; 2], score: &mut Score) -> usize {
    let hits: Vec<Point> = [(a, c, d), (b, c, d), (c, a, b), (d, a, b)]
        .into_iter()
        .filter(|&(p, q, r)| near_line(p, q, r))
        .map(|(p, _, _)| p)
        .collect();
    if let Some(&at) = hits.first() {
        if hits.iter().any(|&p| !same(p, at)) {
            score.overlap += 1;
        } else if !tips.iter().any(|&t| same(t, at)) {
            score.corner += 1;
        }
        return 0;
    }
    let side = |p: Point, q: Point, r: Point| (q.x - p.x) * (r.y - p.y) - (q.y - p.y) * (r.x - p.x);
    usize::from((side(a, b, c) > 0.0) != (side(a, b, d) > 0.0) && (side(c, d, a) > 0.0) != (side(c, d, b) > 0.0))
}

/// 2つの形が交差する数 (編集前の交差を調べるのに使う)。
fn crossings(a: &[Point], b: &[Point]) -> usize {
    let mut other = Segs::default();
    other.add(b, 1);
    let mut score = Score::default();
    against(a, 0, &other, false, &mut score)
}

/// 形と、ほかの配線の区間を比べる。交差の数を返す。
fn against(points: &[Point], net: usize, other: &Segs, sorted: bool, score: &mut Score) -> usize {
    let tips = [points[0], points[points.len() - 1]];
    let mut total = 0;
    for s in points.windows(2) {
        let (a, b) = (s[0], s[1]);
        if same(a, b) {
            continue;
        }
        if (a.y - b.y).abs() <= EPS {
            let seg = Seg { c: a.y, lo: a.x.min(b.x), hi: a.x.max(b.x), net };
            total += compare(seg, true, net, tips, other, sorted, score);
        } else if (a.x - b.x).abs() <= EPS {
            let seg = Seg { c: a.x, lo: a.y.min(b.y), hi: a.y.max(b.y), net };
            total += compare(seg, false, net, tips, other, sorted, score);
        } else {
            for o in other.h.iter().filter(|o| o.net != net) {
                total += compare_slant(a, b, Point::new(o.lo, o.c), Point::new(o.hi, o.c), tips, score);
            }
            for o in other.v.iter().filter(|o| o.net != net) {
                total += compare_slant(a, b, Point::new(o.c, o.lo), Point::new(o.c, o.hi), tips, score);
            }
        }
        for o in other.slant.iter().filter(|o| o.net != net) {
            total += compare_slant(a, b, o.a, o.b, tips, score);
        }
    }
    total
}

/// 自分の線をなぞる区間の数。
fn retraces(points: &[Point]) -> usize {
    let mut count = 0;
    for i in 1..points.len() {
        for j in i + 1..points.len() {
            let (a, b, c, d) = (points[i - 1], points[i], points[j - 1], points[j]);
            let flat = (a.y - b.y).abs() <= EPS && (c.y - d.y).abs() <= EPS && (a.y - c.y).abs() <= EPS;
            let upright = (a.x - b.x).abs() <= EPS && (c.x - d.x).abs() <= EPS && (a.x - c.x).abs() <= EPS;
            let shared = if flat {
                a.x.max(b.x).min(c.x.max(d.x)) - a.x.min(b.x).max(c.x.min(d.x))
            } else if upright {
                a.y.max(b.y).min(c.y.max(d.y)) - a.y.min(b.y).max(c.y.min(d.y))
            } else {
                0.0
            };
            count += usize::from(shared > EPS);
        }
    }
    count
}

/// 重なる点とまっすぐな区間の途中の点を取り除く (折り返しの先端は残す)。
fn tidy(points: Vec<Point>) -> Vec<Point> {
    let mut out: Vec<Point> = Vec::with_capacity(points.len());
    for q in points {
        if out.last().is_some_and(|&p| same(p, q)) {
            continue;
        }
        while out.len() > 1 && near_line(out[out.len() - 1], out[out.len() - 2], q) {
            out.pop();
        }
        out.push(q);
    }
    out
}

const fn swap(p: Point) -> Point {
    Point { x: p.y, y: p.x }
}

/// 途中の区間をグリッド単位でずらした形と、そのずらし量。`near`から近い位置だけを試す。
/// `pack`なら動く端に近い位置ほどよい (束を端から詰める)。
fn shifts(points: &[Point], pack: bool, out: &mut Vec<(Vec<Point>, f64)>) {
    let last = points.len() - 1;
    for s in 1..last.saturating_sub(1) {
        for turned in [false, true] {
            let get = |i: usize| if turned { swap(points[i]) } else { points[i] };
            // 水平な区間 (turnedなら入れ替えて水平とみなす) と、前後の垂直な区間
            let (p, a, b, q) = (get(s - 1), get(s), get(s + 1), get(s + 2));
            let square = (a.y - b.y).abs() <= EPS && (p.x - a.x).abs() <= EPS && (q.x - b.x).abs() <= EPS;
            if !square || same(a, b) {
                continue;
            }
            let cur = a.y;
            let (lo, hi) = if (p.y < cur) != (q.y < cur) {
                (p.y.min(q.y), p.y.max(q.y))
            } else if p.y < cur {
                (p.y.max(q.y), cur + OUTWARD as f64 * GRID)
            } else {
                (cur - OUTWARD as f64 * GRID, p.y.min(q.y))
            };
            let aim = if pack { get(last).y } else { cur };
            let middle = (aim / GRID + 0.5).floor() as i64;
            let far = (last - 1 - s) as f64 * 4.0;
            for k in middle - REACH..=middle + REACH {
                let y = k as f64 * GRID;
                if y <= lo + EPS || y >= hi - EPS || (y - cur).abs() <= EPS {
                    continue;
                }
                let mut next = points.to_vec();
                let place = |x: f64| if turned { Point::new(y, x) } else { Point::new(x, y) };
                next[s] = place(a.x);
                next[s + 1] = place(b.x);
                out.push((tidy(next), (y - aim).abs() + far));
            }
        }
    }
}

/// 最後の区間の途中で横へよける形。`reversed`なら最初の区間で同じことをする。
fn asides(points: &[Point], reversed: bool, out: &mut Vec<(Vec<Point>, f64)>) {
    let mut path = points.to_vec();
    if reversed {
        path.reverse();
    }
    let last = path.len() - 1;
    let turned = (path[last - 1].y - path[last].y).abs() <= EPS;
    if turned {
        path.iter_mut().for_each(|p| *p = swap(*p));
    }
    let (a, b) = (path[last - 1], path[last]);
    if (a.x - b.x).abs() > EPS || (a.y - b.y).abs() <= EPS {
        return;
    }
    let up = b.y > a.y;
    let sign = if up { 1.0 } else { -1.0 };
    // 端の手前 (グリッド上) の位置
    let rows = |from: f64, forward: bool, k: i64| {
        let r = from / GRID;
        let first = if forward { (r + 1e-6).floor() } else { (r - 1e-6).ceil() };
        (first + if forward { k as f64 } else { -(k as f64) }) * GRID
    };
    let inside = |y: f64| (y - a.y) * sign > EPS && (b.y - y) * sign > EPS;
    let column = (b.x / GRID + 0.5).floor();
    let alone = last == 1;
    if !alone && (path[last - 2].y - a.y).abs() > EPS {
        return;
    }
    for o in 1..=ASIDE {
        for side in [o, -o] {
            let x = (column + side as f64) * GRID;
            for k in 1..=if alone { SHORT_STUBS } else { STUBS } {
                let y = rows(b.y, !up, k);
                if !inside(y) {
                    break;
                }
                let mut push = |start: Option<f64>, extra: f64| {
                    let mut next = path[..last - 1].to_vec();
                    match start {
                        Some(y0) => next.extend([a, Point::new(a.x, y0), Point::new(x, y0)]),
                        None => next.push(Point::new(x, a.y)),
                    }
                    next.extend([Point::new(x, y), Point::new(b.x, y), b]);
                    if turned {
                        next.iter_mut().for_each(|p| *p = swap(*p));
                    }
                    if reversed {
                        next.reverse();
                    }
                    out.push((tidy(next), o as f64 * GRID + (k as f64 + extra) * GRID));
                };
                if !alone {
                    push(None, 0.0);
                    continue;
                }
                for j in 1..=SHORT_STUBS {
                    let y0 = rows(a.y, up, j);
                    if !inside(y0) || (y - y0) * sign <= EPS {
                        break;
                    }
                    push(Some(y0), j as f64);
                }
            }
        }
    }
}

/// 部品の外側を回って、ピンの外側から入る形。部品がピンの行き先を追い越したときと、反転したときに使う。
fn wraps(lane: &Lane, out: &mut Vec<(Vec<Point>, f64)>) {
    let (Some(outward), Some(body)) = (lane.outward, lane.body) else { return };
    let turned = outward.x != 0.0;
    let place = |p: Point| if turned { swap(p) } else { p };
    let mut path: Vec<Point> = lane.options[0].iter().map(|&p| place(p)).collect();
    let end = path[path.len() - 1];
    let down = if place(outward).y > 0.0 { 1.0 } else { -1.0 };
    let (top, bottom) = (place(body.min), place(body.max));
    // 部品の手前の側 (ピンが出ている側の反対)
    let near = if down > 0.0 { top.y } else { bottom.y };
    path.pop();
    // ピンの並びと同じ向きの区間が最後に来るところまで戻る
    while path.len() > 1 && (path[path.len() - 1].y - path[path.len() - 2].y).abs() > EPS {
        path.pop();
    }
    let last = path[path.len() - 1];
    let cell = |v: f64| (v / GRID + 0.5).floor();
    let mut rows = vec![None];
    for j in 1..=6 {
        let y = (cell(near) - down * f64::from(j)) * GRID;
        if (y - last.y) * down > EPS && path.len() == 1 {
            rows.push(Some(y));
        }
    }
    for o in 1..=12i32 {
        for side in [o, -o] {
            let x = (cell(end.x) + f64::from(side)) * GRID;
            for k in 1..=6i32 {
                let y = (cell(end.y) + down * f64::from(k)) * GRID;
                for row in &rows {
                    let mut next = path.clone();
                    match row {
                        Some(r) => next.extend([Point::new(last.x, *r), Point::new(x, *r)]),
                        None => {
                            if next.len() > 1 {
                                next.pop();
                            }
                            next.push(Point::new(x, last.y));
                        }
                    }
                    next.extend([Point::new(x, y), Point::new(end.x, y), end]);
                    out.push((tidy(next.into_iter().map(place).collect()), f64::from(o + k)));
                }
            }
        }
    }
}

/// 配線を決める順番と、ずらし方の好み。
struct Pass {
    order: Vec<usize>,
    pack: bool,
}

struct Field<'a> {
    lanes: &'a [Lane],
    walls: Segs,
    marks: &'a Marks,
    bodies: &'a [Body],
    /// 元から交差していた組。
    crossed: Vec<Vec<bool>>,
    /// これまでに試した形の数。
    tried: Cell<usize>,
}

impl Field<'_> {
    fn score(&self, i: usize, points: &[Point], placed: &[Option<Segs>]) -> Score {
        let lane = &self.lanes[i];
        let mut score = Score { touch: self.marks.touched(points, Some(lane.net), &lane.free), ..Score::default() };
        score.cross = against(points, lane.net, &self.walls, true, &mut score);
        for (j, other) in placed.iter().enumerate() {
            let Some(other) = other else { continue };
            if j == i || self.lanes[j].net == lane.net {
                continue;
            }
            let n = against(points, lane.net, other, false, &mut score);
            if self.crossed[i][j] {
                score.cross += n;
            } else {
                score.tangle += n;
            }
        }
        let n = points.len();
        score.inside = usize::from(lane.outward.is_some_and(|out| from_inside(points[n - 2], points[n - 1], out)))
            + usize::from(lane.far_outward.is_some_and(|out| from_inside(points[1], points[0], out)));
        score.over = over(points, self.bodies).saturating_sub(lane.over_before);
        score.retrace = retraces(points);
        score.bends = points.len() - 2;
        score.length = points.windows(2).map(|s| (s[0].x - s[1].x).abs() + (s[0].y - s[1].y).abs()).sum();
        score
    }

    fn allowed(&self, i: usize, points: &[Point]) -> bool {
        points.len() >= 2 && self.lanes[i].must.iter().all(|group| group.iter().any(|&p| passes(p, points)))
    }

    /// 1本の形を選ぶ。
    fn choose(&self, i: usize, pack: bool, placed: &[Option<Segs>]) -> (Vec<Point>, Score) {
        let options = &self.lanes[i].options;
        let mut best = options[0].clone();
        let mut score = self.score(i, &best, placed);
        if score.clean() && !pack {
            return (best, score);
        }
        let around = self.lanes[i].body.map_or(UNKNOWN_BODY, |b| b.max.x - b.min.x + b.max.y - b.min.y);
        let longest = score.length + DETOUR + around;
        let mut cost = score.cost() + if pack { 1000.0 } else { 0.0 };
        let mut consider = |points: Vec<Point>, extra: f64, best: &mut Vec<Point>, score: &mut Score| {
            if !self.allowed(i, &points) {
                return;
            }
            self.tried.set(self.tried.get() + 1);
            let s = self.score(i, &points, placed);
            if s.length > longest && score.touch == 0 {
                return;
            }
            let c = s.cost() + extra;
            if c < cost - 1e-6 {
                (*best, *score, cost) = (points, s, c);
            }
        };
        let mut tries = Vec::new();
        shifts(&options[0], pack, &mut tries);
        for (points, extra) in tries.drain(..) {
            consider(points, extra, &mut best, &mut score);
        }
        if score.clean() {
            return (best, score);
        }
        for (n, option) in options.iter().enumerate().skip(1) {
            consider(option.clone(), n as f64 * 5.0, &mut best, &mut score);
        }
        if self.tried.get() > ENOUGH && score.touch == 0 {
            return (best, score);
        }
        if !score.clean() {
            wraps(&self.lanes[i], &mut tries);
            for (points, extra) in tries.drain(..) {
                consider(points, extra, &mut best, &mut score);
            }
        }
        for _ in 0..3 {
            if score.clean() {
                break;
            }
            let from = best.clone();
            shifts(&from, pack, &mut tries);
            asides(&from, false, &mut tries);
            asides(&from, true, &mut tries);
            for (points, extra) in tries.drain(..) {
                consider(points, extra, &mut best, &mut score);
            }
            if best == from {
                break;
            }
        }
        // 直角の線ではどうしても別のピンなどに触れるときだけ、斜めの線でよける (つなぎ替わるよりよい)
        if score.touch > 0 {
            for keep in (1..options[0].len()).rev() {
                let slanted = [&options[0][..keep], &options[0][options[0].len() - 1..]].concat();
                consider(tidy(slanted), 0.0, &mut best, &mut score);
            }
        }
        (best, score)
    }

    fn segs(&self, i: usize, points: &[Point]) -> Segs {
        let mut segs = Segs::default();
        segs.add(points, self.lanes[i].net);
        segs
    }

    /// 1つの束を、決まった順に決める。`placed`はほかの束の結果で、この束の分も書き込む。
    fn run(&self, pass: &Pass, placed: &mut [Option<Segs>]) -> (Vec<Vec<Point>>, f64, bool) {
        for &i in &pass.order {
            placed[i] = None;
        }
        let mut paths = Vec::with_capacity(pass.order.len());
        for &i in &pass.order {
            let (points, _) = self.choose(i, pass.pack, placed);
            placed[i] = Some(self.segs(i, &points));
            paths.push(points);
        }
        let mut total = 0.0;
        let mut clean = true;
        for (&i, points) in pass.order.iter().zip(&paths) {
            let score = self.score(i, points, placed);
            total += score.cost();
            clean &= score.clean();
        }
        (paths, total, clean)
    }

    /// 1つの束の形を、順番を変えて試し、いちばん良いものにする。
    fn settle(&self, members: &[usize], placed: &mut [Option<Segs>], paths: &mut [Vec<Point>]) {
        let sorted = self.sorted(members);
        let n = sorted.len();
        let passes = [
            Pass { order: outward(&sorted, n / 2), pack: false },
            Pass { order: outward(&sorted, (n - 1) / 2), pack: false },
            Pass { order: sorted.clone(), pack: true },
            Pass { order: sorted.iter().rev().copied().collect(), pack: true },
        ];
        let mut best: Option<f64> = None;
        for pass in &passes {
            let (shapes, cost, clean) = self.run(pass, placed);
            if best.is_none_or(|c| cost < c - 1e-6) {
                best = Some(cost);
                for (&i, points) in pass.order.iter().zip(shapes) {
                    paths[i] = points;
                }
            }
            if clean || self.tried.get() > ENOUGH {
                break;
            }
        }
        for &i in members {
            placed[i] = Some(self.segs(i, &paths[i]));
        }
    }

    /// 束の並び: 動く端が広がっている向きの順。
    fn sorted(&self, members: &[usize]) -> Vec<usize> {
        let tip = |i: usize| self.lanes[i].options[0][self.lanes[i].options[0].len() - 1];
        let spread = |f: fn(Point) -> f64| {
            let values = members.iter().map(|&i| f(tip(i)));
            let (lo, hi) = values.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)));
            hi - lo
        };
        let wide = spread(|p| p.x) >= spread(|p| p.y);
        let key = |i: usize| if wide { (tip(i).x, tip(i).y) } else { (tip(i).y, tip(i).x) };
        let mut sorted = members.to_vec();
        sorted.sort_by(|&a, &b| {
            let (p, q) = (key(a), key(b));
            p.0.total_cmp(&q.0).then(p.1.total_cmp(&q.1)).then(a.cmp(&b))
        });
        sorted
    }
}

/// 真ん中から外側へ向かう順番。
fn outward(sorted: &[usize], middle: usize) -> Vec<usize> {
    let mut out = vec![sorted[middle]];
    for d in 1..sorted.len() {
        if middle >= d {
            out.push(sorted[middle - d]);
        }
        if middle + d < sorted.len() {
            out.push(sorted[middle + d]);
        }
    }
    out
}

/// 全部の配線の形を決める (結果は`lanes`と同じ並び)。
pub(crate) fn assign(lanes: &[Lane], walls: &[Wall], marks: &Marks, bodies: &[Body]) -> Vec<Vec<Point>> {
    if lanes.is_empty() {
        return Vec::new();
    }
    let mut segs = Segs::default();
    for w in walls {
        segs.add(&w.points, w.net);
    }
    segs.sort();
    let crossed = lanes
        .iter()
        .map(|a| lanes.iter().map(|b| a.net != b.net && crossings(&a.before, &b.before) > 0).collect())
        .collect();
    let field = Field { lanes, walls: segs, marks, bodies, crossed, tried: Cell::new(0) };

    // 同じ部品の同じ側から出る配線を1つの束とする
    let mut bundles: Vec<Vec<usize>> = Vec::new();
    for (i, lane) in lanes.iter().enumerate() {
        let alike = |other: &Lane| lane.outward == other.outward && lane.body == other.body;
        match bundles.iter_mut().find(|b| alike(&lanes[b[0]])) {
            Some(bundle) => bundle.push(i),
            None => bundles.push(vec![i]),
        }
    }
    let mut paths: Vec<Vec<Point>> = lanes.iter().map(|l| l.options[0].clone()).collect();
    let mut placed: Vec<Option<Segs>> = lanes.iter().map(|_| None).collect();
    for bundle in &bundles {
        field.settle(bundle, &mut placed, &mut paths);
    }
    // 先に決めた束は、後の束を知らない。ぶつかっていれば、もう一度だけ決め直す
    if bundles.len() > 1 {
        for bundle in &bundles {
            if bundle.iter().any(|&i| !field.score(i, &paths[i], &placed).clean()) {
                field.settle(bundle, &mut placed, &mut paths);
            }
        }
    }
    paths
}

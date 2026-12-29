//! 配線の自動の引き直し (経路探索)。
//!
//! シートの配線を、接続を変えずに引き直すための計算。格子 ([`RouteGrid`]) の上で A* により
//! 直交の経路を探す。この模塊の関数は全て**純粋**で、図面 (モデル) を書き換えない。
//!
//! ネットリスト ([`madake_base::netlist`]) は「配線の線分上のどこにあっても」ピンを繋ぎ、「端点が一致する」
//! 配線どうしを繋ぐ。そのため経路は、他のネットのピン・ラベル・ジャンクションの上を通らず、
//! 他のネットの配線と端点を共有せず、同じ向きに重ならない (直角に横切るだけは許す)。

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

use serde::{Deserialize, Serialize};

use madake_base::geometry::Point;
use madake_base::model::{Entity, EntityId, Orientation, Sheet, Wire};
use madake_base::netlist::{extract_netlist, on_wire, pin_positions, transform_local, CONNECT_EPS};
use madake_base::pin_wiring::world_dir;
use madake_base::symbol::{DefIndex, PinDir, SymbolDef};
use madake_base::tidy::{crossing_issues, home_text_boxes, symbol_bounds, Rect, TextKind};

mod defects;
mod keep;

/// 経路探索の設定。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct RouteOptions {
    /// 格子の間隔 (mm)。
    pub grid_mm: f64,
    /// 曲がり1回の費用 (mm換算)。
    pub bend_cost: f64,
    /// 他のネットを直角に横切る1回の費用 (mm換算)。
    pub cross_cost: f64,
    /// 他のネットの配線の隣を通る1歩の費用 (mm換算)。
    pub near_cost: f64,
    /// シンボルの外形と文字の枠をこの量 (mm) だけ広げて通れない領域にする。
    pub clearance_mm: f64,
    /// 図枠の余白 (mm)。
    pub frame_margin_mm: f64,
    /// 右下の表題欄の (幅, 高さ) (mm)。通れない領域にする。
    pub title_block_mm: [f64; 2],
}

impl Default for RouteOptions {
    fn default() -> Self {
        Self {
            grid_mm: 1.25,
            bend_cost: 6.0,
            cross_cost: 15.0,
            near_cost: 2.0,
            clearance_mm: 0.6,
            frame_margin_mm: 10.0,
            title_block_mm: [120.0, 32.0],
        }
    }
}

/// 格子の間隔として受け付ける範囲 (mm)。細かすぎると格子が大きくなりすぎ、粗すぎるとピンの間を通れない。
pub const GRID_MM_RANGE: (f64, f64) = (0.5, 10.0);

impl RouteOptions {
    /// 設定が使える値かを確かめる。使えなければ日本語の理由を返す。
    ///
    /// `grid_mm`は [`GRID_MM_RANGE`] の中、費用・すき間・余白・表題欄の大きさは有限で0以上。
    pub fn validate(&self) -> Result<(), String> {
        let (lo, hi) = GRID_MM_RANGE;
        if !self.grid_mm.is_finite() || self.grid_mm < lo || self.grid_mm > hi {
            return Err(format!("grid_mm は {lo}〜{hi} mm の範囲で指定してください (指定値: {})", self.grid_mm));
        }
        let checks = [
            ("bend_cost", self.bend_cost),
            ("cross_cost", self.cross_cost),
            ("near_cost", self.near_cost),
            ("clearance_mm", self.clearance_mm),
            ("frame_margin_mm", self.frame_margin_mm),
            ("title_block_mm[0]", self.title_block_mm[0]),
            ("title_block_mm[1]", self.title_block_mm[1]),
        ];
        for (name, v) in checks {
            if !v.is_finite() || v < 0.0 {
                return Err(format!("{name} は0以上の有限の数で指定してください (指定値: {v})"));
            }
        }
        Ok(())
    }
}

/// 引き出し線が他のネットに触れるので引き直さない、という理由。
const LEAD_REASON: &str = "a pin's lead would touch another net's wire, junction or lead; the old wires are kept";

/// 1回の経路探索で広げる状態の上限。届かない端子を探すときに図面全体を塗りつぶさないため
/// (A0・格子1.25mmで、失敗する探索1回が速い機械で数ms〜十数msに収まる量)。
const MAX_EXPANSIONS: usize = 150_000;
/// 最初の探索の範囲: 始点と木を囲む矩形をこの量 (mm) だけ広げる。見つからなければ図面全体で探し直す。
const SEARCH_MARGIN_MM: f64 = 15.0;

/// 4方向。用紙座標はYが下向きなので、Nはyが減る向き。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    N,
    E,
    S,
    W,
}

impl Dir {
    const ALL: [Dir; 4] = [Dir::N, Dir::E, Dir::S, Dir::W];

    fn idx(self) -> usize {
        match self {
            Dir::N => 0,
            Dir::E => 1,
            Dir::S => 2,
            Dir::W => 3,
        }
    }

    /// 向きを表すビット (N=1, E=2, S=4, W=8)。
    fn bit(self) -> u8 {
        1 << self.idx()
    }

    pub(crate) fn opp(self) -> Dir {
        match self {
            Dir::N => Dir::S,
            Dir::E => Dir::W,
            Dir::S => Dir::N,
            Dir::W => Dir::E,
        }
    }

    fn horizontal(self) -> bool {
        matches!(self, Dir::E | Dir::W)
    }

    fn delta(self) -> (i64, i64) {
        match self {
            Dir::N => (0, -1),
            Dir::E => (1, 0),
            Dir::S => (0, 1),
            Dir::W => (-1, 0),
        }
    }

    fn from_pin(d: PinDir) -> Dir {
        match d {
            PinDir::Up => Dir::N,
            PinDir::Down => Dir::S,
            PinDir::Left => Dir::W,
            PinDir::Right => Dir::E,
        }
    }

    /// 2点が軸に平行なとき、a から b へ向かう向き。
    fn between(a: Point, b: Point) -> Option<Dir> {
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        if dx.abs() >= dy.abs() && dx.abs() > 1e-9 {
            Some(if dx > 0.0 { Dir::E } else { Dir::W })
        } else if dy.abs() > 1e-9 {
            Some(if dy > 0.0 { Dir::S } else { Dir::N })
        } else {
            None
        }
    }
}

const NS: u8 = 0b0101;
const EW: u8 = 0b1010;
/// 持ち主のいない場所の印。
const NONE: u32 = u32::MAX;

/// シート上のピン1本 (用紙座標と、電線が出ていく向き)。
#[derive(Debug, Clone)]
pub struct PinPt {
    pub entity: EntityId,
    pub reference: String,
    pub number: String,
    pub pos: Point,
    pub dir: Dir,
}

/// シート上の全ピン。シンボルのentity id順で決定的。
pub fn pin_points(sheet: &Sheet, defs: &[SymbolDef]) -> Vec<PinPt> {
    let idx = DefIndex::new(defs);
    let mut out = Vec::new();
    for e in sheet.entities.values() {
        let Entity::Symbol(s) = e else { continue };
        let Some(def) = idx.get(s) else { continue };
        for (pin, (number, pos)) in def.pins.iter().zip(pin_positions(s, &def)) {
            out.push(PinPt {
                entity: s.id,
                reference: s.reference.clone(),
                number,
                pos,
                dir: Dir::from_pin(world_dir(pin.dir, s)),
            });
        }
    }
    out
}

/// 2点間の距離が許容誤差内か。
fn same(a: Point, b: Point) -> bool {
    a.distance_to(&b) < CONNECT_EPS
}

/// 経路探索の格子。通れない場所は動かないもの (シンボル・文字・図枠・ピンの位置) だけをここに持つ。
/// 他のネットが使う場所は [`Occ`] が持つ。
pub struct RouteGrid {
    pub(crate) opts: RouteOptions,
    pub(crate) nx: usize,
    pub(crate) ny: usize,
    /// シンボルの外形・文字の枠・図枠・表題欄の中の格子点。
    blocked: Vec<bool>,
    /// ピンやラベルがある格子点。
    pin_blocked: Vec<bool>,
    /// 格子点nからn+1 (東隣) への辺が外形に食い込むか・ピンの上か。
    h_blocked: Vec<bool>,
    /// 格子点nからn+nx (南隣) への辺。
    v_blocked: Vec<bool>,
    /// ピンとラベルの位置 (引き出し線が他のピンの上を通らないかを調べる)。
    points: Vec<Point>,
}

/// 引き直しと並べ直しで使う格子。間隔を図面の2.5mmグリッドの倍数へ切り上げる。
/// これより細かい格子で引くと、配線の曲がりが図面のグリッドから外れる。
pub(crate) fn on_drawing_grid(opts: &RouteOptions) -> RouteOptions {
    let grid_mm = (opts.grid_mm / DRAWING_GRID_MM - 1e-9).ceil().max(1.0) * DRAWING_GRID_MM;
    RouteOptions { grid_mm, ..opts.clone() }
}

/// 図面のグリッド (ピンの間隔) mm。
const DRAWING_GRID_MM: f64 = 2.5;

/// 点が図面のグリッドの上にあるか。
pub(crate) fn on_drawing_point(p: Point) -> bool {
    let on = |v: f64| (v / DRAWING_GRID_MM - (v / DRAWING_GRID_MM).round()).abs() * DRAWING_GRID_MM < CONNECT_EPS;
    on(p.x) && on(p.y)
}

/// ピンから格子点までの引き出し線。
#[derive(Debug, Clone)]
pub struct Lead {
    /// ピンの位置から始まり、格子点で終わる点列。
    pub points: Vec<Point>,
    /// 終わりの格子点。
    pub node: usize,
    /// 終わりの点から先へ出ていく向き。分からなければNone。
    pub out: Option<Dir>,
}

impl Lead {
    /// 終わりの点から見てピンのある側の向き (引き出し線が辺を使っているときだけ)。
    fn back(&self) -> Option<Dir> {
        let n = self.points.len();
        if n < 2 {
            return None;
        }
        Dir::between(self.points[n - 1], self.points[n - 2])
    }
}

/// 他のネットが使っている場所。
pub struct Occ {
    /// 格子点ごとの、そこから出る辺の向きのビット。
    pub(crate) mask: Vec<u8>,
    /// 引き出し線の終わりの点など、持ち主のネットだけが使える点 (持ち主の番号)。
    pub(crate) reserved: Vec<u32>,
    /// 通れない点 (動かない他の配線の曲がり・端・ジャンクションなど)。
    pub(crate) dyn_block: Vec<bool>,
}

impl Occ {
    pub fn new(grid: &RouteGrid) -> Self {
        let n = grid.nx * grid.ny;
        Self { mask: vec![0; n], reserved: vec![NONE; n], dyn_block: vec![false; n] }
    }
}

/// ネットの木。格子点ごとに、すでに使っている辺の向きのビットを持つ。
#[derive(Debug, Clone, Default)]
pub(crate) struct Tree {
    pub(crate) mask: HashMap<usize, u8>,
}

impl Tree {
    /// 点に枝を足せるか。向き`d_in`に動いて着くので、着く側の辺は`d_in`の反対向き。
    /// すでに3方向ある点には足せない (4方向の点を作らない)。
    fn can_join(&self, n: usize, d_in: Dir) -> bool {
        match self.mask.get(&n) {
            Some(m) => m.count_ones() <= 2 && m & d_in.opp().bit() == 0,
            None => false,
        }
    }

    pub(crate) fn add_lead(&mut self, lead: &Lead) {
        let bit = lead.back().map_or(0, Dir::bit);
        *self.mask.entry(lead.node).or_insert(0) |= bit;
    }

    pub(crate) fn add_path(&mut self, path: &[usize], grid: &RouteGrid) {
        for w in path.windows(2) {
            let d = grid.dir_between(w[0], w[1]);
            *self.mask.entry(w[0]).or_insert(0) |= d.bit();
            *self.mask.entry(w[1]).or_insert(0) |= d.opp().bit();
        }
    }

    /// 木が収まる格子の範囲 (x0, y0, x1, y1)。空ならNone。
    fn bbox(&self, grid: &RouteGrid) -> Option<(i64, i64, i64, i64)> {
        let mut it = self.mask.keys().map(|&n| grid.xy(n));
        let (x, y) = it.next()?;
        Some(it.fold((x, y, x, y), |(a, b, c, d), (x, y)| (a.min(x), b.min(y), c.max(x), d.max(y))))
    }
}

impl RouteGrid {
    /// シートから格子を作る。通れない場所: シンボルの外形と文字の枠 (どちらも`clearance_mm`だけ広げる)、
    /// 図枠の外側、表題欄、ピンとラベルの位置。線番の文字は配線のそばに後から付くので数えない。
    pub fn build(sheet: &Sheet, defs: &[SymbolDef], opts: &RouteOptions) -> Self {
        let (mut w, mut h) = sheet.size.dimensions_mm();
        if sheet.orientation == Orientation::Portrait {
            std::mem::swap(&mut w, &mut h);
        }
        let g = opts.grid_mm;
        let nx = (w / g + 1e-9).floor() as usize + 1;
        let ny = (h / g + 1e-9).floor() as usize + 1;
        let n = nx * ny;
        let mut grid = Self {
            opts: opts.clone(),
            nx,
            ny,
            blocked: vec![false; n],
            pin_blocked: vec![false; n],
            h_blocked: vec![false; n],
            v_blocked: vec![false; n],
            points: Vec::new(),
        };

        // 図枠の外側と表題欄
        let m = opts.frame_margin_mm;
        for iy in 0..ny {
            for ix in 0..nx {
                let (x, y) = (ix as f64 * g, iy as f64 * g);
                if x < m - 1e-9 || x > w - m + 1e-9 || y < m - 1e-9 || y > h - m + 1e-9 {
                    grid.blocked[iy * nx + ix] = true;
                }
            }
        }
        let [tw, th] = opts.title_block_mm;
        grid.mark_rect(&Rect { min: Point::new(w - m - tw, h - m - th), max: Point::new(w - m, h - m) });

        // シンボルの外形とピン
        let idx = DefIndex::new(defs);
        let c = opts.clearance_mm;
        for e in sheet.entities.values() {
            match e {
                Entity::Symbol(s) => {
                    let Some(def) = idx.get(s) else { continue };
                    if let Some(r) = symbol_bounds(s, &def) {
                        grid.mark_rect(&inflate(&r, c));
                    }
                    for pin in &def.pins {
                        grid.points.push(transform_local(pin.at, s));
                    }
                }
                Entity::NetLabel(l) => grid.points.push(l.at),
                _ => {}
            }
        }
        // 文字の枠
        for b in home_text_boxes(sheet, defs) {
            if b.kind != TextKind::WireNumber {
                grid.mark_rect(&inflate(&b.rect, c));
            }
        }
        // ピンとラベルの点
        for q in std::mem::take(&mut grid.points) {
            grid.mark_point(q);
            grid.points.push(q);
        }
        grid
    }

    pub(crate) fn node(&self, ix: i64, iy: i64) -> Option<usize> {
        if ix < 0 || iy < 0 || ix >= self.nx as i64 || iy >= self.ny as i64 {
            None
        } else {
            Some(iy as usize * self.nx + ix as usize)
        }
    }

    pub(crate) fn xy(&self, n: usize) -> (i64, i64) {
        ((n % self.nx) as i64, (n / self.nx) as i64)
    }

    pub(crate) fn point(&self, n: usize) -> Point {
        let (x, y) = self.xy(n);
        Point::new(x as f64 * self.opts.grid_mm, y as f64 * self.opts.grid_mm)
    }

    /// 点がちょうど格子点の上にあれば、その格子点。
    pub(crate) fn node_at(&self, p: Point) -> Option<usize> {
        let n = self.nearest(p)?;
        same(self.point(n), p).then_some(n)
    }

    /// 点に最も近い格子点。紙の外ならNone。
    pub(crate) fn nearest(&self, p: Point) -> Option<usize> {
        let g = self.opts.grid_mm;
        self.node((p.x / g).round() as i64, (p.y / g).round() as i64)
    }

    pub(crate) fn step(&self, n: usize, d: Dir) -> Option<usize> {
        let (x, y) = self.xy(n);
        let (dx, dy) = d.delta();
        self.node(x + dx, y + dy)
    }

    /// 隣り合う2点を結ぶ向き。
    pub(crate) fn dir_between(&self, a: usize, b: usize) -> Dir {
        let ((ax, ay), (bx, by)) = (self.xy(a), self.xy(b));
        if bx > ax {
            Dir::E
        } else if bx < ax {
            Dir::W
        } else if by > ay {
            Dir::S
        } else {
            Dir::N
        }
    }

    pub(crate) fn edge_blocked(&self, n: usize, d: Dir) -> bool {
        match d {
            Dir::E => self.h_blocked[n],
            Dir::W => self.h_blocked[n - 1],
            Dir::S => self.v_blocked[n],
            Dir::N => self.v_blocked[n - self.nx],
        }
    }

    /// 矩形の内側 (縁は含まない) の格子点と、内側にかかる辺を通れなくする。
    fn mark_rect(&mut self, r: &Rect) {
        let g = self.opts.grid_mm;
        let (fx0, fx1, fy0, fy1) = (r.min.x / g, r.max.x / g, r.min.y / g, r.max.y / g);
        // 内側の格子点は開区間。辺は、長さ1の区間が開区間と重なるもの。
        let inner = |a: f64, b: f64| ((a + 1e-9).floor() as i64 + 1, (b - 1e-9).ceil() as i64 - 1);
        let touched = |a: f64, b: f64| ((a + 1e-9).floor() as i64, (b - 1e-9).ceil() as i64 - 1);
        let (nx, ny) = (self.nx as i64, self.ny as i64);
        let (ix0, ix1) = inner(fx0, fx1);
        let (iy0, iy1) = inner(fy0, fy1);
        let (ex0, ex1) = touched(fx0, fx1);
        let (ey0, ey1) = touched(fy0, fy1);
        for iy in iy0.max(0)..=iy1.min(ny - 1) {
            for ix in ix0.max(0)..=ix1.min(nx - 1) {
                self.blocked[(iy * nx + ix) as usize] = true;
            }
            for ix in ex0.max(0)..=ex1.min(nx - 1) {
                self.h_blocked[(iy * nx + ix) as usize] = true;
            }
        }
        for ix in ix0.max(0)..=ix1.min(nx - 1) {
            for iy in ey0.max(0)..=ey1.min(ny - 1) {
                self.v_blocked[(iy * nx + ix) as usize] = true;
            }
        }
    }

    /// 矩形を`clearance_mm`だけ広げて通れない領域に足す (シートの中身からは分からない、呼び出し側が決めた立入禁止)。
    pub(crate) fn block_area(&mut self, r: &Rect) {
        let c = self.opts.clearance_mm;
        self.mark_rect(&inflate(r, c));
    }

    /// ピンやラベルの点を通れなくする。格子点の上なら点を、格子の線の上なら線の1辺を塞ぐ。
    /// 「上」の許容誤差はネットリストと同じ [`CONNECT_EPS`] (それより近くを通る配線はピンにつながるため)。
    fn mark_point(&mut self, q: Point) {
        let g = self.opts.grid_mm;
        let (fx, fy) = (q.x / g, q.y / g);
        let on = |v: f64| (v - v.round()).abs() * g < CONNECT_EPS;
        match (on(fx), on(fy)) {
            (true, true) => {
                if let Some(n) = self.node(fx.round() as i64, fy.round() as i64) {
                    self.pin_blocked[n] = true;
                }
            }
            (false, true) => {
                if let Some(n) = self.node(fx.floor() as i64, fy.round() as i64) {
                    self.h_blocked[n] = true;
                }
            }
            (true, false) => {
                if let Some(n) = self.node(fx.round() as i64, fy.floor() as i64) {
                    self.v_blocked[n] = true;
                }
            }
            (false, false) => {}
        }
    }

    /// ピンの位置と向きから、格子の線の上の出発点までの引き出し線を作る。
    ///
    /// ピンが格子の上にあればピンから向きに沿って、外形の外の最初の格子点まで。格子の上になければ、
    /// まず向きに沿って最も近い格子の線まで (向きが分からなければ横へ丸める)、次に直角に最も近い格子点まで
    /// 進む。引き出し線は必ずピンの位置ぴったりから始まる。他のピンの上を通るとき・紙の外へ出るとき・
    /// 外形から出られないときはNone。
    pub fn lead(&self, pos: Point, dir: Option<Dir>) -> Option<Lead> {
        let g = self.opts.grid_mm;
        let on = |v: f64| (v / g - (v / g).round()).abs() * g < 1e-6;
        let mut pts = vec![pos];
        let push = |pts: &mut Vec<Point>, q: Point| {
            if pts.last().is_none_or(|l| l.distance_to(&q) > 1e-9) {
                pts.push(q);
            }
        };
        if !(on(pos.x) && on(pos.y)) {
            let snap = |v: f64, d: Option<Dir>, plus: Dir| -> f64 {
                if on(v) {
                    v
                } else {
                    match d {
                        Some(d) if d == plus => (v / g).ceil() * g,
                        Some(_) => (v / g).floor() * g,
                        None => (v / g).round() * g,
                    }
                }
            };
            let near = |v: f64| (v / g).round() * g;
            if dir.is_none_or(Dir::horizontal) {
                let x = snap(pos.x, dir, Dir::E);
                push(&mut pts, Point::new(x, pos.y));
                push(&mut pts, Point::new(x, near(pos.y)));
            } else {
                let y = snap(pos.y, dir, Dir::S);
                push(&mut pts, Point::new(pos.x, y));
                push(&mut pts, Point::new(near(pos.x), y));
            }
        }
        let end = *pts.last()?;
        let mut node = self.nearest(end)?;
        let out = if pts.len() > 1 { Dir::between(pts[pts.len() - 2], pts[pts.len() - 1]) } else { dir };
        let mut steps = 0;
        while self.blocked[node] {
            let d = out?;
            node = self.step(node, d)?;
            push(&mut pts, self.point(node));
            steps += 1;
            if steps > 8 {
                return None;
            }
        }
        // 他のピンの上を通らない
        for w in pts.windows(2) {
            let hit = self.points.iter().any(|&q| {
                !same(q, pos) && madake_base::netlist::segment_distance(&q, &w[0], &w[1]) < CONNECT_EPS
            });
            if hit {
                return None;
            }
        }
        Some(Lead { points: pts, node, out })
    }

    /// 格子の線の上の縦か横の線分 `a`-`b` が、通れない場所 (箱・文字・図枠・表題欄・立入禁止の領域・ピンやラベルの点) を
    /// 通らないか。経路探索と同じ通れない場所と、同じすき間で調べる。両端は格子点の上にあること。
    pub(crate) fn segment_free(&self, a: Point, b: Point) -> bool {
        let (Some(na), Some(nb)) = (self.node_at(a), self.node_at(b)) else { return false };
        let ((ax, ay), (bx, by)) = (self.xy(na), self.xy(nb));
        if ax != bx && ay != by {
            return false;
        }
        let mut n = na;
        loop {
            if self.blocked[n] || self.pin_blocked[n] {
                return false;
            }
            if n == nb {
                return true;
            }
            let d = self.dir_between(n, nb);
            if self.edge_blocked(n, d) {
                return false;
            }
            match self.step(n, d) {
                Some(next) => n = next,
                None => return false,
            }
        }
    }

    /// 矩形 `r` (辺は外側の格子の線へ広げたもの。格子に乗る辺はそのまま) が、通れない場所 (箱・文字・図枠・表題欄・立入禁止の領域・
    /// ピンやラベルの点) に触れないか。矩形の中の格子の横線と縦線を全て `segment_free` で調べる。紙の外にはみ出すなら通れない。
    /// 内側へ丸めると、格子の線のあいだにある文字に重なる矩形を見逃すので、外側へ広げる。
    pub(crate) fn rect_free(&self, r: &Rect) -> bool {
        let g = self.opts.grid_mm;
        let tol = 1e-6;
        let (x0, x1) = ((r.min.x / g + tol).floor() * g, (r.max.x / g - tol).ceil() * g);
        let (y0, y1) = ((r.min.y / g + tol).floor() * g, (r.max.y / g - tol).ceil() * g);
        let rows = ((y1 - y0) / g).round() as i64;
        let cols = ((x1 - x0) / g).round() as i64;
        (0..=rows).all(|i| self.segment_free(Point::new(x0, y0 + i as f64 * g), Point::new(x1, y0 + i as f64 * g)))
            && (0..=cols).all(|i| self.segment_free(Point::new(x0 + i as f64 * g, y0), Point::new(x0 + i as f64 * g, y1)))
    }

    /// 2つの引き出し線の終わりの点どうしを、他のネットを避けて結ぶ。ピンから ピンまでの点列 (折れ点だけ) を返す。
    pub fn connect(&self, a: &Lead, b: &Lead, occ: &Occ) -> Option<Vec<Point>> {
        let mut tree = Tree::default();
        tree.add_lead(b);
        let path = if a.node == b.node {
            vec![a.node]
        } else {
            Searcher::new(self).search_widening(self, occ, &tree, a.node, a.out)?
        };
        let mut pts = a.points.clone();
        pts.extend(path.iter().skip(1).map(|&n| self.point(n)));
        pts.extend(b.points.iter().rev().skip(1).copied());
        Some(simplify(pts))
    }
}

fn inflate(r: &Rect, c: f64) -> Rect {
    Rect { min: Point::new(r.min.x - c, r.min.y - c), max: Point::new(r.max.x + c, r.max.y + c) }
}

/// 重なった点と一直線上の途中の点を取り除く。
pub(crate) fn simplify(pts: Vec<Point>) -> Vec<Point> {
    let mut out: Vec<Point> = Vec::with_capacity(pts.len());
    for q in pts {
        if out.last().is_some_and(|l| l.distance_to(&q) < 1e-9) {
            continue;
        }
        while out.len() >= 2 {
            let (a, b) = (out[out.len() - 2], out[out.len() - 1]);
            let cross = (b.x - a.x) * (q.y - b.y) - (b.y - a.y) * (q.x - b.x);
            if cross.abs() < 1e-9 {
                out.pop();
            } else {
                break;
            }
        }
        out.push(q);
    }
    out
}

/// A* の作業領域。呼び出しごとの確保を避けるため使い回せる。
pub(crate) struct Searcher {
    cost: Vec<i64>,
    stamp: Vec<u32>,
    parent: Vec<u32>,
    gen: u32,
}

impl Searcher {
    pub(crate) fn new(grid: &RouteGrid) -> Self {
        let n = grid.nx * grid.ny * 5;
        Self { cost: vec![0; n], stamp: vec![0; n], parent: vec![0; n], gen: 0 }
    }

    /// まず始点と木を囲む矩形 (+[`SEARCH_MARGIN_MM`]) の中だけで探し、見つからなければ図面全体で探し直す。
    /// どちらの探索も広げる状態は [`MAX_EXPANSIONS`] まで。
    pub(crate) fn search_widening(
        &mut self,
        grid: &RouteGrid,
        occ: &Occ,
        tree: &Tree,
        start: usize,
        start_dir: Option<Dir>,
    ) -> Option<Vec<usize>> {
        let (bx0, by0, bx1, by1) = tree.bbox(grid)?;
        let (sx, sy) = grid.xy(start);
        let m = (SEARCH_MARGIN_MM / grid.opts.grid_mm).ceil() as i64;
        let near = (bx0.min(sx) - m, by0.min(sy) - m, bx1.max(sx) + m, by1.max(sy) + m);
        let whole = (0, 0, grid.nx as i64 - 1, grid.ny as i64 - 1);
        let covers_all = near.0 <= 0 && near.1 <= 0 && near.2 >= whole.2 && near.3 >= whole.3;
        if let Some(path) = self.search(grid, occ, tree, start, start_dir, near) {
            return Some(path);
        }
        if covers_all {
            return None;
        }
        self.search(grid, occ, tree, start, start_dir, whole)
    }

    /// `start`から木のどこかの点までの最も安い経路 (格子点の列) を、範囲`window` (x0, y0, x1, y1、
    /// 格子の番号、両端を含む) の中で探す。
    ///
    /// 状態は (格子点, 着いた向き)。費用は 1歩=格子間隔 + 曲がり + 横切り + 他の配線の隣。通れない:
    /// 外形・文字・ピンの点・持ち主のいる点・通れない点・他のネットが使う辺。他のネットが
    /// 直線で通る点は、直角に真っすぐ抜けるときだけ通れる。木の点には、3方向未満のときだけ着ける
    /// (着いたところが分岐になる)。`start`から出る最初の向きは`start_dir`の逆には進めない。
    /// 広げた状態が [`MAX_EXPANSIONS`] を超えたら諦める。
    pub(crate) fn search(
        &mut self,
        grid: &RouteGrid,
        occ: &Occ,
        tree: &Tree,
        start: usize,
        start_dir: Option<Dir>,
        window: (i64, i64, i64, i64),
    ) -> Option<Vec<usize>> {
        let inside = |n: usize| {
            let (x, y) = grid.xy(n);
            x >= window.0 && y >= window.1 && x <= window.2 && y <= window.3
        };
        let mut expansions = 0usize;
        self.gen += 1;
        let gen = self.gen;
        let milli = |v: f64| (v * 1000.0).round() as i64;
        let (step_c, bend_c, cross_c, near_c) =
            (milli(grid.opts.grid_mm), milli(grid.opts.bend_cost), milli(grid.opts.cross_cost), milli(grid.opts.near_cost));
        let (bx0, by0, bx1, by1) = tree.bbox(grid)?;
        let h = |n: usize| -> i64 {
            let (x, y) = grid.xy(n);
            let dx = (bx0 - x).max(0).max(x - bx1);
            let dy = (by0 - y).max(0).max(y - by1);
            (dx + dy) * step_c
        };
        let slot0 = start_dir.map_or(4, Dir::idx);
        let st0 = start * 5 + slot0;
        self.cost[st0] = 0;
        self.stamp[st0] = gen;
        self.parent[st0] = u32::MAX;
        let mut heap = BinaryHeap::new();
        heap.push(Reverse((h(start), st0)));
        while let Some(Reverse((f, st))) = heap.pop() {
            let node = st / 5;
            let slot = st % 5;
            let g_cost = self.cost[st];
            if f > g_cost + h(node) {
                continue;
            }
            expansions += 1;
            if expansions > MAX_EXPANSIONS {
                return None;
            }
            if st != st0 && tree.mask.contains_key(&node) {
                let mut path = vec![node];
                let mut cur = st;
                while self.parent[cur] != u32::MAX {
                    cur = self.parent[cur] as usize;
                    path.push(cur / 5);
                }
                path.reverse();
                return Some(path);
            }
            let crossing = node != start && occ.mask[node] != 0;
            for d in Dir::ALL {
                if slot < 4 && d == Dir::ALL[slot].opp() {
                    continue;
                }
                if crossing && !(slot < 4 && d == Dir::ALL[slot]) {
                    continue;
                }
                let Some(n2) = grid.step(node, d) else { continue };
                if !inside(n2) || grid.edge_blocked(node, d) || occ.mask[node] & d.bit() != 0 {
                    continue;
                }
                let mut c = step_c;
                if tree.mask.contains_key(&n2) {
                    if !tree.can_join(n2, d) {
                        continue;
                    }
                } else {
                    if grid.blocked[n2] || grid.pin_blocked[n2] || occ.reserved[n2] != NONE || occ.dyn_block[n2] {
                        continue;
                    }
                    let m = occ.mask[n2];
                    if m != 0 {
                        let straight = if d.horizontal() { m == NS } else { m == EW };
                        if !straight {
                            continue;
                        }
                        c += cross_c;
                    } else {
                        let side = if d.horizontal() { [Dir::N, Dir::S] } else { [Dir::E, Dir::W] };
                        if side.iter().any(|&sd| grid.step(n2, sd).is_some_and(|nb| occ.mask[nb] != 0)) {
                            c += near_c;
                        }
                    }
                }
                if slot < 4 && d != Dir::ALL[slot] {
                    c += bend_c;
                }
                let nst = n2 * 5 + d.idx();
                let nc = g_cost + c;
                if self.stamp[nst] != gen || nc < self.cost[nst] {
                    self.stamp[nst] = gen;
                    self.cost[nst] = nc;
                    self.parent[nst] = st as u32;
                    heap.push(Reverse((nc + h(n2), nst)));
                }
            }
        }
        None
    }
}

/// 引き直しても経路が変わらなかったかたまりの理由。
pub const SAME_ROUTE_REASON: &str = "the current route is already as good";

/// 引き直すと配線の交差が増えるので、残したかたまりの理由。
pub const MORE_CROSSINGS_REASON: &str = "the new route would cross more wires; the old wires are kept";

/// 引き直すと曲がりが増えるので、残したかたまりの理由。
pub const MORE_BENDS_REASON: &str = "the new route would have more bends; the old wires are kept";

/// 引き直しの設定。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct RerouteOptions {
    /// 引き直すネットの名前。空なら全てのネット。
    pub nets: Vec<String>,
    /// 引き直す配線のid。空なら全ての配線。指定した配線と接続点でつながる配線 (1かたまり) をまとめて引き直す。
    pub wires: Vec<EntityId>,
    /// 経路探索の設定。
    pub route: RouteOptions,
    /// かたまりごとに、今の形と新しい経路を 欠陥 ([`defects`])・交差・曲がり・長さ の順に比べ、今より悪くなる経路は使わない。
    /// 利用者の操作はこれを立てる。
    pub keep_simpler: bool,
}

/// 引き直しの計画。図面は書き換えず、消すものと足すものだけを返す。
#[derive(Debug, Clone, Default, Serialize)]
pub struct ReroutePlan {
    /// 消すエンティティ (古い配線とジャンクション)。
    pub remove: Vec<EntityId>,
    /// 足すエンティティ (新しい配線とジャンクション)。
    pub add: Vec<Entity>,
    /// 引き直したネットの名前 (重複なし、名前順)。
    pub rerouted: Vec<String>,
    /// 変えなかったネットの (名前, 理由)。
    pub unchanged: Vec<(String, String)>,
    /// 対象にした配線の本数 (対象 = 全部、指定したネット、または指定した配線のかたまり)。
    pub target_wires: usize,
    /// 経路が変わる古い配線の本数。
    pub changed_wires: usize,
    /// 経路が見つからず、元のまま残す配線 (id順)。
    pub no_route_wires: Vec<EntityId>,
    /// 引き直しの対象にできず、元のまま残す配線 (線色がまちまち、端が浮いている、ケーブルなど。id順)。
    pub kept_wires: Vec<EntityId>,
}

/// 引き直しの1単位: ネットのうち、配線で物理的につながった1かたまり。
///
/// ネットは同名のネットラベルで離れたかたまりをつなぐので、かたまりごとに別々に引き直す
/// (離れたかたまりを新しい配線でつなぐと、図面の見た目が変わるため)。
#[derive(Clone)]
pub(crate) struct RouteUnit {
    pub net: String,
    pub wires: Vec<EntityId>,
    pub junctions: Vec<EntityId>,
    pub template: Wire,
    pub old_lines: Vec<Vec<Point>>,
    pub old_junctions: Vec<Point>,
    /// 端子 (ピン・ラベル) の位置と向き。位置順。
    pub terms: Vec<(Point, Option<Dir>)>,
    pub leads: Vec<Lead>,
}

/// 経路が使う場所。他のネットの探索に対する占有を表す。
pub(crate) struct UnitRoute {
    pub segs: Vec<(Point, Point)>,
    pub nodes: HashMap<usize, u8>,
    /// 経路が収まる格子の範囲 (x0, y0, x1, y1)。
    pub bbox: (i64, i64, i64, i64),
    /// 端子ごとの引き出し線の点列 (ピンの位置から)。
    pub leads: Vec<Vec<Point>>,
}

/// 引き直さずに残したかたまりの理由 (かたまり単位で決まるもの)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KeepReason {
    NoPath,
    Pointed,
    Mixed,
    LengthSources,
    FreeEnd,
    FewTerminals,
}

impl KeepReason {
    /// 今までの返り値と同じ英語の理由。
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            KeepReason::NoPath => "a wire has no path",
            KeepReason::Pointed => "another entity points at a wire or junction here (cable core, note leader, dimension, FreeCAD link, simulation fault or recorded connection data)",
            KeepReason::Mixed => "wires differ in colour, cross-section, part number, wire number, net name, dash or weight",
            KeepReason::LengthSources => "wires carry lengths from different sources (length_source)",
            KeepReason::FreeEnd => "a wire has a free end that touches nothing",
            KeepReason::FewTerminals => "fewer than two terminals",
        }
    }
}

/// 引き直さずに残した、配線で物理的につながった1かたまり。
#[derive(Debug, Clone)]
pub(crate) struct KeptCluster {
    pub net: String,
    pub wires: Vec<EntityId>,
    pub junctions: Vec<EntityId>,
    /// かたまりの上のピンとラベルの位置と向き (ラベルはNone)。
    pub terms: Vec<(Point, Option<Dir>)>,
    pub reason: KeepReason,
}

/// 引き直しの単位の収集結果。
pub(crate) struct Collected {
    pub units: Vec<RouteUnit>,
    /// 動かない配線 (ネット単位で残した配線と、かたまり単位で残した配線)。
    pub fixed_wires: Vec<EntityId>,
    pub kept: Vec<KeptCluster>,
    /// (ネット名, 理由) — ネット単位 (選ばれていない・ポートの接点で共有・ケーブル) と、かたまり単位の理由。
    pub unchanged: Vec<(String, String)>,
    /// ネット単位で残した配線 (指定されていないネットは含めない)。
    pub skipped_wires: Vec<EntityId>,
}

/// 配線の線分を格子の占有に直す。(格子点, 辺のビット, 通れない印) の並び。
///
/// 格子の上の軸に平行な線分は、通る点にその辺のビットを付ける (真っすぐ通る点は直角に横切れる)。
/// それ以外の線分は、近い格子点を通れなくする。
fn rasterize(grid: &RouteGrid, line: &[Point]) -> Vec<(usize, u8, bool)> {
    let g = grid.opts.grid_mm;
    let on = |v: f64| (v / g - (v / g).round()).abs() * g < 1e-6;
    let mut out = Vec::new();
    for w in line.windows(2) {
        let (a, b) = (w[0], w[1]);
        let dir = Dir::between(a, b);
        let aligned = (a.x - b.x).abs() < 1e-9 || (a.y - b.y).abs() < 1e-9;
        match (dir, aligned && on(a.x) && on(a.y) && on(b.x) && on(b.y)) {
            (Some(d), true) => {
                let (Some(na), Some(nb)) = (grid.nearest(a), grid.nearest(b)) else { continue };
                let mut cur = na;
                out.push((cur, d.bit(), false));
                while cur != nb {
                    let Some(next) = grid.step(cur, d) else { break };
                    out.push((next, d.opp().bit() | if next == nb { 0 } else { d.bit() }, false));
                    cur = next;
                }
            }
            _ => {
                let (x0, x1) = ((a.x.min(b.x) / g).floor() as i64 - 1, (a.x.max(b.x) / g).ceil() as i64 + 1);
                let (y0, y1) = ((a.y.min(b.y) / g).floor() as i64 - 1, (a.y.max(b.y) / g).ceil() as i64 + 1);
                for iy in y0..=y1 {
                    for ix in x0..=x1 {
                        if let Some(n) = grid.node(ix, iy) {
                            if madake_base::netlist::segment_distance(&grid.point(n), &a, &b) < g / 2.0 + 1e-6 {
                                out.push((n, 0, true));
                            }
                        }
                    }
                }
            }
        }
    }
    out
}

/// 点の近くの格子点を通れなくする記述。
fn block_point(grid: &RouteGrid, q: Point) -> Vec<(usize, u8, bool)> {
    rasterize(grid, &[q, q]).into_iter().chain(point_nodes(grid, q)).collect()
}

fn point_nodes(grid: &RouteGrid, q: Point) -> Vec<(usize, u8, bool)> {
    let g = grid.opts.grid_mm;
    let (cx, cy) = ((q.x / g).round() as i64, (q.y / g).round() as i64);
    let mut out = Vec::new();
    for iy in cy - 1..=cy + 1 {
        for ix in cx - 1..=cx + 1 {
            if let Some(n) = grid.node(ix, iy) {
                if grid.point(n).distance_to(&q) < g / 2.0 + 1e-6 {
                    out.push((n, 0, true));
                }
            }
        }
    }
    out
}

fn apply_raster(occ: &mut Occ, entries: &[(usize, u8, bool)]) {
    for &(n, bits, block) in entries {
        if block {
            occ.dyn_block[n] = true;
        } else {
            occ.mask[n] |= bits;
        }
    }
}

/// 経路が、動かない配線の占有 (`fixed`) とぶつかるか。
fn conflicts(route: &UnitRoute, fixed: &[(usize, u8, bool)]) -> bool {
    let mut by_node: HashMap<usize, (u8, bool)> = HashMap::new();
    for &(n, bits, block) in fixed {
        let e = by_node.entry(n).or_insert((0, false));
        e.0 |= bits;
        e.1 |= block;
    }
    route.nodes.iter().any(|(n, &mine)| match by_node.get(n) {
        None => false,
        Some(&(theirs, block)) => {
            if block {
                return true;
            }
            if theirs == 0 {
                return false;
            }
            let crossing = (mine == NS && theirs == EW) || (mine == EW && theirs == NS);
            !crossing
        }
    })
}

fn add_route(occ: &mut Occ, r: &UnitRoute) {
    for (&n, &m) in &r.nodes {
        occ.mask[n] |= m;
    }
}

fn remove_route(occ: &mut Occ, r: &UnitRoute) {
    for (&n, &m) in &r.nodes {
        occ.mask[n] &= !m;
    }
}

/// 1つの単位の木を作る。最初に中心に最も近い端子を木の根にし、残りを近い順に木へつなぐ。
fn route_unit(grid: &RouteGrid, occ: &Occ, searcher: &mut Searcher, unit: &RouteUnit) -> Option<UnitRoute> {
    let n = unit.terms.len();
    let (cx, cy) = (
        unit.terms.iter().map(|t| t.0.x).sum::<f64>() / n as f64,
        unit.terms.iter().map(|t| t.0.y).sum::<f64>() / n as f64,
    );
    let first = (0..n)
        .min_by(|&a, &b| {
            let da = (unit.terms[a].0.x - cx).hypot(unit.terms[a].0.y - cy);
            let db = (unit.terms[b].0.x - cx).hypot(unit.terms[b].0.y - cy);
            da.total_cmp(&db).then(a.cmp(&b))
        })
        .unwrap_or(0);
    let mut tree = Tree::default();
    let mut segs: Vec<(Point, Point)> = Vec::new();
    let lead_segs = |l: &Lead, segs: &mut Vec<(Point, Point)>| segs.extend(l.points.windows(2).map(|w| (w[0], w[1])));
    tree.add_lead(&unit.leads[first]);
    lead_segs(&unit.leads[first], &mut segs);
    let mut remaining: Vec<usize> = (0..n).filter(|&i| i != first).collect();
    while !remaining.is_empty() {
        // 木に最も近い端子 (格子上の直線距離)
        let dist = |i: usize| -> i64 {
            let (x, y) = grid.xy(unit.leads[i].node);
            tree.mask
                .keys()
                .map(|&k| {
                    let (kx, ky) = grid.xy(k);
                    (kx - x).abs() + (ky - y).abs()
                })
                .min()
                .unwrap_or(0)
        };
        let pos = (0..remaining.len()).min_by_key(|&k| (dist(remaining[k]), remaining[k]))?;
        let t = remaining.remove(pos);
        let lead = &unit.leads[t];
        let path = if tree.mask.contains_key(&lead.node) {
            let m = tree.mask[&lead.node];
            let bit = lead.back().map_or(0, Dir::bit);
            if m & bit != 0 || (m | bit).count_ones() > 3 {
                return None;
            }
            vec![lead.node]
        } else {
            searcher.search_widening(grid, occ, &tree, lead.node, lead.out)?
        };
        tree.add_lead(lead);
        tree.add_path(&path, grid);
        lead_segs(lead, &mut segs);
        segs.extend(path.windows(2).map(|w| (grid.point(w[0]), grid.point(w[1]))));
    }
    let mut bbox = (i64::MAX, i64::MAX, i64::MIN, i64::MIN);
    for &k in tree.mask.keys() {
        let (x, y) = grid.xy(k);
        bbox = (bbox.0.min(x), bbox.1.min(y), bbox.2.max(x), bbox.3.max(y));
    }
    // 引き出し線が外形の中を進んだ格子点も経路の一部として持つ (辺のビットは無し)。
    // 後で古い配線を残すことになった単位とぶつかるかを [`conflicts`] が調べられるように
    let mut nodes = tree.mask;
    for lead in &unit.leads {
        for &q in lead.points.iter().skip(1) {
            if let Some(n) = grid.node_at(q) {
                nodes.entry(n).or_insert(0);
            }
        }
    }
    Some(UnitRoute { segs, nodes, bbox, leads: unit.leads.iter().map(|l| l.points.clone()).collect() })
}

/// 2つの線分の距離。
fn seg_seg_distance(a: Point, b: Point, c: Point, d: Point) -> f64 {
    let cross = |o: Point, p: Point, q: Point| (p.x - o.x) * (q.y - o.y) - (p.y - o.y) * (q.x - o.x);
    let (d1, d2, d3, d4) = (cross(c, d, a), cross(c, d, b), cross(a, b, c), cross(a, b, d));
    if ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0)) && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0)) {
        return 0.0;
    }
    let sd = madake_base::netlist::segment_distance;
    sd(&a, &c, &d).min(sd(&b, &c, &d)).min(sd(&c, &a, &b)).min(sd(&d, &a, &b))
}

/// 引き出し線 (ピンの位置から始まる点列) が、線`line`または点`spots`に [`CONNECT_EPS`] 未満まで近づくか。
/// ピンの位置そのものに触れている線・点は数えない (元の図面ですでにピンに触れているもの)。
fn lead_touches(lead: &[Point], lines: &[Vec<Point>], spots: &[Point]) -> bool {
    let Some(&pin) = lead.first() else { return false };
    let segs: Vec<(Point, Point)> = if lead.len() == 1 { vec![(pin, pin)] } else { lead.windows(2).map(|w| (w[0], w[1])).collect() };
    let near_seg = |q: Point| segs.iter().any(|&(a, b)| madake_base::netlist::segment_distance(&q, &a, &b) < CONNECT_EPS);
    for &q in spots {
        if !same(q, pin) && near_seg(q) {
            return true;
        }
    }
    for line in lines {
        let parts: Vec<(Point, Point)> = if line.len() == 1 { vec![(line[0], line[0])] } else { line.windows(2).map(|w| (w[0], w[1])).collect() };
        for (c, d) in parts {
            if madake_base::netlist::segment_distance(&pin, &c, &d) < CONNECT_EPS {
                continue;
            }
            if segs.iter().any(|&(a, b)| seg_seg_distance(a, b, c, d) < CONNECT_EPS) {
                return true;
            }
        }
    }
    false
}

fn quant(q: Point) -> (i64, i64) {
    ((q.x * 1000.0).round() as i64, (q.y * 1000.0).round() as i64)
}

/// 経路の線分から、配線とジャンクションを作る。端子とジャンクション (3方向以上の点) の間を1本の配線にし、
/// 途中の一直線上の点は省く。
pub(crate) fn emit(unit: &RouteUnit, route: &UnitRoute) -> Vec<Entity> {
    use std::collections::BTreeMap;
    use std::collections::BTreeSet;
    let mut keys: BTreeMap<(i64, i64), usize> = BTreeMap::new();
    let mut pts: Vec<Point> = Vec::new();
    let intern = |q: Point, keys: &mut BTreeMap<(i64, i64), usize>, pts: &mut Vec<Point>| -> usize {
        *keys.entry(quant(q)).or_insert_with(|| {
            pts.push(q);
            pts.len() - 1
        })
    };
    let terminal: BTreeSet<usize> = unit.terms.iter().map(|t| intern(t.0, &mut keys, &mut pts)).collect();
    let mut adj: Vec<BTreeSet<usize>> = Vec::new();
    for &(a, b) in &route.segs {
        let (ia, ib) = (intern(a, &mut keys, &mut pts), intern(b, &mut keys, &mut pts));
        adj.resize(pts.len(), BTreeSet::new());
        if ia != ib {
            adj[ia].insert(ib);
            adj[ib].insert(ia);
        }
    }
    adj.resize(pts.len(), BTreeSet::new());
    let is_vertex = |v: usize| terminal.contains(&v) || adj[v].len() != 2;
    let mut used: BTreeSet<(usize, usize)> = BTreeSet::new();
    let mut out = Vec::new();
    for v in keys.values().copied().collect::<Vec<_>>() {
        if !is_vertex(v) {
            continue;
        }
        for &nb in &adj[v] {
            if used.contains(&(v, nb)) {
                continue;
            }
            let mut path = vec![v, nb];
            used.insert((v, nb));
            used.insert((nb, v));
            let (mut prev, mut cur) = (v, nb);
            while !is_vertex(cur) {
                let Some(&next) = adj[cur].iter().find(|&&x| x != prev) else { break };
                used.insert((cur, next));
                used.insert((next, cur));
                path.push(next);
                prev = cur;
                cur = next;
            }
            let points = simplify(path.iter().map(|&i| pts[i]).collect());
            if points.len() >= 2 {
                out.push(Entity::Wire(Wire { id: uuid::Uuid::new_v4(), points, ..unit.template.clone() }));
            }
        }
    }
    // 長さ (length_m と length_source) は最も長い新しい配線だけに持たせる。全部に写すと部品表・電線リストで何度も数えられる
    let len = |w: &Wire| -> f64 { w.points.windows(2).map(|s| (s[1].x - s[0].x).hypot(s[1].y - s[0].y)).sum() };
    let mut longest: Option<(usize, f64)> = None;
    for (i, e) in out.iter().enumerate() {
        if let Entity::Wire(w) = e {
            let l = len(w);
            if longest.map_or(true, |(_, best)| l > best) {
                longest = Some((i, l));
            }
        }
    }
    for (i, e) in out.iter_mut().enumerate() {
        if let Entity::Wire(w) = e {
            if Some(i) != longest.map(|(j, _)| j) {
                w.length_m = None;
                w.length_source = Default::default();
            }
        }
    }
    for v in keys.values().copied().collect::<Vec<_>>() {
        if adj[v].len() >= 3 {
            out.push(Entity::Junction(madake_base::model::Junction { id: uuid::Uuid::new_v4(), at: pts[v] }));
        }
    }
    out
}

/// 配線の端点が、ピン・ラベル・ジャンクション・別の配線の端点のどれかにつながっているか。
fn attached(q: Point, owner: EntityId, others: &[(EntityId, Point)], anchors: &[Point]) -> bool {
    anchors.iter().any(|&a| same(a, q)) || others.iter().any(|&(id, e)| id != owner && same(e, q))
}

/// ネットの配線を、配線で物理的につながったかたまりに分ける (ネットリストと同じつなぎ方)。
fn clusters(wires: &[&Wire], anchors: &[Point]) -> Vec<Vec<usize>> {
    let mut parent: Vec<usize> = (0..wires.len()).collect();
    fn find(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let union = |parent: &mut Vec<usize>, a: usize, b: usize| {
        let (ra, rb) = (find(parent, a), find(parent, b));
        if ra != rb {
            parent[ra.max(rb)] = ra.min(rb);
        }
    };
    let ends = |w: &Wire| -> Vec<Point> {
        match (w.points.first(), w.points.last()) {
            (Some(a), Some(b)) => vec![*a, *b],
            _ => vec![],
        }
    };
    for a in 0..wires.len() {
        for b in a + 1..wires.len() {
            if ends(wires[a]).iter().any(|x| ends(wires[b]).iter().any(|y| same(*x, *y))) {
                union(&mut parent, a, b);
            }
        }
    }
    for &q in anchors {
        let hit: Vec<usize> = (0..wires.len()).filter(|&i| on_wire(wires[i], &q)).collect();
        for w in hit.windows(2) {
            union(&mut parent, w[0], w[1]);
        }
    }
    let mut groups: Vec<Vec<usize>> = Vec::new();
    let mut root_of: HashMap<usize, usize> = HashMap::new();
    for i in 0..wires.len() {
        let r = find(&mut parent, i);
        let g = *root_of.entry(r).or_insert_with(|| {
            groups.push(Vec::new());
            groups.len() - 1
        });
        groups[g].push(i);
    }
    groups
}

/// 端子の引き出し線。向きの分からない端子 (ラベル) は、外へ出られる最も短い向きを選ぶ。
pub(crate) fn make_lead(grid: &RouteGrid, pos: Point, dir: Option<Dir>) -> Option<Lead> {
    match dir {
        Some(_) => grid.lead(pos, dir),
        None => grid.lead(pos, None).or_else(|| {
            Dir::ALL
                .iter()
                .enumerate()
                .filter_map(|(i, &d)| grid.lead(pos, Some(d)).map(|l| (l.points.len(), i, l)))
                .min_by_key(|(len, i, _)| (*len, *i))
                .map(|(_, _, l)| l)
        }),
    }
}

/// 引き直しの単位を集める。ネット単位・かたまり単位で引き直さないものは、理由と一緒に記録する。
///
/// 図面は書き換えない。`protected`の意味は [`plan_reroute`] と同じ。
pub(crate) fn collect_route_units(sheet: &Sheet, defs: &[SymbolDef], opts: &RerouteOptions, protected: &[EntityId]) -> Collected {
    use std::collections::{BTreeMap, HashSet};
    let mut unchanged: Vec<(String, String)> = Vec::new();
    let mut kept: Vec<KeptCluster> = Vec::new();
    let nets = extract_netlist(sheet, defs);
    let pins = pin_points(sheet, defs);
    let labels: Vec<Point> = sheet.entities.values().filter_map(|e| if let Entity::NetLabel(l) = e { Some(l.at) } else { None }).collect();
    let junctions: Vec<(EntityId, Point)> =
        sheet.entities.values().filter_map(|e| if let Entity::Junction(j) = e { Some((j.id, j.at)) } else { None }).collect();
    let wires: BTreeMap<EntityId, &Wire> = sheet.entities.iter().filter_map(|(id, e)| if let Entity::Wire(w) = e { Some((*id, w)) } else { None }).collect();
    let anchors: Vec<Point> = pins.iter().map(|q| q.pos).chain(labels.iter().copied()).chain(junctions.iter().map(|j| j.1)).collect();
    let all_ends: Vec<(EntityId, Point)> =
        wires.values().flat_map(|w| [w.points.first(), w.points.last()].into_iter().flatten().map(|&q| (w.id, q))).collect();

    // 他のネットと共有している配線 (ポートの接点) と、ケーブルの区間が使う配線
    let mut uses: HashMap<EntityId, usize> = HashMap::new();
    for net in &nets {
        for id in &net.wire_ids {
            *uses.entry(*id).or_insert(0) += 1;
        }
    }
    let mut cable_wires: HashSet<EntityId> = HashSet::new();
    for e in sheet.entities.values() {
        if let Entity::Cable(c) = e {
            if c.is_run() {
                for core in &c.cores {
                    for end in [&core.end_a, &core.end_b].into_iter().flatten() {
                        if let madake_base::model::CoreEnd::Wire { wire } = end {
                            cable_wires.insert(*wire);
                        }
                    }
                }
            }
        }
    }
    // 他のエンティティ (ケーブルの芯・注記の引き出し線・寸法など) や、シートの外 (FreeCADとの対応付け) から
    // 指されているid。消すと指す先が無くなるので、これを含むかたまりは動かさない
    let pointed: HashSet<EntityId> = sheet.entities.values().flat_map(|e| e.refs()).chain(protected.iter().copied()).collect();

    let selected: HashSet<EntityId> = opts.wires.iter().copied().collect();
    let wanted = |id: &EntityId| selected.is_empty() || selected.contains(id);

    let mut units: Vec<RouteUnit> = Vec::new();
    let mut fixed_wires: Vec<EntityId> = Vec::new();
    let mut skipped_wires: Vec<EntityId> = Vec::new();
    for net in &nets {
        if net.wire_ids.is_empty() {
            continue;
        }
        let asked = (opts.nets.is_empty() || opts.nets.contains(&net.name)) && net.wire_ids.iter().any(wanted);
        let reason = if !asked {
            Some("not selected".to_string())
        } else if net.wire_ids.iter().any(|id| uses.get(id).copied().unwrap_or(0) > 1) {
            Some("wires are shared by several nets (port contacts)".to_string())
        } else if !net.cable_cores.is_empty() || net.wire_ids.iter().any(|id| cable_wires.contains(id)) {
            Some("a cable run uses these wires (cable)".to_string())
        } else {
            None
        };
        if let Some(r) = reason {
            unchanged.push((net.name.clone(), r));
            if asked {
                skipped_wires.extend(net.wire_ids.iter().copied().filter(|id| wanted(id)));
            }
            fixed_wires.extend(net.wire_ids.iter().copied());
            continue;
        }
        let net_wires: Vec<&Wire> = net.wire_ids.iter().filter_map(|id| wires.get(id).copied()).collect();
        for group in clusters(&net_wires, &anchors) {
            let ws: Vec<&Wire> = group.iter().map(|&i| net_wires[i]).collect();
            // 指定した配線を含まないかたまりは、動かない障害物にする
            if !ws.iter().any(|w| wanted(&w.id)) {
                fixed_wires.extend(ws.iter().map(|w| w.id));
                continue;
            }
            let t = ws[0];
            let on_group = |q: Point| ws.iter().any(|w| on_wire(w, &q));
            let group_junctions: Vec<(EntityId, Point)> = junctions.iter().filter(|j| on_group(j.1)).copied().collect();
            // 端子: 配線の上にあるピンとラベル。同じ位置ならピン (向きを持つ) が先
            let mut terms: Vec<(Point, Option<Dir>)> = Vec::new();
            for q in &pins {
                if on_group(q.pos) && !terms.iter().any(|t| same(t.0, q.pos)) {
                    terms.push((q.pos, Some(q.dir)));
                }
            }
            for &q in &labels {
                if on_group(q) && !terms.iter().any(|t| same(t.0, q)) {
                    terms.push((q, None));
                }
            }
            terms.sort_by_key(|t| quant(t.0));
            // 残すかたまり: 理由と一緒に記録し、配線は動かない障害物にする
            let mut keep = |reason: KeepReason| {
                unchanged.push((net.name.clone(), reason.as_str().to_string()));
                fixed_wires.extend(ws.iter().map(|w| w.id));
                kept.push(KeptCluster {
                    net: net.name.clone(),
                    wires: ws.iter().map(|w| w.id).collect(),
                    junctions: group_junctions.iter().map(|j| j.0).collect(),
                    terms: terms.clone(),
                    reason,
                });
            };
            if ws.iter().any(|w| w.points.len() < 2) {
                keep(KeepReason::NoPath);
                continue;
            }
            if ws.iter().any(|w| pointed.contains(&w.id)) || group_junctions.iter().any(|j| pointed.contains(&j.0)) {
                keep(KeepReason::Pointed);
                continue;
            }
            let mixed = ws.iter().any(|w| {
                w.color != t.color
                    || w.sq != t.sq
                    || w.part_no != t.part_no
                    || w.net != t.net
                    || w.number != t.number
                    || w.dashed != t.dashed
                    || w.weight_mm != t.weight_mm
            });
            // ネットの名前は1本に付いていればネット全体の名前なので、違う名前が付いているときだけ残す
            let net_names: std::collections::BTreeSet<&str> = ws.iter().filter_map(|w| w.net_name.as_deref()).collect();
            let mixed = mixed || net_names.len() > 1;
            if mixed {
                keep(KeepReason::Mixed);
                continue;
            }
            let free = ws.iter().any(|w| {
                [w.points[0], *w.points.last().unwrap()].iter().any(|&e| {
                    !attached(e, w.id, &all_ends, &anchors)
                })
            });
            if free {
                keep(KeepReason::FreeEnd);
                continue;
            }
            // 長さ: 長さを持つ古い配線の出所がそろっていれば、合計を一番長い新しい配線に持たせる ([`emit`])。
            // 出所がまちまちなら、どちらの出所として持たせても誤りになるので動かさない
            let with_len: Vec<&&Wire> = ws.iter().filter(|w| w.length_m.is_some()).collect();
            if with_len.iter().any(|w| w.length_source != with_len[0].length_source) {
                keep(KeepReason::LengthSources);
                continue;
            }
            if terms.len() < 2 {
                keep(KeepReason::FewTerminals);
                continue;
            }
            units.push(RouteUnit {
                net: net.name.clone(),
                wires: ws.iter().map(|w| w.id).collect(),
                junctions: group_junctions.iter().map(|j| j.0).collect(),
                template: {
                    // 長さは、かたまりの中で長さを持つ配線の合計 (id順の先頭が長さを持つとは限らない)
                    let mut template = (*t).clone();
                    template.length_m = None;
                    template.length_source = Default::default();
                    // 線番の固定の印は、どの配線に付いていてもかたまり全体のもの
                    template.net_name = net_names.first().map(|n| n.to_string());
                    template.net_fixed = ws.iter().any(|w| w.net_fixed);
                    if let Some(first) = with_len.first() {
                        template.length_m = Some(with_len.iter().filter_map(|w| w.length_m).sum());
                        template.length_source = first.length_source;
                    }
                    template
                },
                old_lines: ws.iter().map(|w| w.points.clone()).collect(),
                old_junctions: group_junctions.iter().map(|j| j.1).collect(),
                terms,
                leads: Vec::new(),
            });
        }
    }
    for name in &opts.nets {
        if !nets.iter().any(|n| &n.name == name) {
            unchanged.push((name.clone(), "no such net".to_string()));
        }
    }
    Collected { units, fixed_wires, kept, unchanged, skipped_wires }
}


/// 単位の並びを格子の上に引く。返り値は単位ごとに、引けた経路か、諦めた理由。
/// `fixed_lines`/`fixed_spots`は動かない配線の点列とジャンクションの位置 (占有と、引き出し線の接触の検査に使う)。
pub(crate) fn route_units(
    grid: &RouteGrid,
    units: &mut [RouteUnit],
    mut fixed_lines: Vec<Vec<Point>>,
    mut fixed_spots: Vec<Point>,
) -> Vec<Result<UnitRoute, &'static str>> {
    use std::collections::VecDeque;
    // 動かない配線と、引き直さないネットのジャンクション
    let mut occ = Occ::new(grid);
    for line in &fixed_lines {
        apply_raster(&mut occ, &rasterize(grid, line));
    }
    for &at in &fixed_spots {
        apply_raster(&mut occ, &block_point(grid, at));
    }

    // 引き出し線。出られない端子のある単位は引き直せない。引き出し線が動かない配線・ジャンクション・
    // 他の単位の引き出し線に触れる単位も引き直さない (A* は引き出し線の終わりの点を占有の検査から外すため、
    // ここで調べないと他のネットとつながってしまう)
    let mut failed: Vec<bool> = vec![false; units.len()];
    let mut why: Vec<Option<&'static str>> = vec![None; units.len()];
    let mut accepted_leads: Vec<Vec<Point>> = Vec::new();
    for i in 0..units.len() {
        let leads: Option<Vec<Lead>> = units[i].terms.iter().map(|&(pos, dir)| make_lead(grid, pos, dir)).collect();
        let Some(leads) = leads else {
            failed[i] = true;
            continue;
        };
        let bad = leads.iter().any(|l| {
            let occupied = l.points.iter().skip(1).any(|&q| grid.node_at(q).is_some_and(|n| occ.dyn_block[n] || occ.mask[n] != 0));
            let taken = occ.reserved[l.node] != NONE && occ.reserved[l.node] != i as u32;
            occupied || taken || lead_touches(&l.points, &fixed_lines, &fixed_spots) || lead_touches(&l.points, &accepted_leads, &[])
        });
        if bad {
            failed[i] = true;
            why[i] = Some(LEAD_REASON);
            continue;
        }
        for lead in &leads {
            occ.reserved[lead.node] = i as u32;
            accepted_leads.push(lead.points.clone());
        }
        units[i].leads = leads;
    }

    // 順序: 端子が少なく、範囲が小さい単位から。同点は端子の位置で決める (名前は自動の名前のことがあり、
    // 配線のidで変わるので、位置が同じときだけ使う)
    let span = |u: &RouteUnit| -> i64 {
        let (x0, x1) = u.terms.iter().fold((f64::MAX, f64::MIN), |(a, b), t| (a.min(t.0.x), b.max(t.0.x)));
        let (y0, y1) = u.terms.iter().fold((f64::MAX, f64::MIN), |(a, b), t| (a.min(t.0.y), b.max(t.0.y)));
        ((x1 - x0 + y1 - y0) * 1000.0).round() as i64
    };
    let mut order: Vec<usize> = (0..units.len()).collect();
    order.sort_by(|&a, &b| {
        let (ua, ub) = (&units[a], &units[b]);
        (ua.terms.len(), span(ua), places(ua), &ua.net, a).cmp(&(ub.terms.len(), span(ub), places(ub), &ub.net, b))
    });

    let mut searcher = Searcher::new(grid);
    let mut routes: Vec<Option<UnitRoute>> = (0..units.len()).map(|_| None).collect();
    let mut tries: Vec<u32> = vec![0; units.len()];
    let mut routed: Vec<usize> = Vec::new();
    let mut queue: VecDeque<usize> = order.into_iter().collect();
    let max_rounds = 3;

    // 経路を諦めた単位: 古い配線を動かない障害物にし、それとぶつかる経路は引き直しに回す
    let settle_failed = |first: usize,
                         units: &[RouteUnit],
                         occ: &mut Occ,
                         routes: &mut Vec<Option<UnitRoute>>,
                         routed: &mut Vec<usize>,
                         queue: &mut VecDeque<usize>,
                         failed: &mut Vec<bool>,
                         tries: &mut Vec<u32>,
                         why: &mut Vec<Option<&'static str>>,
                         fixed_lines: &mut Vec<Vec<Point>>,
                         fixed_spots: &mut Vec<Point>| {
        let mut work = vec![first];
        while let Some(u) = work.pop() {
            failed[u] = true;
            let mut entries: Vec<(usize, u8, bool)> = Vec::new();
            for line in &units[u].old_lines {
                entries.extend(rasterize(grid, line));
            }
            for &q in &units[u].old_junctions {
                entries.extend(block_point(grid, q));
            }
            let (old_lines, old_spots) = (&units[u].old_lines, &units[u].old_junctions);
            let hit: Vec<(usize, bool)> = routed
                .iter()
                .copied()
                .filter_map(|v| {
                    let r = routes[v].as_ref()?;
                    let lead_hit = r.leads.iter().any(|l| lead_touches(l, old_lines, old_spots));
                    (lead_hit || conflicts(r, &entries)).then_some((v, lead_hit))
                })
                .collect();
            for (v, lead_hit) in hit {
                if let Some(r) = routes[v].take() {
                    remove_route(occ, &r);
                }
                routed.retain(|&x| x != v);
                tries[v] += 1;
                if lead_hit {
                    // 引き出し線は動かせないので、引き直しても同じところに触れる
                    why[v] = Some(LEAD_REASON);
                    work.push(v);
                } else if tries[v] > max_rounds {
                    work.push(v);
                } else {
                    queue.push_front(v);
                }
            }
            apply_raster(occ, &entries);
            fixed_lines.extend(old_lines.iter().cloned());
            fixed_spots.extend(old_spots.iter().copied());
        }
    };

    for u in 0..units.len() {
        if failed[u] {
            let mut work_queue = VecDeque::new();
            settle_failed(u, &units, &mut occ, &mut routes, &mut routed, &mut work_queue, &mut failed, &mut tries, &mut why, &mut fixed_lines, &mut fixed_spots);
            for v in work_queue.into_iter().rev() {
                queue.push_front(v);
            }
        }
    }
    queue.retain(|&u| !failed[u]);

    while let Some(u) = queue.pop_front() {
        if failed[u] {
            continue;
        }
        // 引き出し線が、経路を諦めた単位の古い配線に触れるようになっていないか
        if units[u].leads.iter().any(|l| lead_touches(&l.points, &fixed_lines, &fixed_spots)) {
            why[u] = Some(LEAD_REASON);
            let mut work_queue = VecDeque::new();
            settle_failed(u, &units, &mut occ, &mut routes, &mut routed, &mut work_queue, &mut failed, &mut tries, &mut why, &mut fixed_lines, &mut fixed_spots);
            for v in work_queue.into_iter().rev() {
                queue.push_front(v);
            }
            queue.retain(|&x| !failed[x]);
            continue;
        }
        if let Some(r) = route_unit(grid, &occ, &mut searcher, &units[u]) {
            add_route(&mut occ, &r);
            routes[u] = Some(r);
            routed.push(u);
            continue;
        }
        // 引き直し: 邪魔をしている最新の経路をいったん外し、この単位を引いてから、外した単位を引き直す
        let want = {
            let t = &units[u].terms;
            let (x0, x1) = t.iter().fold((f64::MAX, f64::MIN), |(a, b), q| (a.min(q.0.x), b.max(q.0.x)));
            let (y0, y1) = t.iter().fold((f64::MAX, f64::MIN), |(a, b), q| (a.min(q.0.y), b.max(q.0.y)));
            let m = 20.0 / grid.opts.grid_mm;
            (
                (x0 / grid.opts.grid_mm - m) as i64,
                (y0 / grid.opts.grid_mm - m) as i64,
                (x1 / grid.opts.grid_mm + m) as i64,
                (y1 / grid.opts.grid_mm + m) as i64,
            )
        };
        let mut tried: Vec<usize> = Vec::new();
        let mut done = false;
        for _ in 0..max_rounds {
            let victim = routed.iter().rev().copied().find(|&v| {
                !tried.contains(&v)
                    && tries[v] < max_rounds
                    && routes[v].as_ref().is_some_and(|r| r.bbox.0 <= want.2 && r.bbox.2 >= want.0 && r.bbox.1 <= want.3 && r.bbox.3 >= want.1)
            });
            let Some(v) = victim else { break };
            tried.push(v);
            let at = routed.iter().position(|&x| x == v).unwrap_or(0);
            let rv = routes[v].take().expect("routed");
            remove_route(&mut occ, &rv);
            routed.remove(at);
            if let Some(r) = route_unit(grid, &occ, &mut searcher, &units[u]) {
                add_route(&mut occ, &r);
                routes[u] = Some(r);
                routed.push(u);
                tries[v] += 1;
                queue.push_front(v);
                done = true;
                break;
            }
            add_route(&mut occ, &rv);
            routes[v] = Some(rv);
            routed.insert(at, v);
        }
        if !done {
            let mut work_queue = VecDeque::new();
            settle_failed(u, &units, &mut occ, &mut routes, &mut routed, &mut work_queue, &mut failed, &mut tries, &mut why, &mut fixed_lines, &mut fixed_spots);
            for v in work_queue.into_iter().rev() {
                queue.push_front(v);
            }
            queue.retain(|&x| !failed[x]);
        }
    }
    // 結果
    routes
        .into_iter()
        .zip(failed)
        .zip(why)
        .map(|((r, f), w)| match (r, f) {
            (Some(route), false) => Ok(route),
            _ => Err(w.unwrap_or("no route found; the old wires are kept")),
        })
        .collect()
}

/// 端子の位置の並び。図面の形だけで決まる、単位の順の鍵。
fn places(u: &RouteUnit) -> Vec<(i64, i64)> {
    u.terms.iter().map(|t| quant(t.0)).collect()
}

/// 2本の折れ線が同じ経路か (向きは問わない)。
fn same_line(a: &[Point], b: &[Point]) -> bool {
    a.len() == b.len() && (a.iter().zip(b).all(|(p, q)| same(*p, *q)) || a.iter().zip(b.iter().rev()).all(|(p, q)| same(*p, *q)))
}

/// 交差が同じ数だけ増えるかたまりのうち、残して試す数の上限。
const MAX_CROSSING_TRIES: usize = 4;
/// かたまりを1つずつ残す回数の上限。超えたら、交差が増えるかたまりを全て残す (大きいシートで計画を何度も作り直さないため)。
const MAX_SINGLE_HOLDS: usize = 8;

/// 配線の交差の数と、配線ごとの数。別のネットの配線の途中に端が乗る所も、交差と同じく数える。
fn crossings(sheet: &Sheet, defs: &[SymbolDef]) -> (usize, HashMap<EntityId, usize>) {
    let mut spots: Vec<[EntityId; 2]> =
        crossing_issues(sheet).iter().filter_map(|i| <[EntityId; 2]>::try_from(i.entity_ids.as_slice()).ok()).collect();
    let mut net_of: HashMap<EntityId, usize> = HashMap::new();
    for (i, net) in extract_netlist(sheet, defs).iter().enumerate() {
        net_of.extend(net.wire_ids.iter().map(|id| (*id, i)));
    }
    let wires: Vec<&Wire> = sheet.entities.values().filter_map(|e| if let Entity::Wire(w) = e { Some(w) } else { None }).collect();
    let mut seen = std::collections::BTreeSet::new();
    for a in &wires {
        for q in [a.points.first(), a.points.last()].into_iter().flatten() {
            for b in wires.iter().filter(|b| net_of.get(&b.id) != net_of.get(&a.id) && on_wire(b, q)) {
                if seen.insert((quant(*q), b.id)) {
                    spots.push([a.id, b.id]);
                }
            }
        }
    }
    let mut by_wire = HashMap::new();
    spots.iter().flatten().for_each(|id| *by_wire.entry(*id).or_insert(0) += 1);
    (spots.len(), by_wire)
}

/// 配線のかたまりの曲がり角の数。配線の分け方によらないように、全部の線を頂点で切って重ね、
/// 線が2本だけ出ていて一直線でない点を数える。斜めの線分があればNone (直角に直すと必ず曲がりが増えるので比べない)。
pub(crate) fn corners(lines: &[&[Point]]) -> Option<usize> {
    let vertices: Vec<Point> = lines.iter().flat_map(|l| l.iter().copied()).collect();
    let mut near: HashMap<(i64, i64), std::collections::BTreeSet<(i64, i64)>> = HashMap::new();
    for s in lines.iter().flat_map(|l| l.windows(2)) {
        let (a, b) = (s[0], s[1]);
        if (a.x - b.x).abs() > CONNECT_EPS && (a.y - b.y).abs() > CONNECT_EPS {
            return None;
        }
        let mut stops: Vec<Point> = vertices.iter().copied().filter(|q| madake_base::netlist::segment_distance(q, &a, &b) < CONNECT_EPS).collect();
        stops.extend([a, b]);
        stops.sort_by(|p, q| a.distance_to(p).total_cmp(&a.distance_to(q)));
        for w in stops.windows(2) {
            let (p, q) = (quant(w[0]), quant(w[1]));
            if p != q {
                near.entry(p).or_default().insert(q);
                near.entry(q).or_default().insert(p);
            }
        }
    }
    let turns = |(p, n): (&(i64, i64), &std::collections::BTreeSet<(i64, i64)>)| {
        let v: Vec<_> = n.iter().collect();
        v.len() == 2 && !((v[0].0 == p.0 && v[1].0 == p.0) || (v[0].1 == p.1 && v[1].1 == p.1))
    };
    Some(near.iter().filter(|&e| turns(e)).count())
}

/// シートの配線を、接続を変えずに引き直す計画を作る。図面は書き換えない。
///
/// ネットごと、配線で物理的につながったかたまりごとに、ピン・ネットラベル・ネット名シンボルのピンを
/// 端子とする木を格子の上に引く。引き直さないネット (ケーブルの芯・属性がまちまち・端が浮いている・
/// 選ばれていない) の配線は動かない障害物として扱う。経路が見つからないかたまりは古い配線を残す。
///
/// `protected`は、シートの外から指されている配線・ジャンクションのid (FreeCADとの対応付け
/// [`madake_base::model::Project::mech_links`] など)。シートの中のエンティティが指すもの ([`Entity::refs`]) と
/// 合わせて、これらを含むかたまりは消さずにそのまま残す。設定が使えない値ならエラー (日本語の理由)。
///
/// 引き直した後の配線の交差が今より増えるときは、交差が増えるかたまりを残して計画し直す。
/// [`RerouteOptions::keep_simpler`] なら、かたまりごとにも見て、交差・曲がり・長さの順に比べて今より悪くなるものは
/// 今の形のまま残す (斜めの線があるかたまりは、直角に直すと必ず曲がりが増えるので、曲がりと長さは比べない)。
/// どちらでも、部品を突き抜ける・別のネットの配線に重なる・別のネットに触れて見える配線 ([`defects`]) は、
/// それが減る経路があれば、交差や曲がりが増えても引き直す。
/// 経路の格子は、図面のグリッド (2.5mm) の倍数へ切り上げる ([`on_drawing_grid`])。
pub fn plan_reroute(sheet: &Sheet, defs: &[SymbolDef], opts: &RerouteOptions, protected: &[EntityId]) -> Result<ReroutePlan, String> {
    opts.route.validate()?;
    let mut plan = plan_pass(sheet, defs, opts, protected);
    if !opts.keep_simpler {
        return Ok(plan);
    }
    // 残したかたまりがあると、ほかの配線が動いた後にもう一度引くと良くなることがある。
    // 何も変わらなくなるまで重ねて、1つの計画にまとめる (続けて実行しても何も変わらないように)
    let mut work = sheet.clone();
    let mut next = plan.clone();
    let mut opts = opts.clone();
    if !opts.nets.is_empty() {
        // 名前の無いネットの自動の名前は、新しい配線のidで入れ替わる。2回目からは配線で選ぶ
        let named = extract_netlist(sheet, defs).into_iter().filter(|n| opts.nets.contains(&n.name)).flat_map(|n| n.wire_ids);
        opts.wires = named.filter(|id| opts.wires.is_empty() || opts.wires.contains(id)).collect();
        opts.nets.clear();
    }
    for _ in 0..MAX_PASSES {
        if next.remove.is_empty() && next.add.is_empty() {
            break;
        }
        next.remove.iter().for_each(|id| drop(work.entities.remove(id)));
        work.entities.extend(next.add.iter().map(|e| (e.id(), e.clone())));
        if !opts.wires.is_empty() {
            opts.wires.extend(next.add.iter().map(|e| e.id()));
        }
        next = plan_pass(&work, defs, &opts, protected);
    }
    plan.remove = sheet.entities.keys().filter(|id| !work.entities.contains_key(id)).copied().collect();
    plan.add = work.entities.iter().filter(|(id, _)| !sheet.entities.contains_key(id)).map(|(_, e)| e.clone()).collect();
    // 名前と本数は、元の図面の配線で数え直す (後の回で引き直したものは、1回目には残したと数えている)
    let gone: std::collections::BTreeSet<EntityId> = plan.remove.iter().copied().collect();
    let nets = extract_netlist(sheet, defs);
    let changed = |all: bool| -> std::collections::BTreeSet<&str> {
        let hit = |ids: &[EntityId]| if all { ids.iter().all(|id| gone.contains(id)) } else { ids.iter().any(|id| gone.contains(id)) };
        nets.iter().filter(|n| !n.wire_ids.is_empty() && hit(&n.wire_ids)).map(|n| n.name.as_str()).collect()
    };
    plan.rerouted = changed(false).into_iter().map(str::to_string).collect();
    let whole = changed(true);
    plan.unchanged.retain(|(net, _)| !whole.contains(net.as_str()));
    plan.kept_wires.retain(|id| !gone.contains(id));
    plan.no_route_wires.retain(|id| !gone.contains(id));
    let moved = |id: &&EntityId| match sheet.entities.get(id) {
        Some(Entity::Wire(old)) => !plan.add.iter().any(|e| matches!(e, Entity::Wire(w) if same_line(&w.points, &old.points))),
        _ => false,
    };
    plan.changed_wires = gone.iter().filter(moved).count();
    Ok(plan)
}

/// [`plan_reroute`] を重ねる回数の上限。
const MAX_PASSES: usize = 4;

/// 計画1つと、当てた後の図面の交差と欠陥。
struct Trial {
    plan: ReroutePlan,
    replaced: Replaced,
    after: Sheet,
    crossings: (usize, HashMap<EntityId, usize>),
    defects: defects::Defects,
}

/// 配線idごとの数の合計。
fn sum(by_wire: &HashMap<EntityId, usize>, ids: &[EntityId]) -> usize {
    ids.iter().filter_map(|id| by_wire.get(id)).sum()
}

/// かたまりの配線の点列。
fn lines_of<'a>(sheet: &'a Sheet, ids: &[EntityId]) -> Vec<&'a [Point]> {
    ids.iter().filter_map(|id| if let Some(Entity::Wire(w)) = sheet.entities.get(id) { Some(w.points.as_slice()) } else { None }).collect()
}

fn length(lines: &[&[Point]]) -> f64 {
    lines.iter().flat_map(|l| l.windows(2)).map(|s| s[0].distance_to(&s[1])).sum()
}

/// [`plan_reroute`] を1回分: 引いて、今より悪くなるかたまりを残す。
fn plan_pass(sheet: &Sheet, defs: &[SymbolDef], opts: &RerouteOptions, protected: &[EntityId]) -> ReroutePlan {
    use std::collections::BTreeSet;
    let before = crossings(sheet, defs);
    let faults = defects::find(sheet, defs);
    let with_plan = |held: &BTreeSet<EntityId>| {
        let mut keep = protected.to_vec();
        keep.extend(held);
        let (plan, replaced) = plan_once(sheet, defs, opts, &keep, &faults);
        let mut after = sheet.clone();
        plan.remove.iter().for_each(|id| drop(after.entities.remove(id)));
        after.entities.extend(plan.add.iter().map(|e| (e.id(), e.clone())));
        let (crossings, defects) = (crossings(&after, defs), defects::find(&after, defs));
        Trial { plan, replaced, after, crossings, defects }
    };
    let mut held: BTreeSet<EntityId> = BTreeSet::new();
    let mut planned = with_plan(&held);
    let mut rounds = 0;
    let mut bent: BTreeSet<EntityId> = BTreeSet::new();
    // 残すと図面の欠陥が増えるので、残さないと決めたかたまりの配線
    let mut loose: BTreeSet<EntityId> = BTreeSet::new();
    loop {
        let (now, flaws) = (&planned.crossings, &planned.defects);
        // 欠陥が減るかたまりは、交差や曲がりが増えても引き直す
        let may_hold = |old: &[EntityId], new: &[EntityId]| {
            sum(&faults.by_wire, old) <= sum(&flaws.by_wire, new) && !old.iter().any(|id| loose.contains(id))
        };
        if now.0 > before.0 {
            // 交差が最も増えるかたまりを1つ残す。同じ数なら、残したときに交差が最も少なくなるもの
            // (残すかたまりは毎回増えるので終わる)
            let more: Vec<(usize, &Vec<EntityId>)> = planned
                .replaced
                .iter()
                .filter(|(old, new)| may_hold(old, new))
                .map(|(old, new)| (sum(&now.1, new).saturating_sub(sum(&before.1, old)), old))
                .filter(|(d, _)| *d > 0)
                .collect();
            let most = more.iter().map(|(d, _)| *d).max().unwrap_or(0);
            let single = rounds < MAX_SINGLE_HOLDS;
            rounds += 1;
            let sets: Vec<Vec<EntityId>> = if single {
                more.iter().filter(|(d, _)| *d == most).take(MAX_CROSSING_TRIES).map(|(_, old)| (*old).clone()).collect()
            } else if more.is_empty() {
                Vec::new()
            } else {
                vec![more.iter().flat_map(|(_, old)| old.iter().copied()).collect()]
            };
            let tries = sets.into_iter().map(|old| {
                let held: BTreeSet<EntityId> = held.iter().copied().chain(old).collect();
                (with_plan(&held), held)
            });
            let best = tries.filter(|(t, _)| t.defects.total <= flaws.total).min_by_key(|(t, _)| t.crossings.0);
            if let Some((next, more)) = best {
                (planned, held) = (next, more);
                continue;
            }
        }
        // かたまりごとに、交差・曲がり・長さの順に比べて悪くなるものは、今の形を残して計画し直す
        let mut worse: Vec<(Vec<EntityId>, bool)> = Vec::new();
        for (old, new) in planned.replaced.iter().filter(|(old, new)| opts.keep_simpler && may_hold(old, new)) {
            let (old_lines, new_lines) = (lines_of(sheet, old), lines_of(&planned.after, new));
            let crossed = sum(&now.1, new);
            let bends = corners(&old_lines).zip(corners(&new_lines));
            // ほかの配線が動いたおかげで減った交差は、この経路の手柄に数えない
            let as_is = || sum(&before.1, old).min(defects::crossed_by(&planned.after, new, &old_lines));
            if sum(&faults.by_wire, old) < sum(&flaws.by_wire, new) || crossed > sum(&before.1, old) {
                worse.push((old.clone(), false));
            } else if bends.is_some_and(|(o, n)| n > o) && as_is() <= crossed {
                worse.push((old.clone(), true));
            } else if bends.is_some_and(|(o, n)| n == o)
                && old_lines.iter().copied().flatten().all(|q| on_drawing_point(*q))
                && length(&new_lines) > length(&old_lines) + CONNECT_EPS
                && as_is() <= crossed
            {
                worse.push((old.clone(), false));
            }
        }
        if !worse.is_empty() {
            // まとめて残し、それで図面の欠陥が増えるなら1つずつ残す。1つでも増えるものは残さない
            let all: Vec<EntityId> = worse.iter().flat_map(|(ids, _)| ids.iter().copied()).collect();
            let mut sets = vec![all];
            if worse.len() > 1 {
                sets.extend(worse.iter().map(|(ids, _)| ids.clone()));
            }
            let mut kept: Vec<EntityId> = Vec::new();
            for ids in sets {
                let more: BTreeSet<EntityId> = held.iter().chain(&ids).copied().collect();
                let next = with_plan(&more);
                if next.defects.total <= planned.defects.total {
                    (planned, held, kept) = (next, more, ids);
                    break;
                }
                if worse.iter().any(|(w, _)| *w == ids) {
                    loose.extend(ids);
                }
            }
            bent.extend(worse.iter().filter(|w| w.1).flat_map(|w| &w.0).filter(|id| kept.contains(id)));
            continue;
        }
        // 残した理由を、ほかから指されているかたまりと分ける
        let nets: BTreeSet<String> =
            extract_netlist(sheet, defs).into_iter().filter(|n| n.wire_ids.iter().any(|id| held.contains(id))).map(|n| n.name).collect();
        let bent_nets: BTreeSet<String> =
            extract_netlist(sheet, defs).into_iter().filter(|n| n.wire_ids.iter().any(|id| bent.contains(id))).map(|n| n.name).collect();
        for (net, why) in &mut planned.plan.unchanged {
            if why == KeepReason::Pointed.as_str() && nets.contains(net) {
                let reason = if bent_nets.contains(net) { MORE_BENDS_REASON } else { MORE_CROSSINGS_REASON };
                *why = reason.to_string();
            }
        }
        return planned.plan;
    }
}

/// 作り直すかたまりごとの、消す配線と足す配線のid。
type Replaced = Vec<(Vec<EntityId>, Vec<EntityId>)>;

/// [`plan_reroute`] の1回分の計画。
///
/// 図面の格子で引けないかたまりのうち、グリッドから外れた端子があるものと、欠陥 (`faults`) があるものは、
/// ほかの配線を決めた後に、指定の細かい格子で引く。ほかの配線は図面のグリッドの上に残る。
/// 残りも、図面にグリッドから外れたピンがあれば細かい格子で試し、結果がグリッドの上にあれば使う。
fn plan_once(
    sheet: &Sheet,
    defs: &[SymbolDef],
    opts: &RerouteOptions,
    protected: &[EntityId],
    faults: &defects::Defects,
) -> (ReroutePlan, Replaced) {
    use std::collections::{BTreeSet, HashSet};
    let mut replaced: Replaced = Vec::new();
    let grid = RouteGrid::build(sheet, defs, &on_drawing_grid(&opts.route));
    let mut c = collect_route_units(sheet, defs, opts, protected);
    // 集めた順は配線のidによるので、図面の形だけで決まる順に直す (同じ図面なら何度でも同じ結果にする)
    c.units.sort_by_cached_key(places);
    let fixed_lines: Vec<Vec<Point>> = c
        .fixed_wires
        .iter()
        .filter_map(|id| if let Some(Entity::Wire(w)) = sheet.entities.get(id) { Some(w.points.clone()) } else { None })
        .collect();
    let moving: HashSet<EntityId> = c.units.iter().flat_map(|u| u.junctions.iter().copied()).collect();
    let fixed_spots: Vec<Point> = sheet
        .entities
        .values()
        .filter_map(|e| if let Entity::Junction(j) = e { (!moving.contains(&j.id)).then_some(j.at) } else { None })
        .collect();
    let mut results = route_units(&grid, &mut c.units, fixed_lines.clone(), fixed_spots.clone());
    let mut keep = keep::keep_current(&grid, &c.units, &results, &fixed_lines, &fixed_spots);
    let failed: Vec<usize> = (0..c.units.len()).filter(|&i| results[i].is_err()).collect();
    if !failed.is_empty() && opts.route.grid_mm < grid.opts.grid_mm {
        let (needs, rest): (Vec<usize>, Vec<usize>) = failed
            .into_iter()
            .partition(|&i| c.units[i].terms.iter().any(|t| !on_drawing_point(t.0)) || sum(&faults.by_wire, &c.units[i].wires) > 0);
        // グリッドから外れたピンの間を通る配線は、グリッドの上の線でも細かい格子でしか引けない。
        // 結果がグリッドの上にあるときだけ使うので、1つずつ引く
        let dense = pin_points(sheet, defs).iter().any(|p| !on_drawing_point(p.pos));
        let singles = rest.into_iter().filter(|_| dense).map(|i| (vec![i], true));
        let groups: Vec<(Vec<usize>, bool)> = Some((needs, false)).filter(|g| !g.0.is_empty()).into_iter().chain(singles).collect();
        let fine = (!groups.is_empty()).then(|| RouteGrid::build(sheet, defs, &opts.route));
        for ((group, only_on_grid), fine) in groups.into_iter().zip(fine.iter().cycle()) {
            let (mut lines, mut spots) = (fixed_lines.clone(), fixed_spots.clone());
            for i in (0..c.units.len()).filter(|i| !group.contains(i)) {
                match &results[i] {
                    Ok(r) if !keep[i] => {
                        for e in emit(&c.units[i], r) {
                            match e {
                                Entity::Wire(w) => lines.push(w.points),
                                Entity::Junction(j) => spots.push(j.at),
                                _ => {}
                            }
                        }
                    }
                    _ => {
                        lines.extend(c.units[i].old_lines.iter().cloned());
                        spots.extend(c.units[i].old_junctions.iter().copied());
                    }
                }
            }
            let mut units: Vec<RouteUnit> = group.iter().map(|&i| RouteUnit { leads: Vec::new(), ..c.units[i].clone() }).collect();
            let found = route_units(fine, &mut units, lines.clone(), spots.clone());
            let as_is = keep::keep_current(fine, &units, &found, &lines, &spots);
            for (((i, u), r), k) in group.into_iter().zip(units).zip(found).zip(as_is) {
                let on_grid = |r: &UnitRoute| {
                    emit(&u, r).iter().all(|e| !matches!(e, Entity::Wire(w) if w.points.iter().any(|q| !on_drawing_point(*q))))
                };
                if !only_on_grid || r.as_ref().is_ok_and(on_grid) {
                    (c.units[i], results[i], keep[i]) = (u, r, k);
                }
            }
        }
    }
    let mut plan = ReroutePlan { unchanged: c.unchanged, ..Default::default() };
    let mut names: BTreeSet<String> = BTreeSet::new();
    let mut kept: BTreeSet<EntityId> = c.skipped_wires.iter().copied().collect();
    kept.extend(c.kept.iter().flat_map(|k| k.wires.iter().copied()));
    let mut no_route: BTreeSet<EntityId> = BTreeSet::new();
    let mut moved: BTreeSet<EntityId> = BTreeSet::new();
    let mut rerouted_wires: BTreeSet<EntityId> = BTreeSet::new();
    for ((u, r), keep) in c.units.iter().zip(results).zip(keep) {
        match r {
            // 今の経路を残すので、消すものも足すものもない
            Ok(_) if keep => {
                rerouted_wires.extend(u.wires.iter().copied());
                plan.unchanged.push((u.net.clone(), SAME_ROUTE_REASON.to_string()));
            }
            Ok(route) => {
                let added = emit(u, &route);
                for (id, line) in u.wires.iter().zip(&u.old_lines) {
                    rerouted_wires.insert(*id);
                    if !added.iter().any(|e| matches!(e, Entity::Wire(w) if same_line(&w.points, line))) {
                        moved.insert(*id);
                    }
                }
                replaced.push((u.wires.clone(), added.iter().map(|e| e.id()).collect()));
                plan.remove.extend(u.wires.iter().copied());
                plan.remove.extend(u.junctions.iter().copied());
                plan.add.extend(added);
                names.insert(u.net.clone());
            }
            Err(why) => {
                no_route.extend(u.wires.iter().copied());
                plan.unchanged.push((u.net.clone(), why.to_string()));
            }
        }
    }
    // 複数のネットで共有する配線は1回だけ数える
    let all: BTreeSet<EntityId> = kept.iter().chain(&no_route).chain(&rerouted_wires).copied().collect();
    plan.target_wires = all.len();
    plan.changed_wires = moved.len();
    plan.no_route_wires = no_route.into_iter().collect();
    plan.kept_wires = kept.into_iter().collect();
    plan.rerouted = names.into_iter().collect();
    (plan, replaced)
}


#[cfg(test)]
mod tests {
    use super::*;
    use madake_base::model::*;
    use madake_base::symbol::{PinDef, PinDir, Primitive};
    use uuid::Uuid;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    fn pin(number: &str, x: f64, y: f64, dir: PinDir) -> PinDef {
        PinDef { number: number.into(), name: String::new(), at: p(x, y), dir, contacts: vec![] }
    }

    fn rect(x1: f64, y1: f64, x2: f64, y2: f64) -> Primitive {
        Primitive::Rect { p1: p(x1, y1), p2: p(x2, y2), filled: false }
    }

    fn def(id: &str, primitives: Vec<Primitive>, pins: Vec<PinDef>) -> SymbolDef {
        SymbolDef {
            id: id.into(),
            name: id.into(),
            name_ja: id.into(),
            category: "test".into(),
            ref_prefix: "X".into(),
            keywords: vec![],
            primitives,
            pins,
            text_slots: vec![],
            free_pins: false,
            net: None,
            net_from_value: false,
            through: false,
            sim: None,
        }
    }

    /// 20 x 10 mm box with a pin on the left (number 1) and on the right (number 2).
    fn box2() -> SymbolDef {
        def("box2", vec![rect(-5.0, -5.0, 5.0, 5.0)], vec![pin("1", -10.0, 0.0, PinDir::Left), pin("2", 10.0, 0.0, PinDir::Right)])
    }

    /// 10 x 20 mm box with a pin on top (number 1) and on the bottom (number 2).
    fn cap() -> SymbolDef {
        def("cap", vec![rect(-5.0, -5.0, 5.0, 5.0)], vec![pin("1", 0.0, -10.0, PinDir::Up), pin("2", 0.0, 10.0, PinDir::Down)])
    }

    /// A pin-less rectangle that only blocks space.
    fn wall(id: &str, w: f64, h: f64) -> SymbolDef {
        def(id, vec![rect(-w / 2.0, -h / 2.0, w / 2.0, h / 2.0)], vec![])
    }

    /// A box whose single pin is 7.3 mm to the right of the centre, off the 1.25 mm grid.
    fn freebox() -> SymbolDef {
        let mut d = def("freebox", vec![rect(-5.0, -5.0, 5.0, 5.0)], vec![pin("1", 7.3, 0.0, PinDir::Right)]);
        d.free_pins = true;
        d
    }

    /// Like `freebox`, but the off-grid pin is 7.3 mm to the left and points left.
    fn freeleft() -> SymbolDef {
        let mut d = def("freeleft", vec![rect(-5.0, -5.0, 5.0, 5.0)], vec![pin("1", -7.3, 0.0, PinDir::Left)]);
        d.free_pins = true;
        d
    }

    /// Like `freebox`, but the off-grid pin is 7.3 mm below the centre and points down.
    fn freedown() -> SymbolDef {
        let mut d = def("freedown", vec![rect(-5.0, -5.0, 5.0, 5.0)], vec![pin("1", 0.0, 7.3, PinDir::Down)]);
        d.free_pins = true;
        d
    }

    /// A box whose single pin is 7.492 mm to the right of the centre: placed on the grid, the pin is 0.008 mm short of a grid line.
    fn nudge() -> SymbolDef {
        let mut d = def("nudge", vec![rect(-5.0, -5.0, 5.0, 5.0)], vec![pin("1", 7.492, 0.0, PinDir::Right)]);
        d.free_pins = true;
        d
    }

    fn defs() -> Vec<SymbolDef> {
        vec![
            box2(),
            cap(),
            wall("wall_h", 70.0, 5.0),
            wall("wall_v", 5.0, 40.0),
            wall("slab", 20.0, 10.0),
            freebox(),
            freeleft(),
            freedown(),
            nudge(),
        ]
    }

    fn place(sheet: &mut Sheet, symbol_id: &str, at: (f64, f64), reference: &str) -> EntityId {
        let id = Uuid::new_v4();
        sheet.entities.insert(
            id,
            Entity::Symbol(SymbolInstance {
                device: None,
                function: None,
                id,
                symbol_id: symbol_id.into(),
                at: p(at.0, at.1),
                rotation: 0,
                mirror: false,
                reference: reference.into(),
                value: String::new(),
                attrs: Default::default(),
            }),
        );
        id
    }

    fn new_sheet() -> Sheet {
        Sheet::new("t", PaperSize::A3, Orientation::Landscape)
    }

    fn pin_of(sheet: &Sheet, defs: &[SymbolDef], reference: &str, number: &str) -> PinPt {
        pin_points(sheet, defs)
            .into_iter()
            .find(|q| q.reference == reference && q.number == number)
            .expect("pin exists")
    }

    fn lead_of(grid: &RouteGrid, pin: &PinPt) -> Lead {
        grid.lead(pin.pos, Some(pin.dir)).expect("lead")
    }

    fn connect(sheet: &Sheet, a: (&str, &str), b: (&str, &str)) -> Option<Vec<Point>> {
        let defs = defs();
        let grid = RouteGrid::build(sheet, &defs, &RouteOptions::default());
        let (pa, pb) = (pin_of(sheet, &defs, a.0, a.1), pin_of(sheet, &defs, b.0, b.1));
        let (la, lb) = (lead_of(&grid, &pa), lead_of(&grid, &pb));
        grid.connect(&la, &lb, &Occ::new(&grid))
    }

    fn orthogonal(pts: &[Point]) -> bool {
        pts.windows(2).all(|w| (w[0].x - w[1].x).abs() < 1e-9 || (w[0].y - w[1].y).abs() < 1e-9)
    }

    /// True if an axis-parallel segment runs through the inside of the rectangle (touching the edge does not count).
    fn hits(a: Point, b: Point, min: Point, max: Point) -> bool {
        let (x0, x1) = (a.x.min(b.x), a.x.max(b.x));
        let (y0, y1) = (a.y.min(b.y), a.y.max(b.y));
        x0 < max.x - 1e-6 && x1 > min.x + 1e-6 && y0 < max.y - 1e-6 && y1 > min.y + 1e-6
    }

    /// Two pins that face each other on one line are joined by one straight wire.
    /// 向かい合ったピンが一直線上にあるときは、1本の直線の配線でつながる。
    #[test]
    fn facing_pins_on_one_line_get_a_straight_wire() {
        let mut sheet = new_sheet();
        place(&mut sheet, "box2", (50.0, 50.0), "R1");
        place(&mut sheet, "box2", (100.0, 50.0), "R2");
        let route = connect(&sheet, ("R1", "2"), ("R2", "1")).expect("route");
        assert_eq!(route, vec![p(60.0, 50.0), p(90.0, 50.0)]);
    }

    /// Two pins that are not in line are joined by an L shape with exactly one bend.
    /// 一直線上にないピンどうしは、曲がりが1回だけのL字の配線でつながる。
    #[test]
    fn pins_not_in_line_get_an_l_shaped_wire() {
        let mut sheet = new_sheet();
        place(&mut sheet, "box2", (50.0, 50.0), "R1");
        place(&mut sheet, "cap", (100.0, 30.0), "C1");
        let route = connect(&sheet, ("R1", "2"), ("C1", "2")).expect("route");
        assert_eq!(route, vec![p(60.0, 50.0), p(100.0, 50.0), p(100.0, 40.0)]);
    }

    /// A symbol standing between two pins makes the wire go around it, never through its outline.
    /// 2つのピンの間にシンボルがあるときは、外形の中を通らずに迂回する。
    #[test]
    fn the_wire_goes_around_a_symbol_in_the_way() {
        let mut sheet = new_sheet();
        place(&mut sheet, "box2", (50.0, 50.0), "R1");
        place(&mut sheet, "box2", (90.0, 50.0), "R2");
        place(&mut sheet, "box2", (130.0, 50.0), "R3");
        let route = connect(&sheet, ("R1", "2"), ("R3", "1")).expect("route");
        assert_eq!((route[0], *route.last().unwrap()), (p(60.0, 50.0), p(120.0, 50.0)));
        assert!(orthogonal(&route), "{route:?}");
        for w in route.windows(2) {
            assert!(!hits(w[0], w[1], p(80.0, 45.0), p(100.0, 55.0)), "{route:?}");
        }
    }

    /// A text note in the way makes the wire go around the text box.
    /// 途中に文字の注記があるときは、文字の枠を避けて迂回する。
    #[test]
    fn the_wire_goes_around_a_text_box_in_the_way() {
        let mut sheet = new_sheet();
        place(&mut sheet, "box2", (50.0, 50.0), "R1");
        place(&mut sheet, "box2", (130.0, 50.0), "R2");
        let id = Uuid::new_v4();
        sheet.entities.insert(
            id,
            Entity::Text(TextEntity {
                id,
                at: p(85.0, 52.0),
                text: "NOTE".into(),
                height: 4.0,
                rotation: 0,
                anchor: TextAnchor::Start,
                color: None,
                bold: false,
                leader_to: None,
                spacing: None,
                stretch: None,
            }),
        );
        let boxes = madake_base::tidy::text_boxes(&sheet, &defs());
        let note = boxes.iter().find(|b| b.text == "NOTE").expect("note box");
        let route = connect(&sheet, ("R1", "2"), ("R2", "1")).expect("route");
        assert!(route.len() > 2, "{route:?}");
        for w in route.windows(2) {
            assert!(!hits(w[0], w[1], note.rect.min, note.rect.max), "{route:?}");
        }
    }

    /// When a pin is walled in so that no wire can reach it, no route is returned.
    /// ピンが壁で完全に囲まれていて届かないときは、経路なしになる。
    #[test]
    fn a_pin_that_is_walled_in_has_no_route() {
        let mut sheet = new_sheet();
        place(&mut sheet, "box2", (50.0, 50.0), "R1");
        place(&mut sheet, "box2", (130.0, 50.0), "R2");
        place(&mut sheet, "wall_h", (130.0, 35.0), "");
        place(&mut sheet, "wall_h", (130.0, 65.0), "");
        place(&mut sheet, "wall_v", (97.5, 50.0), "");
        place(&mut sheet, "wall_v", (162.5, 50.0), "");
        assert!(connect(&sheet, ("R1", "2"), ("R2", "1")).is_none());
    }

    /// A pin that is not on the routing grid gets a short lead that starts exactly at the pin and ends on the grid.
    /// 格子の上にないピンには、ピンの位置ぴったりから始まり格子の上で終わる短い引き出し線がつく。
    #[test]
    fn an_off_grid_pin_gets_a_lead_that_starts_exactly_at_the_pin() {
        let mut sheet = new_sheet();
        place(&mut sheet, "freebox", (50.0, 50.0), "F1");
        place(&mut sheet, "box2", (100.0, 50.0), "R2");
        let defs = defs();
        let grid = RouteGrid::build(&sheet, &defs, &RouteOptions::default());
        let pin = pin_of(&sheet, &defs, "F1", "1");
        let lead = lead_of(&grid, &pin);
        assert_eq!((lead.points[0], *lead.points.last().unwrap()), (pin.pos, p(58.75, 50.0)));
        let route = connect(&sheet, ("F1", "1"), ("R2", "1")).expect("route");
        assert_eq!((route[0], *route.last().unwrap()), (pin.pos, p(90.0, 50.0)));
    }

    // ------------------------------------------------------------------
    // ネットの木・他のネット・計画 (タスク2)
    // ------------------------------------------------------------------

    use std::collections::BTreeSet;

    /// A ground mark: a net-name symbol whose single pin sits on its top edge.
    fn gnd() -> SymbolDef {
        let mut d = def(
            "gnd",
            vec![Primitive::Line { pts: vec![p(0.0, 0.0), p(0.0, 4.0)] }, Primitive::Line { pts: vec![p(-3.0, 4.0), p(3.0, 4.0)] }],
            vec![pin("1", 0.0, 0.0, PinDir::Up)],
        );
        d.net = Some("GND".into());
        d
    }

    fn all_defs() -> Vec<SymbolDef> {
        let mut d = defs();
        d.push(gnd());
        d
    }

    fn old_wire(sheet: &mut Sheet, pts: &[(f64, f64)]) -> EntityId {
        let id = Uuid::new_v4();
        sheet.entities.insert(
            id,
            Entity::Wire(Wire {
                id,
                points: pts.iter().map(|&(x, y)| p(x, y)).collect(),
                color: "black".into(),
                sq: 0.75,
                length_m: None,
                length_source: Default::default(),
                part_no: None,
                net: None,
                dashed: false,
                weight_mm: None,
                net_fixed: false,
                number: None,
                net_name: None,
            }),
        );
        id
    }

    fn old_junction(sheet: &mut Sheet, at: (f64, f64)) -> EntityId {
        let id = Uuid::new_v4();
        sheet.entities.insert(id, Entity::Junction(Junction { id, at: p(at.0, at.1) }));
        id
    }

    fn old_label(sheet: &mut Sheet, at: (f64, f64), name: &str) -> EntityId {
        let id = Uuid::new_v4();
        sheet.entities.insert(id, Entity::NetLabel(NetLabel { id, at: p(at.0, at.1), name: name.into(), rotation: 0, attrs: Default::default() }));
        id
    }

    fn run(sheet: &Sheet) -> ReroutePlan {
        plan_reroute(sheet, &all_defs(), &RerouteOptions::default(), &[]).expect("default options are valid")
    }

    /// Applies a plan to a copy of the sheet (test only: production code never edits the model).
    fn apply(sheet: &Sheet, plan: &ReroutePlan) -> Sheet {
        let mut out = sheet.clone();
        for id in &plan.remove {
            assert!(out.entities.remove(id).is_some(), "removed id exists");
        }
        for e in &plan.add {
            out.entities.insert(e.id(), e.clone());
        }
        out
    }

    /// The set of pin groups of all nets, e.g. {["R1:2", "R2:1"]}.
    fn pin_sets(sheet: &Sheet) -> BTreeSet<Vec<String>> {
        extract_netlist(sheet, &all_defs())
            .iter()
            .map(|n| {
                let mut v: Vec<String> = n.pins.iter().map(|q| format!("{}:{}", q.reference, q.pin)).collect();
                v.sort();
                v
            })
            .collect()
    }

    fn assert_connectivity_kept(sheet: &Sheet, plan: &ReroutePlan) {
        let after = apply(sheet, plan);
        assert_eq!(pin_sets(sheet), pin_sets(&after));
    }

    fn added_wires(plan: &ReroutePlan) -> Vec<&Wire> {
        plan.add.iter().filter_map(|e| if let Entity::Wire(w) = e { Some(w) } else { None }).collect()
    }

    fn added_junctions(plan: &ReroutePlan) -> Vec<Point> {
        plan.add.iter().filter_map(|e| if let Entity::Junction(j) = e { Some(j.at) } else { None }).collect()
    }

    /// Geometry of a plan without the random ids, for comparing two runs.
    fn shape(plan: &ReroutePlan) -> (Vec<Vec<(i64, i64)>>, Vec<(i64, i64)>, Vec<String>, Vec<(String, String)>) {
        let q = |a: Point| ((a.x * 1000.0).round() as i64, (a.y * 1000.0).round() as i64);
        let wires = added_wires(plan).iter().map(|w| w.points.iter().map(|&a| q(a)).collect()).collect();
        let junctions = added_junctions(plan).into_iter().map(q).collect();
        (wires, junctions, plan.rerouted.clone(), plan.unchanged.clone())
    }

    /// The most branches meeting at any vertex, end or junction of the added wires.
    fn max_branches(plan: &ReroutePlan) -> u32 {
        let segs: Vec<(Point, Point)> = added_wires(plan).iter().flat_map(|w| w.points.windows(2).map(|s| (s[0], s[1]))).collect();
        let mut spots: Vec<Point> = added_wires(plan).iter().flat_map(|w| w.points.iter().copied()).collect();
        spots.extend(added_junctions(plan));
        let mut best = 0;
        for s in spots {
            let mut dirs = 0u8;
            for &(a, b) in &segs {
                let dir = Dir::between(a, b).expect("segment has length");
                if same(s, a) {
                    dirs |= dir.bit();
                } else if same(s, b) {
                    dirs |= dir.opp().bit();
                } else if madake_base::netlist::segment_distance(&s, &a, &b) < CONNECT_EPS {
                    dirs |= dir.bit() | dir.opp().bit();
                }
            }
            best = best.max(dirs.count_ones());
        }
        best
    }

    fn net_of_pin(sheet: &Sheet, reference: &str, number: &str) -> madake_base::netlist::Net {
        extract_netlist(sheet, &all_defs())
            .into_iter()
            .find(|n| n.pins.iter().any(|q| q.reference == reference && q.pin == number))
            .expect("net of pin")
    }

    fn wire_ends(sheet: &Sheet, net: &madake_base::netlist::Net) -> Vec<Point> {
        net.wire_ids
            .iter()
            .filter_map(|id| if let Some(Entity::Wire(w)) = sheet.entities.get(id) { Some(w) } else { None })
            .flat_map(|w| [w.points[0], *w.points.last().unwrap()])
            .collect()
    }

    /// Two nets that cross: R1.2 to R4.1 and R2.2 to R3.1, drawn as long diagonals.
    fn crossing_pair() -> Sheet {
        let mut sheet = new_sheet();
        place(&mut sheet, "box2", (50.0, 50.0), "R1");
        place(&mut sheet, "box2", (50.0, 70.0), "R2");
        place(&mut sheet, "box2", (100.0, 50.0), "R3");
        place(&mut sheet, "box2", (100.0, 70.0), "R4");
        old_wire(&mut sheet, &[(60.0, 50.0), (90.0, 70.0)]);
        old_wire(&mut sheet, &[(60.0, 70.0), (90.0, 50.0)]);
        sheet
    }

    /// A closed room: its left and right ends are walls touching R1 and R2, so a wire from the top half to the bottom half must cross the line between R1 and R2.
    fn closed_room() -> Sheet {
        let mut sheet = new_sheet();
        place(&mut sheet, "box2", (45.0, 50.0), "R1");
        place(&mut sheet, "box2", (135.0, 50.0), "R2");
        place(&mut sheet, "cap", (90.0, 25.0), "C1");
        place(&mut sheet, "cap", (90.0, 75.0), "C2");
        for x in [65.0, 115.0] {
            place(&mut sheet, "wall_h", (x, 12.5), "");
            place(&mut sheet, "wall_h", (x, 87.5), "");
        }
        for y in [30.0, 70.0] {
            place(&mut sheet, "wall_v", (32.5, y), "");
            place(&mut sheet, "wall_v", (147.5, y), "");
        }
        old_wire(&mut sheet, &[(55.0, 50.0), (60.0, 50.0), (60.0, 55.0), (120.0, 55.0), (120.0, 50.0), (125.0, 50.0)]);
        old_wire(&mut sheet, &[(90.0, 35.0), (90.0, 65.0)]);
        sheet
    }

    /// Two resistors in a row whose pins face each other; the wire between them is a long loop.
    fn two_resistors_with_loop() -> (Sheet, EntityId) {
        let mut sheet = new_sheet();
        place(&mut sheet, "box2", (50.0, 50.0), "R1");
        place(&mut sheet, "box2", (100.0, 70.0), "R2");
        let id = old_wire(&mut sheet, &[(60.0, 50.0), (60.0, 30.0), (75.0, 30.0), (75.0, 70.0), (90.0, 70.0)]);
        (sheet, id)
    }

    /// A two-pin net with a long detour is replaced by one new wire that is orthogonal and starts and ends exactly on the pins.
    /// 遠回りしている2ピンのネットは、ピンぴったりに始まり終わる、直交する1本の新しい配線に置き換わる。
    #[test]
    fn a_two_pin_net_is_replaced_by_one_orthogonal_wire() {
        let (sheet, old) = two_resistors_with_loop();
        let plan = run(&sheet);
        assert_eq!(plan.remove, vec![old]);
        let wires = added_wires(&plan);
        assert_eq!(wires.len(), 1, "{plan:?}");
        assert!(orthogonal(&wires[0].points), "{:?}", wires[0].points);
        assert_eq!((wires[0].points[0], *wires[0].points.last().unwrap()), (p(60.0, 50.0), p(90.0, 70.0)));
        assert!(plan.add.iter().all(|e| matches!(e, Entity::Wire(_))));
        assert_eq!((plan.rerouted.len(), plan.unchanged.len()), (1, 0));
        assert_connectivity_kept(&sheet, &plan);
    }

    /// A net with three terminals becomes a tree with exactly one T, and the T gets a junction dot.
    /// 端子が3つのネットは、T字の分岐が1か所だけの木になり、分岐点にはジャンクションの点が付く。
    #[test]
    fn a_three_terminal_net_gets_one_t_and_a_junction() {
        let mut sheet = new_sheet();
        place(&mut sheet, "box2", (50.0, 50.0), "R1");
        place(&mut sheet, "box2", (110.0, 50.0), "R2");
        place(&mut sheet, "cap", (80.0, 80.0), "C1");
        old_wire(&mut sheet, &[(60.0, 50.0), (80.0, 50.0)]);
        old_wire(&mut sheet, &[(80.0, 50.0), (100.0, 50.0)]);
        old_wire(&mut sheet, &[(80.0, 50.0), (80.0, 70.0)]);
        old_junction(&mut sheet, (80.0, 50.0));
        let plan = run(&sheet);
        assert_eq!(plan.remove.len(), 4);
        assert_eq!(added_junctions(&plan).len(), 1, "{plan:?}");
        assert_eq!(added_wires(&plan).len(), 3);
        assert_eq!(max_branches(&plan), 3);
        assert_connectivity_kept(&sheet, &plan);
    }

    /// Four terminals around one point never meet in a four-way point: the tree makes two Ts, each with a junction.
    /// 1点のまわりに4つの端子があっても、4本が1点で出会う十字にはならず、ジャンクション付きのT字が2か所になる。
    #[test]
    fn four_terminals_around_one_point_never_make_a_four_way_point() {
        let mut sheet = new_sheet();
        place(&mut sheet, "box2", (50.0, 50.0), "R1");
        place(&mut sheet, "box2", (120.0, 50.0), "R2");
        place(&mut sheet, "cap", (85.0, 20.0), "C1");
        place(&mut sheet, "cap", (85.0, 80.0), "C2");
        old_wire(&mut sheet, &[(60.0, 50.0), (85.0, 50.0)]);
        old_wire(&mut sheet, &[(110.0, 50.0), (85.0, 50.0)]);
        old_wire(&mut sheet, &[(85.0, 30.0), (85.0, 50.0)]);
        old_wire(&mut sheet, &[(85.0, 70.0), (85.0, 50.0)]);
        old_junction(&mut sheet, (85.0, 50.0));
        let plan = run(&sheet);
        assert_eq!(plan.rerouted.len(), 1, "{plan:?}");
        assert!(max_branches(&plan) <= 3, "{plan:?}");
        assert_eq!(added_junctions(&plan).len(), 2, "{plan:?}");
        assert_connectivity_kept(&sheet, &plan);
    }

    /// A new route never passes over a pin of another part, because the netlist would join that pin to the wire.
    /// 新しい配線は、別の部品のピンの上を通らない。通るとネットリスト上でそのピンが配線につながってしまうため。
    #[test]
    fn a_route_never_passes_over_another_nets_pin() {
        let mut sheet = new_sheet();
        place(&mut sheet, "box2", (50.0, 50.0), "R1");
        place(&mut sheet, "box2", (90.0, 50.0), "R2");
        place(&mut sheet, "box2", (130.0, 50.0), "R3");
        old_wire(&mut sheet, &[(60.0, 50.0), (60.0, 30.0), (120.0, 30.0), (120.0, 50.0)]);
        let plan = run(&sheet);
        assert_eq!(plan.rerouted.len(), 1, "{plan:?}");
        let (a, b) = (pin_of(&sheet, &all_defs(), "R2", "1").pos, pin_of(&sheet, &all_defs(), "R2", "2").pos);
        for w in added_wires(&plan) {
            assert!(!on_wire(w, &a) && !on_wire(w, &b), "{:?}", w.points);
        }
        assert_connectivity_kept(&sheet, &plan);
    }

    /// A new route never runs over a lone net label, because the netlist would join the label to the wire.
    /// 新しい配線は、ぽつんと置かれたネットラベルの上を通らない。通るとネットリスト上でラベルが配線につながってしまうため。
    #[test]
    fn a_route_never_passes_over_a_lone_net_label() {
        let mut sheet = new_sheet();
        place(&mut sheet, "box2", (50.0, 50.0), "R1");
        place(&mut sheet, "box2", (100.0, 50.0), "R2");
        old_wire(&mut sheet, &[(60.0, 50.0), (60.0, 30.0), (90.0, 30.0), (90.0, 50.0)]);
        old_label(&mut sheet, (75.3, 50.0), "LONE");
        let plan = run(&sheet);
        assert_eq!(plan.rerouted.len(), 1, "{plan:?}");
        for w in added_wires(&plan) {
            assert!(!on_wire(w, &p(75.3, 50.0)), "{:?}", w.points);
        }
        assert_connectivity_kept(&sheet, &plan);
    }

    /// Two nets that are drawn close together never end up sharing a wire end, because the netlist would merge them.
    /// 近くに描かれた2つのネットの新しい配線は、端点を共有しない。共有するとネットリスト上で1つに合体してしまうため。
    #[test]
    fn two_nets_never_share_a_wire_endpoint() {
        let sheet = crossing_pair();
        let plan = run(&sheet);
        assert_eq!(plan.rerouted.len(), 2, "{plan:?}");
        let after = apply(&sheet, &plan);
        let (n1, n2) = (net_of_pin(&after, "R1", "2"), net_of_pin(&after, "R2", "2"));
        let (e1, e2) = (wire_ends(&after, &n1), wire_ends(&after, &n2));
        assert!(!e1.is_empty() && !e2.is_empty());
        for a in &e1 {
            assert!(!e2.iter().any(|b| same(*a, *b)), "shared end {a:?}");
        }
        assert_connectivity_kept(&sheet, &plan);
    }

    /// When the only way is across another net, the wire crosses it at a right angle without touching it.
    /// 他のネットを横切るしかないときは、直角に横切るだけで、つながらない。
    #[test]
    fn a_perpendicular_crossing_is_used_when_it_cannot_be_avoided() {
        let sheet = closed_room();
        let plan = run(&sheet);
        assert_eq!(plan.rerouted.len(), 2, "{plan:?}");
        let after = apply(&sheet, &plan);
        let (horizontal, vertical) = (net_of_pin(&after, "R1", "2"), net_of_pin(&after, "C1", "2"));
        let segs = |net: &madake_base::netlist::Net| -> Vec<(Point, Point)> {
            net.wire_ids
                .iter()
                .filter_map(|id| if let Some(Entity::Wire(w)) = after.entities.get(id) { Some(w) } else { None })
                .flat_map(|w| w.points.windows(2).map(|s| (s[0], s[1])).collect::<Vec<_>>())
                .collect()
        };
        let crossings = segs(&horizontal)
            .iter()
            .flat_map(|h| segs(&vertical).into_iter().map(move |v| (*h, v)))
            .filter(|((h0, h1), (v0, v1))| {
                h0.y == h1.y && v0.x == v1.x && v0.x > h0.x.min(h1.x) && v0.x < h0.x.max(h1.x) && h0.y > v0.y.min(v1.y) && h0.y < v0.y.max(v1.y)
            })
            .count();
        assert_eq!(crossings, 1);
        assert_connectivity_kept(&sheet, &plan);
    }

    /// A net whose wires have different colours is left as it is, and the reply says why.
    /// 線の色がまちまちなネットは、そのまま残し、理由を知らせる。
    #[test]
    fn a_net_with_mixed_wire_colours_is_left_unchanged_with_a_reason() {
        let (mut sheet, old) = two_resistors_with_loop();
        old_wire(&mut sheet, &[(60.0, 50.0), (60.0, 45.0)]);
        if let Some(Entity::Wire(w)) = sheet.entities.get_mut(&old) {
            w.color = "red".into();
        }
        let plan = run(&sheet);
        assert!(plan.remove.is_empty() && plan.add.is_empty(), "{plan:?}");
        assert!(plan.rerouted.is_empty());
        assert_eq!(plan.unchanged.len(), 1);
        assert!(plan.unchanged[0].1.contains("colour"), "{:?}", plan.unchanged);
    }

    /// Re-routing a net keeps its fixed wire number mark, whichever of its old wires carried the mark.
    /// 引き直しても、線番の固定の印は残る。印が元のどの配線に付いていても同じ。
    #[test]
    fn a_rerouted_net_keeps_its_fixed_mark() {
        for marked in [None, Some(0), Some(1)] {
            let mut sheet = new_sheet();
            place(&mut sheet, "box2", (50.0, 50.0), "R1");
            place(&mut sheet, "box2", (100.0, 70.0), "R2");
            let mut ids = [
                old_wire(&mut sheet, &[(60.0, 50.0), (60.0, 30.0), (75.0, 30.0)]),
                old_wire(&mut sheet, &[(75.0, 30.0), (75.0, 70.0), (90.0, 70.0)]),
            ];
            ids.sort(); // 計画はid順の先頭の配線を写す
            for (i, id) in ids.iter().enumerate() {
                let Some(Entity::Wire(w)) = sheet.entities.get_mut(id) else { panic!() };
                w.net = Some("5".into());
                w.net_fixed = marked == Some(i);
            }
            let plan = run(&sheet);
            let wires = added_wires(&plan);
            assert!(!wires.is_empty(), "{plan:?}");
            assert!(wires.iter().all(|w| w.net.as_deref() == Some("5") && w.net_fixed == marked.is_some()), "{marked:?} {wires:?}");
        }
    }

    /// A net whose wire is used by a cable run is left as it is, so the cable keeps its wire.
    /// ケーブルの区間が使っている配線のネットは、ケーブルが配線を失わないよう、そのまま残す。
    #[test]
    fn a_net_used_by_a_cable_run_is_left_unchanged() {
        let (mut sheet, old) = two_resistors_with_loop();
        let id = Uuid::new_v4();
        sheet.entities.insert(
            id,
            Entity::Cable(Cable {
                id,
                reference: "W1".into(),
                part_no: String::new(),
                core_count: 1,
                sq: 0.0,
                points: vec![],
                cores: vec![CableCore { core: "1".into(), end_a: Some(CoreEnd::Wire { wire: old }), ..Default::default() }],
                shield: None,
                length_m: None,
                run: vec![p(10.0, 100.0), p(20.0, 100.0)],
                device: None,
            }),
        );
        let plan = run(&sheet);
        assert!(plan.remove.is_empty() && plan.add.is_empty(), "{plan:?}");
        assert_eq!(plan.unchanged.len(), 1);
        assert!(plan.unchanged[0].1.contains("cable"), "{:?}", plan.unchanged);
    }

    /// A net that cannot be routed keeps its old wires and is reported.
    /// 経路が見つからないネットは、古い配線をそのまま残し、理由を知らせる。
    #[test]
    fn an_unroutable_net_keeps_its_old_wires() {
        let mut sheet = new_sheet();
        place(&mut sheet, "box2", (50.0, 50.0), "R1");
        place(&mut sheet, "box2", (130.0, 50.0), "R2");
        place(&mut sheet, "wall_h", (130.0, 35.0), "");
        place(&mut sheet, "wall_h", (130.0, 65.0), "");
        place(&mut sheet, "wall_v", (97.5, 50.0), "");
        place(&mut sheet, "wall_v", (162.5, 50.0), "");
        old_wire(&mut sheet, &[(60.0, 50.0), (120.0, 50.0)]);
        let plan = run(&sheet);
        assert!(plan.remove.is_empty() && plan.add.is_empty(), "{plan:?}");
        assert_eq!(plan.unchanged.len(), 1);
        assert!(plan.unchanged[0].1.contains("no route"), "{:?}", plan.unchanged);
    }

    /// Running the planner twice on the same sheet gives the same wires, in the same order.
    /// 同じ図面に2回かけても、同じ配線が同じ順序で得られる。
    #[test]
    fn the_result_is_deterministic() {
        let sheet = crossing_pair();
        assert!(!shape(&run(&sheet)).0.is_empty());
        assert_eq!(shape(&run(&sheet)), shape(&run(&sheet)));
        let room = closed_room();
        assert_eq!(shape(&run(&room)), shape(&run(&room)));
    }

    fn run_named(sheet: &Sheet, nets: Vec<String>) -> ReroutePlan {
        let opts = RerouteOptions { nets, ..Default::default() };
        plan_reroute(sheet, &all_defs(), &opts, &[]).expect("default options are valid")
    }

    /// When nets are named, only those nets are rerouted.
    /// ネットの名前を指定すると、そのネットだけを引き直す。
    #[test]
    fn only_the_named_nets_are_rerouted() {
        let sheet = crossing_pair();
        let first = extract_netlist(&sheet, &all_defs())[0].name.clone();
        let plan = run_named(&sheet, vec![first.clone()]);
        assert_eq!(plan.rerouted, vec![first]);
        assert_connectivity_kept(&sheet, &plan);
    }

    /// When nets are named, every other net with wires is reported as not selected.
    /// ネットの名前を指定すると、配線を持つほかのネットは「選ばれていない」と知らせる。
    #[test]
    fn nets_that_are_not_named_are_reported_as_not_selected() {
        let sheet = crossing_pair();
        let nets = extract_netlist(&sheet, &all_defs());
        let plan = run_named(&sheet, vec![nets[0].name.clone()]);
        assert!(plan.unchanged.iter().any(|(n, r)| n == &nets[1].name && r.contains("not selected")), "{:?}", plan.unchanged);
    }

    /// A requested net name that does not exist on the sheet is reported as no such net.
    /// 指定したネットの名前がシートに無いときは「そのネットは無い」と知らせる。
    #[test]
    fn an_unknown_net_name_is_reported() {
        let sheet = crossing_pair();
        let plan = run_named(&sheet, vec!["NO_SUCH_NET".into()]);
        assert!(plan.rerouted.is_empty(), "{plan:?}");
        assert!(plan.unchanged.iter().any(|(n, r)| n == "NO_SUCH_NET" && r.contains("no such net")), "{:?}", plan.unchanged);
    }

    /// New wires carry the colour, cross-section, part number, wire number, dash, weight and length of the old wires.
    /// 新しい配線には、古い配線の色・線径・品番・線番・破線・太さ・長さがそのまま引き継がれる。
    #[test]
    fn new_wires_keep_the_attributes_of_the_old_wires() {
        let (mut sheet, old) = two_resistors_with_loop();
        if let Some(Entity::Wire(w)) = sheet.entities.get_mut(&old) {
            w.color = "red".into();
            w.sq = 1.5;
            w.part_no = Some("WIRE-15".into());
            w.net = Some("W7".into());
            w.dashed = true;
            w.weight_mm = Some(0.5);
            w.length_m = Some(2.5);
        }
        let plan = run(&sheet);
        let wires = added_wires(&plan);
        assert!(!wires.is_empty());
        for w in &wires {
            assert_eq!(
                (w.color.as_str(), w.sq, w.part_no.as_deref(), w.net.as_deref(), w.dashed, w.weight_mm),
                ("red", 1.5, Some("WIRE-15"), Some("W7"), true, Some(0.5))
            );
        }
        assert_eq!(wires.iter().filter_map(|w| w.length_m).collect::<Vec<_>>(), vec![2.5]);
    }

    /// When a net is rebuilt as several wires, only the longest new wire keeps the old length, so totals do not count it twice.
    /// 1つのネットが何本かの配線に引き直されたとき、元の長さは一番長い新しい配線だけが持ち、合計で二重に数えられない。
    #[test]
    fn only_the_longest_new_wire_keeps_the_old_length() {
        let mut sheet = new_sheet();
        place(&mut sheet, "box2", (50.0, 50.0), "R1");
        place(&mut sheet, "box2", (100.0, 70.0), "R2");
        place(&mut sheet, "box2", (100.0, 30.0), "R3");
        let a = old_wire(&mut sheet, &[(60.0, 50.0), (62.5, 50.0), (62.5, 45.0), (70.0, 45.0), (70.0, 50.0), (75.0, 50.0)]);
        old_wire(&mut sheet, &[(75.0, 50.0), (75.0, 70.0), (90.0, 70.0)]);
        old_wire(&mut sheet, &[(75.0, 50.0), (75.0, 30.0), (90.0, 30.0)]);
        if let Some(Entity::Wire(w)) = sheet.entities.get_mut(&a) {
            w.length_m = Some(3.0);
        }
        let plan = run(&sheet);
        let wires = added_wires(&plan);
        assert!(wires.len() >= 2, "{plan:?}");
        let with_len: Vec<&&Wire> = wires.iter().filter(|w| w.length_m.is_some()).collect();
        assert_eq!(with_len.len(), 1, "{plan:?}");
        let len = |w: &Wire| -> f64 { w.points.windows(2).map(|s| (s[1].x - s[0].x).hypot(s[1].y - s[0].y)).sum() };
        assert!(wires.iter().all(|w| len(w) <= len(with_len[0]) + 1e-9));
    }

    /// A net with a wire end that touches nothing is left as it is, because the new route could not know what that end is for.
    /// 何にもつながっていない配線の端があるネットは、その端が何のためか分からないので、そのまま残す。
    #[test]
    fn a_net_with_a_free_wire_end_is_left_unchanged() {
        let (mut sheet, _) = two_resistors_with_loop();
        old_wire(&mut sheet, &[(60.0, 50.0), (60.0, 45.0)]);
        let plan = run(&sheet);
        assert!(plan.remove.is_empty() && plan.add.is_empty(), "{plan:?}");
        assert_eq!(plan.unchanged.len(), 1);
        assert!(plan.unchanged[0].1.contains("free end"), "{:?}", plan.unchanged);
    }

    /// Several plain nets keep exactly the same pin groups after the reroute.
    /// ふつうのネットが何本あっても、引き直した後のピンのまとまりは元とまったく同じになる。
    #[test]
    fn plain_nets_keep_the_same_pin_groups() {
        let sheet = crossing_pair();
        let plan = run(&sheet);
        assert!(!plan.add.is_empty());
        assert_connectivity_kept(&sheet, &plan);
        let room = closed_room();
        let plan = run(&room);
        assert!(!plan.add.is_empty());
        assert_connectivity_kept(&room, &plan);
    }

    /// Nets joined only by net labels keep their pins, and each label stays on its wire.
    /// ネットラベルだけでつながったネットも、ピンのまとまりは変わらず、ラベルは配線の上に残る。
    #[test]
    fn nets_joined_by_net_labels_keep_their_pins_and_labels() {
        let mut sheet = new_sheet();
        place(&mut sheet, "box2", (50.0, 50.0), "R1");
        place(&mut sheet, "box2", (150.0, 90.0), "R2");
        old_wire(&mut sheet, &[(60.0, 50.0), (60.0, 35.0), (80.0, 35.0)]);
        old_label(&mut sheet, (80.0, 35.0), "SIG");
        old_wire(&mut sheet, &[(140.0, 90.0), (120.0, 90.0), (120.0, 70.0)]);
        old_label(&mut sheet, (120.0, 70.0), "SIG");
        let plan = run(&sheet);
        assert_eq!(plan.rerouted, vec!["SIG".to_string()], "{plan:?}");
        assert_connectivity_kept(&sheet, &plan);
        let after = apply(&sheet, &plan);
        for at in [p(80.0, 35.0), p(120.0, 70.0)] {
            assert!(madake_base::netlist::label_is_attached(&after, &all_defs(), &at), "label at {at:?} is not on a wire");
        }
        assert_eq!(net_of_pin(&after, "R1", "2").name, "SIG");
    }

    /// Nets joined through ground marks (net-name symbols) keep their pins, and the marks stay connected to their wires.
    /// 接地の印 (ネット名を持つシンボル) でつながったネットも、ピンのまとまりは変わらず、印は配線につながったままになる。
    #[test]
    fn nets_joined_by_ground_marks_keep_their_pins() {
        let mut sheet = new_sheet();
        place(&mut sheet, "box2", (50.0, 50.0), "R1");
        place(&mut sheet, "box2", (130.0, 50.0), "R2");
        place(&mut sheet, "gnd", (60.0, 90.0), "G1");
        place(&mut sheet, "gnd", (140.0, 80.0), "G2");
        old_wire(&mut sheet, &[(60.0, 50.0), (75.0, 50.0), (75.0, 70.0), (60.0, 70.0), (60.0, 90.0)]);
        old_wire(&mut sheet, &[(140.0, 50.0), (150.0, 50.0), (150.0, 65.0), (140.0, 65.0), (140.0, 80.0)]);
        let plan = run(&sheet);
        assert_eq!(plan.rerouted, vec!["GND".to_string()], "{plan:?}");
        assert!(!plan.add.is_empty());
        assert_connectivity_kept(&sheet, &plan);
    }

    /// A tiny pseudo-random generator so the generated sheets are the same on every run.
    fn lcg(seed: &mut u64) -> usize {
        *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (*seed >> 33) as usize
    }

    /// For many generated sheets (a grid of parts joined by random diagonal wires), the reroute keeps every net's pin group.
    /// 部品を格子に並べてランダムに配線した多数の図面で、引き直した後もネットのピンのまとまりは元と同じになる。
    #[test]
    fn generated_sheets_keep_the_same_pin_groups() {
        for seed in 1..=25u64 {
            let mut state = seed * 7919;
            let mut sheet = new_sheet();
            let mut pins: Vec<Point> = Vec::new();
            for row in 0..3 {
                for col in 0..4 {
                    let at = (50.0 + col as f64 * 55.0, 50.0 + row as f64 * 45.0);
                    let name = format!("R{}", row * 4 + col + 1);
                    place(&mut sheet, if (row + col) % 2 == 0 { "box2" } else { "cap" }, at, &name);
                }
            }
            for q in pin_points(&sheet, &all_defs()) {
                pins.push(q.pos);
            }
            for _ in 0..(3 + lcg(&mut state) % 6) {
                let (a, b) = (pins[lcg(&mut state) % pins.len()], pins[lcg(&mut state) % pins.len()]);
                if same(a, b) {
                    continue;
                }
                old_wire(&mut sheet, &[(a.x, a.y), (b.x, b.y)]);
            }
            let plan = run(&sheet);
            assert_connectivity_kept(&sheet, &plan);
            for w in added_wires(&plan) {
                assert!(orthogonal(&w.points), "seed {seed}: {:?}", w.points);
            }
            assert!(max_branches(&plan) <= 3, "seed {seed}");
        }
    }

    /// A part turned by 90 degrees sends its wire out in the turned pin direction, so the wire first runs down from a pin that points down.
    /// 90度回した部品は、回したあとのピンの向きに配線を出す。下向きになったピンからは、まず下へ線が出る。
    #[test]
    fn a_rotated_part_sends_its_wire_out_in_the_turned_direction() {
        let mut sheet = new_sheet();
        let r1 = place(&mut sheet, "box2", (50.0, 50.0), "R1");
        if let Some(Entity::Symbol(s)) = sheet.entities.get_mut(&r1) {
            s.rotation = 90;
        }
        place(&mut sheet, "box2", (100.0, 80.0), "R2");
        let start = pin_of(&sheet, &all_defs(), "R1", "2").pos;
        old_wire(&mut sheet, &[(start.x, start.y), (90.0, 80.0)]);
        let plan = run(&sheet);
        let wires = added_wires(&plan);
        let first = wires.iter().find(|w| same(w.points[0], start) || same(*w.points.last().unwrap(), start)).expect("wire at the pin");
        let pts: Vec<Point> = if same(first.points[0], start) { first.points.clone() } else { first.points.iter().rev().copied().collect() };
        assert_eq!(pts[0].x, pts[1].x, "{pts:?}");
        assert!(pts[1].y > pts[0].y, "{pts:?}");
        assert_connectivity_kept(&sheet, &plan);
    }

    /// A pin that is not on the routing grid keeps a wire that starts exactly on the pin.
    /// 格子の上にないピンにも、ピンの位置ぴったりから始まる配線がつく。
    #[test]
    fn a_wire_at_an_off_grid_pin_starts_exactly_on_the_pin() {
        let mut sheet = new_sheet();
        place(&mut sheet, "freebox", (50.0, 50.0), "F1");
        place(&mut sheet, "box2", (100.0, 70.0), "R2");
        let start = pin_of(&sheet, &all_defs(), "F1", "1").pos;
        old_wire(&mut sheet, &[(start.x, start.y), (90.0, 70.0)]);
        let plan = run(&sheet);
        assert_eq!(plan.rerouted.len(), 1, "{plan:?}");
        assert!(added_wires(&plan).iter().any(|w| w.points[0] == start || *w.points.last().unwrap() == start), "{plan:?}");
        assert_connectivity_kept(&sheet, &plan);
    }

    /// A pin off the grid gets a short lead, and every other point of the new wire is on the 2.5 mm grid.
    /// グリッドから外れたピンへは短い引き出し線でつなぎ、新しい配線のそれ以外の点は2.5mmグリッドの上にある。
    #[test]
    fn only_the_lead_of_an_off_grid_pin_leaves_the_drawing_grid() {
        let mut sheet = new_sheet();
        place(&mut sheet, "freebox", (50.0, 50.0), "F1");
        place(&mut sheet, "box2", (100.0, 80.0), "R2");
        let pin = pin_of(&sheet, &all_defs(), "F1", "1").pos;
        old_wire(&mut sheet, &[(pin.x, pin.y), (90.0, 80.0)]);
        let plan = run(&sheet);
        assert_eq!(plan.rerouted.len(), 1, "{plan:?}");
        for w in added_wires(&plan) {
            for q in w.points.iter().filter(|q| !same(**q, pin)) {
                assert!((q.x / 2.5).fract().abs() < 1e-6 && (q.y / 2.5).fract().abs() < 1e-6, "{:?}", w.points);
            }
        }
    }

    /// The reroute a user starts: a clean wire is kept where the new route would be worse.
    fn run_simpler(sheet: &Sheet) -> ReroutePlan {
        let options = RerouteOptions { keep_simpler: true, ..Default::default() };
        plan_reroute(sheet, &all_defs(), &options, &[]).expect("default options are valid")
    }

    /// True if any wire runs through the inside of a rectangle.
    fn any_wire_hits(sheet: &Sheet, min: Point, max: Point) -> bool {
        sheet.entities.values().any(|e| matches!(e, Entity::Wire(w) if w.points.windows(2).any(|s| hits(s[0], s[1], min, max))))
    }

    /// A straight wire drawn through a part is rerouted around the part, although the new wire has more bends.
    /// 部品を突き抜けている真っすぐな配線は、曲がりが増えても、部品を避けて引き直される。
    #[test]
    fn a_wire_through_a_part_is_rerouted_although_it_gets_more_bends() {
        let mut sheet = new_sheet();
        place(&mut sheet, "box2", (50.0, 50.0), "R1");
        place(&mut sheet, "slab", (90.0, 50.0), "");
        place(&mut sheet, "box2", (130.0, 50.0), "R2");
        let old = old_wire(&mut sheet, &[(60.0, 50.0), (120.0, 50.0)]);
        let plan = run_simpler(&sheet);
        assert_eq!(plan.remove, vec![old], "{plan:?}");
        assert!(!any_wire_hits(&apply(&sheet, &plan), p(80.0, 45.0), p(100.0, 55.0)));
        assert_connectivity_kept(&sheet, &plan);
    }

    /// A wire that runs back through the body of its own part is rerouted too.
    /// 自分がつながる部品の本体を突き抜けている配線も、引き直される。
    #[test]
    fn a_wire_through_its_own_part_is_rerouted() {
        let mut sheet = new_sheet();
        place(&mut sheet, "box2", (100.0, 50.0), "R1");
        place(&mut sheet, "box2", (50.0, 50.0), "R2");
        // R1の右のピンから、R1の本体を通って左へ戻る
        old_wire(&mut sheet, &[(110.0, 50.0), (110.0, 52.5), (75.0, 52.5), (75.0, 50.0), (60.0, 50.0)]);
        let plan = run_simpler(&sheet);
        assert_eq!(plan.rerouted.len(), 1, "{plan:?}");
        assert!(!any_wire_hits(&apply(&sheet, &plan), p(95.0, 45.0), p(105.0, 55.0)));
        assert_connectivity_kept(&sheet, &plan);
    }

    /// Two nets drawn on top of each other are pulled apart, although one of them gets more bends.
    /// 別のネットどうしが重なって描かれているときは、曲がりが増えても、重ならないように引き直される。
    #[test]
    fn wires_of_two_nets_on_top_of_each_other_are_pulled_apart() {
        let mut sheet = new_sheet();
        place(&mut sheet, "box2", (50.0, 50.0), "R1");
        place(&mut sheet, "box2", (130.0, 50.0), "R2");
        place(&mut sheet, "cap", (75.0, 37.5), "C1");
        place(&mut sheet, "cap", (100.0, 62.5), "C2");
        old_wire(&mut sheet, &[(60.0, 50.0), (120.0, 50.0)]);
        old_wire(&mut sheet, &[(75.0, 47.5), (75.0, 50.0), (100.0, 50.0), (100.0, 52.5)]);
        let plan = run_simpler(&sheet);
        assert!(!plan.rerouted.is_empty(), "{plan:?}");
        let after = apply(&sheet, &plan);
        let segs: Vec<(EntityId, Point, Point)> = after
            .entities
            .values()
            .filter_map(|e| if let Entity::Wire(w) = e { Some(w) } else { None })
            .flat_map(|w| w.points.windows(2).map(|s| (w.id, s[0], s[1])))
            .collect();
        for a in &segs {
            for b in segs.iter().filter(|b| b.0 != a.0) {
                let level = |s: &(EntityId, Point, Point)| (s.1.y - s.2.y).abs() < 1e-9;
                let near = seg_seg_distance(a.1, a.2, b.1, b.2) < 1e-6;
                assert!(!near || level(a) != level(b), "{a:?} {b:?}");
            }
        }
        assert_connectivity_kept(&sheet, &plan);
    }

    /// Two nets whose corners touch look connected, so one of them is rerouted although it gets more bends.
    /// 別のネットの曲がり角どうしが触れていると、つながって見えるので、曲がりが増えても引き直される。
    #[test]
    fn touching_corners_of_two_nets_are_separated() {
        let mut sheet = new_sheet();
        place(&mut sheet, "box2", (50.0, 50.0), "R1");
        place(&mut sheet, "cap", (75.0, 30.0), "C1");
        place(&mut sheet, "box2", (100.0, 50.0), "R2");
        place(&mut sheet, "cap", (75.0, 70.0), "C2");
        old_wire(&mut sheet, &[(60.0, 50.0), (75.0, 50.0), (75.0, 40.0)]);
        old_wire(&mut sheet, &[(90.0, 50.0), (75.0, 50.0), (75.0, 60.0)]);
        let plan = run_simpler(&sheet);
        let after = apply(&sheet, &plan);
        let at_corner = after.entities.values().filter(|e| matches!(e, Entity::Wire(w) if on_wire(w, &p(75.0, 50.0)))).count();
        assert!(at_corner <= 1, "{plan:?}");
        assert_connectivity_kept(&sheet, &plan);
    }

    /// A wire that passes so close to a pin of another net that it looks connected is rerouted, although it gets more bends.
    /// 別のネットのピンに触れて見えるほど近くを通る配線は、曲がりが増えても引き直される。
    #[test]
    fn a_wire_that_grazes_a_foreign_pin_is_rerouted() {
        let mut sheet = new_sheet();
        place(&mut sheet, "box2", (50.0, 50.0), "R1");
        place(&mut sheet, "box2", (130.0, 50.0), "R2");
        // ピンは配線の0.2mm上にある
        place(&mut sheet, "cap", (90.0, 39.8), "C1");
        old_wire(&mut sheet, &[(60.0, 50.0), (120.0, 50.0)]);
        let plan = run_simpler(&sheet);
        assert_eq!(plan.rerouted.len(), 1, "{plan:?}");
        let pin = pin_of(&sheet, &all_defs(), "C1", "2").pos;
        for w in added_wires(&plan) {
            assert!(w.points.windows(2).all(|s| madake_base::netlist::segment_distance(&pin, &s[0], &s[1]) > 0.3), "{:?}", w.points);
        }
    }

    /// A clean wire is kept when the new route saves no crossing and has more bends, and the reason says so.
    /// 部品にもほかの配線にも触れていない配線は、引き直すと曲がりが増えるなら残し、その理由を返す。
    #[test]
    fn a_clean_wire_is_kept_when_the_new_route_has_more_bends() {
        let mut sheet = new_sheet();
        place(&mut sheet, "box2", (50.0, 50.0), "R1");
        place(&mut sheet, "box2", (130.0, 50.0), "R2");
        // 箱の外形から0.5mm: 引き直しのすき間 (0.6mm) より近いが、触れてはいない
        place(&mut sheet, "slab", (90.0, 55.5), "");
        let old = old_wire(&mut sheet, &[(60.0, 50.0), (120.0, 50.0)]);
        let plan = run_simpler(&sheet);
        assert!(plan.remove.is_empty() && sheet.entities.contains_key(&old), "{plan:?}");
        assert!(plan.unchanged.iter().any(|(_, why)| why == MORE_BENDS_REASON), "{plan:?}");
    }

    /// Only the selected net is rerouted, even when nets without a name get new automatic names on the way.
    /// 選んだネットだけを引き直す。名前の無いネットの自動の名前が途中で入れ替わっても、ほかのネットは変えない。
    #[test]
    fn only_the_selected_net_is_rerouted() {
        // 自動の名前は配線のidで決まり、新しい配線のidは毎回変わるので、何回か試す
        for _ in 0..16 {
            let (mut sheet, a) = two_resistors_with_loop();
            place(&mut sheet, "box2", (50.0, 150.0), "R3");
            place(&mut sheet, "box2", (100.0, 170.0), "R4");
            let b = old_wire(&mut sheet, &[(60.0, 150.0), (60.0, 130.0), (75.0, 130.0), (75.0, 170.0), (90.0, 170.0)]);
            let name = net_of_pin(&sheet, "R1", "2").name;
            for keep_simpler in [false, true] {
                let options = RerouteOptions { nets: vec![name.clone()], keep_simpler, ..Default::default() };
                let plan = plan_reroute(&sheet, &all_defs(), &options, &[]).expect("plan");
                assert_eq!(plan.remove, vec![a], "{plan:?}");
                assert_eq!(plan.rerouted, vec![name.clone()]);
                assert!(!plan.remove.contains(&b));
            }
        }
    }

    /// A wall with one gap of 2.5 mm: only a line between two grid lines passes through it.
    fn wall_with_a_narrow_gap(sheet: &mut Sheet) {
        for y in [0.0, 40.0, 80.0, 122.5, 162.5, 202.5, 242.5, 282.5] {
            place(sheet, "wall_v", (90.0, y), "");
        }
    }

    /// A wire through a part leaves the 2.5 mm grid when only a finer line gets around the part.
    /// 部品を突き抜けている配線は、2.5mmグリッドの上に通り道がないとき、細かい格子で部品を避けて引き直される。
    #[test]
    fn a_wire_through_a_part_uses_the_finer_grid_when_nothing_else_is_clean() {
        let mut sheet = new_sheet();
        place(&mut sheet, "box2", (50.0, 50.0), "R1");
        place(&mut sheet, "box2", (130.0, 50.0), "R2");
        wall_with_a_narrow_gap(&mut sheet);
        old_wire(&mut sheet, &[(60.0, 50.0), (120.0, 50.0)]);
        let plan = run_simpler(&sheet);
        assert_eq!(plan.rerouted.len(), 1, "{plan:?}");
        assert!(!any_wire_hits(&apply(&sheet, &plan), p(87.5, 20.0), p(92.5, 100.0)));
        assert_connectivity_kept(&sheet, &plan);
    }

    /// A connector whose pins are 1.25 mm apart gets all its wires, and the wires of the other parts stay on the 2.5 mm grid.
    /// ピンの間隔が1.25mmのコネクタの配線は全て引け、ほかの部品の配線は2.5mmグリッドの上に残る。
    #[test]
    fn a_dense_connector_is_wired_and_the_other_wires_stay_on_the_grid() {
        let dense = |id: &str, x: f64, dir: PinDir| {
            let pins = (0..6).map(|i| pin(&(i + 1).to_string(), x, f64::from(i) * 1.25, dir)).collect();
            let mut d = def(id, vec![rect(-5.0, -5.0, 5.0, 12.5)], pins);
            d.free_pins = true;
            d
        };
        let mut defs = all_defs();
        defs.extend([dense("dense_r", 7.5, PinDir::Right), dense("dense_l", -7.5, PinDir::Left)]);
        let mut sheet = new_sheet();
        place(&mut sheet, "dense_r", (50.0, 50.0), "J1");
        place(&mut sheet, "dense_l", (120.0, 50.0), "J2");
        for i in 0..6 {
            let y = 50.0 + f64::from(i) * 1.25;
            // 途中で1本ずつ遠回りする
            let x = 62.5 + f64::from(i) * 2.5;
            old_wire(&mut sheet, &[(57.5, y), (x, y), (x, y + 60.0), (x + 25.0, y + 60.0), (x + 25.0, y), (112.5, y)]);
        }
        place(&mut sheet, "box2", (200.0, 50.0), "R1");
        place(&mut sheet, "box2", (250.0, 70.0), "R2");
        let far = old_wire(&mut sheet, &[(210.0, 50.0), (210.0, 30.0), (225.0, 30.0), (225.0, 70.0), (240.0, 70.0)]);
        let options = RerouteOptions { keep_simpler: true, ..Default::default() };
        let plan = plan_reroute(&sheet, &defs, &options, &[]).expect("plan");
        assert!(plan.no_route_wires.is_empty(), "{:?}", plan.unchanged);
        assert!(plan.remove.contains(&far));
        for w in added_wires(&plan).iter().filter(|w| w.points[0].x > 150.0) {
            assert!(w.points.iter().all(|q| on_drawing_point(*q)), "{:?}", w.points);
        }
        let sets = |s: &Sheet| -> BTreeSet<Vec<String>> {
            let nets = extract_netlist(s, &defs);
            nets.iter().map(|n| n.pins.iter().map(|q| format!("{}:{}", q.reference, q.pin)).collect::<BTreeSet<_>>().into_iter().collect()).collect()
        };
        assert_eq!(sets(&sheet), sets(&apply(&sheet, &plan)));
    }

    /// A net that is left unchanged stays where it is and the other nets route around it without touching it.
    /// そのまま残すネットの配線は動かさず、ほかのネットはそれにつながらないように避けて引かれる。
    #[test]
    fn a_net_left_unchanged_is_avoided_by_the_other_nets() {
        let mut sheet = new_sheet();
        place(&mut sheet, "box2", (50.0, 50.0), "R1");
        place(&mut sheet, "box2", (100.0, 50.0), "R2");
        place(&mut sheet, "cap", (75.0, 20.0), "C1");
        place(&mut sheet, "cap", (75.0, 80.0), "C2");
        let red = old_wire(&mut sheet, &[(60.0, 50.0), (75.0, 50.0)]);
        old_wire(&mut sheet, &[(75.0, 50.0), (90.0, 50.0)]);
        if let Some(Entity::Wire(w)) = sheet.entities.get_mut(&red) {
            w.color = "red".into();
        }
        old_wire(&mut sheet, &[(75.0, 30.0), (75.0, 70.0)]);
        let plan = run(&sheet);
        assert_eq!(plan.unchanged.len(), 1, "{plan:?}");
        assert!(!plan.remove.contains(&red));
        assert_eq!(plan.rerouted.len(), 1, "{plan:?}");
        assert_connectivity_kept(&sheet, &plan);
    }

    // ------------------------------------------------------------------
    // レビュー対応: 引き出し線・指されている配線・設定の確認・長さ・探索の範囲
    // ------------------------------------------------------------------

    fn set_length(sheet: &mut Sheet, id: EntityId, length_m: f64, source: LengthSource) {
        if let Some(Entity::Wire(w)) = sheet.entities.get_mut(&id) {
            w.length_m = Some(length_m);
            w.length_source = source;
        }
    }

    fn is_unchanged_for(plan: &ReroutePlan, net: &str, needle: &str) -> bool {
        plan.unchanged.iter().any(|(n, r)| n == net && r.contains(needle))
    }

    /// When a pin's lead would end on a junction of a net that is not rerouted, that net stays separate: the pin's net is left as it is.
    /// ピンの引き出し線が、引き直さないネットのジャンクションの上で終わってしまうときは、2つのネットはつながらず、ピンのネットはそのまま残る。
    #[test]
    fn a_lead_never_ends_on_a_fixed_junction_of_another_net() {
        let mut sheet = new_sheet();
        place(&mut sheet, "freebox", (50.0, 50.0), "F1");
        place(&mut sheet, "box2", (100.0, 50.0), "R2");
        let pin = pin_of(&sheet, &all_defs(), "F1", "1");
        let x = p(58.75, 50.0);
        old_wire(&mut sheet, &[(pin.pos.x, pin.pos.y), (pin.pos.x, 20.0), (90.0, 20.0), (90.0, 50.0)]);
        let b1 = old_wire(&mut sheet, &[(x.x, x.y - 20.0), (x.x, x.y)]);
        old_wire(&mut sheet, &[(x.x, x.y), (x.x, x.y + 20.0)]);
        old_junction(&mut sheet, (x.x, x.y));
        let net = net_of_pin(&sheet, "F1", "1");
        let plan = run_named(&sheet, vec![net.name.clone()]);
        let after = apply(&sheet, &plan);
        assert!(!net_of_pin(&after, "F1", "1").wire_ids.contains(&b1), "nets merged: {plan:?}");
        assert!(is_unchanged_for(&plan, &net.name, "lead"), "{:?}", plan.unchanged);
    }

    /// When a pin's lead would run over a wire end of a net that is not rerouted, the pin's net is left as it is.
    /// ピンの引き出し線が、引き直さないネットの配線の端の上を通ってしまうときは、ピンのネットはそのまま残る。
    #[test]
    fn a_lead_never_touches_a_fixed_wire_of_another_net() {
        let mut sheet = new_sheet();
        place(&mut sheet, "freebox", (50.0, 50.0), "F1");
        place(&mut sheet, "box2", (100.0, 50.0), "R2");
        let pin = pin_of(&sheet, &all_defs(), "F1", "1");
        old_wire(&mut sheet, &[(pin.pos.x, pin.pos.y), (pin.pos.x, 20.0), (90.0, 20.0), (90.0, 50.0)]);
        old_wire(&mut sheet, &[(58.0, 50.0), (58.0, 80.0), (30.0, 80.0)]);
        let net = net_of_pin(&sheet, "F1", "1");
        let plan = run_named(&sheet, vec![net.name.clone()]);
        assert!(plan.rerouted.is_empty(), "{plan:?}");
        assert!(is_unchanged_for(&plan, &net.name, "lead"), "{:?}", plan.unchanged);
    }

    /// When a pin's lead touches the old wire of a net that later turns out to be unroutable (and so keeps its old wires), the pin's net is left as it is too.
    /// ピンの引き出し線が、後で経路が見つからず古い配線を残すことになったネットの配線に触れるときは、ピンのネットもそのまま残る。
    #[test]
    fn a_lead_never_touches_the_old_wire_of_a_net_that_keeps_its_wires() {
        let mut sheet = new_sheet();
        place(&mut sheet, "box2", (50.0, 50.0), "R1");
        place(&mut sheet, "box2", (130.0, 50.0), "R2");
        place(&mut sheet, "wall_h", (130.0, 35.0), "");
        place(&mut sheet, "wall_h", (130.0, 65.0), "");
        place(&mut sheet, "wall_v", (97.5, 50.0), "");
        place(&mut sheet, "wall_v", (162.5, 50.0), "");
        old_wire(&mut sheet, &[(60.0, 50.0), (120.0, 50.0)]);
        place(&mut sheet, "freedown", (75.0, 42.4), "F1");
        place(&mut sheet, "cap", (90.0, 20.0), "C1");
        let pin = pin_of(&sheet, &all_defs(), "F1", "1");
        old_wire(&mut sheet, &[(pin.pos.x, pin.pos.y), (90.0, 30.0)]);
        let net = net_of_pin(&sheet, "F1", "1");
        let plan = run(&sheet);
        assert!(plan.rerouted.is_empty(), "{plan:?}");
        assert!(is_unchanged_for(&plan, &net.name, "lead"), "{:?}", plan.unchanged);
        assert_connectivity_kept(&sheet, &plan);
    }

    /// When the leads of two nets would end on the same grid point, only the first net is rerouted and the second keeps its old wires, so the nets stay apart.
    /// 2つのネットの引き出し線が同じ格子点で終わってしまうときは、先のネットだけを引き直し、後のネットは古い配線を残すので、ネットはつながらない。
    #[test]
    fn two_leads_never_end_on_the_same_grid_point() {
        let mut sheet = new_sheet();
        place(&mut sheet, "freebox", (50.0, 50.0), "F1");
        place(&mut sheet, "freeleft", (67.5, 50.0), "F2");
        place(&mut sheet, "cap", (40.0, 20.0), "C1");
        place(&mut sheet, "cap", (80.0, 80.0), "C2");
        let (a, b) = (pin_of(&sheet, &all_defs(), "F1", "1").pos, pin_of(&sheet, &all_defs(), "F2", "1").pos);
        old_wire(&mut sheet, &[(a.x, a.y), (40.0, 30.0)]);
        old_wire(&mut sheet, &[(b.x, b.y), (80.0, 70.0)]);
        let plan = run(&sheet);
        assert_eq!(plan.rerouted.len(), 1, "{plan:?}");
        assert!(plan.unchanged.iter().any(|(_, r)| r.contains("lead")), "{:?}", plan.unchanged);
        assert_connectivity_kept(&sheet, &plan);
    }

    /// A net label's lead does not run through the label's own text, whether the label is plain or drawn as a tag pointing left or right.
    /// ネットラベルの引き出し線は、文字だけのラベルでも左向き・右向きのタグのラベルでも、そのラベル自身の文字の中を通らない。
    #[test]
    fn a_label_lead_does_not_run_through_its_own_text() {
        for tag in [None, Some("left"), Some("right")] {
            let mut sheet = new_sheet();
            let id = old_label(&mut sheet, (80.0, 35.0), "SIGNAL");
            if let (Some(t), Some(Entity::NetLabel(l))) = (tag, sheet.entities.get_mut(&id)) {
                l.attrs.insert(madake_base::net_tag::TAG_ATTR.into(), t.into());
            }
            let defs = all_defs();
            let grid = RouteGrid::build(&sheet, &defs, &RouteOptions::default());
            let lead = make_lead(&grid, p(80.0, 35.0), None).expect("lead");
            let boxes = madake_base::tidy::text_boxes(&sheet, &defs);
            let text = boxes.iter().find(|b| b.text == "SIGNAL").expect("label text box");
            for w in lead.points.windows(2) {
                assert!(!hits(w[0], w[1], text.rect.min, text.rect.max), "tag {tag:?}: {:?} runs through {:?}", lead.points, text.rect);
            }
        }
    }

    fn run_wires(sheet: &Sheet, wires: Vec<EntityId>) -> ReroutePlan {
        let opts = RerouteOptions { wires, ..Default::default() };
        plan_reroute(sheet, &all_defs(), &opts, &[]).expect("default options are valid")
    }

    fn wire_ids(sheet: &Sheet) -> Vec<EntityId> {
        let mut ids: Vec<EntityId> = sheet.entities.iter().filter_map(|(id, e)| matches!(e, Entity::Wire(_)).then_some(*id)).collect();
        ids.sort();
        ids
    }

    /// When wires are selected, only the group of connected wires that holds them is rerouted.
    /// 配線を指定すると、その配線とつながっている配線のまとまりだけを引き直す。
    #[test]
    fn only_the_selected_wires_group_is_rerouted() {
        let sheet = crossing_pair();
        let nets = extract_netlist(&sheet, &all_defs());
        let chosen = nets[0].wire_ids[0];
        let plan = run_wires(&sheet, vec![chosen]);
        assert_eq!(plan.rerouted, vec![nets[0].name.clone()]);
        assert!(plan.remove.contains(&chosen));
        assert!(!plan.remove.contains(&nets[1].wire_ids[0]));
        assert_eq!(plan.target_wires, nets[0].wire_ids.len());
        assert_connectivity_kept(&sheet, &plan);
    }

    /// Selecting wires that are not on the sheet changes nothing and counts no wire.
    /// シートに無い配線を指定しても何も変わらず、対象の本数は0になる。
    #[test]
    fn selecting_an_unknown_wire_changes_nothing() {
        let sheet = crossing_pair();
        let plan = run_wires(&sheet, vec![Uuid::new_v4()]);
        assert!(plan.remove.is_empty() && plan.add.is_empty(), "{plan:?}");
        assert_eq!((plan.target_wires, plan.changed_wires), (0, 0));
    }

    /// A wire that cannot be routed is counted as a wire with no route and is kept.
    /// 経路が見つからない配線は、経路が無い配線として数え、元のまま残す。
    #[test]
    fn a_wire_without_a_route_is_counted() {
        let mut sheet = new_sheet();
        place(&mut sheet, "box2", (50.0, 50.0), "R1");
        place(&mut sheet, "box2", (130.0, 50.0), "R2");
        place(&mut sheet, "wall_h", (130.0, 35.0), "");
        place(&mut sheet, "wall_h", (130.0, 65.0), "");
        place(&mut sheet, "wall_v", (97.5, 50.0), "");
        place(&mut sheet, "wall_v", (162.5, 50.0), "");
        old_wire(&mut sheet, &[(60.0, 50.0), (120.0, 50.0)]);
        let plan = run(&sheet);
        assert_eq!(plan.no_route_wires, wire_ids(&sheet));
        assert_eq!((plan.target_wires, plan.changed_wires), (1, 0));
    }

    /// Wires that the planner leaves alone, such as a protected one, are listed apart from wires with no route.
    /// 守る指定などで対象にしなかった配線は、経路が無い配線とは分けて数える。
    #[test]
    fn a_protected_wire_is_counted_as_kept() {
        let (sheet, old) = two_resistors_with_loop();
        let plan = plan_reroute(&sheet, &all_defs(), &RerouteOptions::default(), &[old]).expect("valid");
        assert!(plan.kept_wires.contains(&old), "{plan:?}");
        assert!(plan.no_route_wires.is_empty());
        assert_eq!(plan.changed_wires, 0);
    }

    /// Rerouting a sheet that is already tidy reports no changed wire.
    /// すでに整っている配線を引き直すと、変更した配線は0本になる。
    #[test]
    fn a_second_reroute_changes_no_wire() {
        let (sheet, _) = two_resistors_with_loop();
        let first = run(&sheet);
        assert_eq!(first.changed_wires, 1, "{first:?}");
        let second = run(&apply(&sheet, &first));
        assert_eq!(second.changed_wires, 0, "{second:?}");
        assert!(second.remove.is_empty() && second.add.is_empty(), "{second:?}");
    }

    /// On a symmetric crossing, where two results are equally good, every further reroute keeps the wires with their ids.
    /// 同じ良さの経路が2通りある対称な交差でも、引き直しを繰り返して配線とそのidは変わらない。
    #[test]
    fn a_symmetric_crossing_stays_as_it_is_on_every_further_reroute() {
        // 配線のidは毎回変わるので、idの並びで結果が決まると何回かに1回は入れ替わる
        for _ in 0..8 {
            let sheet = crossing_pair();
            let once = apply(&sheet, &run(&sheet));
            let again = run(&once);
            assert_eq!((again.changed_wires, again.remove.len(), again.add.len()), (0, 0, 0), "{again:?}");
        }
    }

    /// The mirror image of a rerouted crossing is just as good, so a drawing that already has it is left alone.
    /// 引き直した交差を上下に裏返した図も同じ良さなので、すでにその形の図面は変更しない。
    #[test]
    fn an_equally_good_drawing_is_left_alone() {
        let sheet = crossing_pair();
        let mut mirrored = apply(&sheet, &run(&sheet));
        for e in mirrored.entities.values_mut() {
            if let Entity::Wire(w) = e {
                w.points.iter_mut().for_each(|q| q.y = 120.0 - q.y);
            }
        }
        let plan = run(&mirrored);
        assert_eq!((plan.target_wires, plan.changed_wires, plan.remove.len()), (2, 0, 0), "{plan:?}");
        assert!(plan.unchanged.iter().all(|(_, why)| why == SAME_ROUTE_REASON), "{plan:?}");
    }

    /// The closed room with a gap of 1 mm at the top left and at the bottom left: too narrow for a new route, but an old wire may use it.
    fn closed_room_with_old_wire(wire: &[(f64, f64)]) -> Sheet {
        let mut sheet = closed_room();
        for e in sheet.entities.values_mut() {
            match e {
                Entity::Symbol(s) if s.symbol_id == "wall_v" && s.at.x < 90.0 => s.at.y = if s.at.y < 50.0 { 36.0 } else { 64.0 },
                Entity::Wire(w) if same(w.points[0], p(90.0, 35.0)) => w.points = wire.iter().map(|q| p(q.0, q.1)).collect(),
                _ => {}
            }
        }
        sheet
    }

    /// A clean wire whose only new route would add a crossing stays where it is, and the reason says so.
    /// 部品を突き抜けていない配線は、新しい経路では交差が増えてしまうなら元のまま残し、理由を返す。
    #[test]
    fn a_wire_that_would_add_a_crossing_is_kept() {
        let around = [(90.0, 35.0), (80.0, 35.0), (80.0, 15.5), (20.0, 15.5), (20.0, 84.5), (80.0, 84.5), (80.0, 65.0), (90.0, 65.0)];
        let sheet = closed_room_with_old_wire(&around);
        let plan = run(&sheet);
        assert_eq!(madake_base::tidy::wire_crossings(&apply(&sheet, &plan)), 0);
        assert_eq!((plan.kept_wires.len(), plan.changed_wires), (1, 1), "{plan:?}");
        assert!(plan.unchanged.iter().any(|(_, why)| why == MORE_CROSSINGS_REASON), "{plan:?}");
        let again = run(&apply(&sheet, &plan));
        assert_eq!((again.changed_wires, again.remove.len()), (0, 0), "{again:?}");
    }

    /// A wire that runs through a part is rerouted around it, even if the only clean route crosses another wire.
    /// 部品を突き抜けている配線は、部品を避ける経路がほかの配線と交差するときも、引き直される。
    #[test]
    fn a_wire_through_a_part_is_rerouted_although_it_adds_a_crossing() {
        let sheet = closed_room_with_old_wire(&[(90.0, 35.0), (20.0, 35.0), (20.0, 65.0), (90.0, 65.0)]);
        assert_eq!(madake_base::tidy::wire_crossings(&sheet), 0);
        for plan in [run(&sheet), run_simpler(&sheet)] {
            let after = apply(&sheet, &plan);
            assert_eq!(madake_base::tidy::wire_crossings(&after), 1);
            assert!(!any_wire_hits(&after, p(30.0, 16.0), p(35.0, 84.0)));
            assert_connectivity_kept(&sheet, &plan);
        }
    }

    /// A net name that only one wire of a group carries stays on the new wires, and a group with two different net names is left as it is.
    /// かたまりの1本だけに付いたネットの名前は新しい配線に残し、違うネットの名前が付いたかたまりは引き直さない。
    #[test]
    fn a_net_name_on_one_wire_survives() {
        let mut sheet = new_sheet();
        place(&mut sheet, "box2", (50.0, 50.0), "R1");
        place(&mut sheet, "box2", (100.0, 70.0), "R2");
        let a = old_wire(&mut sheet, &[(60.0, 50.0), (60.0, 30.0), (75.0, 30.0)]);
        let b = old_wire(&mut sheet, &[(75.0, 30.0), (75.0, 70.0), (90.0, 70.0)]);
        let mut name = |id: EntityId, text: Option<&str>| {
            if let Some(Entity::Wire(w)) = sheet.entities.get_mut(&id) {
                w.net_name = text.map(str::to_string);
            }
            sheet.clone()
        };
        for (first, second) in [(Some("SAMPLE"), None), (None, Some("SAMPLE"))] {
            name(a, first);
            let plan = run(&name(b, second));
            assert!(!added_wires(&plan).is_empty(), "{plan:?}");
            assert!(added_wires(&plan).iter().all(|w| w.net_name.as_deref() == Some("SAMPLE")), "{plan:?}");
        }
        name(a, Some("OTHER"));
        let plan = run(&name(b, Some("SAMPLE")));
        assert_eq!((plan.remove.len(), plan.kept_wires.len()), (0, 2), "{plan:?}");
    }

    /// With no clearance around outlines, a pin that is 0.008 mm off a grid line counts as on the line, so no new wire passes close enough to join it.
    /// 外形のまわりのすき間が0でも、格子の線から0.008mmだけずれたピンは線の上にあるものとして扱い、新しい配線がそのピンにつながるほど近くを通らない。
    #[test]
    fn a_pin_a_hair_off_a_grid_line_is_still_avoided() {
        let mut sheet = new_sheet();
        // 参照記号の文字を出さない (文字の枠が真っすぐの経路を塞がないように)
        for (symbol, at, reference) in [("cap", (75.0, 20.0), "C1"), ("cap", (75.0, 80.0), "C2"), ("nudge", (67.5, 50.0), "N1")] {
            let id = place(&mut sheet, symbol, at, reference);
            if let Some(Entity::Symbol(s)) = sheet.entities.get_mut(&id) {
                s.attrs.insert(HIDE_REFERENCE_ATTR.into(), "true".into());
            }
        }
        old_wire(&mut sheet, &[(75.0, 30.0), (95.0, 30.0), (95.0, 70.0), (75.0, 70.0)]);
        // すき間0: 外形を広げないので、ピンを避けるのは格子の印だけ
        let mut opts = RerouteOptions::default();
        opts.route.clearance_mm = 0.0;
        let plan = plan_reroute(&sheet, &all_defs(), &opts, &[]).expect("valid");
        assert_eq!(plan.rerouted.len(), 1, "{plan:?}");
        let lone = pin_of(&sheet, &all_defs(), "N1", "1").pos;
        for w in added_wires(&plan) {
            assert!(!on_wire(w, &lone), "{:?} touches {lone:?}", w.points);
        }
        assert_connectivity_kept(&sheet, &plan);
    }

    /// A wire that a cable's core is assigned to (a cable drawn as a definition line) is kept, so the cable does not lose its wire.
    /// ケーブルの芯が割り当てられた配線 (定義線で描いたケーブル) は残し、ケーブルが配線を失わない。
    #[test]
    fn a_wire_assigned_to_a_cable_core_is_kept() {
        let (mut sheet, old) = two_resistors_with_loop();
        let id = Uuid::new_v4();
        sheet.entities.insert(
            id,
            Entity::Cable(Cable {
                id,
                reference: "W1".into(),
                part_no: String::new(),
                core_count: 1,
                sq: 0.0,
                points: vec![p(70.0, 100.0), p(80.0, 100.0)],
                cores: vec![CableCore { core: "1".into(), wire: Some(old), ..Default::default() }],
                shield: None,
                length_m: None,
                run: vec![],
                device: None,
            }),
        );
        let plan = run(&sheet);
        assert!(!plan.remove.contains(&old), "{plan:?}");
        assert!(plan.unchanged.iter().any(|(_, r)| r.contains("points at")), "{:?}", plan.unchanged);
    }

    /// A wire that a note's leader points at is kept, so the leader keeps its target.
    /// 注記の引き出し線が指している配線は残し、引き出し線が行き先を失わない。
    #[test]
    fn a_wire_that_a_note_leader_points_at_is_kept() {
        let (mut sheet, old) = two_resistors_with_loop();
        let id = Uuid::new_v4();
        sheet.entities.insert(
            id,
            Entity::Text(TextEntity {
                id,
                at: p(150.0, 120.0),
                text: "SEE".into(),
                height: 3.5,
                rotation: 0,
                anchor: TextAnchor::Start,
                color: None,
                bold: false,
                leader_to: Some(old),
                spacing: None,
                stretch: None,
            }),
        );
        let plan = run(&sheet);
        assert!(!plan.remove.contains(&old), "{plan:?}");
        assert!(plan.unchanged.iter().any(|(_, r)| r.contains("points at")), "{:?}", plan.unchanged);
    }

    /// A wire named in the extra protected ids (for example one linked to a FreeCAD object) is kept.
    /// 外から守るよう渡された配線 (FreeCADのオブジェクトと対応付けた配線など) は残す。
    #[test]
    fn a_wire_in_the_protected_ids_is_kept() {
        let (sheet, old) = two_resistors_with_loop();
        let plan = plan_reroute(&sheet, &all_defs(), &RerouteOptions::default(), &[old]).expect("valid");
        assert!(!plan.remove.contains(&old), "{plan:?}");
        assert!(plan.add.is_empty(), "{plan:?}");
        assert!(plan.unchanged.iter().any(|(_, r)| r.contains("points at")), "{:?}", plan.unchanged);
    }

    /// A grid spacing of zero is refused with an error instead of crashing.
    /// 格子の間隔が0のときは、落ちずにエラーで断る。
    #[test]
    fn a_zero_grid_is_refused() {
        let (sheet, _) = two_resistors_with_loop();
        let mut opts = RerouteOptions::default();
        opts.route.grid_mm = 0.0;
        let err = plan_reroute(&sheet, &all_defs(), &opts, &[]).expect_err("refused");
        assert!(err.contains("grid_mm"), "{err}");
    }

    /// A negative cost is refused with an error that names the setting.
    /// 費用が負のときは、その設定の名前を挙げてエラーで断る。
    #[test]
    fn a_negative_cost_is_refused() {
        let (sheet, _) = two_resistors_with_loop();
        let mut opts = RerouteOptions::default();
        opts.route.bend_cost = -1.0;
        let err = plan_reroute(&sheet, &all_defs(), &opts, &[]).expect_err("refused");
        assert!(err.contains("bend_cost"), "{err}");
    }

    /// A three-terminal net whose old wires carry lengths from the same source puts the sum of those lengths on the longest new wire.
    /// 古い配線の長さの出所がそろっている3端子のネットは、長さの合計を一番長い新しい配線に持たせる。
    #[test]
    fn the_sum_of_the_old_lengths_goes_on_the_longest_new_wire() {
        let mut sheet = new_sheet();
        place(&mut sheet, "box2", (50.0, 50.0), "R1");
        place(&mut sheet, "box2", (100.0, 70.0), "R2");
        place(&mut sheet, "box2", (100.0, 30.0), "R3");
        let a = old_wire(&mut sheet, &[(60.0, 50.0), (62.5, 50.0), (62.5, 45.0), (70.0, 45.0), (70.0, 50.0), (75.0, 50.0)]);
        let b = old_wire(&mut sheet, &[(75.0, 50.0), (75.0, 70.0), (90.0, 70.0)]);
        old_wire(&mut sheet, &[(75.0, 50.0), (75.0, 30.0), (90.0, 30.0)]);
        set_length(&mut sheet, a, 1.25, LengthSource::Freecad);
        set_length(&mut sheet, b, 2.5, LengthSource::Freecad);
        let plan = run(&sheet);
        let wires = added_wires(&plan);
        assert!(wires.len() >= 2, "{plan:?}");
        let with_len: Vec<&&Wire> = wires.iter().filter(|w| w.length_m.is_some()).collect();
        assert_eq!(with_len.len(), 1, "{plan:?}");
        assert!((with_len[0].length_m.unwrap() - 3.75).abs() < 1e-9, "{plan:?}");
        assert_eq!(with_len[0].length_source, LengthSource::Freecad);
    }

    /// A net whose old wires carry lengths from different sources (typed in and measured in FreeCAD) is left as it is, with the reason.
    /// 古い配線の長さの出所がまちまち (手入力とFreeCADの計測) なネットは、理由を付けてそのまま残す。
    #[test]
    fn a_net_with_lengths_from_different_sources_is_left_unchanged() {
        let mut sheet = new_sheet();
        place(&mut sheet, "box2", (50.0, 50.0), "R1");
        place(&mut sheet, "box2", (100.0, 70.0), "R2");
        place(&mut sheet, "box2", (100.0, 30.0), "R3");
        let a = old_wire(&mut sheet, &[(60.0, 50.0), (75.0, 50.0)]);
        let b = old_wire(&mut sheet, &[(75.0, 50.0), (75.0, 70.0), (90.0, 70.0)]);
        old_wire(&mut sheet, &[(75.0, 50.0), (75.0, 30.0), (90.0, 30.0)]);
        set_length(&mut sheet, a, 1.25, LengthSource::Manual);
        set_length(&mut sheet, b, 2.5, LengthSource::Freecad);
        let plan = run(&sheet);
        assert!(plan.remove.is_empty() && plan.add.is_empty(), "{plan:?}");
        assert!(plan.unchanged.iter().any(|(_, r)| r.contains("length")), "{:?}", plan.unchanged);
    }

    /// A large A0 sheet where many nets are walled in and cannot be routed still finishes quickly, and every such net keeps its wires.
    /// 多くのネットが壁に囲まれて経路が見つからない大きなA0の図面でも、すぐに終わり、そのネットは全て古い配線を残す。
    #[test]
    fn a_large_sheet_with_many_unroutable_nets_finishes_quickly() {
        let mut sheet = Sheet::new("t", PaperSize::A0, Orientation::Landscape);
        let mut k = 0;
        for row in 0..2 {
            for col in 0..4 {
                let (ox, oy) = (100.0 + col as f64 * 250.0, 100.0 + row as f64 * 300.0);
                place(&mut sheet, "box2", (ox, oy), &format!("R{k}a"));
                place(&mut sheet, "box2", (ox + 80.0, oy), &format!("R{k}b"));
                k += 1;
                place(&mut sheet, "wall_h", (ox, oy - 15.0), "");
                place(&mut sheet, "wall_h", (ox, oy + 15.0), "");
                place(&mut sheet, "wall_v", (ox - 32.5, oy), "");
                place(&mut sheet, "wall_v", (ox + 32.5, oy), "");
                old_wire(&mut sheet, &[(ox + 10.0, oy), (ox + 70.0, oy)]);
            }
        }
        let t = std::time::Instant::now();
        let plan = run(&sheet);
        let elapsed = t.elapsed();
        eprintln!("A0, 8 walled-in nets: {elapsed:?}");
        assert!(elapsed < std::time::Duration::from_secs(10), "{elapsed:?}");
        assert!(plan.add.is_empty(), "{plan:?}");
        assert_eq!(plan.unchanged.iter().filter(|(_, r)| r.contains("no route")).count(), 8, "{:?}", plan.unchanged);
    }

    /// For many generated sheets with off-grid pins, net labels and nets that are not selected, the reroute keeps every net's pin group and every label stays on a wire.
    /// 格子の外のピン・ネットラベル・選ばれていないネットを含む多数の生成した図面で、引き直した後もネットのピンのまとまりは元と同じで、ラベルは配線の上に残る。
    #[test]
    fn generated_sheets_with_off_grid_pins_labels_and_fixed_nets_keep_the_same_pin_groups() {
        let kinds = ["box2", "cap", "freebox", "freeleft", "freedown"];
        let (mut rerouted, mut fixed, mut label_count) = (0, 0, 0);
        for seed in 1..=30u64 {
            let mut state = seed * 104_729;
            let mut sheet = new_sheet();
            for row in 0..3 {
                for col in 0..4 {
                    let at = (50.0 + col as f64 * 55.0, 50.0 + row as f64 * 45.0);
                    place(&mut sheet, kinds[lcg(&mut state) % kinds.len()], at, &format!("P{}", row * 4 + col + 1));
                }
            }
            let pins: Vec<Point> = pin_points(&sheet, &all_defs()).into_iter().map(|q| q.pos).collect();
            let mut labels: Vec<Point> = Vec::new();
            for _ in 0..(3 + lcg(&mut state) % 6) {
                let (a, b) = (pins[lcg(&mut state) % pins.len()], pins[lcg(&mut state) % pins.len()]);
                if same(a, b) {
                    continue;
                }
                old_wire(&mut sheet, &[(a.x, a.y), (b.x, b.y)]);
                if lcg(&mut state) % 3 == 0 {
                    let mid = p((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
                    old_label(&mut sheet, (mid.x, mid.y), ["SA", "SB"][lcg(&mut state) % 2]);
                    labels.push(mid);
                }
            }
            let names: Vec<String> = extract_netlist(&sheet, &all_defs())
                .into_iter()
                .filter(|n| !n.wire_ids.is_empty())
                .map(|n| n.name)
                .filter(|_| lcg(&mut state) % 3 != 0)
                .collect();
            let plan = run_named(&sheet, names);
            rerouted += plan.rerouted.len();
            fixed += plan.unchanged.iter().filter(|(_, r)| r == "not selected").count();
            label_count += labels.len();
            assert_connectivity_kept(&sheet, &plan);
            let after = apply(&sheet, &plan);
            for at in &labels {
                assert!(madake_base::netlist::label_is_attached(&after, &all_defs(), at), "seed {seed}: label at {at:?} is off its wire");
            }
            for w in added_wires(&plan) {
                assert!(orthogonal(&w.points), "seed {seed}: {:?}", w.points);
            }
            assert!(max_branches(&plan) <= 3, "seed {seed}");
        }
        // 生成した図面が、引き直し・選ばれていないネット・ラベルを実際に含んでいること
        eprintln!("rerouted {rerouted}, not selected {fixed}, labels {label_count}");
        assert!(rerouted > 0 && fixed > 0 && label_count > 0, "rerouted {rerouted}, not selected {fixed}, labels {label_count}");
    }

    /// Collecting the wires of a sheet sorts two simple clusters into routable units and keeps none.
    /// シートの配線を集めると、単純な2つのかたまりは引き直せる単位になり、残すものは無い。
    #[test]
    fn collecting_finds_simple_clusters_as_units() {
        let mut sheet = new_sheet();
        place(&mut sheet, "box2", (50.0, 50.0), "A1");
        place(&mut sheet, "box2", (100.0, 50.0), "A2");
        place(&mut sheet, "box2", (50.0, 100.0), "A3");
        place(&mut sheet, "box2", (100.0, 100.0), "A4");
        old_wire(&mut sheet, &[(60.0, 50.0), (90.0, 50.0)]);
        old_wire(&mut sheet, &[(60.0, 100.0), (90.0, 100.0)]);
        let c = collect_route_units(&sheet, &defs(), &RerouteOptions::default(), &[]);
        assert_eq!(c.units.len(), 2);
        assert!(c.kept.is_empty());
        assert!(c.fixed_wires.is_empty());
    }

    /// A cluster with a free end is kept, and the kept record lists its wire and the reason.
    /// 端が浮いたかたまりは残され、残した記録にその配線と理由が入る。
    #[test]
    fn collecting_records_a_free_end_cluster() {
        let mut sheet = new_sheet();
        place(&mut sheet, "box2", (50.0, 50.0), "A1");
        let w = old_wire(&mut sheet, &[(60.0, 50.0), (80.0, 50.0)]);
        let c = collect_route_units(&sheet, &defs(), &RerouteOptions::default(), &[]);
        assert!(c.units.is_empty());
        assert_eq!(c.kept.len(), 1);
        assert_eq!(c.kept[0].wires, vec![w]);
        assert_eq!(c.kept[0].reason, KeepReason::FreeEnd);
        assert_eq!(c.kept[0].terms.len(), 1);
    }
}

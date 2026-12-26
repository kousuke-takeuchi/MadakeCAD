//! 接続の表 (接続モデルの段階2): 端子から端子への接続 (From-To) を図面から導く。
//!
//! 保存はしない。図面から毎回作る純粋な関数で、電線リスト・端子台チャート・PLC I/Oレポート・
//! 盤内配線図はすべてこの表を読む (帳票ごとの端の調べ方は持たない)。
//!
//! - 端子 (端点) は、シンボルのピンの接続点1つ。端子台の端子のように接続点が左右2つあれば、
//!   左右は別の端点で、表はそこを通り抜けてつながない。端点の名前は [`terminal_key`] だけが決める。
//! - 端子どうしは、描いた配線 (端点の一致、接続点)、ネットラベルと接地・電源の印 (シートをまたぐ)、
//!   ケーブルの芯でまとまりになる。判定はネットリストと同じ [`on_wire`] と [`same_point`]。
//! - n端子のまとまりは接続n-1件。順序は、読み順で最初の端子から描いた配線をたどる順
//!   (分かれ道はまっすぐ進む側が先)。新しく着いた端子は、直前に着いた端子へ戻る道で最初に出会う
//!   端子とつなぐ。
//! - 渡り ([`Conductor::Jumper`]) と重ねた端子 ([`Conductor::Direct`]) は、配線ではない接続。
//! - どの接続にも載らない配線と芯は [`ConnectionTable::open`] に残る (黙って落とさない)。

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::conn::{end_ref, instance_pin_label};
use crate::device::DeviceId;
use crate::diagnostic::{Diagnostic, Severity};
use crate::geometry::Point;
use crate::model::{Cable, CoreEnd, Entity, EntityId, Harness, Project, RunEnd, Sheet, SheetId, SymbolInstance, Wire};
use crate::natural::natural_cmp;
use crate::netlist::{
    pin_positions, same_point, segment_distance, terminal_jumper_links, transform_local, CONNECT_EPS,
};
use crate::symbol::{sheet_symbol_defs, DefIndex, SymbolDef};

/// 検証: 1つの接続の道にある配線の線色・線径・品番が食い違っている。
pub const CONN_ATTRIBUTE_CONFLICT: &str = "conn.attribute_conflict";

/// 接続を作る導体の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Conductor {
    /// 配線 (描いた配線が無く、ラベルや印だけでつながるものも含む)。
    Wire,
    /// ケーブルの芯 (分岐の配線を含む)。
    Core,
    /// 端子台の渡り。
    Jumper,
    /// 端子どうしを直接重ねた接続。
    Direct,
}

/// 端点の名前。同じ名前の端点は同じ端子。
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EndKey {
    /// 機器。参照記号の無い図面では参照記号、それも無ければシンボルごと。
    device: (Option<DeviceId>, String, Option<EntityId>),
    function: Option<String>,
    terminal: String,
    contact: Option<String>,
    /// 接続点が2つある端子の、左 (同じなら上) から何番目か。
    side: Option<u8>,
}

/// 端子の名前を決める唯一の場所 (機器モデルの段階3はここだけを置き換える)。
///
/// リレーのコイルと接点は、同じ参照記号・同じピン番号でも別のねじなので、シンボルごとに別の端子にする。
fn terminal_key(s: &SymbolInstance, raw_pin: &str, side: Option<u8>, contact: Option<&str>) -> EndKey {
    let reference = s.reference.trim();
    let device = if crate::relay_xref::relay_role(&s.symbol_id).is_some() || (s.device.is_none() && reference.is_empty()) {
        (None, String::new(), Some(s.id))
    } else if s.device.is_some() {
        (s.device, String::new(), None)
    } else {
        (None, reference.to_string(), None)
    };
    EndKey {
        device,
        function: s.function.clone(),
        terminal: instance_pin_label(s, raw_pin),
        contact: contact.map(str::to_string),
        side,
    }
}

/// 端点。
#[derive(Debug, Clone)]
pub struct End {
    pub key: EndKey,
    /// 帳票に書く表記 (`参照記号:端子`)。
    pub text: String,
    pub reference: String,
    /// 読み順で最初に描いた場所のシート (表を作ったシートの並びの番号)、シンボル、ピン番号、位置。
    pub sheet: usize,
    pub entity: EntityId,
    pub pin: String,
    pub pos: Point,
    /// 別の端子が直接重なっている。
    pub stacked: bool,
}

/// 接続1件の道にある電線の仕様。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WireData {
    /// 線色 (空を除き、重複なし、道の順)。芯の接続は芯の色。
    pub colors: Vec<String>,
    pub sqs: Vec<f64>,
    /// 配線・ケーブルに書かれた品番。
    pub part_nos: Vec<String>,
    /// 長さ。芯はケーブルの長さ。配線は、道が描いた配線1本まるごとのときだけ。
    pub length_m: Option<f64>,
    pub numbers: Vec<String>,
    /// まとまりのネット名 (ラベル・印)。無ければ空。
    pub net_name: String,
    pub harnesses: Vec<String>,
    /// `W45/D-` の形のケーブル芯。
    pub cores: Vec<String>,
    /// 道にある描いた配線 (シートid, 配線id)。
    pub wires: Vec<(SheetId, EntityId)>,
    /// 道がある一番前のシート (表を作ったシートの並びの番号)。
    pub sheet: usize,
}

impl WireData {
    /// 道の途中で線色・線径・品番が食い違っている。
    pub fn conflict(&self) -> bool {
        self.colors.len() > 1 || self.sqs.len() > 1 || self.part_nos.len() > 1
    }
}

/// 接続1件。
#[derive(Debug, Clone)]
pub struct Connection {
    /// [`ConnectionTable::ends`] の番号。表記の順で先が From。
    pub ends: [usize; 2],
    pub conductor: Conductor,
    pub data: WireData,
    /// 端ごとの、その端から出ていく配線の反対側の点 (端子台チャートのページ順が使う)。
    far: [Vec<(usize, Point)>; 2],
    /// 端ごとの、その端に直接着く配線 (芯が直接着く端は None)。
    lead: [Option<EntityId>; 2],
}

/// どの接続にも載らない配線 (描いた配線1本ごと) か芯 (1本ごと)。
#[derive(Debug, Clone)]
pub struct Open {
    /// つながっている先の端点。
    pub ends: Vec<usize>,
    /// この配線・芯が直接着いている端点。
    touching: Vec<usize>,
    /// 描いた配線の端の点 (端子台チャートのページ順が使う)。
    far: Vec<(usize, Point)>,
    /// まとまりに付いているラベル・印の名前。
    pub names: Vec<String>,
    pub conductor: Conductor,
    pub data: WireData,
    /// すでにつながっている所どうしを結ぶ、余分な道 (輪や二重の配線)。
    pub redundant: bool,
}

/// 端子1つから見た接続1件。
#[derive(Debug, Clone, PartialEq)]
pub struct PinConnection {
    /// この端子に直接着く図面の配線のid。端子に直接着くケーブルの芯と、重なった他のピンは None。
    pub wire_id: Option<EntityId>,
    /// 線番。無ければ空。
    pub wire_no: String,
    /// 反対側にあるもの (`参照記号:端子` かラベル名)。
    pub dests: Vec<String>,
    /// 反対側の配線の端の位置 (この端子と同じシートのもの)。
    pub far_points: Vec<Point>,
    /// 線色 (食い違うときは " / " で並べる)。
    pub color: String,
    /// 線径 (食い違うときは最初のもの)。
    pub sq: f64,
    /// 線径の表記 (食い違うときは " / " で並べる。無ければ空)。
    pub sq_text: String,
    pub part_no: String,
    pub harness: String,
    pub cable_core: String,
}

/// 図面に描いた端子の接続点 → 端点。
#[derive(Debug, Clone)]
struct Instance {
    end: usize,
    at: Point,
}

/// 接続の表。
#[derive(Debug, Clone, Default)]
pub struct ConnectionTable {
    pub ends: Vec<End>,
    pub connections: Vec<Connection>,
    pub open: Vec<Open>,
    /// 表を作ったシート。
    pub sheets: Vec<SheetId>,
    instances: HashMap<(EntityId, String), Vec<Instance>>,
    /// 端点ごとの、接続と未接続の番号。
    by_end: Vec<Vec<usize>>,
    open_by_end: Vec<Vec<usize>>,
}

/// 数値の表記 (小数第2位まで、末尾の0は書かない。0以下は空)。
fn sq_text(sq: f64) -> String {
    crate::reports::fmt_num(sq)
}

/// 空と重複を除いて足す。
fn push_unique<T: PartialEq>(list: &mut Vec<T>, value: T) {
    if !list.contains(&value) {
        list.push(value);
    }
}

impl ConnectionTable {
    /// シート上のシンボル`entity`の端子`raw_pin`に繋がるもの。`at`を指定すると、その接続点のぶんだけ。
    /// 並びは、配線、直接着くケーブルの芯 (ケーブル名、芯の順)、重なった端子 (表記順)。渡りは含まない。
    pub fn at(&self, entity: EntityId, raw_pin: &str, at: Option<&Point>) -> Vec<PinConnection> {
        let Some(instances) = self.instances.get(&(entity, raw_pin.to_string())) else { return Vec::new() };
        let ends: BTreeSet<usize> =
            instances.iter().filter(|i| at.is_none_or(|p| same_point(p, &i.at))).map(|i| i.end).collect();
        let mut out: Vec<((u8, String, String), PinConnection)> = Vec::new();
        for &me in &ends {
            let sheet = self.ends[me].sheet;
            for c in self.by_end[me].iter().map(|&i| &self.connections[i]).filter(|c| c.conductor != Conductor::Jumper) {
                for side in 0..2 {
                    if c.ends[side] != me {
                        continue;
                    }
                    let other = &self.ends[c.ends[1 - side]];
                    // 同じ端子を2回描いたものは自分自身なので、接続先にしない
                    if c.conductor == Conductor::Direct && other.text == self.ends[me].text {
                        continue;
                    }
                    let far = c.far[side].iter().filter(|(s, _)| *s == sheet).map(|p| p.1).collect();
                    // 端子の左右を結ぶだけの配線には、接続先が無い
                    let own = other.entity == self.ends[me].entity && other.pin == self.ends[me].pin;
                    let dest = if own { String::new() } else { other.text.clone() };
                    out.push(pin_connection(&c.data, c.conductor, c.lead[side], dest, far));
                }
            }
            for o in self.open_by_end[me].iter().map(|&i| &self.open[i]) {
                let far: Vec<Point> = o
                    .far
                    .iter()
                    .filter(|(s, p)| *s == sheet && !instances.iter().any(|i| i.end == me && same_point(p, &i.at)))
                    .map(|p| p.1)
                    .collect();
                let mut dests: Vec<String> = o.names.clone();
                dests.dedup();
                dests.extend(o.ends.iter().filter(|&&e| e != me).map(|&e| self.ends[e].text.clone()));
                if dests.is_empty() {
                    dests.push(String::new());
                }
                for dest in dests {
                    let lead = o.data.wires.first().map(|w| w.1);
                    out.push(pin_connection(&o.data, o.conductor, lead, dest, far.clone()));
                }
            }
        }
        out.sort_by(|a, b| {
            a.0 .0.cmp(&b.0 .0).then_with(|| natural_cmp(&a.0 .1, &b.0 .1)).then_with(|| natural_cmp(&a.0 .2, &b.0 .2))
        });
        out.into_iter().map(|(_, c)| c).collect()
    }
}

/// [`ConnectionTable::at`] の1件と、その並びの鍵。
fn pin_connection(
    data: &WireData,
    conductor: Conductor,
    lead: Option<EntityId>,
    dest: String,
    far_points: Vec<Point>,
) -> ((u8, String, String), PinConnection) {
    let core = data.cores.join(", ");
    let key = match conductor {
        Conductor::Direct => (2, dest.clone(), String::new()),
        _ => match lead {
            Some(w) => (0, w.to_string(), dest.clone()),
            None => (1, core.clone(), dest.clone()),
        },
    };
    let c = PinConnection {
        wire_id: lead,
        wire_no: data.numbers.join("/"),
        dests: if dest.is_empty() { Vec::new() } else { vec![dest] },
        far_points,
        color: data.colors.join(" / "),
        sq: data.sqs.first().copied().unwrap_or(0.0),
        sq_text: data.sqs.iter().map(|s| sq_text(*s)).collect::<Vec<_>>().join(" / "),
        part_no: data.part_nos.join(" / "),
        harness: data.harnesses.join(", "),
        cable_core: core,
    };
    (key, c)
}

/// 線分を升目に入れ、点の近くの配線だけを調べる索引。
struct SegmentIndex {
    cells: HashMap<(i64, i64), Vec<(u32, u32)>>,
}

const CELL_MM: f64 = 10.0;

fn cell(v: f64) -> i64 {
    (v / CELL_MM).floor() as i64
}

impl SegmentIndex {
    fn new(wires: &[&Wire]) -> Self {
        let mut cells: HashMap<(i64, i64), Vec<(u32, u32)>> = HashMap::new();
        for (w, wire) in wires.iter().enumerate() {
            for (s, seg) in wire.points.windows(2).enumerate() {
                let xs = (cell(seg[0].x.min(seg[1].x) - CONNECT_EPS), cell(seg[0].x.max(seg[1].x) + CONNECT_EPS));
                let ys = (cell(seg[0].y.min(seg[1].y) - CONNECT_EPS), cell(seg[0].y.max(seg[1].y) + CONNECT_EPS));
                for x in xs.0..=xs.1 {
                    for y in ys.0..=ys.1 {
                        cells.entry((x, y)).or_default().push((w as u32, s as u32));
                    }
                }
            }
        }
        Self { cells }
    }

    /// 点`p`が載っている (配線, 線分)。配線ごとに1つ。判定は [`crate::netlist::on_wire`] と同じ。
    fn at(&self, wires: &[&Wire], p: &Point) -> Vec<(usize, usize)> {
        let mut out: Vec<(usize, usize)> = Vec::new();
        for &(w, s) in self.cells.get(&(cell(p.x), cell(p.y))).into_iter().flatten() {
            let (w, s) = (w as usize, s as usize);
            let points = &wires[w].points;
            if segment_distance(p, &points[s], &points[s + 1]) < CONNECT_EPS && out.last().is_none_or(|l| l.0 != w) {
                out.push((w, s));
            }
        }
        out
    }
}

/// 同じ位置 ([`same_point`]) の点を1つの節にする索引。
#[derive(Default)]
struct PointIndex {
    cells: HashMap<(i64, i64), Vec<(Point, usize)>>,
}

impl PointIndex {
    fn find(&self, p: &Point) -> Option<usize> {
        let (x, y) = (cell(p.x), cell(p.y));
        (x - 1..=x + 1)
            .flat_map(|x| (y - 1..=y + 1).map(move |y| (x, y)))
            .filter_map(|k| self.cells.get(&k))
            .flatten()
            .find(|(q, _)| same_point(p, q))
            .map(|(_, n)| *n)
    }

    fn insert(&mut self, p: Point, node: usize) {
        self.cells.entry((cell(p.x), cell(p.y))).or_default().push((p, node));
    }
}

struct Dsu(Vec<usize>);

impl Dsu {
    fn new(n: usize) -> Self {
        Self((0..n).collect())
    }
    fn find(&mut self, mut i: usize) -> usize {
        while self.0[i] != i {
            self.0[i] = self.0[self.0[i]];
            i = self.0[i];
        }
        i
    }
    fn union(&mut self, a: usize, b: usize) {
        let (a, b) = (self.find(a), self.find(b));
        if a != b {
            self.0[a.max(b)] = a.min(b);
        }
    }
}

/// 節。位置のある点か、名前の集まる点 (シート番号は`usize::MAX`)。
struct Node {
    sheet: usize,
    pos: Point,
    /// 端子の接続点なら、[`Builder::terminals`] の番号。
    terminal: Option<usize>,
}

struct Terminal {
    node: usize,
    key: EndKey,
    text: String,
    reference: String,
    entity: EntityId,
    pin: String,
    stacked: bool,
    /// ポートの接点 (接点の節を持つピンだけ)。
    contacts: Vec<String>,
}

/// 辺が運ぶ導体。
#[derive(Debug, Clone, Copy, PartialEq)]
enum Cond {
    None,
    /// (配線の番号, この区間の長さ)
    Wire(usize, f64),
    /// 芯の番号
    Core(usize),
}

struct Edge {
    a: usize,
    b: usize,
    cond: Cond,
    /// `a` から出る向きと `b` から出る向き (配線の区間だけ)。
    dir: [Option<(f64, f64)>; 2],
    /// 電気的につながるだけで、道には使わない (端子台の左右、渡り)。
    electrical_only: bool,
}

struct WireRef<'a> {
    sheet: usize,
    wire: &'a Wire,
    length: f64,
    /// 配線が入るハーネスの名前 (無ければ空)。
    harness: String,
    /// 定義線ケーブルの芯の配線なら `W1/1`。
    core_label: Option<String>,
    /// 線色・線径・品番。区間ケーブルの分岐の配線は、空の欄を芯とケーブルから借りる
    /// ([`crate::cable::effective_wire`] と同じ)。
    color: String,
    sq: f64,
    part_no: Option<String>,
}

struct Builder<'a> {
    sheets: &'a [&'a Sheet],
    nodes: Vec<Node>,
    edges: Vec<Edge>,
    terminals: Vec<Terminal>,
    wires: Vec<WireRef<'a>>,
    cores: Vec<(usize, &'a Cable, usize)>,
    hubs: BTreeMap<String, usize>,
    jumpers: Vec<(usize, usize)>,
    /// 接地・電源の印がある節と、その名前。
    marks: BTreeSet<(usize, String)>,
    instances: HashMap<(EntityId, String), Vec<(usize, Point)>>,
}

fn direction(from: &Point, to: &Point) -> Option<(f64, f64)> {
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    let len = dx.hypot(dy);
    (len > CONNECT_EPS).then(|| (dx / len, dy / len))
}

impl<'a> Builder<'a> {
    fn node(&mut self, sheet: usize, pos: Point) -> usize {
        self.nodes.push(Node { sheet, pos, terminal: None });
        self.nodes.len() - 1
    }

    fn at(&mut self, points: &mut PointIndex, sheet: usize, pos: Point) -> usize {
        points.find(&pos).unwrap_or_else(|| {
            let n = self.node(sheet, pos);
            points.insert(pos, n);
            n
        })
    }

    fn link(&mut self, a: usize, b: usize, cond: Cond) {
        self.edges.push(Edge { a, b, cond, dir: [None, None], electrical_only: false });
    }

    fn electrical(&mut self, a: usize, b: usize) {
        self.edges.push(Edge { a, b, cond: Cond::None, dir: [None, None], electrical_only: true });
    }

    fn hub(&mut self, name: &str) -> usize {
        if let Some(&n) = self.hubs.get(name) {
            return n;
        }
        let n = self.node(usize::MAX, Point::new(0.0, 0.0));
        self.hubs.insert(name.to_string(), n);
        n
    }

    fn sheet(&mut self, si: usize, defs: &[SymbolDef]) {
        let sheet = self.sheets[si];
        let index = DefIndex::new(defs);
        let mut points = PointIndex::default();
        let mut wires: Vec<&Wire> = Vec::new();
        let mut junctions: Vec<Point> = Vec::new();
        // (位置, 名前, 接地・電源の印か)
        let mut names: Vec<(Point, String, bool)> = Vec::new();
        let mut harnesses: Vec<&Harness> = Vec::new();
        let core_labels = crate::cable::definition_core_labels(sheet);
        let mut cables: Vec<&Cable> = Vec::new();
        // (接続点, 端子の表記, シンボル, ピン番号, 側, 接点)
        let mut pins: Vec<(Point, String, &SymbolInstance, String, Option<u8>, Vec<String>)> = Vec::new();
        // ピンの接続点を定義順に (芯の`index`が数える順)
        let mut pin_points: HashMap<(EntityId, String), Vec<Point>> = HashMap::new();
        for entity in sheet.entities.values() {
            match entity {
                Entity::Wire(w) if !w.points.is_empty() => wires.push(w),
                Entity::Junction(j) => junctions.push(j.at),
                Entity::NetLabel(l) if !l.name.trim().is_empty() => names.push((l.at, l.name.trim().to_string(), false)),
                Entity::Harness(h) => harnesses.push(h),
                Entity::Cable(c) if c.is_run() => cables.push(c),
                Entity::Symbol(s) => {
                    let Some(def) = index.get(s) else { continue };
                    if let Some(name) = def.net_name() {
                        names.extend(def.pins.iter().map(|p| (transform_local(p.at, s), name.trim().to_string(), true)));
                        continue;
                    }
                    let mut own: BTreeMap<String, (Vec<Point>, Vec<String>)> = BTreeMap::new();
                    for ((no, pos), pin) in pin_positions(s, &def).into_iter().zip(&def.pins) {
                        let entry = own.entry(no.clone()).or_default();
                        pin_points.entry((s.id, no)).or_default().push(pos);
                        push_point(&mut entry.0, pos);
                        for c in &pin.contacts {
                            push_unique(&mut entry.1, c.clone());
                        }
                    }
                    for (no, (mut at, contacts)) in own {
                        at.sort_by(|a, b| side_order(a, b));
                        let sided = at.len() > 1;
                        for (i, pos) in at.into_iter().enumerate() {
                            let side = sided.then_some(i as u8);
                            let text = end_ref(sheet, s.id, &s.reference, &no, None);
                            pins.push((pos, text, s, no.clone(), side, contacts.clone()));
                        }
                    }
                }
                _ => {}
            }
        }

        // 端子。同じ位置の端子は、表記の順で先のものを位置の節にし、残りを直接つなぐ
        pins.sort_by(|a, b| natural_cmp(&a.1, &b.1).then_with(|| a.2.id.cmp(&b.2.id)).then_with(|| a.3.cmp(&b.3)));
        let mut sides: BTreeMap<(EntityId, String), Vec<usize>> = BTreeMap::new();
        for (pos, text, s, pin, side, contacts) in pins {
            let first = self.at(&mut points, si, pos);
            let node = match self.nodes[first].terminal {
                None => first,
                Some(other) => {
                    let n = self.node(si, pos);
                    self.link(first, n, Cond::None);
                    let same = self.terminals[other].entity == s.id && self.terminals[other].pin == pin;
                    if !same && self.terminals[other].text != text {
                        self.terminals[other].stacked = true;
                    }
                    n
                }
            };
            let stacked = node != first && self.terminals[self.nodes[first].terminal.unwrap_or(0)].text != text;
            let t = self.terminals.len();
            self.nodes[node].terminal = Some(t);
            self.terminals.push(Terminal {
                node,
                key: terminal_key(s, &pin, side, None),
                text,
                reference: s.reference.clone(),
                entity: s.id,
                pin: pin.clone(),
                stacked,
                contacts,
            });
            self.instances.entry((s.id, pin.clone())).or_default().push((t, pos));
            sides.entry((s.id, pin)).or_default().push(node);
        }
        // 端子台の左右は電気的にはつながる (表はそこを通り抜けない)
        for nodes in sides.values() {
            for n in &nodes[1..] {
                self.electrical(nodes[0], *n);
            }
        }
        for link in terminal_jumper_links(sheet, defs) {
            let of = |pin: &str| sides.get(&(link.entity_id, pin.to_string())).map(|n| n[0]);
            if let (Some(a), Some(b)) = (of(&link.pin_a), of(&link.pin_b)) {
                self.electrical(a, b);
                let (ta, tb) = (self.nodes[a].terminal, self.nodes[b].terminal);
                self.jumpers.extend(ta.zip(tb));
            }
        }

        // 配線の上の節: 端点と、載っている接続点・端子・ラベル
        let base = self.wires.len();
        let mut borrowed: HashMap<EntityId, (&str, f64, &str)> = HashMap::new();
        for cable in &cables {
            for core in &cable.cores {
                for end in RunEnd::BOTH {
                    if let Some(CoreEnd::Wire { wire }) = core.end(end) {
                        borrowed.entry(*wire).or_insert((core.color.as_str(), cable.sq, cable.part_no.trim()));
                    }
                }
            }
        }
        let segments = SegmentIndex::new(&wires);
        let mut on: Vec<Vec<(f64, usize, Point)>> = vec![Vec::new(); wires.len()];
        let along: Vec<Vec<f64>> = wires
            .iter()
            .map(|w| {
                let mut sum = 0.0;
                std::iter::once(0.0)
                    .chain(w.points.windows(2).map(|s| {
                        sum += s[0].distance_to(&s[1]);
                        sum
                    }))
                    .collect()
            })
            .collect();
        for (w, wire) in wires.iter().enumerate() {
            let length = *along[w].last().unwrap_or(&0.0);
            for (at, p) in [(0.0, wire.points[0]), (length, wire.points[wire.points.len() - 1])] {
                let n = self.at(&mut points, si, p);
                on[w].push((at, n, p));
            }
            let harness = crate::harness::innermost(&harnesses, wire).map(|h| h.name.clone()).unwrap_or_default();
            let (mut color, mut sq, mut part_no) = (wire.color.clone(), wire.sq, wire.part_no.clone());
            if let Some(&(core_color, core_sq, part)) = borrowed.get(&wire.id) {
                if color.trim().is_empty() {
                    color = core_color.to_string();
                }
                if sq <= 0.0 {
                    sq = core_sq;
                }
                if part_no.as_deref().is_none_or(|p| p.trim().is_empty()) && !part.is_empty() {
                    part_no = Some(part.to_string());
                }
            }
            let core_label = core_labels.get(&wire.id).cloned();
            self.wires.push(WireRef { sheet: si, wire, length, harness, core_label, color, sq, part_no });
        }
        let attach: Vec<Point> = junctions
            .iter()
            .copied()
            .chain(self.nodes.iter().filter(|n| n.sheet == si && n.terminal.is_some()).map(|n| n.pos))
            .chain(names.iter().map(|n| n.0))
            .collect();
        for p in attach {
            let hits = segments.at(&wires, &p);
            if hits.is_empty() {
                continue;
            }
            let n = self.at(&mut points, si, p);
            for (w, s) in hits {
                on[w].push((along[w][s] + wires[w].points[s].distance_to(&p), n, p));
            }
        }
        for (w, mut list) in on.into_iter().enumerate() {
            list.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            list.dedup_by_key(|e| e.1);
            for pair in list.windows(2) {
                let ((from, a, pa), (to, b, pb)) = (pair[0], pair[1]);
                // 区間の向き: 端から出る最初の線分
                let points_of = &wires[w].points;
                let next = |at: f64| (0..points_of.len()).find(|&i| along[w][i] > at + CONNECT_EPS).map(|i| points_of[i]);
                let prev = |at: f64| (0..points_of.len()).rev().find(|&i| along[w][i] < at - CONNECT_EPS).map(|i| points_of[i]);
                let da = direction(&pa, &next(from).unwrap_or(pb));
                let db = direction(&pb, &prev(to).unwrap_or(pa));
                // 同じ端子の左右を結ぶ部分は端子の中なので、配線に数えない
                let terminal = |n: usize| self.nodes[n].terminal.map(|t| (self.terminals[t].entity, self.terminals[t].pin.clone()));
                let straight = (to - from - pa.distance_to(&pb)).abs() < CONNECT_EPS;
                if straight && terminal(a).is_some_and(|t| terminal(b) == Some(t)) {
                    continue;
                }
                self.edges.push(Edge { a, b, cond: Cond::Wire(base + w, to - from), dir: [da, db], electrical_only: false });
            }
        }

        for (p, name, mark) in names {
            let n = self.at(&mut points, si, p);
            let hub = self.hub(&name);
            self.link(n, hub, Cond::None);
            if mark {
                self.marks.insert((n, name));
            }
        }

        cables.sort_by(|a, b| natural_cmp(&a.reference, &b.reference).then(a.id.cmp(&b.id)));
        for cable in cables {
            for (k, c) in cable.cores.iter().enumerate() {
                let core = self.cores.len();
                self.cores.push((si, cable, k));
                let mut ends = Vec::new();
                for end in RunEnd::BOTH {
                    let node = match c.end(end) {
                        Some(CoreEnd::Pin { part, pin, index, contact }) => {
                            let at = pin_points
                                .get(&(*part, pin.clone()))
                                .and_then(|p| p.get(index.unwrap_or(1).saturating_sub(1) as usize).or_else(|| p.first()));
                            at.and_then(|at| points.find(at)).and_then(|first| {
                                let t = self.instances.get(&(*part, pin.clone()))?.iter().find(|(_, p)| same_point(p, &self.nodes[first].pos))?.0;
                                Some(self.core_pin(sheet, t, contact.as_deref(), &c.core))
                            })
                        }
                        Some(CoreEnd::Wire { wire }) => crate::cable::breakout_point(sheet, cable, end, *wire)
                            .and_then(|p| points.find(&p)),
                        None => None,
                    };
                    ends.extend(node);
                }
                // 行き先の無い端は、宙に浮いた節にする
                while ends.len() < 2 {
                    let n = self.node(si, Point::new(0.0, 0.0));
                    ends.push(n);
                }
                self.link(ends[0], ends[1], Cond::Core(core));
            }
        }
    }

    /// 端子`t`に直接着く芯の節。ポートの接点を運ぶ芯は、接点ごとの別の端点になる。
    fn core_pin(&mut self, sheet: &Sheet, t: usize, contact: Option<&str>, core: &str) -> usize {
        let terminal = &self.terminals[t];
        let want = contact.map(str::to_string).or_else(|| {
            terminal.contacts.iter().find(|c| *c == core.trim()).cloned()
        });
        let node = terminal.node;
        let Some(want) = want else { return node };
        self.contact_node(sheet, t, &want, contact.is_some())
    }

    /// 端子`t`の接点`contact`の節 (無ければ作る)。`named`なら表記に接点を添える。
    fn contact_node(&mut self, sheet: &Sheet, t: usize, contact: &str, named: bool) -> usize {
        let terminal = &self.terminals[t];
        let mut key = terminal.key.clone();
        key.contact = Some(contact.to_string());
        if let Some(found) = self.terminals.iter().find(|x| x.entity == terminal.entity && x.key == key) {
            return found.node;
        }
        let (node, entity, pin) = (terminal.node, terminal.entity, terminal.pin.clone());
        let (reference, contacts) = (terminal.reference.clone(), terminal.contacts.clone());
        let text = end_ref(sheet, entity, &reference, &pin, named.then_some(contact));
        let n = self.node(self.nodes[node].sheet, self.nodes[node].pos);
        let new = self.terminals.len();
        self.nodes[n].terminal = Some(new);
        self.terminals.push(Terminal { node: n, key, text, reference, entity, pin: pin.clone(), stacked: false, contacts });
        let pos = self.nodes[n].pos;
        self.instances.entry((entity, pin)).or_default().push((new, pos));
        self.electrical(node, n);
        n
    }

    /// 「ポートのラベル.接点」という名前を、そのラベルのポートの接点につなぐ (ネットリストと同じ)。
    fn dotted_names(&mut self) {
        if self.terminals.iter().all(|t| t.contacts.is_empty()) {
            return;
        }
        let mut dsu = Dsu::new(self.nodes.len());
        for e in self.edges.iter().filter(|e| !e.electrical_only) {
            dsu.union(e.a, e.b);
        }
        let hubs: Vec<(String, usize)> = self.hubs.iter().map(|(n, h)| (n.clone(), *h)).collect();
        let mut ports: Vec<(usize, Point, usize, usize)> = (0..self.terminals.len())
            .filter(|&t| !self.terminals[t].contacts.is_empty())
            .map(|t| (self.nodes[self.terminals[t].node].sheet, self.nodes[self.terminals[t].node].pos, self.terminals[t].node, t))
            .collect();
        ports.sort_by(|a, b| (a.0, a.1.y, a.1.x).partial_cmp(&(b.0, b.1.y, b.1.x)).unwrap_or(std::cmp::Ordering::Equal));
        let mut done: BTreeSet<String> = BTreeSet::new();
        for (sheet, _, node, t) in ports {
            let root = dsu.find(node);
            for (name, _) in hubs.iter().filter(|(_, h)| dsu.find(*h) == root) {
                for contact in self.terminals[t].contacts.clone() {
                    let dotted = format!("{name}.{contact}");
                    let Some(&hub) = self.hubs.get(&dotted) else { continue };
                    if done.insert(dotted) {
                        let pin = self.contact_node(self.sheets[sheet], t, &contact, true);
                        self.link(pin, hub, Cond::None);
                    }
                }
            }
        }
    }
}

fn push_point(list: &mut Vec<Point>, p: Point) {
    if !list.iter().any(|q| same_point(q, &p)) {
        list.push(p);
    }
}

/// 端子の左右の接続点の順: 左 (同じなら上) が先。回転した端子台もこの見た目の順。
fn side_order(a: &Point, b: &Point) -> std::cmp::Ordering {
    if (a.x - b.x).abs() < CONNECT_EPS {
        a.y.total_cmp(&b.y)
    } else {
        a.x.total_cmp(&b.x)
    }
}

impl Builder<'_> {
    fn finish(mut self) -> ConnectionTable {
        let n = self.nodes.len();
        // 電気的なまとまり (端子台の左右と渡りを含む)
        let mut electrical = Dsu::new(n);
        for e in &self.edges {
            electrical.union(e.a, e.b);
        }
        let order = |node: &Node| (node.sheet, node.pos.y, node.pos.x);
        let cmp = |a: &Node, b: &Node| order(a).partial_cmp(&order(b)).unwrap_or(std::cmp::Ordering::Equal);
        // 同じ電気的なまとまりの同じ名前の端子は、読み順で最初の節1つにまとめる
        let mut by_key: HashMap<(usize, EndKey), Vec<usize>> = HashMap::new();
        for t in 0..self.terminals.len() {
            let root = electrical.find(self.terminals[t].node);
            by_key.entry((root, self.terminals[t].key.clone())).or_default().push(t);
        }
        let mut rep: Vec<usize> = (0..n).collect();
        let mut ends: Vec<End> = Vec::new();
        let mut end_of_terminal = vec![0usize; self.terminals.len()];
        let mut groups: Vec<Vec<usize>> = by_key.into_values().collect();
        for g in &mut groups {
            g.sort_by(|&a, &b| {
                cmp(&self.nodes[self.terminals[a].node], &self.nodes[self.terminals[b].node])
                    .then_with(|| self.terminals[a].entity.cmp(&self.terminals[b].entity))
            });
        }
        groups.sort_by(|a, b| {
            let (ta, tb) = (&self.terminals[a[0]], &self.terminals[b[0]]);
            cmp(&self.nodes[ta.node], &self.nodes[tb.node]).then_with(|| natural_cmp(&ta.text, &tb.text))
        });
        let mut end_of_node: HashMap<usize, usize> = HashMap::new();
        for g in &groups {
            let first = &self.terminals[g[0]];
            let at = &self.nodes[first.node];
            let end = ends.len();
            ends.push(End {
                key: first.key.clone(),
                text: first.text.clone(),
                reference: first.reference.clone(),
                sheet: at.sheet,
                entity: first.entity,
                pin: first.pin.clone(),
                pos: at.pos,
                stacked: g.iter().any(|&t| self.terminals[t].stacked),
            });
            end_of_node.insert(first.node, end);
            for &t in g {
                rep[self.terminals[t].node] = first.node;
                end_of_terminal[t] = end;
            }
        }
        for e in &mut self.edges {
            e.a = rep[e.a];
            e.b = rep[e.b];
        }
        // まとまりの名前
        let mut names: HashMap<usize, String> = HashMap::new();
        for (name, hub) in &self.hubs {
            names.entry(electrical.find(*hub)).or_insert_with(|| name.clone());
        }

        let mut adjacency: Vec<Vec<(usize, usize)>> = vec![Vec::new(); n];
        for (i, e) in self.edges.iter().enumerate() {
            if !e.electrical_only && e.a != e.b {
                adjacency[e.a].push((e.b, i));
                adjacency[e.b].push((e.a, i));
            }
        }

        // 端子から順に深さ優先でたどる
        let mut used = vec![false; self.edges.len()];
        let mut visited = vec![false; n];
        let mut parent: Vec<Option<(usize, usize)>> = vec![None; n];
        let mut depth = vec![0usize; n];
        // (端点の節, 端点, 道, 電気的なまとまり)
        let mut found: Vec<([usize; 2], [usize; 2], Vec<usize>, usize)> = Vec::new();
        let starts: Vec<usize> = groups.iter().map(|g| self.terminals[g[0]].node).collect();
        for start in starts {
            if visited[start] {
                continue;
            }
            let root = electrical.find(start);
            let mut last = start;
            let mut stack: Vec<(usize, Option<(usize, usize)>)> = vec![(start, None)];
            while let Some((v, from)) = stack.pop() {
                if visited[v] {
                    continue;
                }
                visited[v] = true;
                parent[v] = from;
                depth[v] = from.map_or(0, |(p, _)| depth[p] + 1);
                if v != start && end_of_node.contains_key(&v) {
                    let (to, path) = back_to_terminal(v, last, &parent, &depth, &end_of_node);
                    for &e in &path {
                        used[e] = true;
                    }
                    // 線色などは From の端から順に並べる (`path`は`v`の側から)
                    found.push(([to, v], [end_of_node[&to], end_of_node[&v]], path, root));
                    last = v;
                }
                // 次に進む先。まっすぐ進む側が先、その次は読み順
                let incoming = from.and_then(|(_, e)| {
                    let edge = &self.edges[e];
                    edge.dir[usize::from(edge.b == v)]
                });
                let mut next: Vec<(usize, usize)> = adjacency[v].iter().copied().filter(|(w, _)| !visited[*w]).collect();
                next.sort_by(|a, b| {
                    let straight = |&(_, e): &(usize, usize)| {
                        let edge = &self.edges[e];
                        let out = edge.dir[usize::from(edge.a != v)];
                        matches!((incoming, out), (Some(i), Some(o)) if i.0 * o.0 + i.1 * o.1 < -0.99)
                    };
                    straight(b)
                        .cmp(&straight(a))
                        .then_with(|| cmp(&self.nodes[a.0], &self.nodes[b.0]))
                        .then_with(|| a.1.cmp(&b.1))
                });
                stack.extend(next.into_iter().rev().map(|(w, e)| (w, Some((v, e)))));
            }
        }

        // 電線の仕様は、他の接続と共有しない区間のもの (分岐の接続は分岐した配線の仕様になる)。
        // 共有しない区間に配線も芯も無ければ、道の全部から集める
        let mut shared = vec![0usize; self.edges.len()];
        for (.., path, _) in &found {
            for &e in path {
                shared[e] += 1;
            }
        }
        let mut connections: Vec<Connection> = Vec::new();
        for (nodes, [a, b], path, root) in found {
            let mut route = path.clone();
            if ordered(a, b, &ends)[0] == a {
                route.reverse();
            }
            let own: Vec<usize> =
                route.iter().copied().filter(|&e| shared[e] == 1 && self.edges[e].cond != Cond::None).collect();
            let spec = if own.is_empty() { &route } else { &own };
            let data = self.wire_data(spec, &route, names.get(&root));
            connections.push(self.connection(nodes, [a, b], &path, data, &ends));
        }
        // 渡り
        for &(a, b) in &self.jumpers {
            let (a, b) = (end_of_terminal[a], end_of_terminal[b]);
            let data = WireData { sheet: ends[a].sheet, ..Default::default() };
            connections.push(Connection {
                ends: ordered(a, b, &ends),
                conductor: Conductor::Jumper,
                data,
                far: Default::default(),
                lead: [None, None],
            });
        }

        let open = self.open_items(&used, &adjacency, &end_of_node, &rep, &names, &mut electrical, &ends);
        let mut instances: HashMap<(EntityId, String), Vec<Instance>> = HashMap::new();
        for (key, list) in &self.instances {
            instances.insert(key.clone(), list.iter().map(|&(t, at)| Instance { end: end_of_terminal[t], at }).collect());
        }
        let mut by_end = vec![Vec::new(); ends.len()];
        for (i, c) in connections.iter().enumerate() {
            for end in c.ends.iter().take(if c.ends[0] == c.ends[1] { 1 } else { 2 }) {
                by_end[*end].push(i);
            }
        }
        let mut open_by_end = vec![Vec::new(); ends.len()];
        for (i, o) in open.iter().enumerate() {
            for end in &o.touching {
                open_by_end[*end].push(i);
            }
        }
        let sheets = self.sheets.iter().map(|s| s.id).collect();
        ConnectionTable { ends, connections, open, sheets, instances, by_end, open_by_end }
    }

    /// 端点の節 `nodes` (端点は `[a, b]`) の間の道 `path` (b の側から a の側へ並ぶ) の接続1件。
    fn connection(&self, nodes: [usize; 2], [a, b]: [usize; 2], path: &[usize], data: WireData, ends: &[End]) -> Connection {
        let lead_of = |e: Option<&usize>, at: usize| -> (Option<EntityId>, Vec<(usize, Point)>) {
            let Some(&e) = e else { return (None, Vec::new()) };
            let Cond::Wire(w, _) = self.edges[e].cond else { return (None, Vec::new()) };
            let w = &self.wires[w];
            // この端から区間の先にある配線の端
            let edge = &self.edges[e];
            let near = &self.nodes[at].pos;
            let other = &self.nodes[if edge.a == at { edge.b } else { edge.a }].pos;
            let far = [w.wire.points[0], w.wire.points[w.wire.points.len() - 1]]
                .into_iter()
                .filter(|p| !same_point(p, near))
                .min_by(|x, y| x.distance_to(other).total_cmp(&y.distance_to(other)));
            (Some(w.wire.id), far.map(|p| (w.sheet, p)).into_iter().collect())
        };
        let ordered = ordered(a, b, ends);
        let (lead_a, far_a) = lead_of(path.last(), nodes[0]);
        let (lead_b, far_b) = lead_of(path.first(), nodes[1]);
        let (lead, far) = if ordered[0] == a { ([lead_a, lead_b], [far_a, far_b]) } else { ([lead_b, lead_a], [far_b, far_a]) };
        let has_core = path.iter().any(|&e| matches!(self.edges[e].cond, Cond::Core(_)));
        let has_wire = path.iter().any(|&e| matches!(self.edges[e].cond, Cond::Wire(..)));
        let named = path.iter().any(|&e| self.nodes[self.edges[e].a].sheet == usize::MAX || self.nodes[self.edges[e].b].sheet == usize::MAX);
        let conductor = if has_core {
            Conductor::Core
        } else if has_wire || named {
            Conductor::Wire
        } else {
            Conductor::Direct
        };
        let data = if data.sheet == usize::MAX { WireData { sheet: ends[ordered[0]].sheet, ..data } } else { data };
        Connection { ends: ordered, conductor, data, far, lead }
    }

    /// 道 `path` の配線と芯を集める。線色・線径・品番は `spec` の区間のもの。
    fn wire_data(&self, spec_edges: &[usize], path: &[usize], net_name: Option<&String>) -> WireData {
        let mut out = WireData { sheet: usize::MAX, net_name: net_name.cloned().unwrap_or_default(), ..Default::default() };
        let mut wires: Vec<usize> = Vec::new();
        let mut cores: Vec<usize> = Vec::new();
        let mut covered = 0.0;
        for &e in path {
            match self.edges[e].cond {
                Cond::Wire(w, len) => {
                    push_unique(&mut wires, w);
                    covered += len;
                }
                Cond::Core(c) => push_unique(&mut cores, c),
                Cond::None => {}
            }
        }
        let text = |s: Option<&str>| s.map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
        let spec = |out: &mut WireData, color: Option<String>, sq: f64, part: Option<String>| {
            if let Some(c) = color {
                push_unique(&mut out.colors, c);
            }
            if sq > 0.0 {
                push_unique(&mut out.sqs, sq);
            }
            if let Some(p) = part {
                push_unique(&mut out.part_nos, p);
            }
        };
        let spec_wires: BTreeSet<usize> = spec_edges
            .iter()
            .filter_map(|&e| match self.edges[e].cond {
                Cond::Wire(w, _) => Some(w),
                _ => None,
            })
            .collect();
        for &c in &cores {
            let (sheet, cable, k) = self.cores[c];
            let core = &cable.cores[k];
            spec(&mut out, text(Some(&core.color)), cable.sq, text(Some(&cable.part_no)));
            push_unique(&mut out.harnesses, cable.reference.clone());
            push_unique(&mut out.cores, format!("{}/{}", cable.reference, core.core));
            out.sheet = out.sheet.min(sheet);
        }
        for &w in &wires {
            let WireRef { sheet: si, wire, ref harness, ref core_label, ref color, sq, ref part_no, .. } = self.wires[w];
            let sheet = self.sheets[si];
            out.sheet = out.sheet.min(si);
            out.wires.push((sheet.id, wire.id));
            if let Some(n) = text(wire.net.as_deref()) {
                push_unique(&mut out.numbers, n);
            }
            // 芯の接続の線色・線径・品番は芯とケーブルのもの。分岐の配線の値は、芯に無いときだけ使う
            if spec_wires.contains(&w) {
                let color = text(Some(color)).filter(|_| cores.is_empty() || out.colors.is_empty());
                let sq = if cores.is_empty() || out.sqs.is_empty() { sq } else { 0.0 };
                let part = text(part_no.as_deref()).filter(|_| cores.is_empty() || out.part_nos.is_empty());
                spec(&mut out, color, sq, part);
            }
            if cores.is_empty() {
                if !harness.is_empty() {
                    push_unique(&mut out.harnesses, harness.clone());
                }
                if let Some(label) = core_label {
                    push_unique(&mut out.cores, label.clone());
                }
            }
        }
        out.length_m = match (cores.as_slice(), wires.as_slice()) {
            ([c], _) => self.cores[*c].1.length_m,
            ([], [w]) if (covered - self.wires[*w].length).abs() < CONNECT_EPS => self.wires[*w].wire.length_m,
            _ => None,
        };
        out
    }

    /// どの接続にも載らない配線と芯を、つながっているまとまりごとに集める。
    fn open_items(
        &self,
        used: &[bool],
        adjacency: &[Vec<(usize, usize)>],
        end_of_node: &HashMap<usize, usize>,
        rep: &[usize],
        names: &HashMap<usize, String>,
        electrical: &mut Dsu,
        ends: &[End],
    ) -> Vec<Open> {
        let conductor = |e: &Edge| e.cond != Cond::None;
        let mut on_path_wires = vec![false; self.wires.len()];
        for (i, e) in self.edges.iter().enumerate() {
            if let Cond::Wire(w, _) = e.cond {
                on_path_wires[w] |= used[i];
            }
        }
        let loose: Vec<usize> = (0..self.edges.len()).filter(|&i| !used[i] && conductor(&self.edges[i])).collect();
        // 端子にも接続の道にも当たらない節を共有する区間を、1つのまとまりにする。
        // 端子や接続の道の節では区切るので、2本目の配線は1本ごとに1行になる
        let mut anchored: BTreeSet<usize> = end_of_node.keys().copied().collect();
        for (i, e) in self.edges.iter().enumerate() {
            if used[i] {
                anchored.extend([e.a, e.b]);
            }
        }
        // ラベルは、接続の道が通る名前に付いていれば、そこも道の上
        for e in self.edges.iter().filter(|e| e.cond == Cond::None && !e.electrical_only) {
            for (from, to) in [(e.a, e.b), (e.b, e.a)] {
                if anchored.contains(&from) && self.nodes[from].sheet == usize::MAX {
                    anchored.insert(to);
                }
            }
        }
        let is_core = |i: usize| matches!(self.edges[i].cond, Cond::Core(_));
        let mut dsu = Dsu::new(self.edges.len());
        let mut has_core: Vec<bool> = (0..self.edges.len()).map(is_core).collect();
        let mut at_node: HashMap<usize, usize> = HashMap::new();
        for &i in &loose {
            for node in [self.edges[i].a, self.edges[i].b] {
                if anchored.contains(&node) {
                    continue;
                }
                let first = *at_node.entry(node).or_insert(i);
                let (x, y) = (dsu.find(first), dsu.find(i));
                // 別の芯は、同じ節を通っても別の行にする
                if x != y && !(has_core[x] && has_core[y]) {
                    dsu.union(x, y);
                    let root = dsu.find(x);
                    has_core[root] = has_core[x] || has_core[y];
                }
            }
        }
        let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for &i in &loose {
            groups.entry(dsu.find(i)).or_default().push(i);
        }
        // ループにした配線のほかに端点の無い区間が残らないように、電気的なまとまりの最初の端子を引く
        let mut first_end: HashMap<usize, usize> = HashMap::new();
        for (&node, &end) in end_of_node {
            let e = first_end.entry(electrical.find(node)).or_insert(end);
            *e = (*e).min(end);
        }
        let hub_names: HashMap<usize, &String> = self.hubs.iter().map(|(n, h)| (*h, n)).collect();
        let mut node_of_end = vec![0usize; ends.len()];
        for (&node, &end) in end_of_node {
            node_of_end[end] = node;
        }
        let mut out = Vec::new();
        for mut edges in groups.into_values() {
            // 線色などは読み順に並べる
            edges.sort_by(|&a, &b| {
                let key = |i: usize| {
                    let n = &self.nodes[self.edges[i].a];
                    let m = &self.nodes[self.edges[i].b];
                    (n.sheet.min(m.sheet), n.pos.y.min(m.pos.y), n.pos.x.min(m.pos.x))
                };
                key(a).partial_cmp(&key(b)).unwrap_or(std::cmp::Ordering::Equal)
            });
            let mut own: Vec<usize> = Vec::new();
            // (節, 名前)。両端の同じ名前は2つと数える
            let mut tags: BTreeSet<(usize, String)> = BTreeSet::new();
            for &i in &edges {
                for node in [self.edges[i].a, self.edges[i].b] {
                    if let Some(&end) = end_of_node.get(&node) {
                        push_unique(&mut own, end);
                    }
                    for &(other, _) in &adjacency[node] {
                        if let Some(name) = hub_names.get(&other) {
                            tags.insert((node, (*name).clone()));
                        }
                    }
                }
            }
            // 接続に載った配線の余り (端子やラベルの先へはみ出した部分) は、同じ配線なので別に出さない
            let whole = edges.iter().any(|&i| match self.edges[i].cond {
                Cond::Wire(w, _) => !on_path_wires[w],
                _ => true,
            });
            if !whole {
                continue;
            }
            let nodes: BTreeSet<usize> = edges.iter().flat_map(|&i| [self.edges[i].a, self.edges[i].b]).collect();
            let redundant = nodes.iter().filter(|n| anchored.contains(n)).count() > 1;
            let root = electrical.find(self.edges[edges[0]].a);
            // 端子に当たらない余分な配線は、どのネットかが分かるようにまとまりの端子を1つ添える
            if own.is_empty() && redundant {
                own.extend(first_end.get(&root));
            }
            own.sort_by(|&a, &b| natural_cmp(&ends[a].text, &ends[b].text));
            let names_of_group: Vec<String> = tags.into_iter().map(|t| t.1).collect();
            // 芯があれば芯と分岐の配線で1件、配線だけなら描いた配線1本ごとに1件
            let mut items: Vec<(Conductor, Vec<usize>)> = Vec::new();
            if edges.iter().any(|&i| is_core(i)) {
                items.push((Conductor::Core, edges.clone()));
            } else {
                let mut by_wire: Vec<(usize, Vec<usize>)> = Vec::new();
                for &i in &edges {
                    let Cond::Wire(w, _) = self.edges[i].cond else { continue };
                    match by_wire.iter_mut().find(|x| x.0 == w) {
                        Some(x) => x.1.push(i),
                        None => by_wire.push((w, vec![i])),
                    }
                }
                items.extend(by_wire.into_iter().map(|x| (Conductor::Wire, x.1)));
            }
            for (conductor, edges) in items {
                let data = self.wire_data(&edges, &edges, names.get(&root));
                let mut touching: Vec<usize> = Vec::new();
                for &i in &edges {
                    for node in [self.edges[i].a, self.edges[i].b] {
                        if let Some(&end) = end_of_node.get(&node) {
                            push_unique(&mut touching, end);
                        }
                    }
                }
                let far = if conductor == Conductor::Wire {
                    let mut far = Vec::new();
                    for &i in &edges {
                        if let Cond::Wire(w, _) = self.edges[i].cond {
                            let WireRef { sheet, wire, .. } = self.wires[w];
                            far.extend([wire.points[0], wire.points[wire.points.len() - 1]].map(|p| (sheet, p)));
                            break;
                        }
                    }
                    far
                } else {
                    Vec::new()
                };
                out.push(Open { ends: own.clone(), far, touching, names: names_of_group.clone(), conductor, data, redundant });
            }
        }
        // 節が1つにつぶれた配線 (長さ0など) も、必ずどこかに出す
        let mut listed: BTreeSet<usize> = BTreeSet::new();
        for e in &self.edges {
            if let Cond::Wire(w, _) = e.cond {
                listed.insert(w);
            }
        }
        for w in (0..self.wires.len()).filter(|w| !listed.contains(w)) {
            let data = self.wire_data(&[], &[], None);
            let WireRef { sheet, wire, .. } = self.wires[w];
            let data = WireData {
                sheet,
                wires: vec![(self.sheets[sheet].id, wire.id)],
                colors: Some(wire.color.trim().to_string()).filter(|c| !c.is_empty()).into_iter().collect(),
                sqs: Some(wire.sq).filter(|q| *q > 0.0).into_iter().collect(),
                ..data
            };
            out.push(Open { ends: Vec::new(), far: Vec::new(), touching: Vec::new(), names: Vec::new(), conductor: Conductor::Wire, data, redundant: false });
        }
        // 接地の印に直接重ねた端子は、配線が無くても行き先 (印の名前) がある
        let mut tagged: BTreeMap<usize, Vec<String>> = BTreeMap::new();
        for (node, name) in &self.marks {
            if let Some(&end) = end_of_node.get(&rep[*node]) {
                push_unique(tagged.entry(end).or_default(), name.clone());
            }
        }
        for (end, tags) in tagged {
            let node = node_of_end[end];
            let connected = adjacency[node].len() > tags.len() || tags.iter().any(|t| adjacency[self.hubs[t]].len() > 1);
            if !connected {
                let data = WireData { sheet: ends[end].sheet, ..Default::default() };
                out.push(Open { ends: vec![end], far: Vec::new(), touching: vec![end], names: tags, conductor: Conductor::Direct, data, redundant: false });
            }
        }
        out
    }
}

/// 表記の順 (空は後ろ) で From、To にする。
fn ordered(a: usize, b: usize, ends: &[End]) -> [usize; 2] {
    if ends[a].text <= ends[b].text {
        [a, b]
    } else {
        [b, a]
    }
}

/// 新しく着いた端子の節`v`から、直前に着いた端子の節`last`へ戻る道で最初に出会う端子と、
/// そこまでの辺 (`v`の側から順)。
fn back_to_terminal(
    v: usize,
    last: usize,
    parent: &[Option<(usize, usize)>],
    depth: &[usize],
    terminals: &HashMap<usize, usize>,
) -> (usize, Vec<usize>) {
    let (mut y, mut p) = (v, last);
    let mut up = Vec::new();
    // `last`の側は、木の上を共通の先祖まで登る
    let mut down: Vec<(usize, usize)> = Vec::new();
    while y != p {
        if depth[y] >= depth[p] {
            let Some((next, edge)) = parent[y] else { break };
            up.push(edge);
            y = next;
            if y != p && terminals.contains_key(&y) {
                return (y, up);
            }
        } else {
            let Some((next, edge)) = parent[p] else { break };
            down.push((p, edge));
            p = next;
        }
    }
    // 共通の先祖から`last`へ下りる道の、最初の端子
    let mut here = y;
    for &(below, edge) in down.iter().rev() {
        if here != v && terminals.contains_key(&here) {
            break;
        }
        up.push(edge);
        here = below;
    }
    (here, up)
}

/// `sheets` (図面の一部か全部) の接続の表。シンボル定義はシートごとに`defs_for`で引く。
pub(crate) fn table_of<'a>(sheets: &'a [&'a Sheet], defs_for: impl Fn(&Sheet) -> Vec<SymbolDef>) -> ConnectionTable {
    let mut b = Builder {
        sheets,
        nodes: Vec::new(),
        edges: Vec::new(),
        terminals: Vec::new(),
        wires: Vec::new(),
        cores: Vec::new(),
        hubs: BTreeMap::new(),
        jumpers: Vec::new(),
        marks: BTreeSet::new(),
        instances: HashMap::new(),
    };
    for si in 0..sheets.len() {
        let defs = defs_for(sheets[si]);
        b.sheet(si, &defs);
    }
    b.dotted_names();
    b.finish()
}

/// プロジェクト全体 (配置比較用の複製シートを除く) の接続の表。線番は帳票に出す形
/// ([`crate::number_table::shown`])。
pub fn connection_table(project: &Project) -> ConnectionTable {
    let project = &*crate::number_table::shown(project);
    let sheets: Vec<&Sheet> = project.real_sheets().collect();
    table_of(&sheets, sheet_symbol_defs)
}

/// シート1枚だけの接続の表 (他のシートのラベルはたどらない)。
pub fn sheet_connection_table(sheet: &Sheet) -> ConnectionTable {
    let defs = sheet_symbol_defs(sheet);
    let sheet = &*crate::number_table::shown_sheet(sheet, &defs);
    table_of(&[sheet], |_| defs.clone())
}

/// 配線の道で線色・線径・品番が食い違う接続の知らせ。主回路の太い配線と制御の細い配線が1つの接続になる
/// 描き方は同梱の回路にもあるので、情報にする (帳票の行には両方の値が並ぶ)。
pub fn conflict_diagnostics(table: &ConnectionTable) -> Vec<Diagnostic> {
    table
        .connections
        .iter()
        .filter(|c| c.data.conflict())
        .filter_map(|c| {
            let sheet_id = *table.sheets.get(c.data.sheet)?;
            Some(Diagnostic {
                severity: Severity::Info,
                code: CONN_ATTRIBUTE_CONFLICT.into(),
                message: format!(
                    "{} と {} の接続の途中で、配線の線色・線径・品番が食い違っています",
                    table.ends[c.ends[0]].text, table.ends[c.ends[1]].text
                ),
                sheet_id,
                entity_ids: c.data.wires.iter().filter(|w| w.0 == sheet_id).map(|w| w.1).collect(),
            })
        })
        .collect()
}

#[cfg(test)]
#[path = "connection_tests.rs"]
mod tests;

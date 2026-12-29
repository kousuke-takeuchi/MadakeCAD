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
//!   (分かれ道はまっすぐ進む側が先)。描いた配線をたどり終えてから、ラベルや印の先へ進む (シートを
//!   またぐ接続を増やさない)。新しく着いた端子は、直前に着いた端子へ戻る道で最初に出会う端子とつなぐ。
//! - ケーブルの芯は端が2つの導体なので、芯の同じ区間を2つの接続に使わない ([`Tree::nearest`])。
//! - 道の区間は、最初にそこを通る接続のもの。線色・線径・品番はその区間の配線から集めるので、描いた値は
//!   必ずどれかの接続に出る。他の接続に同じ値で出る区間は、値が食い違うときに除く ([`Builder::spec_edges`])。
//! - 渡り ([`Conductor::Jumper`])、重ねた端子 ([`Conductor::Direct`])、かみ合うコネクタの極どうし
//!   ([`Conductor::Internal`]) は、配線ではない接続。
//! - 並びと組み合わせは図面の位置と文字だけで決まり、内部のid (UUID) には左右されない。
//! - どの接続にも載らない配線と芯は [`ConnectionTable::open`] に残る (黙って落とさない)。

#[path = "connection_order.rs"]
mod order;
pub use order::{OrderGroup, OrderProblem, ProblemKind, Unapplied};
pub(crate) use order::Stored;

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

use crate::conn::{end_text, PinLabels};
use crate::connection_data::EndRef;
use crate::device_function::Devices;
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
    /// かみ合うコネクタ (`mates_with`) の、プラグとソケットの同じ極。ネットは別のまま。
    Internal,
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
/// `label`は端子の表記 ([`PinLabels`])。
fn terminal_key(s: &SymbolInstance, label: String, side: Option<u8>) -> EndKey {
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
        terminal: label,
        contact: None,
        side,
    }
}

impl EndKey {
    /// 左右を問わず同じ端子か。
    fn same_terminal(&self, other: &EndKey) -> bool {
        (&self.device, &self.function, &self.terminal, &self.contact)
            == (&other.device, &other.function, &other.terminal, &other.contact)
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
    /// 部品の端子に接続できる電線が1本。
    pub single: bool,
    /// この端点を描く端子 (読み順で最初のものが先)。接続のデータの鍵に使う。
    pub refs: Vec<EndRef>,
}

/// 接続1件の道にある電線の仕様。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WireData {
    /// 線色 (空を除き、重複なし、道の順。日本語と英語の色名は同じ色)。芯の接続は芯の色。
    pub colors: Vec<String>,
    pub sqs: Vec<f64>,
    /// 配線・ケーブルに書かれた品番。
    pub part_nos: Vec<String>,
    /// 長さ。芯はケーブルの長さ。配線は、道が描いた配線1本まるごとのときだけ (同じ長さを2行に出さない)。
    pub length_m: Option<f64>,
    pub numbers: Vec<String>,
    /// `numbers`が無いときの、同じネットの配線の線番 (配線のないケーブルの芯など)。
    pub net_number: Option<String>,
    /// まとまりのネット名 (ラベル・印)。無ければ空。
    pub net_name: String,
    pub harnesses: Vec<String>,
    /// 道にある配線が入るハーネスの囲みの名前 (ケーブルの参照記号は含まない。名前のない囲みは空文字)。他の接続と
    /// 共有する配線も含む。この接続の電線もそこを通る。
    pub boundaries: Vec<String>,
    /// `W45/D-` の形のケーブル芯。
    pub cores: Vec<String>,
    /// 道にある描いた配線 (シートid, 配線id)。
    pub wires: Vec<(SheetId, EntityId)>,
    /// 道が描いた配線1本まるごとなら、その配線 (シートid, 配線id)。
    pub whole_wire: Option<(SheetId, EntityId)>,
    /// この接続だけの区間にある配線 (接続ごとの線番を指定するときの対象)。
    pub own_wires: Vec<(SheetId, EntityId)>,
    /// この接続だけの区間の線分 (シートid, 配線id, 両端)。接続ごとの線番を描く位置。
    pub pieces: Vec<(SheetId, EntityId, Point, Point)>,
    /// `wires`のうち、線色・線径・品番を取った配線。
    pub spec_wires: Vec<(SheetId, EntityId)>,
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
    /// 指定した接続順の接続 (From は順の先の端子。帳票もこの向きで出す)。
    pub sequenced: bool,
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

impl Open {
    /// 接続のある2つの端子を直接結ぶ2本目以降の配線・芯なら、その両端 (From, To)。
    pub(crate) fn parallel(&self, ends: &[End]) -> Option<[usize; 2]> {
        match self.touching[..] {
            [a, b] if self.redundant => Some(ordered(a, b, ends)),
            _ => None,
        }
    }
}

/// 端子1つから見た接続1件。
#[derive(Debug, Clone, PartialEq)]
pub struct PinConnection {
    /// この接続を表の中で区別する番号 (同じ端子を2か所に描いても、同じ接続なら同じ番号)。
    pub id: usize,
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
    /// 接続順の単位ごとの順。
    pub orders: Vec<OrderGroup>,
    /// 使っていない接続順の指定。
    pub unapplied: Vec<Unapplied>,
    /// 表を作ったシート。
    pub sheets: Vec<SheetId>,
    instances: HashMap<(EntityId, String), Vec<Instance>>,
    /// 端点ごとの、接続と未接続の番号。
    by_end: Vec<Vec<usize>>,
    open_by_end: Vec<Vec<usize>>,
    /// 端点ごとの、電気的なまとまり (端子台の左右と渡りを含む) の番号。
    net_of_end: Vec<usize>,
    /// まとまりごとの端点。
    ends_of_net: HashMap<usize, Vec<usize>>,
    /// まとまりの名前 (ラベル・印。名前順で最初のもの)。
    net_names: HashMap<usize, String>,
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
    /// 並びは、配線 (相手の表記順)、直接着くケーブルの芯 (ケーブル名、芯の順)、重なった端子 (表記順)。
    /// 渡りとコネクタのかみ合わせは含まない。
    pub fn at(&self, entity: EntityId, raw_pin: &str, at: Option<&Point>) -> Vec<PinConnection> {
        let Some(instances) = self.instances.get(&(entity, raw_pin.to_string())) else { return Vec::new() };
        let ends: BTreeSet<usize> =
            instances.iter().filter(|i| at.is_none_or(|p| same_point(p, &i.at))).map(|i| i.end).collect();
        let mut out: Vec<((u8, String, String), PinConnection)> = Vec::new();
        for &me in &ends {
            let sheet = self.ends[me].sheet;
            for &id in &self.by_end[me] {
                let c = &self.connections[id];
                if matches!(c.conductor, Conductor::Jumper | Conductor::Internal) {
                    continue;
                }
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
                    let own = other.key.same_terminal(&self.ends[me].key);
                    let dest = if own { String::new() } else { other.text.clone() };
                    out.push(pin_connection(id, &c.data, c.conductor, c.lead[side], dest, far));
                }
            }
            for &i in &self.open_by_end[me] {
                let o = &self.open[i];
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
                    out.push(pin_connection(self.connections.len() + i, &o.data, o.conductor, lead, dest, far.clone()));
                }
            }
        }
        out.sort_by(|a, b| {
            a.0 .0.cmp(&b.0 .0).then_with(|| natural_cmp(&a.0 .1, &b.0 .1)).then_with(|| natural_cmp(&a.0 .2, &b.0 .2))
        });
        out.into_iter().map(|(_, c)| c).collect()
    }

    /// 端点`end`の電気的なまとまりの番号。
    pub(crate) fn net_of(&self, end: usize) -> usize {
        self.net_of_end[end]
    }

    /// 端点ごとの、端子に着く電線と芯の線径 (線径の無いものは0)。渡り・重ねた端子は数えない。
    pub(crate) fn conductors(&self) -> Vec<Vec<f64>> {
        let largest = |data: &WireData| data.sqs.iter().copied().fold(0.0, f64::max);
        let mut out: Vec<Vec<f64>> = vec![Vec::new(); self.ends.len()];
        for c in self.connections.iter().filter(|c| matches!(c.conductor, Conductor::Wire | Conductor::Core)) {
            // 端子の左右ではなく同じ接続点どうしなら、電線は1本
            for &end in c.ends.iter().take(if c.ends[0] == c.ends[1] { 1 } else { 2 }) {
                out[end].push(largest(&c.data));
            }
        }
        for o in self.open.iter().filter(|o| matches!(o.conductor, Conductor::Wire | Conductor::Core)) {
            for &end in &o.touching {
                out[end].push(largest(&o.data));
            }
        }
        out
    }

    /// シンボル`entity`の端子`raw_pin`が、同じ機器の別の端子ともつながっている (母線など) ときの、
    /// そのネットの名前。1つの端子だけがつながるネットと、名前の無いネットはNone。
    pub(crate) fn shared_net_name(&self, entity: EntityId, raw_pin: &str) -> Option<&str> {
        let instances = self.instances.get(&(entity, raw_pin.to_string()))?;
        instances.iter().find_map(|i| {
            let me = &self.ends[i.end];
            let net = self.net_of_end[i.end];
            let shared = self.ends_of_net[&net].iter().any(|&e| {
                let other = &self.ends[e];
                other.reference.trim() == me.reference.trim() && !other.key.same_terminal(&me.key)
            });
            shared.then(|| self.net_names.get(&net).map(String::as_str)).flatten()
        })
    }
}

/// [`ConnectionTable::at`] の1件と、その並びの鍵。
fn pin_connection(
    id: usize,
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
            Some(_) => (0, dest.clone(), core.clone()),
            None => (1, core.clone(), dest.clone()),
        },
    };
    let c = PinConnection {
        id,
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
    /// 端子の表記 ([`PinLabels`])。
    label: String,
    stacked: bool,
    single: bool,
    /// ポートの接点 (接点の節を持つピンだけ)。
    contacts: Vec<String>,
    /// この端子の鍵 (接点の節は接点を持つ)。
    end_ref: EndRef,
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
    /// 配線がハーネスの囲みに入るか (名前のない囲みも含む)。
    enclosed: bool,
    /// 定義線ケーブルの芯の配線なら `W1/1`。
    core_label: Option<String>,
    /// 区間ケーブルの分岐の配線。
    breakout: bool,
    /// 線色・線径・品番。区間ケーブルの分岐の配線は、空の欄を芯とケーブルから借りる
    /// ([`crate::cable::effective_wire`] と同じ)。
    color: String,
    sq: f64,
    part_no: Option<String>,
}

struct Builder<'a> {
    stored: Stored<'a>,
    /// 端子番号を引く機器表。
    devices: &'a Devices,
    sheets: &'a [&'a Sheet],
    nodes: Vec<Node>,
    edges: Vec<Edge>,
    terminals: Vec<Terminal>,
    wires: Vec<WireRef<'a>>,
    cores: Vec<(usize, &'a Cable, usize)>,
    hubs: BTreeMap<String, usize>,
    jumpers: Vec<(usize, usize)>,
    /// ほかのシンボルへ渡るジャンパの名前 → その端の節。
    ties: BTreeMap<String, Vec<usize>>,
    /// 接地・電源の印がある節と、その名前。
    marks: BTreeSet<(usize, String)>,
    /// ほかのシートの部品へ行く芯。全シートを読んだ後でつなぐ。
    remote: Vec<RemoteCore<'a>>,
    instances: HashMap<(EntityId, String), Vec<(usize, Point)>>,
    /// ポートの接点ごとの節。
    contact_nodes: HashMap<(EntityId, EndKey), usize>,
    /// コネクタの参照記号と、宣言したかみ合う相手 (無ければ空)。
    mates: BTreeMap<String, String>,
}

/// 配線を調べる順: 短いもの、上、左、書いた仕様の順。2つの端子を同じ形で結ぶ配線が2本あっても、
/// どちらを接続にするかが内部のidで変わらないようにする。
fn wire_order(a: &(f64, &Wire), b: &(f64, &Wire)) -> std::cmp::Ordering {
    let points = |w: &Wire| w.points.iter().map(|p| (p.y, p.x)).collect::<Vec<_>>();
    let spec = |w: &Wire| (w.color.clone(), w.part_no.clone(), w.net.clone());
    a.0.total_cmp(&b.0)
        .then_with(|| points(a.1).partial_cmp(&points(b.1)).unwrap_or(std::cmp::Ordering::Equal))
        .then_with(|| a.1.sq.total_cmp(&b.1.sq))
        .then_with(|| spec(a.1).cmp(&spec(b.1)))
        .then_with(|| a.1.id.cmp(&b.1.id))
}

fn direction(from: &Point, to: &Point) -> Option<(f64, f64)> {
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    let len = dx.hypot(dy);
    (len > CONNECT_EPS).then(|| (dx / len, dy / len))
}

/// ほかのシートの部品へ行く端のある芯。
struct RemoteCore<'a> {
    core: usize,
    sheet: usize,
    name: &'a str,
    /// このシートで決まった端の節。
    ends: Vec<usize>,
    /// ほかのシートの端: (部品, ピン, 何番目の接続点, 接点)。
    far: Vec<(EntityId, &'a str, Option<u32>, Option<&'a str>)>,
}

impl<'a> Builder<'a> {
    fn link_remote(&mut self) {
        for pending in std::mem::take(&mut self.remote) {
            let mut ends = pending.ends;
            for (part, pin, index, contact) in pending.far {
                let found = self.instances.get(&(part, pin.to_string())).and_then(|list| {
                    list.get(index.unwrap_or(1).saturating_sub(1) as usize).or_else(|| list.first())
                });
                if let Some(&(t, _)) = found {
                    let node = self.core_pin(t, contact, pending.name);
                    ends.push(node);
                }
            }
            while ends.len() < 2 {
                let n = self.node(pending.sheet, Point::new(0.0, 0.0));
                ends.push(n);
            }
            self.link(ends[0], ends[1], Cond::Core(pending.core));
        }
    }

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

    /// ほかのシンボルへ渡るジャンパの両端を、全シートを読んだ後でつなぐ。
    fn tie_jumpers(&mut self) {
        for nodes in std::mem::take(&mut self.ties).into_values() {
            if let [a, b] = nodes[..] {
                self.electrical(a, b);
                let (ta, tb) = (self.nodes[a].terminal, self.nodes[b].terminal);
                self.jumpers.extend(ta.zip(tb));
            }
        }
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
        // (接続点, 端子の表記 (参照記号なし), シンボル, ピン番号, 側, 接点)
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
                    if crate::mate::is_connector_instance(&s.symbol_id) && !s.reference.trim().is_empty() {
                        let mate = s.attrs.get(crate::mate::MATES_WITH_ATTR).map(|m| m.trim()).unwrap_or_default();
                        let known = self.mates.entry(s.reference.trim().to_string()).or_default();
                        if known.is_empty() || (!mate.is_empty() && mate < known.as_str()) {
                            *known = mate.to_string();
                        }
                    }
                    let labels = PinLabels::of(self.devices, s, Some(&def));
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
                        let label = labels.display(&no);
                        for (i, pos) in at.into_iter().enumerate() {
                            let side = sided.then_some(i as u8);
                            pins.push((pos, label.clone(), s, no.clone(), side, contacts.clone()));
                        }
                    }
                }
                _ => {}
            }
        }

        let mut sized: Vec<(f64, &Wire)> =
            wires.iter().map(|w| (w.points.windows(2).map(|s| s[0].distance_to(&s[1])).sum(), *w)).collect();
        sized.sort_by(wire_order);
        wires = sized.into_iter().map(|w| w.1).collect();
        let run = |c: &Cable| c.run.iter().map(|p| (p.y, p.x)).collect::<Vec<_>>();
        cables.sort_by(|a, b| {
            natural_cmp(&a.reference, &b.reference)
                .then_with(|| run(a).partial_cmp(&run(b)).unwrap_or(std::cmp::Ordering::Equal))
                .then(a.id.cmp(&b.id))
        });

        // 端子。同じ位置の端子は、表記の順で先のものを位置の節にし、残りを直接つなぐ
        pins.sort_by(|a, b| {
            let at = |p: &SymbolInstance| (p.at.y, p.at.x);
            natural_cmp(&a.2.reference, &b.2.reference)
                .then_with(|| natural_cmp(&a.1, &b.1))
                .then_with(|| at(a.2).partial_cmp(&at(b.2)).unwrap_or(std::cmp::Ordering::Equal))
                .then_with(|| a.2.symbol_id.cmp(&b.2.symbol_id))
                .then_with(|| a.2.id.cmp(&b.2.id))
                .then_with(|| a.3.cmp(&b.3))
        });
        let mut sides: BTreeMap<(EntityId, String), Vec<usize>> = BTreeMap::new();
        for (pos, label, s, pin, side, contacts) in pins {
            let text = end_text(&s.reference, &label, None);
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
            // 接続点の番号は、回転・反転で変わらないシンボル定義の順
            let local = side.and_then(|_| pin_points.get(&(s.id, pin.clone()))?.iter().position(|p| same_point(p, &pos))).map(|i| i as u8);
            self.terminals.push(Terminal {
                node,
                key: terminal_key(s, label.clone(), side),
                text,
                reference: s.reference.clone(),
                entity: s.id,
                pin: pin.clone(),
                label,
                stacked,
                single: s.attrs.get(crate::connection_data::MAX_WIRES_ATTR).and_then(|v| v.trim().parse::<f64>().ok()) == Some(1.0),
                contacts,
                end_ref: crate::connection_data::end_ref(s.id, &pin, local, None),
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

        for entity in sheet.entities.values() {
            let Entity::Symbol(s) = entity else { continue };
            for (pin, tie) in crate::strip::ties_of(s) {
                if let Some(n) = sides.get(&(s.id, pin.to_string())).map(|n| n[0]) {
                    self.ties.entry(tie.to_string()).or_default().push(n);
                }
            }
        }

        // 配線の上の節: 端点と、載っている接続点・端子・ラベル
        let base = self.wires.len();
        let mut borrowed: HashMap<EntityId, (&str, f64, &str)> = HashMap::new();
        for cable in &cables {
            for core in &cable.cores {
                for end in RunEnd::BOTH {
                    if let Some(CoreEnd::Wire { wire }) = core.end(end) {
                        borrowed.entry(*wire).or_insert((core.color.as_str(), core.sq_in(cable), cable.part_no.trim()));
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
            let boundary = crate::harness::innermost(&harnesses, wire);
            let enclosed = boundary.is_some();
            let harness = boundary.map(|h| h.name.clone()).unwrap_or_default();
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
            let breakout = borrowed.contains_key(&wire.id);
            self.wires.push(WireRef { sheet: si, wire, length, harness, enclosed, core_label, breakout, color, sq, part_no });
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

        for cable in cables {
            for (k, c) in cable.cores.iter().enumerate() {
                let core = self.cores.len();
                self.cores.push((si, cable, k));
                let mut ends = Vec::new();
                let mut far = Vec::new();
                for end in RunEnd::BOTH {
                    let node = match c.end(end) {
                        Some(CoreEnd::Pin { part, pin, index, contact }) if !sheet.entities.contains_key(part) => {
                            far.push((*part, pin.as_str(), *index, contact.as_deref()));
                            None
                        }
                        Some(CoreEnd::Pin { part, pin, index, contact }) => {
                            let at = pin_points
                                .get(&(*part, pin.clone()))
                                .and_then(|p| p.get(index.unwrap_or(1).saturating_sub(1) as usize).or_else(|| p.first()));
                            at.and_then(|at| points.find(at)).and_then(|first| {
                                let t = self.instances.get(&(*part, pin.clone()))?.iter().find(|(_, p)| same_point(p, &self.nodes[first].pos))?.0;
                                Some(self.core_pin(t, contact.as_deref(), &c.core))
                            })
                        }
                        Some(CoreEnd::Wire { wire }) => crate::cable::breakout_point(sheet, cable, end, *wire)
                            .and_then(|p| points.find(&p)),
                        None => None,
                    };
                    ends.extend(node);
                }
                if !far.is_empty() {
                    self.remote.push(RemoteCore { core, sheet: si, name: &c.core, ends, far });
                    continue;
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
    fn core_pin(&mut self, t: usize, contact: Option<&str>, core: &str) -> usize {
        let terminal = &self.terminals[t];
        let want = contact.map(str::to_string).or_else(|| {
            terminal.contacts.iter().find(|c| *c == core.trim()).cloned()
        });
        let node = terminal.node;
        let Some(want) = want else { return node };
        self.contact_node(t, &want, contact.is_some())
    }

    /// 端子`t`の接点`contact`の節 (無ければ作る)。`named`なら表記に接点を添える。
    fn contact_node(&mut self, t: usize, contact: &str, named: bool) -> usize {
        let terminal = &self.terminals[t];
        let mut key = terminal.key.clone();
        key.contact = Some(contact.to_string());
        if let Some(&found) = self.contact_nodes.get(&(terminal.entity, key.clone())) {
            return found;
        }
        let (node, entity, pin, label) = (terminal.node, terminal.entity, terminal.pin.clone(), terminal.label.clone());
        let (reference, contacts) = (terminal.reference.clone(), terminal.contacts.clone());
        let text = end_text(&reference, &label, named.then_some(contact));
        self.contact_nodes.insert((entity, key.clone()), self.nodes.len());
        let n = self.node(self.nodes[node].sheet, self.nodes[node].pos);
        let new = self.terminals.len();
        self.nodes[n].terminal = Some(new);
        let end_ref = EndRef { contact: Some(contact.to_string()), ..self.terminals[t].end_ref.clone() };
        let single = self.terminals[t].single;
        self.terminals.push(Terminal { node: n, key, text, reference, entity, pin: pin.clone(), label, stacked: false, single, contacts, end_ref });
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
        for (_, _, node, t) in ports {
            let root = dsu.find(node);
            for (name, _) in hubs.iter().filter(|(_, h)| dsu.find(*h) == root) {
                for contact in self.terminals[t].contacts.clone() {
                    let dotted = format!("{name}.{contact}");
                    let Some(&hub) = self.hubs.get(&dotted) else { continue };
                    if done.insert(dotted) {
                        let pin = self.contact_node(t, &contact, true);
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
                    .then_with(|| a.cmp(&b))
            });
        }
        groups.sort_by(|a, b| {
            let (ta, tb) = (&self.terminals[a[0]], &self.terminals[b[0]]);
            // 端子の番号は、シートごとに表記と位置の順で振ってある
            cmp(&self.nodes[ta.node], &self.nodes[tb.node]).then_with(|| natural_cmp(&ta.text, &tb.text)).then_with(|| a[0].cmp(&b[0]))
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
                single: g.iter().any(|&t| self.terminals[t].single),
                refs: g.iter().map(|&t| self.terminals[t].end_ref.clone()).collect(),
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
        let hub_names: HashMap<usize, &String> = self.hubs.iter().map(|(n, h)| (*h, n)).collect();
        let mut used = vec![false; self.edges.len()];
        let mut visited = vec![false; n];
        let mut tree = Tree::new(n);
        let mut found: Vec<Route> = Vec::new();
        // 順の単位ごとの、着いた順の端点
        let mut arrival: Vec<Vec<usize>> = Vec::new();
        let starts: Vec<usize> = groups.iter().map(|g| self.terminals[g[0]].node).collect();
        for start in starts {
            if visited[start] {
                continue;
            }
            let root = electrical.find(start);
            let group = arrival.len();
            arrival.push(vec![end_of_node[&start]]);
            let mut last = start;
            let mut stack: Vec<(usize, Option<(usize, usize)>)> = vec![(start, None)];
            // 名前の集まる節は、描いた配線をたどり終えてから進む
            let mut later: VecDeque<(usize, Option<(usize, usize)>)> = VecDeque::new();
            while let Some((v, from)) = stack.pop().or_else(|| later.pop_front()) {
                if visited[v] {
                    continue;
                }
                visited[v] = true;
                tree.add(v, from);
                if v != start && end_of_node.contains_key(&v) {
                    let (mut to, mut path) = tree.back_to_terminal(v, last, &end_of_node);
                    let blocked = |e: usize| used[e] && self.is_core(e);
                    if path.iter().any(|&e| blocked(e)) {
                        if let Some(other) = tree.nearest(v, &end_of_node, blocked) {
                            (to, path) = other;
                        }
                    }
                    let own = path.iter().copied().filter(|&e| !std::mem::replace(&mut used[e], true)).collect();
                    // 線色などは From の端から順に並べる (`path`は`v`の側から)
                    arrival[group].push(end_of_node[&v]);
                    found.push(Route { nodes: [to, v], ends: [end_of_node[&to], end_of_node[&v]], path, own, root, group, sequenced: false });
                    last = v;
                }
                // 次に進む先。まっすぐ進む側が先、その次は読み順
                let incoming = from.and_then(|(_, e)| {
                    let edge = &self.edges[e];
                    edge.dir[usize::from(edge.b == v)]
                });
                let (mut hubs, mut next): (Vec<(usize, usize)>, Vec<(usize, usize)>) =
                    adjacency[v].iter().copied().filter(|(w, _)| !visited[*w]).partition(|(w, _)| hub_names.contains_key(w));
                hubs.sort_by_key(|(w, _)| hub_names[w]);
                later.extend(hubs.into_iter().map(|(w, e)| (w, Some((v, e)))));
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

        let mut node_of_end = vec![0usize; ends.len()];
        for (&node, &end) in &end_of_node {
            node_of_end[end] = node;
        }
        let (found, orders, unapplied) = self.apply_orders(found, arrival, &tree, &ends, &node_of_end);
        // 順を変えても道の区間の和は同じだが、配線の余りは使った区間で決まるので数え直す
        let mut used = vec![false; self.edges.len()];
        for &e in found.iter().flat_map(|r| &r.path) {
            used[e] = true;
        }
        let specs = self.spec_edges(&found);
        let mut connections: Vec<Connection> = Vec::new();
        let mut net_numbers: Option<[HashMap<usize, String>; 2]> = None;
        for (r, mut spec) in found.into_iter().zip(specs) {
            let [a, b] = r.ends;
            let (mut route, mut own) = (r.path.clone(), r.own);
            let from = if r.sequenced { a } else { ordered(a, b, &ends)[0] };
            if from == a {
                route.reverse();
                own.reverse();
                spec.reverse();
            }
            let data = self.wire_data(&spec, &own, &route, names.get(&r.root));
            let pair = if from == a { [a, b] } else { [b, a] };
            let mut made = self.connection(r.nodes, [a, b], pair, &r.path, data, &ends);
            made.sequenced = r.sequenced;
            // 端子に置いたラベルだけでつなぐ接続には描いた配線が無い。両端の端子の配線の番号か、無ければ
            // 同じネットの番号を付ける
            if made.conductor == Conductor::Wire && made.data.wires.is_empty() {
                let [here, whole] = net_numbers.get_or_insert_with(|| [self.net_numbers(false), self.net_numbers(true)]);
                for number in r.nodes.iter().filter_map(|n| here.get(n)) {
                    push_unique(&mut made.data.numbers, number.clone());
                }
                if made.data.numbers.is_empty() {
                    made.data.numbers.extend(whole.get(&r.nodes[0]).cloned());
                }
            }
            if made.data.numbers.is_empty() {
                let [here, whole] = net_numbers.get_or_insert_with(|| [self.net_numbers(false), self.net_numbers(true)]);
                made.data.net_number = r.nodes.iter().find_map(|n| here.get(n)).or_else(|| whole.get(&r.nodes[0])).cloned();
            }
            connections.push(made);
        }
        // 渡り (シートの要素は内部のidの順なので、端子の順に並べる)
        let mut jumpers: Vec<[usize; 2]> =
            self.jumpers.iter().map(|&(a, b)| ordered(end_of_terminal[a], end_of_terminal[b], &ends)).collect();
        jumpers.sort_by_key(|&[a, b]| (a.min(b), a.max(b)));
        for [a, b] in jumpers {
            let data = WireData { sheet: ends[a.min(b)].sheet, ..Default::default() };
            connections.push(Connection {
                ends: [a, b],
                conductor: Conductor::Jumper,
                data,
                sequenced: false,
                far: Default::default(),
                lead: [None, None],
            });
        }
        connections.extend(self.mated_poles(&ends));

        let mut open = self.open_items(&used, &adjacency, &end_of_node, &rep, &names, &mut electrical, &ends, &tree);
        for o in open.iter_mut().filter(|o| o.data.numbers.is_empty()) {
            let Some(node) = o.touching.first().map(|&e| node_of_end[e]) else { continue };
            let [here, whole] = net_numbers.get_or_insert_with(|| [self.net_numbers(false), self.net_numbers(true)]);
            o.data.net_number = here.get(&node).or_else(|| whole.get(&node)).cloned();
        }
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
        let mut net_of_end = vec![0usize; ends.len()];
        let mut ends_of_net: HashMap<usize, Vec<usize>> = HashMap::new();
        for (&node, &end) in &end_of_node {
            let root = electrical.find(node);
            net_of_end[end] = root;
            ends_of_net.entry(root).or_default().push(end);
        }
        let sheets = self.sheets.iter().map(|s| s.id).collect();
        ConnectionTable { ends, connections, open, orders, unapplied, sheets, instances, by_end, open_by_end, net_of_end, ends_of_net, net_names: names }
    }

    /// 辺がケーブルの芯か (両方の種類のケーブル)。
    fn is_core(&self, e: usize) -> bool {
        match self.edges[e].cond {
            Cond::Core(_) => true,
            Cond::Wire(w, _) => self.wires[w].core_label.is_some(),
            Cond::None => false,
        }
    }

    /// 接続ごとの、線色・線径・品番を読む区間。その接続が最初に通った区間のうち配線と芯。1つも無ければ
    /// (ラベルだけでつながるなど) 道の全部。
    ///
    /// 値が食い違うときは、後の接続も通り、その接続に同じ値が出る区間を除く (太い幹に細い分岐から入る
    /// 接続は、分岐の値だけになる)。除いた値は後の接続に必ず残るので、描いた値が帳票から消えることはない。
    fn spec_edges(&self, routes: &[Route]) -> Vec<Vec<usize>> {
        let mut through: HashMap<usize, Vec<usize>> = HashMap::new();
        for (k, r) in routes.iter().enumerate() {
            for &e in &r.path {
                through.entry(e).or_default().push(k);
            }
        }
        // 書いてある仕様 (何も書いていない配線はNone)
        let written = |e: usize| {
            let Cond::Wire(w, _) = self.edges[e].cond else { return None };
            let w = &self.wires[w];
            let key = (crate::wire_note::color_display(&w.color), w.sq.max(0.0).to_bits(), w.part_no.as_deref().unwrap_or("").trim());
            (!key.0.is_empty() || w.sq > 0.0 || !key.2.is_empty()).then_some(key)
        };
        let mut out: Vec<Vec<usize>> = vec![Vec::new(); routes.len()];
        for (k, r) in routes.iter().enumerate().rev() {
            let mut own: Vec<usize> = r.own.iter().copied().filter(|&e| self.edges[e].cond != Cond::None).collect();
            let has_core = own.iter().any(|&e| matches!(self.edges[e].cond, Cond::Core(_)));
            if own.is_empty() {
                own = r.path.clone();
            } else if !has_core {
                let elsewhere = |e: usize| {
                    let value = written(e);
                    through[&e].iter().any(|&j| j > k && out[j].iter().any(|&o| written(o) == value))
                };
                let mut kept: Vec<usize> = own.iter().copied().filter(|&e| written(e).is_some() && !elsewhere(e)).collect();
                // 同じ仕様の区間は、1つでも残るなら全部残す
                let values: HashSet<_> = kept.iter().map(|&e| written(e)).collect();
                if !kept.is_empty() {
                    kept = own.iter().copied().filter(|&e| values.contains(&written(e))).collect();
                    own = kept;
                }
            }
            out[k] = own;
        }
        out
    }

    /// かみ合うコネクタの、同じ極どうしの接続。どちらか片方が宣言していれば結ぶ (宣言の誤りはERCが知らせる)。
    fn mated_poles(&self, ends: &[End]) -> Vec<Connection> {
        let mut pairs: BTreeSet<(&str, &str)> = BTreeSet::new();
        for (a, b) in &self.mates {
            if a != b && self.mates.contains_key(b) {
                pairs.insert((a.min(b), a.max(b)));
            }
        }
        if pairs.is_empty() {
            return Vec::new();
        }
        // 同じ極を2か所に描いた図では、読み順で最初のもの
        let mut poles: BTreeMap<&str, BTreeMap<&str, usize>> = BTreeMap::new();
        for (i, e) in ends.iter().enumerate().filter(|(_, e)| e.key.contact.is_none()) {
            let reference = e.reference.trim();
            if self.mates.contains_key(reference) {
                poles.entry(reference).or_default().entry(&e.key.terminal).or_insert(i);
            }
        }
        let mut out = Vec::new();
        for (a, b) in pairs {
            let (Some(pa), Some(pb)) = (poles.get(a), poles.get(b)) else { continue };
            for (pole, &i) in pa {
                let Some(&j) = pb.get(pole) else { continue };
                let data = WireData { sheet: ends[i].sheet.min(ends[j].sheet), ..Default::default() };
                out.push(Connection {
                    ends: ordered(i, j, ends),
                    conductor: Conductor::Internal,
                    data,
                    sequenced: false,
                    far: Default::default(),
                    lead: [None, None],
                });
            }
        }
        out
    }

    /// 端点の節 `nodes` (端点は `[a, b]`) の間の道 `path` (b の側から a の側へ並ぶ) の接続1件。
    fn connection(
        &self,
        nodes: [usize; 2],
        [a, b]: [usize; 2],
        ordered: [usize; 2],
        path: &[usize],
        data: WireData,
        ends: &[End],
    ) -> Connection {
        let lead_of = |e: Option<&usize>, at: usize| -> (Option<EntityId>, Vec<(usize, Point)>) {
            let Some(&e) = e else { return (None, Vec::new()) };
            let Cond::Wire(w, _) = self.edges[e].cond else { return (None, Vec::new()) };
            let w = &self.wires[w];
            // この端から区間の先にある配線の端
            let edge = &self.edges[e];
            // 2枚のシートに描いた端子の位置は読み順で最初の場所のものなので、配線のあるシートの節だけを比べる
            let on_sheet = |n: usize| Some(&self.nodes[n]).filter(|n| n.sheet == w.sheet).map(|n| &n.pos);
            let near = on_sheet(at);
            let other = &self.nodes[if edge.a == at { edge.b } else { edge.a }].pos;
            let far = [w.wire.points[0], w.wire.points[w.wire.points.len() - 1]]
                .into_iter()
                .filter(|p| near.is_none_or(|near| !same_point(p, near)))
                .min_by(|x, y| x.distance_to(other).total_cmp(&y.distance_to(other)));
            (Some(w.wire.id), far.map(|p| (w.sheet, p)).into_iter().collect())
        };
        debug_assert!(ordered == [a, b] || ordered == [b, a]);
        let (lead_a, far_a) = lead_of(path.last(), nodes[0]);
        let (lead_b, far_b) = lead_of(path.first(), nodes[1]);
        let (lead, far) = if ordered[0] == a { ([lead_a, lead_b], [far_a, far_b]) } else { ([lead_b, lead_a], [far_b, far_a]) };
        // 芯を通っても、その芯が他の接続のものなら、この接続は分岐の配線
        let has_core = !data.cores.is_empty() && path.iter().any(|&e| matches!(self.edges[e].cond, Cond::Core(_)));
        let has_wire = path.iter().any(|&e| self.edges[e].cond != Cond::None);
        let named = path.iter().any(|&e| self.nodes[self.edges[e].a].sheet == usize::MAX || self.nodes[self.edges[e].b].sheet == usize::MAX);
        let conductor = if has_core {
            Conductor::Core
        } else if has_wire || named {
            Conductor::Wire
        } else {
            Conductor::Direct
        };
        let data = if data.sheet == usize::MAX { WireData { sheet: ends[ordered[0]].sheet, ..data } } else { data };
        Connection { ends: ordered, conductor, data, sequenced: false, far, lead }
    }

    /// 節ごとの、端子台の渡りを越えないまとまりの線番 (状態・発行順で勝つもの)。`by_name` なら、同じ名前の
    /// ラベルでつながる所も1つのまとまり。
    fn net_numbers(&self, by_name: bool) -> HashMap<usize, String> {
        let mut direct = Dsu::new(self.nodes.len());
        let named = |e: &Edge| [e.a, e.b].iter().any(|n| self.nodes[*n].sheet == usize::MAX);
        for e in self.edges.iter().filter(|e| !e.electrical_only && (by_name || !named(e))) {
            direct.union(e.a, e.b);
        }
        let mut best: HashMap<usize, ((u8, u64), &str)> = HashMap::new();
        for e in &self.edges {
            let Cond::Wire(w, _) = e.cond else { continue };
            let wire = self.wires[w].wire;
            let Some(text) = wire.net.as_deref().map(str::trim).filter(|t| !t.is_empty()) else { continue };
            let rank = wire.number.and_then(|r| r.rank).unwrap_or((u8::MAX, u64::MAX));
            let held = best.entry(direct.find(e.a)).or_insert((rank, text));
            if rank.cmp(&held.0).then_with(|| crate::netlist::wire_no_order(text, held.1)).is_lt() {
                *held = (rank, text);
            }
        }
        (0..self.nodes.len()).filter_map(|n| Some((n, best.get(&direct.find(n))?.1.to_string()))).collect()
    }

    /// 道 `route` の接続の電線の仕様。線色・線径・品番は `spec` の区間、線番・ハーネス・芯は、この接続だけの
    /// 区間 `own` のもの。
    fn wire_data(&self, spec: &[usize], own: &[usize], route: &[usize], net_name: Option<&String>) -> WireData {
        let mut out = WireData { sheet: usize::MAX, net_name: net_name.cloned().unwrap_or_default(), ..Default::default() };
        let wires_of = |edges: &[usize]| {
            let (mut wires, mut covered) = (Vec::new(), 0.0);
            for &e in edges {
                if let Cond::Wire(w, len) = self.edges[e].cond {
                    push_unique(&mut wires, w);
                    covered += len;
                }
            }
            (wires, covered)
        };
        let cores_of = |edges: &[usize]| {
            let mut cores: Vec<usize> = Vec::new();
            for &e in edges {
                if let Cond::Core(c) = self.edges[e].cond {
                    push_unique(&mut cores, c);
                }
            }
            cores
        };
        let text = |s: &str| Some(s.trim().to_string()).filter(|s| !s.is_empty());
        let add_color = |list: &mut Vec<String>, color: String| {
            let same = crate::wire_note::color_display(&color);
            if !list.iter().any(|c| crate::wire_note::color_display(c) == same) {
                list.push(color);
            }
        };
        let add_sq = |list: &mut Vec<f64>, sq: f64| {
            if sq > 0.0 && !list.iter().any(|q| (q - sq).abs() < crate::wire_parts::SQ_EPS) {
                list.push(sq);
            }
        };

        // 線色・線径・品番。芯の接続は芯とケーブルのもの。分岐の配線の値は、芯に無いときだけ使う
        for c in cores_of(spec) {
            let (_, cable, k) = self.cores[c];
            text(&cable.cores[k].color).into_iter().for_each(|c| add_color(&mut out.colors, c));
            add_sq(&mut out.sqs, cable.cores[k].sq_in(cable));
            text(&cable.part_no).into_iter().for_each(|p| push_unique(&mut out.part_nos, p));
        }
        let from_core = (!out.colors.is_empty(), !out.sqs.is_empty(), !out.part_nos.is_empty());
        for w in wires_of(spec).0 {
            let w = &self.wires[w];
            out.spec_wires.push((self.sheets[w.sheet].id, w.wire.id));
            if !from_core.0 {
                text(&w.color).into_iter().for_each(|c| add_color(&mut out.colors, c));
            }
            if !from_core.1 {
                add_sq(&mut out.sqs, w.sq);
            }
            if !from_core.2 {
                w.part_no.as_deref().and_then(text).into_iter().for_each(|p| push_unique(&mut out.part_nos, p));
            }
        }

        // 線番・ハーネス・芯
        let own_cores = cores_of(own);
        for &c in &own_cores {
            let (_, cable, k) = self.cores[c];
            push_unique(&mut out.harnesses, cable.reference.clone());
            push_unique(&mut out.cores, format!("{}/{}", cable.reference, cable.cores[k].core));
        }
        let own_wires = wires_of(own).0;
        out.own_wires = own_wires.iter().map(|&w| (self.sheets[self.wires[w].sheet].id, self.wires[w].wire.id)).collect();
        out.pieces = self.pieces(own);
        let numbers = |wires: &[usize]| {
            let mut list = Vec::new();
            for no in wires.iter().filter_map(|&w| self.wires[w].wire.net.as_deref().and_then(text)) {
                push_unique(&mut list, no);
            }
            list
        };
        out.numbers = numbers(&own_wires);
        let (all_wires, covered) = wires_of(route);
        if out.numbers.is_empty() {
            out.numbers = numbers(&all_wires);
        }
        // 区間ケーブルの分岐の配線は、ケーブルの一部。別の (定義線) ケーブルの芯なら、その名前も並べる
        for w in own_wires.iter().map(|&w| &self.wires[w]).filter(|w| own_cores.is_empty() || w.core_label.is_some()) {
            text(&w.harness).into_iter().for_each(|h| push_unique(&mut out.harnesses, h));
            w.core_label.iter().for_each(|l| push_unique(&mut out.cores, l.clone()));
        }

        for &w in &all_wires {
            let w = &self.wires[w];
            out.sheet = out.sheet.min(w.sheet);
            out.wires.push((self.sheets[w.sheet].id, w.wire.id));
            if w.enclosed {
                push_unique(&mut out.boundaries, w.harness.trim().to_string());
            }
        }
        for c in cores_of(route) {
            out.sheet = out.sheet.min(self.cores[c].0);
        }
        let whole = match (own_cores.as_slice(), all_wires.as_slice()) {
            ([], [w]) if own_wires.contains(w) && cores_of(route).is_empty() && (covered - self.wires[*w].length).abs() < CONNECT_EPS => {
                Some(&self.wires[*w])
            }
            _ => None,
        };
        out.whole_wire = whole.map(|w| (self.sheets[w.sheet].id, w.wire.id));
        out.length_m = match own_cores.as_slice() {
            [c] => self.cores[*c].1.length_m,
            _ => whole.and_then(|w| w.wire.length_m),
        };
        out
    }

    /// 区間 `edges` のうち配線の部分の線分。
    fn pieces(&self, edges: &[usize]) -> Vec<(SheetId, EntityId, Point, Point)> {
        let mut out = Vec::new();
        for &e in edges {
            let edge = &self.edges[e];
            let Cond::Wire(w, _) = edge.cond else { continue };
            let w = &self.wires[w];
            let points = &w.wire.points;
            // 配線に沿った位置。節がほかのシートにあるときは配線の端まで
            let at = |n: usize, other: f64| {
                let node = &self.nodes[n];
                let mut run = 0.0;
                for s in points.windows(2) {
                    if node.sheet == w.sheet && segment_distance(&node.pos, &s[0], &s[1]) < CONNECT_EPS {
                        return run + s[0].distance_to(&node.pos);
                    }
                    run += s[0].distance_to(&s[1]);
                }
                other
            };
            let (a, b) = (at(edge.a, 0.0), at(edge.b, w.length));
            let (from, to) = (a.min(b), a.max(b));
            let mut run = 0.0;
            for s in points.windows(2) {
                let len = s[0].distance_to(&s[1]);
                let (lo, hi) = (from.max(run), to.min(run + len));
                if hi - lo > CONNECT_EPS && len > 0.0 {
                    let point = |d: f64| {
                        let t = (d - run) / len;
                        Point::new(s[0].x + (s[1].x - s[0].x) * t, s[0].y + (s[1].y - s[0].y) * t)
                    };
                    out.push((self.sheets[w.sheet].id, w.wire.id, point(lo), point(hi)));
                }
                run += len;
            }
        }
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
        tree: &Tree,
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
            // 端子に当たらない配線 (余分な道、途中から出て終わる枝) は、図面で探せるように一番近い端子を添える
            if own.is_empty() && (redundant || tags.is_empty()) {
                let from = nodes.iter().copied().filter(|n| anchored.contains(n)).min_by(|&a, &b| {
                    let key = |n: usize| (self.nodes[n].sheet, self.nodes[n].pos.y, self.nodes[n].pos.x);
                    key(a).partial_cmp(&key(b)).unwrap_or(std::cmp::Ordering::Equal)
                });
                own.extend(from.and_then(|n| tree.nearest(n, end_of_node, |_| false)).map(|(n, _)| end_of_node[&n]));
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
                    // 接続に使っている配線の余りは、もう一度出さない
                    if on_path_wires[w] {
                        continue;
                    }
                    match by_wire.iter_mut().find(|x| x.0 == w) {
                        Some(x) => x.1.push(i),
                        None => by_wire.push((w, vec![i])),
                    }
                }
                items.extend(by_wire.into_iter().map(|x| (Conductor::Wire, x.1)));
            }
            for (conductor, edges) in items {
                let data = self.wire_data(&edges, &edges, &edges, names.get(&root));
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
            let data = self.wire_data(&[], &[], &[], None);
            let WireRef { sheet, wire, .. } = self.wires[w];
            let data = WireData {
                sheet,
                wires: vec![(self.sheets[sheet].id, wire.id)],
                spec_wires: vec![(self.sheets[sheet].id, wire.id)],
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

/// 接続1件の道。
struct Route {
    /// 端点の節 (前からある端子、新しく着いた端子) と、その端点。
    nodes: [usize; 2],
    ends: [usize; 2],
    /// 道の辺 (新しく着いた端子の側から)。
    path: Vec<usize>,
    /// `path`のうち、他の接続より先に通った辺。
    own: Vec<usize>,
    /// 電気的なまとまり。
    root: usize,
    /// 順の単位の番号。
    group: usize,
    /// 指定した順の道 (`ends`は順の先と後)。
    sequenced: bool,
}

/// たどった順にできる木。
struct Tree {
    parent: Vec<Option<(usize, usize)>>,
    children: Vec<Vec<(usize, usize)>>,
    depth: Vec<usize>,
}

impl Tree {
    fn new(n: usize) -> Self {
        Self { parent: vec![None; n], children: vec![Vec::new(); n], depth: vec![0; n] }
    }

    /// 節`v`を、(親, 辺) の先に足す。
    fn add(&mut self, v: usize, from: Option<(usize, usize)>) {
        self.parent[v] = from;
        if let Some((p, e)) = from {
            self.children[p].push((v, e));
            self.depth[v] = self.depth[p] + 1;
        }
    }

    /// 新しく着いた端子の節`v`から、直前に着いた端子の節`last`へ戻る道で最初に出会う端子と、
    /// そこまでの辺 (`v`の側から順)。
    fn back_to_terminal(&self, v: usize, last: usize, terminals: &HashMap<usize, usize>) -> (usize, Vec<usize>) {
        let (mut y, mut p) = (v, last);
        let mut up = Vec::new();
        // `last`の側は、木の上を共通の先祖まで登る
        let mut down: Vec<(usize, usize)> = Vec::new();
        while y != p {
            if self.depth[y] >= self.depth[p] {
                let Some((next, edge)) = self.parent[y] else { break };
                up.push(edge);
                y = next;
                if y != p && terminals.contains_key(&y) {
                    return (y, up);
                }
            } else {
                let Some((next, edge)) = self.parent[p] else { break };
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

    /// 節`from`から一番近い (通る区間の数が少ない) 端子と、そこまでの辺 (`from`の側から順)。
    /// `from`自身が端子ならその端子は数えない。`blocked`の辺は通らない。
    fn nearest(&self, from: usize, terminals: &HashMap<usize, usize>, blocked: impl Fn(usize) -> bool) -> Option<(usize, Vec<usize>)> {
        let mut came: HashMap<usize, (usize, usize)> = HashMap::new();
        let mut queue = VecDeque::from([from]);
        while let Some(v) = queue.pop_front() {
            if v != from && terminals.contains_key(&v) {
                let mut path = Vec::new();
                let mut at = v;
                while at != from {
                    let (before, edge) = came[&at];
                    path.push(edge);
                    at = before;
                }
                path.reverse();
                return Some((v, path));
            }
            for &(w, e) in self.parent[v].iter().chain(&self.children[v]) {
                if w != from && !came.contains_key(&w) && !blocked(e) {
                    came.insert(w, (v, e));
                    queue.push_back(w);
                }
            }
        }
        None
    }
}

/// `sheets` (図面の一部か全部) の接続の表。シンボル定義はシートごとに`defs_for`で引く。
pub(crate) fn table_of<'a>(
    devices: &'a Devices,
    sheets: &'a [&'a Sheet],
    stored: Stored<'a>,
    defs_for: impl Fn(&Sheet) -> Vec<SymbolDef>,
) -> ConnectionTable {
    built(devices, sheets, stored, defs_for).finish()
}

/// 配線ごとの、端子台の端子と渡りを越えないまとまりの番号 (端子で番号を変える書式の採番の単位)。
pub(crate) fn wire_sides(sheets: &[&Sheet]) -> HashMap<(SheetId, EntityId), usize> {
    let devices = Devices::default();
    let b = built(&devices, sheets, Default::default(), sheet_symbol_defs);
    let mut dsu = Dsu::new(b.nodes.len());
    for e in b.edges.iter().filter(|e| !e.electrical_only) {
        dsu.union(e.a, e.b);
    }
    let mut out = HashMap::new();
    for e in &b.edges {
        if let Cond::Wire(w, _) = e.cond {
            let wire = &b.wires[w];
            out.entry((b.sheets[wire.sheet].id, wire.wire.id)).or_insert_with(|| dsu.find(e.a));
        }
    }
    out
}

fn built<'a>(
    devices: &'a Devices,
    sheets: &'a [&'a Sheet],
    stored: Stored<'a>,
    defs_for: impl Fn(&Sheet) -> Vec<SymbolDef>,
) -> Builder<'a> {
    let mut b = Builder {
        stored,
        devices,
        sheets,
        nodes: Vec::new(),
        edges: Vec::new(),
        terminals: Vec::new(),
        wires: Vec::new(),
        cores: Vec::new(),
        hubs: BTreeMap::new(),
        jumpers: Vec::new(),
        ties: BTreeMap::new(),
        marks: BTreeSet::new(),
        remote: Vec::new(),
        instances: HashMap::new(),
        contact_nodes: HashMap::new(),
        mates: BTreeMap::new(),
    };
    for si in 0..sheets.len() {
        let defs = defs_for(sheets[si]);
        b.sheet(si, &defs);
    }
    b.link_remote();
    b.tie_jumpers();
    b.dotted_names();
    b
}

/// プロジェクト全体 (配置比較用の複製シートを除く) の接続の表。線番は帳票に出す形
/// ([`crate::number_table::shown`])。
pub fn connection_table(project: &Project) -> ConnectionTable {
    shown_with_table(project).1
}

/// 帳票に出す形の図面と、その接続の表 (帳票が両方を使うときに、線番を2回写さないためのもの)。
pub(crate) fn shown_with_table(project: &Project) -> (Cow<'_, Project>, ConnectionTable) {
    let shown = crate::number_table::shown(project);
    let sheets: Vec<&Sheet> = shown.real_sheets().collect();
    let mut table = crate::derived::connection_table(project, || table_of(&shown.devices, &sheets, stored_of(project), sheet_symbol_defs));
    drop(sheets);
    crate::connection_data::apply_lengths(project, &mut table);
    crate::connection_number::apply_numbers(project, &mut table);
    (shown, table)
}

fn stored_of(project: &Project) -> Stored<'_> {
    Stored { sequences: &project.net_sequences, data: &project.connection_data, forced: None }
}

/// [`connection_table`]と同じ表を、指定`forced`は使えなくても使って作る (接続順の確認の画面)。
pub(crate) fn previewed_table(project: &Project, forced: Option<usize>) -> ConnectionTable {
    let shown = crate::number_table::shown(project);
    let sheets: Vec<&Sheet> = shown.real_sheets().collect();
    let stored = Stored { forced, ..stored_of(project) };
    let mut table = table_of(&shown.devices, &sheets, stored, sheet_symbol_defs);
    crate::connection_data::apply_lengths(project, &mut table);
    crate::connection_number::apply_numbers(project, &mut table);
    table
}

/// シート1枚だけの接続の表 (他のシートのラベルはたどらない)。機器表を持たないので、端子はシンボルの表記になる。
pub fn sheet_connection_table(sheet: &Sheet) -> ConnectionTable {
    let defs = sheet_symbol_defs(sheet);
    let sheet = &*crate::number_table::shown_sheet(sheet, &defs);
    table_of(&Default::default(), &[sheet], Default::default(), |_| defs.clone())
}

/// 1つの接続の配線で線色・線径・品番が食い違うときの警告。1本の電線では配線できないので、図面のどちらかが
/// 誤っているか、接続の途中に端子が足りない (帳票の行には両方の値が並ぶ)。
pub fn conflict_diagnostics(table: &ConnectionTable) -> Vec<Diagnostic> {
    table
        .connections
        .iter()
        .filter(|c| c.data.conflict())
        .filter_map(|c| {
            let sheet_id = c.data.spec_wires.first().map(|w| w.0).or_else(|| table.sheets.get(c.data.sheet).copied())?;
            Some(Diagnostic {
                severity: Severity::Warning,
                code: CONN_ATTRIBUTE_CONFLICT.into(),
                message: crate::t!("{} と {} の接続の途中で、配線の線色・線径・品番が食い違っています", "The wire colour, size or part number of the wires differ within the connection between {} and {}"; table.ends[c.ends[0]].text, table.ends[c.ends[1]].text),
                sheet_id,
                entity_ids: c.data.spec_wires.iter().filter(|w| w.0 == sheet_id).map(|w| w.1).collect(),
            })
        })
        .collect()
}

#[cfg(test)]
#[path = "connection_tests.rs"]
mod tests;

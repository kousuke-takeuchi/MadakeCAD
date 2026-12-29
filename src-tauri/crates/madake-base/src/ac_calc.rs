//! 交流の計算 (単相と平衡した三相)。回路計算プログラムは使わず、式で求める。
//!
//! - 負荷の電流: 定格電流。無ければ 単相 `P ÷ (V × 力率)`、三相 `P ÷ (√3 × V × 力率)`
//! - 電圧降下: `e = K × 長さ(m) × 電流(A) ÷ (1000 × 太さ(mm2))`。K は1本あたり17.8 (2線式は往復で35.6)、
//!   三相3線式は30.8
//! - 変圧器の一次電流: 二次の負荷の換算。定格容量の電流では超える所は「判定していません」にする
//!
//! 判断できないものは、理由と部品を付けて「判定していません」にする。そういう負荷のある電源の
//! 電線と保護機器は、超過のときだけ指摘し、超過していないことは示さない。

use crate::lang::{Lang, Text};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::contact_short::{self, Closes};
use crate::diagnostic::{Diagnostic, Severity};
use crate::electrical_data::{Field, RatingValue, Ratings};
use crate::model::{Entity, EntityId, Project, Sheet, SheetId, SimFault, SymbolInstance};
use crate::sim::{DeviceResult, EntityLoad, LimitKind, LoadKind, RatingUnit, SimFinding, SimOpResult, Unjudged};
use crate::potential::{Pole, Potentials};
use crate::rating::{normalize, parse_quantity, tighter, Unit, AMPACITY_NOTE, AMPACITY_NOTE_EN};
use crate::not_calculated::SkipReason;
use crate::voltage_drop::{DropReason, DropSection, Drops, LoadDrop, Piece};
use crate::spice::{point_key, ContactMode, DeckOptions, Groups};
use crate::symbol::{ContactKind, ContactPosition, DefIndex, SimRole, SymbolDef};
use crate::verify::{ContactNote, ContactPlan, NotRunCause, SolveStatus, VerifyReport, NOT_JUDGED};

/// 電圧降下の係数 (導体1本あたり)。2線式は往復の2本で 35.6 になる。
const K_PER_CONDUCTOR: f64 = 17.8;
/// 電圧降下の係数 (三相3線式の線間)。
const K_THREE_PHASE: f64 = 30.8;

/// 指摘の種類。コードは検証が `elec.`、シミュレーションが `sim.` を付ける。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AcCode {
    WireAmpacity,
    WireUnchecked,
    FuseRating,
    ContactRating,
    TransformerRating,
    VoltageDrop,
    NotJudged,
}

#[derive(Debug, Clone)]
pub struct AcFinding {
    pub code: AcCode,
    pub message: Text,
    pub reference: String,
    pub entity_id: EntityId,
    /// 測った値と限度 (A、%、VA)。判定していない指摘は 0。
    pub value: f64,
    pub limit: f64,
    /// 接点の状態ごとに計算したときに、一番大きいものを1つだけ残す指摘の大きさ。0 は文が同じものだけをまとめる。
    weight: f64,
    /// ケーブルの芯の指摘の、芯の呼び。芯ごとに1つ残す。
    core: Option<String>,
}

/// 電流を消費する部品1つ (負荷、変圧器の一次側、消費の分からない部品)。
#[derive(Debug, Clone, serde::Serialize, schemars::JsonSchema)]
pub struct AcSink {
    pub entity_id: EntityId,
    pub reference: String,
    pub symbol_id: String,
    pub amps: Option<f64>,
    /// 回路の電圧 (線間、または相と中性線の間)。
    pub volts: Option<f64>,
    pub drop_percent: Option<f64>,
}

/// 電線・区間ケーブル1本の電流。
#[derive(Debug, Clone)]
pub struct AcWire {
    pub entity_id: EntityId,
    /// 区間ケーブル。値は、余裕の一番少ない芯のもの。
    pub cable: bool,
    pub amps: f64,
    /// 低減係数を掛けた許容電流。表にない太さは None。
    pub limit: Option<f64>,
    /// 電流の分からない負荷がある電源の電線。`amps` は分かっている分だけ。
    pub partial: bool,
}

/// 保護機器と接点1つの電流と定格。
#[derive(Debug, Clone)]
pub struct AcDevice {
    pub entity_id: EntityId,
    pub reference: String,
    pub symbol_id: String,
    pub amps: f64,
    pub rating: Option<f64>,
    /// 電流の合計が足りないか、決められない。`amps` は分かっている分だけ。
    pub partial: bool,
}

#[derive(Debug, Default)]
pub struct AcReport {
    /// 交流の電源がある。無ければ、ほかの項目は空。
    pub active: bool,
    /// 最初の電源の電圧 (V)。
    pub voltage: f64,
    pub sinks: Vec<AcSink>,
    pub wires: Vec<AcWire>,
    pub devices: Vec<AcDevice>,
    pub findings: Vec<AcFinding>,
    /// 交流の計算が扱った電源と負荷。直流側の「判定していません」はこの部品には出さない。
    pub handled: BTreeSet<EntityId>,
    pub assumptions: Vec<Text>,
    /// 接点をすべて閉じると短絡する回路の、計算のしかたの通知。
    pub(crate) contact_notes: Vec<ContactNote>,
    /// 端子の経路と相が決まった部品。
    fed: BTreeSet<EntityId>,
    /// 開いた接点の先にあるため計算していない部品がある。
    behind_open: bool,
    /// 電圧か相が決まらず、使えない電源。
    unusable: BTreeSet<EntityId>,
    /// 電流を計算できなかった部品の理由と、値を読み取れない電源の参照記号、説明の文。
    pub(crate) skipped: BTreeMap<EntityId, (SkipReason, Option<String>, Text)>,
    /// 負荷ごとの電圧降下。
    pub(crate) drops: Drops,
}

impl AcReport {
    /// `shown` の部品のうち、電流を計算できたものが1つもない。
    fn nothing_judged(&self, shown: impl Fn(&EntityId) -> bool) -> bool {
        let mut sinks = self.sinks.iter().filter(|s| shown(&s.entity_id)).peekable();
        if sinks.peek().is_none() {
            return self.unusable.iter().any(shown);
        }
        sinks.all(|s| s.amps.is_none())
    }
}

/// 計算できた交流の負荷がないときの、計算の状態の理由。
fn nothing_judged_reason() -> Text {
    Text::new("電流を計算できた交流の負荷がありません。理由は、判定していない部品ごとに表示します", "There is no AC load whose current could be calculated. The reason is shown for each part that is not judged")
}

struct Conductor {
    entity: EntityId,
    /// 区間ケーブルの芯の呼び。電線は None。
    core: Option<String>,
    length_m: Option<f64>,
    sq: f64,
}

struct Edge {
    a: usize,
    b: usize,
    conductor: Option<Conductor>,
    /// 通り抜ける保護機器か接点。
    device: Option<EntityId>,
    /// 今の接点の状態でつながっている。
    closed: bool,
    /// コイルで動く接点の、参照記号と閉じるとき。
    contact: Option<(String, Closes)>,
}

#[derive(Default)]
struct Graph {
    nodes: BTreeMap<String, usize>,
    edges: Vec<Edge>,
    adjacent: Vec<Vec<usize>>,
}

impl Graph {
    fn node(&mut self, key: String) -> usize {
        let next = self.nodes.len();
        let at = *self.nodes.entry(key).or_insert(next);
        if at == next {
            self.adjacent.push(Vec::new());
        }
        at
    }

    fn edge(&mut self, a: usize, b: usize, conductor: Option<Conductor>, device: Option<EntityId>, closed: bool) {
        if a == b {
            return;
        }
        let index = self.edges.len();
        self.edges.push(Edge { a, b, conductor, device, closed, contact: None });
        self.adjacent[a].push(index);
        self.adjacent[b].push(index);
    }

    fn other(&self, edge: usize, node: usize) -> usize {
        let e = &self.edges[edge];
        if e.a == node {
            e.b
        } else {
            e.a
        }
    }

    /// `from` からたどった木。届いた節点の、来た辺。`all` は開いている接点も通る。
    fn tree(&self, from: usize, all: bool) -> BTreeMap<usize, Option<usize>> {
        let mut came = BTreeMap::from([(from, None)]);
        let mut queue = VecDeque::from([from]);
        while let Some(n) = queue.pop_front() {
            for &e in &self.adjacent[n] {
                if !(all || self.edges[e].closed) {
                    continue;
                }
                let next = self.other(e, n);
                came.entry(next).or_insert_with(|| {
                    queue.push_back(next);
                    Some(e)
                });
            }
        }
        came
    }

    /// 橋 (外すと行けなくなる辺)。橋でない辺を通る経路には、別の道がある。
    fn bridges(&self) -> Vec<bool> {
        let n = self.adjacent.len();
        let (mut order, mut low) = (vec![0usize; n], vec![0usize; n]);
        let mut bridge = vec![false; self.edges.len()];
        let mut time = 0;
        for root in 0..n {
            if order[root] != 0 {
                continue;
            }
            time += 1;
            (order[root], low[root]) = (time, time);
            // (節点, 来た辺, 次に見る隣の番号)
            let mut stack: Vec<(usize, Option<usize>, usize)> = vec![(root, None, 0)];
            while let Some(&mut (at, came, ref mut next)) = stack.last_mut() {
                if let Some(&e) = self.adjacent[at].get(*next) {
                    *next += 1;
                    if !self.edges[e].closed || came == Some(e) {
                        continue;
                    }
                    let to = self.other(e, at);
                    if order[to] == 0 {
                        time += 1;
                        (order[to], low[to]) = (time, time);
                        stack.push((to, Some(e), 0));
                    } else {
                        low[at] = low[at].min(order[to]);
                    }
                } else {
                    stack.pop();
                    if let (Some(e), Some(&(parent, ..))) = (came, stack.last()) {
                        low[parent] = low[parent].min(low[at]);
                        bridge[e] = low[at] > order[parent];
                    }
                }
            }
        }
        bridge
    }
}

/// 交流の電源 (電源の部品か、変圧器の二次側)。
struct Supply {
    entity_id: EntityId,
    reference: String,
    three_phase: bool,
    /// 線間電圧 (単相は端子間)。読み取れなければ None。
    volts: Option<f64>,
    transformer: bool,
    /// 使えない理由。
    problem: Option<Text>,
}

/// 電源の端子1つ。
struct Feed {
    supply: usize,
    pole: Pole,
    node: usize,
    tree: BTreeMap<usize, Option<usize>>,
}

/// 経路が決まった負荷。
struct Run {
    sink: usize,
    supply: usize,
    volts: f64,
    amps: f64,
    /// 変圧器の一次側を定格容量の電流としたときの電流。ほかの負荷は `amps` と同じ。
    high: f64,
    three_phase: bool,
    /// 端子ごとの (電源側の相, 電源の端子から負荷の端子までの辺)。
    paths: Vec<(Pole, Vec<usize>)>,
}

/// 接点の状態によらない、図面の内容。
struct Drawing<'a> {
    sheet: Sheet,
    symbols: Vec<SymbolDef>,
    raw: BTreeMap<EntityId, &'a SymbolInstance>,
    ratings: BTreeMap<EntityId, Ratings>,
    net_of: BTreeMap<(EntityId, String), usize>,
    potentials: Potentials,
}

/// 1つの辺を流れる電流。
#[derive(Debug, Clone, Default)]
struct Flow {
    amps: f64,
    /// 変圧器の一次側を定格容量の電流としたときの電流。
    high: f64,
    supply: Option<usize>,
    /// 単相の負荷の電流が流れる。
    single: bool,
    /// 中性線を通って戻る電流の相。
    phases: BTreeSet<Pole>,
}

impl Flow {
    /// 複数の相の負荷で使う中性線。電流はベクトルの和なので、計算しない。
    fn shared_neutral(&self) -> bool {
        self.phases.len() > 1
    }
}

/// 負荷の電流は限度の内側で、変圧器の定格容量の電流では超えるときの文。
fn within_rating(amps: f64, high: f64, what: &Text, limit: f64) -> Text {
    let (high, amps) = (ampere(high), ampere(amps));
    Text::new(
        format!("変圧器の定格容量の電流では {high} になり、{what} {limit}A を超えるため、判定していません (接続した負荷の電流は {amps})"),
        format!("At the rated capacity current of the transformer it is {high}, which exceeds the {} of {limit} A, so it is not judged (the current of the connected loads is {amps})", what.get(Lang::En)),
    )
}

struct Calc<'a> {
    drawing: &'a Drawing<'a>,
    sheet: &'a Sheet,
    defs: DefIndex<'a>,
    raw: &'a BTreeMap<EntityId, &'a SymbolInstance>,
    ratings: &'a BTreeMap<EntityId, Ratings>,
    opts: &'a DeckOptions,
    /// ほかの接点の状態で計算する部品。この状態で開いた接点の先にあれば、電流は流れない。
    elsewhere: &'a BTreeSet<EntityId>,
    graph: Graph,
    pins: BTreeMap<(EntityId, String), usize>,
    supplies: Vec<Supply>,
    feeds: Vec<Feed>,
    bridge: Vec<bool>,
    report: AcReport,
    runs: Vec<Run>,
    /// 電流の分からない負荷がある電源。
    partial: BTreeSet<usize>,
    /// 計算中の変圧器の一次電流 (二次の負荷の換算, 定格容量の電流との大きいほう)。
    primary: Option<(f64, f64)>,
    /// 区間の内訳を作る負荷。
    detail: Option<EntityId>,
}

fn label_of(s: &SymbolInstance) -> &str {
    if s.reference.is_empty() {
        &s.symbol_id
    } else {
        &s.reference
    }
}

fn ampere(a: f64) -> String {
    format!("{a:.2}A")
}

impl<'a> Calc<'a> {
    /// 部品の項目の値 (置き換え、属性、機器の入力と部品DBの順)。
    fn text(&self, id: EntityId, keys: &[&str], field: Option<Field>) -> Option<String> {
        let s = self.raw.get(&id)?;
        if let Some(found) = self.opts.overrides.get(&s.reference).and_then(|m| keys.iter().find_map(|k| m.get(*k))) {
            return Some(found.clone()).filter(|t| !t.trim().is_empty());
        }
        if let Some(found) = keys.iter().find_map(|k| s.attrs.get(*k)).filter(|t| !t.trim().is_empty()) {
            return Some(found.clone());
        }
        match self.ratings.get(&id)?.get(&field?)? {
            RatingValue::Number(n) => Some(n.to_string()),
            RatingValue::Text(t) => Some(t.clone()),
        }
    }

    /// 正の数の項目。書かれていなければ Ok(None)、読み取れなければ Err。
    fn number(&self, id: EntityId, keys: &[&str], field: Option<Field>, unit: Unit) -> Result<Option<f64>, Text> {
        let Some(text) = self.text(id, keys, field) else { return Ok(None) };
        let read = if unit == Unit::Ratio { crate::rating::parse_share(&text) } else { parse_quantity(&text, unit) };
        match read {
            Ok(n) if n.is_finite() && n > 0.0 => Ok(Some(n)),
            _ => Err(crate::t!("「{text}」を数値として読み取れないため、判定していません", "\"{text}\" cannot be read as a number, so it is not judged")),
        }
    }

    fn not_judged(&mut self, id: EntityId, reason: Text) {
        let label = self.raw.get(&id).map_or("", |s| label_of(s)).to_string();
        self.report.findings.push(AcFinding {
            code: AcCode::NotJudged,
            message: Text::new(format!("{label}: {reason}"), format!("{label}: {}", reason.get(Lang::En))),
            reference: label,
            entity_id: id,
            value: 0.0,
            limit: 0.0,
            weight: 0.0,
            core: None,
        });
    }

    fn pin(&self, id: EntityId, no: &str) -> Option<usize> {
        self.pins.get(&(id, no.to_string())).copied()
    }
}

/// 端子ごとの、届く電源の端子の番号。
fn reaching(feeds: &[Feed], node: usize) -> Vec<usize> {
    feeds.iter().enumerate().filter(|(_, f)| f.tree.contains_key(&node)).map(|(i, _)| i).collect()
}

/// 交流を出力する電源の部品。
fn is_source(def: Option<&SymbolDef>, s: &SymbolInstance, opts: &DeckOptions) -> bool {
    if matches!(s.symbol_id.as_str(), "ac_source" | "ac3_source") {
        return true;
    }
    let Some(def) = def else { return false };
    let source = def.id == "battery" || def.sim.as_ref().is_some_and(|sim| sim.role == SimRole::Source);
    source && opts.alternating_supply(s, "voltage")
}

/// 導体・保護機器・接点をまたぐ辺1本。
pub(crate) struct TopoEdge {
    pub a: usize,
    pub b: usize,
    /// 電線か区間ケーブルの芯 (部品, 芯の呼び, 太さ sq)。
    pub conductor: Option<(EntityId, Option<String>, f64)>,
    /// 通り抜ける保護機器か接点。
    pub device: Option<EntityId>,
}

/// 図面のつながり (接点はどの状態のものも含む)。全シートを1枚にまとめたもの。保護の確認が使う。
pub(crate) struct Topology {
    pub nodes: usize,
    pub edges: Vec<TopoEdge>,
    pub pins: BTreeMap<(EntityId, String), usize>,
    pub sheet: Sheet,
    pub symbols: Vec<SymbolDef>,
    /// 機器の入力と部品DBの値。
    pub ratings: BTreeMap<EntityId, Ratings>,
    /// (部品, ピン) → [`Potentials::nets`] の番号。
    pub net_of: BTreeMap<(EntityId, String), usize>,
    pub potentials: Potentials,
}

pub(crate) fn sink_pins(def: &SymbolDef) -> Option<Vec<String>> {
    Calc::sink_pins(def)
}

pub(crate) fn topology(project: &Project) -> Topology {
    let project = &*crate::connection_data::with_connection_lengths(project);
    let drawing = Drawing::new(project);
    let opts = DeckOptions { contacts: ContactMode::AllClosed { changeover: ContactPosition::Operated }, ..Default::default() };
    let nobody = BTreeSet::new();
    let (nodes, edges, pins) = {
        let calc = Calc::new(&drawing, &opts, &nobody);
        let edges = calc
            .graph
            .edges
            .iter()
            .map(|e| TopoEdge {
                a: e.a,
                b: e.b,
                conductor: e.conductor.as_ref().map(|c| (c.entity, c.core.clone(), c.sq)),
                device: e.device,
            })
            .collect();
        (calc.graph.adjacent.len(), edges, calc.pins)
    };
    let Drawing { sheet, symbols, ratings, net_of, potentials, .. } = drawing;
    Topology { nodes, edges, pins, sheet, symbols, ratings, net_of, potentials }
}

/// プロジェクト全体の交流の計算。`opts` は接点の扱い、操作と開路の指定、値の置き換え。
/// 接点をすべて閉じる計算では、切り替え接点の両側と、同時に閉じると短絡する接点の組み合わせを順に計算し、
/// 一番大きい電流を結果にする。
pub fn calculate(project: &Project, opts: &DeckOptions) -> AcReport {
    calculate_with(project, opts, None)
}

/// [`calculate`] で、`detail` の負荷の電圧降下には区間の内訳も付ける。
pub(crate) fn calculate_with(project: &Project, opts: &DeckOptions, detail: Option<EntityId>) -> AcReport {
    let resolved: Vec<(std::borrow::Cow<Sheet>, Vec<SymbolDef>)> = project
        .real_sheets()
        .filter(|s| !s.is_panel())
        .map(|s| (crate::electrical::resolved_sheet(project, s), crate::symbol::sheet_symbol_defs(s)))
        .collect();
    // 交流の電源がなければ、何もしない (直流だけの図面の結果を変えない)
    let supplied = resolved.iter().any(|(sheet, symbols)| {
        let defs = DefIndex::new(symbols);
        sheet.entities.values().any(|e| matches!(e, Entity::Symbol(s) if is_source(defs.get(s).as_deref(), s, opts)))
    });
    if !supplied {
        return AcReport::default();
    }
    drop(resolved);
    let project = &*crate::connection_data::with_connection_lengths(project);
    let drawing = Drawing::new(project);
    let ContactMode::AllClosed { .. } = opts.contacts else {
        let none = BTreeSet::new();
        let mut calc = Calc::new(&drawing, opts, &none);
        calc.detail = detail;
        return calc.run();
    };
    let mut positions = vec![ContactPosition::Operated];
    if crate::verify::has_switching_contact(&drawing.sheet, &drawing.symbols) {
        positions.push(ContactPosition::Rest);
    }
    let (mut plans, mut states) = (Vec::new(), Vec::new());
    for changeover in positions {
        let at = DeckOptions { contacts: ContactMode::AllClosed { changeover }, ..opts.clone() };
        let plan = Calc::new(&drawing, &at, &BTreeSet::new()).plan();
        for open in &plan.open_sets {
            let mut state = at.clone();
            state.open_switches.extend(open.iter().cloned());
            states.push(state);
        }
        plans.push(plan);
    }
    let run = |elsewhere: &BTreeSet<EntityId>| -> Vec<AcReport> {
        states
            .iter()
            .map(|state| {
                let mut calc = Calc::new(&drawing, state, elsewhere);
                calc.detail = detail;
                calc.run()
            })
            .collect()
    };
    let mut reports = run(&BTreeSet::new());
    if reports.len() > 1 && reports.iter().any(|r| r.behind_open) {
        // ある状態で電流が流れる部品は、別の状態で開いた接点の先にあっても「判定していない」ではない
        let fed: BTreeSet<EntityId> = reports.iter().flat_map(|r| r.fed.iter().copied()).collect();
        reports = run(&fed);
    }
    let mut report = reports.into_iter().reduce(AcReport::merge).unwrap_or_default();
    report.sort_findings();
    report.contact_notes = crate::verify::contact_notes(&plans.iter().collect::<Vec<_>>());
    report
}

/// `into` に同じ部品があれば `join` で合わせ、なければ足す。
fn fold<T>(into: &mut Vec<T>, from: Vec<T>, id: impl Fn(&T) -> EntityId, join: impl Fn(&mut T, T)) {
    let at: BTreeMap<EntityId, usize> = into.iter().enumerate().map(|(i, x)| (id(x), i)).collect();
    for item in from {
        match at.get(&id(&item)) {
            Some(&i) => join(&mut into[i], item),
            None => into.push(item),
        }
    }
}

impl AcReport {
    /// 別の接点の状態の結果を合わせる。電流は大きいほう、指摘は両方。
    fn merge(mut self, other: Self) -> Self {
        fold(&mut self.sinks, other.sinks, |s| s.entity_id, |found, sink| {
            let size = |s: &AcSink| (s.amps.unwrap_or(-1.0), s.drop_percent.unwrap_or(-1.0));
            if size(&sink) > size(found) {
                *found = sink;
            }
        });
        fold(&mut self.wires, other.wires, |w| w.entity_id, |found, wire| {
            let partial = found.partial || wire.partial;
            if tighter((wire.amps, wire.limit), (found.amps, found.limit)) {
                *found = wire;
            }
            found.partial = partial;
        });
        fold(&mut self.devices, other.devices, |d| d.entity_id, |found, device| {
            (found.amps, found.partial) = (found.amps.max(device.amps), found.partial || device.partial);
        });
        self.findings.extend(other.findings);
        self.handled.extend(other.handled);
        self.fed.extend(other.fed);
        self.unusable.extend(other.unusable);
        self.skipped.extend(other.skipped);
        self.drops.merge(other.drops);
        self
    }

    /// 指摘を並べ、同じ部品の同じ指摘を1つにする (値のある指摘は一番大きいもの)。
    fn sort_findings(&mut self) {
        self.findings.sort_by(|a, b| {
            (a.code, a.entity_id, &a.core, a.weight == 0.0)
                .cmp(&(b.code, b.entity_id, &b.core, b.weight == 0.0))
                .then_with(|| b.weight.total_cmp(&a.weight))
                .then_with(|| a.message.cmp(&b.message))
        });
        self.findings.dedup_by(|b, a| {
            a.code == b.code && a.entity_id == b.entity_id && a.core == b.core && (a.message == b.message || (a.weight > 0.0 && b.weight > 0.0))
        });
    }
}

impl<'a> Drawing<'a> {
    fn new(project: &'a Project) -> Self {
        let resolved: Vec<(std::borrow::Cow<Sheet>, Vec<SymbolDef>)> = project
            .real_sheets()
            .filter(|s| !s.is_panel())
            .map(|s| (crate::electrical::resolved_sheet(project, s), crate::symbol::sheet_symbol_defs(s)))
            .collect();
        let (mut sheet, symbols, _) = crate::project_sim::merged_sheet(resolved.iter().map(|(s, d)| (&**s, d.as_slice())));
        sheet.electrical = project.electrical.clone();
        let raw = project
            .real_sheets()
            .flat_map(|s| s.entities.values())
            .filter_map(|e| match e {
                Entity::Symbol(s) => Some((s.id, s)),
                _ => None,
            })
            .collect();
        let mut net_of: BTreeMap<(EntityId, String), usize> = BTreeMap::new();
        for (i, net) in crate::netlist::extract_netlist_project(project).nets.iter().enumerate() {
            for pin in net.members.iter().flat_map(|m| &m.net.pins) {
                net_of.insert((pin.entity_id, pin.pin.trim().to_string()), i);
            }
        }
        let potentials = crate::potential::project_potentials(project);
        Self { sheet, symbols, raw, ratings: crate::electrical::symbol_ratings(project), net_of, potentials }
    }
}

impl<'a> Calc<'a> {
    /// 図面の節点と、電源の端子から届く範囲。
    fn new(drawing: &'a Drawing<'a>, opts: &'a DeckOptions, elsewhere: &'a BTreeSet<EntityId>) -> Self {
        let mut calc = Calc {
            drawing,
            sheet: &drawing.sheet,
            defs: DefIndex::new(&drawing.symbols),
            raw: &drawing.raw,
            ratings: &drawing.ratings,
            opts,
            elsewhere,
            graph: Graph::default(),
            pins: BTreeMap::new(),
            supplies: Vec::new(),
            feeds: Vec::new(),
            bridge: Vec::new(),
            report: AcReport { active: true, ..Default::default() },
            runs: Vec::new(),
            partial: BTreeSet::new(),
            primary: None,
            detail: None,
        };
        calc.build();
        calc.supplies();
        calc
    }

    fn run(mut self) -> AcReport {
        self.bridge = self.graph.bridges();
        self.sinks();
        self.transformers();
        self.coil_contacts();
        self.conductors();
        self.assumptions();
        self.report.sort_findings();
        self.report
    }

    /// 同じ電源の端子どうしが接点だけでつながる (短絡する) ときに、同時に閉じない接点の組を分ける。
    fn plan(&self) -> ContactPlan {
        let shorted: Vec<(usize, usize)> = self
            .feeds
            .iter()
            .enumerate()
            .flat_map(|(i, a)| self.feeds[i + 1..].iter().map(move |b| (a, b)))
            .filter(|(a, b)| a.supply == b.supply && a.tree.contains_key(&b.node))
            .map(|(a, b)| (a.node, b.node))
            .collect();
        if shorted.is_empty() {
            return ContactPlan::default();
        }
        let names: Vec<String> = (0..self.graph.adjacent.len()).map(|n| format!("{n:06}")).collect();
        let closed = || self.graph.edges.iter().filter(|e| e.closed);
        let edges: Vec<contact_short::Edge> = closed()
            .map(|e| contact_short::Edge {
                a: &names[e.a],
                b: &names[e.b],
                contact: e.contact.as_ref().map(|(reference, closes)| contact_short::Contact { reference, closes: *closes }),
            })
            .collect();
        let owners: Vec<EntityId> = closed().map(|e| e.device.unwrap_or_default()).collect();
        let pairs: Vec<(&str, &str)> = shorted.iter().map(|&(a, b)| (names[a].as_str(), names[b].as_str())).collect();
        ContactPlan::new(&edges, &owners, &pairs)
    }
}

impl Calc<'_> {
    fn is_source(&self, s: &SymbolInstance) -> bool {
        is_source(self.defs.get(s).as_deref(), s, self.opts)
    }

    /// 電線・区間ケーブル・部品の導通から、節点と辺を作る。
    fn build(&mut self) {
        let (sheet, symbols) = (self.sheet, self.drawing.symbols.as_slice());
        let mut attachments = Vec::new();
        let mut labels: BTreeMap<String, Vec<(i64, i64)>> = BTreeMap::new();
        for e in sheet.entities.values() {
            match e {
                Entity::Symbol(s) => {
                    let Some(def) = self.defs.get(s) else { continue };
                    let pins = crate::netlist::pin_positions(s, &def);
                    attachments.extend(pins.iter().map(|(_, p)| *p));
                    let name = if def.net_from_value { Some(s.value.trim()).filter(|v| !v.is_empty()) } else { def.net_name() };
                    if let Some(name) = name {
                        labels.entry(name.to_string()).or_default().extend(pins.iter().map(|(_, p)| point_key(*p)));
                    }
                }
                Entity::Junction(j) => attachments.push(j.at),
                Entity::NetLabel(l) => {
                    attachments.push(l.at);
                    if !l.name.trim().is_empty() {
                        labels.entry(l.name.trim().to_string()).or_default().push(point_key(l.at));
                    }
                }
                _ => {}
            }
        }
        let cores = crate::spice::cable_cores(sheet, symbols, &mut attachments, &mut Vec::new());
        let mut groups = Groups::new();
        for points in labels.values() {
            for p in points {
                groups.union(&points[0], p);
            }
        }
        let alias: BTreeMap<(i64, i64), (i64, i64)> =
            labels.values().flatten().map(|p| (*p, groups.find(p))).collect();
        let key = |p: crate::geometry::Point| {
            let k = point_key(p);
            format!("{:?}", alias.get(&k).copied().unwrap_or(k))
        };
        let opened: BTreeSet<EntityId> = self
            .opts
            .faults
            .iter()
            .filter_map(|f| match f {
                SimFault::Open { wire_id } => Some(*wire_id),
                _ => None,
            })
            .collect();
        let mut by_x: Vec<(f64, usize)> = attachments.iter().enumerate().map(|(i, p)| (p.x, i)).collect();
        by_x.sort_by(|a, b| a.0.total_cmp(&b.0));
        for e in sheet.entities.values() {
            let Entity::Wire(w) = e else { continue };
            if w.points.len() < 2 || opened.contains(&w.id) {
                continue;
            }
            let Some((cuts, total)) = crate::spice::wire_cuts(w, &attachments, &by_x) else { continue };
            for pair in cuts.windows(2) {
                let ((t0, p0), (t1, p1)) = (pair[0], pair[1]);
                let (a, b) = (self.graph.node(key(p0)), self.graph.node(key(p1)));
                let length_m = w.length_m.filter(|l| *l > 0.0).map(|l| l * (t1 - t0) / total);
                self.graph.edge(a, b, Some(Conductor { entity: w.id, core: None, length_m, sq: w.sq }), None, true);
            }
        }
        for core in cores {
            let Some(Entity::Cable(c)) = sheet.entities.get(&core.cable) else { continue };
            let (a, b) = (self.graph.node(key(core.a)), self.graph.node(key(core.b)));
            let length_m = c.length_m.filter(|l| *l > 0.0);
            self.graph.edge(a, b, Some(Conductor { entity: c.id, core: Some(core.core.clone()), length_m, sq: core.sq }), None, true);
        }
        let operated_refs: BTreeSet<&str> = sheet
            .entities
            .values()
            .filter_map(|e| match e {
                Entity::Symbol(s) if self.opts.attr(s, "sim_state").is_some_and(|v| v.trim() == "operated") => Some(s.reference.as_str()),
                _ => None,
            })
            .chain(self.opts.operated.iter().map(String::as_str))
            .filter(|r| !r.is_empty())
            .collect();
        for e in sheet.entities.values() {
            let Entity::Symbol(s) = e else { continue };
            let Some(def) = self.defs.get(s) else { continue };
            let mut by_no: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
            let positions = crate::netlist::pin_positions(s, &def);
            for (no, p) in &positions {
                by_no.entry(no.trim()).or_default().push(self.graph.node(key(*p)));
            }
            for (no, nodes) in &by_no {
                self.pins.insert((s.id, no.to_string()), nodes[0]);
                for pair in nodes.windows(2) {
                    self.graph.edge(pair[0], pair[1], None, None, true);
                }
            }
            let conductor = match &def.sim {
                Some(sim) => matches!(sim.role, SimRole::Fuse | SimRole::Conductor),
                None => crate::verify::is_conductor(&def),
            };
            if !conductor {
                continue;
            }
            let is_open = self.opts.open_switches.contains(&s.reference);
            let operated = self.opts.switched(s, operated_refs.contains(s.reference.as_str()));
            let explicit: &[String] = def.sim.as_ref().map_or(&[], |sim| &sim.pins);
            let closed = if is_open {
                Vec::new()
            } else {
                crate::spice::contact_groups(&def, explicit, self.opts.contacts, operated).unwrap_or_default()
            };
            for group in &closed {
                let contact = crate::verify::is_coil_contact(&def).then(|| (s.reference.trim().to_string(), self.closes(&def, group)));
                for no in group.iter().skip(1) {
                    if let (Some(a), Some(b)) = (self.pin(s.id, group[0].trim()), self.pin(s.id, no.trim())) {
                        let before = self.graph.edges.len();
                        self.graph.edge(a, b, None, Some(s.id), true);
                        if let Some(edge) = self.graph.edges.get_mut(before) {
                            edge.contact = contact.clone();
                        }
                    }
                }
            }
            for group in crate::spice::potential_groups(&def) {
                for no in group.iter().skip(1) {
                    if closed.iter().any(|g| g.contains(&group[0]) && g.contains(no)) {
                        continue;
                    }
                    if let (Some(a), Some(b)) = (self.pin(s.id, group[0].trim()), self.pin(s.id, no.trim())) {
                        self.graph.edge(a, b, None, Some(s.id), false);
                    }
                }
            }
        }
        // 端子台の渡りと、ほかのシンボルへのジャンパ
        for link in crate::netlist::terminal_jumper_links(sheet, symbols) {
            if let (Some(a), Some(b)) = (self.pin(link.entity_id, link.pin_a.trim()), self.pin(link.entity_id, link.pin_b.trim())) {
                self.graph.edge(a, b, None, None, true);
            }
        }
        let mut tied: BTreeMap<String, usize> = BTreeMap::new();
        for e in sheet.entities.values() {
            let Entity::Symbol(s) = e else { continue };
            for (no, tie) in crate::strip::ties_of(s) {
                let Some(at) = self.pin(s.id, no.trim()) else { continue };
                let first = *tied.entry(tie.to_string()).or_insert(at);
                self.graph.edge(first, at, None, None, true);
            }
        }
    }

    /// 接点のまとまりが閉じるとき。切り替え接点は、計算している側。
    fn closes(&self, def: &SymbolDef, group: &[&str]) -> Closes {
        let operated = matches!(self.opts.contacts, ContactMode::AllClosed { changeover: ContactPosition::Operated });
        let kind = match crate::symbol::contact_kind(def) {
            ContactKind::Changeover | ContactKind::CentreOff if operated => ContactKind::Make,
            ContactKind::Changeover | ContactKind::CentreOff => ContactKind::Break,
            _ => crate::symbol::pole_kind(def, group),
        };
        match kind {
            ContactKind::Make => Closes::WhenOperated,
            ContactKind::Break => Closes::AtRest,
            _ => Closes::Always,
        }
    }

    /// 電源の端子を集める。相は、ネットに指定した電位を優先する。
    fn supplies(&mut self) {
        let Drawing { net_of, potentials, .. } = self.drawing;
        let ids: Vec<EntityId> = self.sheet.entities.keys().copied().collect();
        for id in ids {
            let Some(Entity::Symbol(s)) = self.sheet.entities.get(&id) else { continue };
            let Some(def) = self.defs.get(s).map(|d| d.into_owned()) else { continue };
            let transformer = def.id == "transformer";
            if !transformer && !self.is_source(s) {
                continue;
            }
            let reference = label_of(s).to_string();
            let written = self.text(id, &["voltage"], Some(Field::NominalV)).unwrap_or_else(|| s.value.clone());
            let three_phase = def.id == "ac3_source" || self.text(id, &["system"], Some(Field::System)).is_some_and(|v| v.trim() == "ac3");
            let pins: Vec<(String, Pole)> = match def.id.as_str() {
                "ac3_source" => [("L1", Pole::L1), ("L2", Pole::L2), ("L3", Pole::L3), ("N", Pole::N)]
                    .iter()
                    .map(|(n, p)| (n.to_string(), *p))
                    .collect(),
                "transformer" => vec![("3".into(), Pole::L), ("4".into(), Pole::N)],
                _ => {
                    let numbers: Vec<String> = match &def.sim {
                        Some(sim) => sim.pins.clone(),
                        None => def.pins.iter().map(|p| p.number.clone()).collect(),
                    };
                    let entered = |no: &str| net_of.get(&(id, no.to_string())).and_then(|&i| potentials.nets.get(i)?.pole);
                    numbers
                        .iter()
                        .take(2)
                        .enumerate()
                        .map(|(i, no)| {
                            let pole = match entered(no) {
                                Some(p @ (Pole::L | Pole::L1 | Pole::L2 | Pole::L3 | Pole::N)) => p,
                                _ => [Pole::L, Pole::N][i],
                            };
                            (no.clone(), pole)
                        })
                        .collect()
                }
            };
            let conflicted = pins
                .iter()
                .any(|(no, _)| net_of.get(&(id, no.clone())).is_some_and(|&i| potentials.nets.get(i).is_some_and(|n| n.conflicted)));
            let volts = if transformer {
                self.number(id, &["secondary_v"], Some(Field::SecondaryV), Unit::Volt).ok().flatten()
            } else {
                crate::rating::supply_voltage(&written, crate::rating::SupplyKind::Source).ok().filter(|v| *v > 0.0)
            };
            let problem = if conflicted {
                Some(Text::new("電源の端子の電位が一致していないため", "The potentials of the supply terminals do not match"))
            } else if three_phase && def.id != "ac3_source" {
                Some(crate::t!("電源 {reference} は端子が2つの三相の指定で、相が分からないため", "Supply {reference} is specified as three-phase with two terminals, so the phases are unknown"))
            } else if volts.is_none() {
                Some(if transformer {
                    crate::t!("変圧器 {reference} の二次電圧が未入力か、読み取れないため", "The secondary voltage of transformer {reference} is empty or cannot be read")
                } else {
                    crate::t!("電源 {reference} の電圧を読み取れないため", "The voltage of supply {reference} cannot be read")
                })
            } else {
                None
            };
            let index = self.supplies.len();
            if !transformer {
                self.report.handled.insert(id);
                if self.report.voltage == 0.0 {
                    self.report.voltage = volts.unwrap_or(0.0);
                }
                if let Some(problem) = &problem {
                    self.report.unusable.insert(id);
                    self.not_judged(id, Text::new(format!("{problem}、この電源の回路は判定していません"), format!("{}, so the circuit of this supply is not judged", problem.get(Lang::En))));
                }
            }
            self.supplies.push(Supply { entity_id: id, reference, three_phase, volts, transformer, problem });
            for (no, pole) in pins {
                if let Some(node) = self.pin(id, &no) {
                    let tree = self.graph.tree(node, false);
                    self.feeds.push(Feed { supply: index, pole, node, tree });
                }
            }
        }
    }

    /// 電流を消費する部品の端子。
    fn sink_pins(def: &SymbolDef) -> Option<Vec<String>> {
        let numbered = |n: usize| def.pins.iter().take(n).map(|p| p.number.clone()).collect::<Vec<_>>();
        let role = def.sim.as_ref().map(|s| s.role);
        match def.id.as_str() {
            "transformer" => return Some(vec!["1".into(), "2".into()]),
            "rectifier_bridge" => return Some(vec!["1".into(), "2".into()]),
            "motor_3ph" => return Some(vec!["U".into(), "V".into(), "W".into()]),
            // 結線ごとの計算はしないが、交流の電源につながれば判定しないことを知らせる
            crate::verify::SIX_LEAD_MOTOR_ID => return Some(def.pins.iter().map(|p| p.number.clone()).collect()),
            "ac_source" | "ac3_source" | "battery" => return None,
            id if crate::mate::is_mate_half(id) => return Some(def.pins.iter().map(|p| p.number.clone()).collect()),
            _ => {}
        }
        let listed = def.sim.as_ref().map(|s| s.pins.iter().take(2).cloned().collect::<Vec<_>>());
        match role {
            Some(SimRole::Load | SimRole::Converter) => listed,
            Some(SimRole::Source | SimRole::Fuse | SimRole::Conductor) => None,
            _ if crate::verify::draws_current(def) => Some(numbered(2)),
            _ if ["plc", "block", "user", "semiconductor", "instrument", "passive"].contains(&def.category.as_str()) => {
                Some(def.pins.iter().filter(|p| p.number != "PE").map(|p| p.number.clone()).collect())
            }
            _ => None,
        }
    }

    /// 消費する部品をすべて調べる。変圧器の一次側は、二次の電流が出てから [`Self::transformers`] で計算する。
    fn sinks(&mut self) {
        let ids: Vec<EntityId> = self.sheet.entities.keys().copied().collect();
        for id in ids {
            let Some(Entity::Symbol(s)) = self.sheet.entities.get(&id) else { continue };
            let Some(def) = self.defs.get(s).map(|d| d.into_owned()) else { continue };
            if def.id != "transformer" {
                self.sink(id, &def);
            }
        }
    }

    /// 部品1つを調べて、計算できれば経路と電流を `runs` に足す。
    fn sink(&mut self, id: EntityId, def: &SymbolDef) {
        if self.report.handled.contains(&id) {
            return;
        }
        let Some(numbers) = Self::sink_pins(def) else { return };
        let nodes: Vec<usize> = numbers.iter().filter_map(|n| self.pin(id, n.trim())).collect();
        if nodes.is_empty() {
            return;
        }
        let found: Vec<Vec<usize>> = nodes.iter().map(|&n| reaching(&self.feeds, n)).collect();
        // 開いた接点の先にある端子は、状態が分からないので判定しない
        let behind: BTreeSet<usize> = nodes
            .iter()
            .zip(&found)
            .filter(|(_, f)| f.is_empty())
            .flat_map(|(&n, _)| {
                let all = self.graph.tree(n, true);
                self.feeds.iter().filter(move |f| all.contains_key(&f.node)).map(|f| f.supply)
            })
            .collect();
        let touched: BTreeSet<usize> = found.iter().flatten().map(|&f| self.feeds[f].supply).chain(behind.iter().copied()).collect();
        if touched.is_empty() {
            return;
        }
        if def.id == crate::verify::SIX_LEAD_MOTOR_ID {
            return self.fail(id, &touched, SkipReason::Other, crate::verify::six_lead_motor_reason());
        }
        if crate::mate::is_mate_half(&def.id) {
            return self.fail(id, &touched, SkipReason::Other, Text::new("コネクタの相手側につながる負荷の電流は計算していないため、判定していません", "The current of loads connected through the connector mate is not calculated, so it is not judged"));
        }
        if !behind.is_empty() {
            if self.elsewhere.contains(&id) {
                // 別の接点の状態で計算する。この状態では電流が流れない
                self.report.handled.insert(id);
                return;
            }
            self.report.behind_open = true;
            return self.fail(id, &touched, SkipReason::OpenContact, Text::new("開いている接点か開閉器の先にあるため、電流と電圧は判定していません", "Behind an open contact or switch, so current and voltage are not judged"));
        }
        if found.iter().any(Vec::is_empty) || numbers.len() != nodes.len() {
            return self.fail(id, &touched, SkipReason::NotFed, Text::new("電源につながらない端子があるため、電流と電圧は判定していません", "A terminal is not connected to the supply, so current and voltage are not judged"));
        }
        if let [supply] = touched.iter().copied().collect::<Vec<_>>()[..] {
            if found.iter().any(|f| f.len() > 1) {
                let reason = crate::t!("{} の違う端子どうしが、負荷を通らずにつながっているため、判定していません", "Different terminals of {} are connected without passing through a load, so it is not judged"; self.supplies[supply].reference);
                return self.fail(id, &touched, SkipReason::Other, reason);
            }
        }
        if found.iter().any(|f| f.len() > 1) {
            return self.fail(id, &touched, SkipReason::Other, Text::new("端子が2つ以上の電源の端子につながるため、判定していません", "A terminal is connected to the terminals of two or more supplies, so it is not judged"));
        }
        let feeds: Vec<usize> = found.iter().map(|f| f[0]).collect();
        if touched.len() != 1 {
            return self.fail(id, &touched, SkipReason::Other, Text::new("端子ごとに違う電源につながるため、判定していません", "Each terminal is connected to a different supply, so it is not judged"));
        }
        let supply = self.feeds[feeds[0]].supply;
        if let Some(problem) = self.supplies[supply].problem.clone() {
            return self.fail(id, &touched, SkipReason::UnreadableSupply, Text::new(format!("{problem}、電流と電圧は判定していません"), format!("{}, so current and voltage are not judged", problem.get(Lang::En))));
        }
        let poles: Vec<Pole> = feeds.iter().map(|&f| self.feeds[f].pole).collect();
        if poles.iter().enumerate().any(|(i, p)| poles[..i].contains(p)) {
            return self.fail(id, &touched, SkipReason::Other, Text::new("端子が同じ相につながるため、判定していません", "The terminals are connected to the same phase, so it is not judged"));
        }
        // 相と回路の電圧
        let line = self.supplies[supply].volts.expect("電圧のない電源は problem がある");
        let three_source = self.supplies[supply].three_phase;
        let (three_phase, volts) = match poles.as_slice() {
            [a, b] if *a != Pole::N && *b != Pole::N => (false, line),
            [_, _] if three_source => (false, line / 3f64.sqrt()),
            [_, _] => (false, line),
            [_, _, _] if three_source && !poles.contains(&Pole::N) => (true, line),
            _ => return self.fail(id, &touched, SkipReason::Other, Text::new("端子のつながる相の組み合わせを判定できません", "The combination of phases on the terminals cannot be determined")),
        };
        let system = self.text(id, &["system"], Some(Field::System)).map(|t| t.trim().to_string());
        let mismatch = match system.as_deref() {
            Some("dc") => true,
            Some("ac1") => three_phase,
            Some("ac3") => !three_phase,
            _ => def.id == "motor_dc" || (def.id == "motor_1ph" && three_phase) || (def.id == "motor_3ph" && !three_phase),
        };
        if mismatch {
            return self.fail(id, &touched, SkipReason::Other, Text::new("部品の電源方式が、つながる回路の相と合わないため、判定していません", "The supply type of the part does not match the phases of the connected circuit, so it is not judged"));
        }
        // 経路
        let mut paths = Vec::new();
        for (&node, &f) in nodes.iter().zip(&feeds) {
            let feed = &self.feeds[f];
            let mut at = node;
            let mut path = Vec::new();
            while let Some(&Some(edge)) = feed.tree.get(&at) {
                if !self.bridge[edge] {
                    return self.fail(id, &touched, SkipReason::Other, Text::new("電源からの経路が2つ以上あるため、電流と電圧は判定していません", "There are two or more paths from the supply, so current and voltage are not judged"));
                }
                path.push(edge);
                at = self.graph.other(edge, at);
            }
            paths.push((feed.pole, path));
        }
        self.report.fed.insert(id);
        match self.current(id, def, three_phase, volts) {
            Ok((amps, high)) => {
                self.report.handled.insert(id);
                let sink = self.report.sinks.len();
                self.push_sink(id, Some(amps), Some(volts));
                self.runs.push(Run { sink, supply, volts, amps, high, three_phase, paths });
                if def.id != "transformer" && self.covers(id, volts) == Some(false) {
                    self.not_judged(id, crate::t!("定格電圧が回路の電圧 {}V と違います。電圧は判定せず、電流は定格電流で計算しています", "The rated voltage differs from the circuit voltage of {} V. The voltage is not judged and the current is calculated with the rated current"; volts.round()));
                }
            }
            Err(reason) => {
                let why = match reason.as_str() {
                    r if r.starts_with("電流も消費電力も") => SkipReason::NoCurrent,
                    r if r.starts_with("力率が未入力") => SkipReason::NoPowerFactor,
                    _ => SkipReason::Other,
                };
                self.fail(id, &touched, why, reason)
            }
        }
    }

    fn push_sink(&mut self, id: EntityId, amps: Option<f64>, volts: Option<f64>) {
        let s = self.raw[&id];
        self.report.sinks.push(AcSink {
            entity_id: id,
            reference: label_of(s).to_string(),
            symbol_id: s.symbol_id.clone(),
            amps,
            volts,
            drop_percent: None,
        });
    }

    /// 計算していない部品と理由を、一覧のために残す。
    fn skip(&mut self, id: EntityId, why: SkipReason, supply: Option<String>, reason: Text) {
        self.report.skipped.insert(id, (why, supply, reason));
    }

    /// 判定できない部品。電流が合計に入らないので、つながる電源は部分的な計算になる。
    fn fail(&mut self, id: EntityId, supplies: &BTreeSet<usize>, why: SkipReason, reason: Text) {
        let supply = (why == SkipReason::UnreadableSupply)
            .then(|| supplies.iter().next().map(|&i| self.supplies[i].reference.clone()))
            .flatten();
        self.skip(id, why, supply, reason.clone());
        self.report.handled.insert(id);
        self.partial.extend(supplies);
        self.push_sink(id, None, None);
        self.not_judged(id, reason);
    }

    /// 部品の定格電圧が回路の電圧に当てはまるか。定格電圧が分からなければ None。
    fn covers(&self, id: EntityId, volts: f64) -> Option<bool> {
        let s = self.raw[&id];
        let coil = crate::relay_xref::relay_role(&s.symbol_id) == Some(crate::relay_xref::RelayRole::Coil);
        let (keys, field): (&[&str], _) = if coil { (&["coil_v"], Field::CoilV) } else { (&["rated_v"], Field::RatedV) };
        match self.text(id, keys, Some(field)) {
            Some(text) => crate::rating::covers_voltage(&text, volts),
            // コイルの値の欄は、電流があれば接点の定格とみなす
            None if coil && !crate::rating::is_alternating_coil_value(&s.value) => None,
            // 値の欄が数だけのときは、電圧とは限らない
            None if s.value.trim().parse::<f64>().is_ok() => None,
            None => crate::rating::covers_voltage(&s.value, volts),
        }
    }

    /// 部品の定格の電流 (三相は線電流) と、変圧器の定格容量の電流まで見込んだ電流。
    fn current(&self, id: EntityId, def: &SymbolDef, three_phase: bool, volts: f64) -> Result<(f64, f64), Text> {
        if let Some(primary) = self.primary.filter(|_| def.id == "transformer") {
            return Ok(primary);
        }
        self.load_current(id, def, three_phase, volts).map(|amps| (amps, amps))
    }

    fn load_current(&self, id: EntityId, def: &SymbolDef, three_phase: bool, volts: f64) -> Result<f64, Text> {
        let s = self.raw[&id];
        let coil = crate::relay_xref::relay_role(&s.symbol_id) == Some(crate::relay_xref::RelayRole::Coil);
        if def.id == "rectifier_bridge" || def.sim.as_ref().is_some_and(|sim| sim.role == SimRole::Converter) {
            return Err(Text::new("電源装置と整流器の入力電流は計算できないため、判定していません", "The input current of power supplies and rectifiers cannot be calculated, so it is not judged"));
        }
        let written: &[&str] = if coil { &["current_a", "coil_a"] } else { &["current_a", "rated_a"] };
        let field = if coil { Field::CoilA } else { Field::RatedA };
        if let Some(amps) = self.number(id, written, Some(field), Unit::Ampere)? {
            return Ok(amps);
        }
        if !coil {
            let written = crate::rating::written_current(&s.value);
            if let Some(amps) = written.map_err(|_| crate::t!("値の欄「{}」の電流を1つに決められないため、判定していません", "The current in the value field \"{}\" cannot be narrowed down to one, so it is not judged"; s.value))? {
                return if amps > 0.0 { Ok(amps) } else { Err(Text::new("電流が 0A のため、判定していません", "The current is 0 A, so it is not judged")) };
            }
        }
        if !crate::verify::draws_current(def) {
            return Err(Text::new("消費する電流が分からない部品のため、判定していません", "The current this part draws is unknown, so it is not judged"));
        }
        // VA は皮相電力なので、電力としては読まない
        let apparent = |text: &str| normalize(text).windows(2).any(|w| w[0].eq_ignore_ascii_case(&'V') && w[1].eq_ignore_ascii_case(&'A'));
        if self.text(id, &["rated_w"], Some(Field::RatedW)).is_some_and(|t| apparent(&t)) {
            return Err(Text::new("消費電力が皮相電力 (VA) で入力されているため、判定していません。Wの値を入力してください", "The power is entered as apparent power (VA), so it is not judged. Enter a value in W"));
        }
        let typed = self.number(id, &["rated_w"], Some(Field::RatedW), Unit::Watt)?;
        let in_value = normalize(&s.value).contains(&'W').then(|| parse_quantity(&s.value, Unit::Watt).ok()).flatten();
        let Some(watts) = typed.or(in_value).filter(|w| *w > 0.0) else {
            return Err(Text::new("電流も消費電力も未入力のため、判定していません", "Neither current nor power is entered, so it is not judged"));
        };
        if def.id.starts_with("motor") {
            return Err(Text::new("電動機の定格電力は出力で、効率が分からないため、電流を計算できません。定格電流を入力してください", "The rated power of a motor is its output and the efficiency is unknown, so the current cannot be calculated. Enter the rated current"));
        }
        let Some(pf) = self.number(id, &["power_factor"], Some(Field::PowerFactor), Unit::Ratio)? else {
            return Err(Text::new("力率が未入力のため、消費電力から電流を計算できません", "The power factor is empty, so the current cannot be calculated from the power"));
        };
        if pf > 1.0 {
            return Err(Text::new("力率が 1 を超えているため、消費電力から電流を計算できません", "The power factor exceeds 1, so the current cannot be calculated from the power"));
        }
        // 定格電圧の指定が回路の電圧と違えば、定格の値は当てはまらない (1V未満の端数は同じとみなす)
        if self.covers(id, volts) == Some(false) {
            return Err(crate::t!("定格電圧が回路の電圧 {}V と違うため、消費電力から電流を計算できません。定格電流を入力してください", "The rated voltage differs from the circuit voltage of {} V, so the current cannot be calculated from the power. Enter the rated current"; volts.round()));
        }
        let factor = if three_phase { 3f64.sqrt() } else { 1.0 };
        Ok(watts / (factor * volts * pf))
    }

    /// 交流のコイルは接点を動作させないので、図面の状態で計算するときは、そのことを知らせる。
    fn coil_contacts(&mut self) {
        if self.opts.contacts != ContactMode::AsDrawn {
            return;
        }
        let coil = |s: &SymbolInstance| crate::relay_xref::relay_role(&s.symbol_id) == Some(crate::relay_xref::RelayRole::Coil);
        let mut notices: Vec<(EntityId, Text)> = Vec::new();
        for sink in &self.report.sinks {
            let Some(s) = self.raw.get(&sink.entity_id) else { continue };
            if !coil(s) || s.reference.is_empty() || self.opts.operated.contains(&s.reference) {
                continue;
            }
            let contacts = || self.raw.values().filter(|c| !coil(c) && c.reference == s.reference);
            // 限時動作の接点は、交流でも経過前の状態で計算する
            let on_delay = |c: &SymbolInstance| crate::timer::delay_of(&c.symbol_id) == crate::timer::Delay::On;
            if contacts().any(|c| on_delay(c)) {
                notices.push((sink.entity_id, Text::new("限時接点は、設定時間の経過前の状態で計算しています", "Timed contacts are calculated in the state before the set time elapses")));
            }
            if contacts().any(|c| !on_delay(c)) {
                notices.push((sink.entity_id, Text::new("交流のコイルによる接点の動作は計算していないため、接点は図面の状態で計算しています", "The operation of contacts by AC coils is not calculated, so the contacts are calculated as drawn")));
            }
        }
        for (id, message) in notices {
            self.not_judged(id, message);
        }
    }

    /// 変圧器の一次側。二次につながる変圧器を先に計算する。
    fn transformers(&mut self) {
        let mut waiting: Vec<usize> = (0..self.supplies.len()).filter(|&i| self.supplies[i].transformer).collect();
        while !waiting.is_empty() {
            // 二次側の先に、まだ計算していない変圧器の一次側がないもの
            let ready = waiting.iter().position(|&i| {
                !waiting.iter().any(|&other| {
                    other != i
                        && ["1", "2"].iter().any(|no| {
                            self.pin(self.supplies[other].entity_id, no)
                                .is_some_and(|n| reaching(&self.feeds, n).iter().any(|&f| self.feeds[f].supply == i))
                        })
                })
            });
            let Some(at) = ready else {
                for i in std::mem::take(&mut waiting) {
                    let id = self.supplies[i].entity_id;
                    self.fail(id, &BTreeSet::from([i]), SkipReason::Other, Text::new("変圧器の接続が循環しているため、判定していません", "The transformer connections form a loop, so it is not judged"));
                }
                return;
            };
            let index = waiting.remove(at);
            self.transformer(index);
        }
    }

    fn transformer(&mut self, index: usize) {
        let id = self.supplies[index].entity_id;
        let reference = self.supplies[index].reference.clone();
        let [Some(a), Some(b)] = ["1", "2"].map(|no| self.pin(id, no)) else { return };
        let served = self.runs.iter().any(|r| r.supply == index) || self.partial.contains(&index);
        let upstream: BTreeSet<usize> = [a, b]
            .iter()
            .flat_map(|&n| {
                let all = self.graph.tree(n, true);
                self.feeds.iter().filter(move |f| all.contains_key(&f.node)).map(|f| f.supply)
            })
            .filter(|&i| i != index)
            .collect();
        if upstream.is_empty() {
            // 一次側が交流の電源につながらなければ、二次側の回路は判定できない
            if served {
                self.drop_secondary(index, Some(crate::t!("変圧器 {reference} の一次側が電源につながらないため、判定していません", "The primary side of transformer {reference} is not connected to a supply, so it is not judged")));
                self.fail(id, &BTreeSet::from([index]), SkipReason::NotFed, Text::new("一次側が電源につながらないため、判定していません", "The primary side is not connected to a supply, so it is not judged"));
            }
            return;
        }
        let read = |calc: &Self, keys: &[&str], field, unit| calc.number(id, keys, Some(field), unit).ok().flatten();
        let primary_v = read(self, &["primary_v"], Field::PrimaryV, Unit::Volt);
        let rated_va = read(self, &["rated_va"], Field::RatedVa, Unit::Watt);
        let secondary_v = self.supplies[index].volts;
        let (Some(primary_v), Some(rated_va), Some(secondary_v)) = (primary_v, rated_va, secondary_v) else {
            let missing: Vec<Text> = [
                (Text::new("一次電圧", "primary voltage"), primary_v),
                (Text::new("二次電圧", "secondary voltage"), secondary_v),
                (Text::new("定格容量", "rated capacity"), rated_va),
            ]
            .into_iter()
            .filter(|(_, v)| v.is_none())
            .map(|(n, _)| n)
            .collect();
            let missing = Text::join(&missing, "と", " and ");
            self.drop_secondary(index, Some(crate::t!("変圧器 {reference} のデータが未入力か、読み取れないため、判定していません", "The data of transformer {reference} is empty or cannot be read, so it is not judged")));
            return self.fail(id, &upstream, SkipReason::Other, Text::new(format!("変圧器の{missing}が未入力か、読み取れないため、判定していません"), format!("The {} of the transformer is empty or cannot be read, so it is not judged", missing.get(Lang::En))));
        };
        let load_va = secondary_v * self.runs.iter().filter(|r| r.supply == index).map(|r| r.amps).sum::<f64>();
        let high_va = secondary_v * self.runs.iter().filter(|r| r.supply == index).map(|r| r.high).sum::<f64>();
        let Some(Entity::Symbol(s)) = self.sheet.entities.get(&id) else { return };
        let Some(def) = self.defs.get(s).map(|d| d.into_owned()) else { return };
        // 電流は二次の負荷の換算。定格容量の電流は、上限として別に合計する
        self.primary = Some((load_va / primary_v, rated_va.max(high_va) / primary_v));
        self.sink(id, &def);
        self.primary = None;
        let Some(at) = self.runs.iter().position(|r| self.report.sinks[r.sink].entity_id == id) else {
            // 一次側に電圧がかからないか、決められない
            let reason = crate::t!("変圧器 {reference} の一次側を計算できないため、判定していません", "The primary side of transformer {reference} cannot be calculated, so it is not judged");
            let off = self.elsewhere.contains(&id);
            return self.drop_secondary(index, (!off).then_some(reason));
        };
        let (volts, sink) = (self.runs[at].volts, self.runs[at].sink);
        if ![volts, volts.floor(), volts.round()].contains(&primary_v) {
            self.runs.remove(at);
            (self.report.sinks[sink].amps, self.report.sinks[sink].volts) = (None, None);
            self.drop_secondary(index, Some(crate::t!("変圧器 {reference} の一次電圧が回路の電圧と違うため、判定していません", "The primary voltage of transformer {reference} differs from the circuit voltage, so it is not judged")));
            let reason = crate::t!("一次電圧 {primary_v}V が回路の電圧 {}V と違うため、判定していません", "The primary voltage of {primary_v} V differs from the circuit voltage of {} V, so it is not judged"; volts.round());
            self.skip(id, SkipReason::Other, None, reason.clone());
            self.not_judged(id, reason);
            self.partial.extend(&upstream);
            return;
        }
        if load_va > rated_va + 1e-9 {
            self.report.findings.push(AcFinding {
                code: AcCode::TransformerRating,
                message: crate::t!("{reference}: 二次側の負荷 {}VA が、定格容量 {rated_va}VA を超えています", "{reference}: the secondary load of {} VA exceeds the rated capacity of {rated_va} VA"; load_va.round()),
                reference,
                entity_id: id,
                value: load_va,
                limit: rated_va,
                weight: load_va,
                core: None,
            });
        }
        if self.partial.contains(&index) {
            // 二次側の負荷の一部が分からなければ、一次電流も分からない
            self.report.sinks[sink].amps = None;
            self.partial.extend(&upstream);
        }
    }

    /// 変圧器 `index` の二次側の負荷を、その先の変圧器の負荷も含めて、計算しないものにする。
    /// `reason` が None なら、開いた接点の先で電流が流れないだけなので、指摘しない。
    fn drop_secondary(&mut self, index: usize, reason: Option<Text>) {
        let sinks: Vec<usize> = self.runs.iter().filter(|r| r.supply == index).map(|r| r.sink).collect();
        self.runs.retain(|r| r.supply != index);
        if reason.is_some() {
            self.partial.insert(index);
        } else {
            self.partial.remove(&index);
        }
        for sink in sinks {
            let sink = &mut self.report.sinks[sink];
            (sink.amps, sink.volts) = (None, None);
            let entity = sink.entity_id;
            match reason.clone() {
                Some(reason) => self.skip(entity, SkipReason::Other, None, reason),
                None => self.skip(entity, SkipReason::OpenContact, None, Text::default()),
            }
            if let Some(reason) = reason.clone() {
                self.not_judged(entity, reason);
            }
            self.report.findings.retain(|f| !(f.code == AcCode::TransformerRating && f.entity_id == entity));
            if let Some(next) = self.supplies.iter().position(|s| s.transformer && s.entity_id == entity) {
                self.drop_secondary(next, reason.clone());
            }
        }
    }

    /// 電線と保護機器の電流を合計し、許容電流、定格、電圧降下を調べる。
    fn conductors(&mut self) {
        let mut flow = vec![Flow::default(); self.graph.edges.len()];
        for run in &self.runs {
            for (pole, path) in &run.paths {
                for &e in path {
                    let f = &mut flow[e];
                    f.amps += run.amps;
                    f.high += run.high;
                    f.supply = Some(run.supply);
                    f.single |= !run.three_phase;
                    if *pole == Pole::N {
                        // 中性線は、戻る電流がどの相のものかを数える
                        f.phases.extend(run.paths.iter().map(|p| p.0).filter(|p| *p != Pole::N));
                    }
                }
            }
        }
        self.wires(&flow);
        self.devices(&flow);
        self.drops(&flow);
        // 複数の相で使う中性線は、線ごとではなく電源ごとに1つ知らせる
        let neutral: BTreeSet<usize> = flow.iter().filter(|f| f.shared_neutral()).filter_map(|f| f.supply).collect();
        for i in neutral {
            let reason = Text::new("複数の相の負荷で使う中性線の電流は計算しないため、その部分の電線、保護機器、接点は判定していません", "The current of a neutral shared by loads on several phases is not calculated, so the wires, protective devices and contacts in that part are not judged");
            self.not_judged(self.supplies[i].entity_id, reason);
        }
        // 電流の分からない負荷がある電源は、合計が足りないことを電源にも示す
        let partial: Vec<EntityId> = self.partial.iter().filter(|&&i| self.supplies[i].problem.is_none()).map(|&i| self.supplies[i].entity_id).collect();
        for id in partial {
            self.not_judged(id, Text::new("判定していない負荷があるため、電流と電圧降下は、分かっている負荷の合計が超過している場合だけ指摘します", "Some loads are not judged, so current and voltage drop are reported only when the total of the known loads exceeds the limit"));
        }
    }

    fn wires(&mut self, flow: &[Flow]) {
        let reduction = self.sheet.electrical.reduction_factor;
        // 電線・区間ケーブルの芯ごとの、太さ、結果、定格容量の電流まで見込んだ電流
        let mut wires: BTreeMap<(EntityId, Option<String>), (f64, AcWire, f64)> = BTreeMap::new();
        for (edge, f) in self.graph.edges.iter().zip(flow) {
            let (Some(c), Some(supply)) = (&edge.conductor, f.supply) else { continue };
            // 掛け算の端数 (33×0.7 = 23.0999…) は、比較と表示に出さない
            let limit = crate::rating::ampacity(c.sq).map(|a| (a * reduction * 1e6).round() / 1e6);
            let (_, wire, high) =
                wires.entry((c.entity, c.core.clone())).or_insert((c.sq, AcWire { entity_id: c.entity, cable: c.core.is_some(), amps: 0.0, limit, partial: false }, 0.0));
            wire.partial |= self.partial.contains(&supply) || f.shared_neutral();
            if !f.shared_neutral() {
                wire.amps = wire.amps.max(f.amps);
                *high = high.max(f.high);
            }
        }
        for ((id, core), (sq, wire, high)) in &mut wires {
            let amps = wire.amps;
            // 直流の計算と同じ書き方で、ケーブルと芯を示す
            let (reference, head) = match (core.as_ref(), self.sheet.entities.get(id)) {
                (Some(core), Some(Entity::Cable(c))) => (c.reference.clone(), Some(crate::t!("ケーブル {} の芯 {core}", "core {core} of cable {}"; c.reference))),
                _ => (String::new(), None),
            };
            let sized = head.as_ref().map_or_else(|| crate::t!("電線 {sq}sq", "{sq} sq wire"), |h| Text::new(format!("{h} ({sq}sq)"), format!("{} ({sq} sq)", h.get(Lang::En))));
            let headed = |text: Text| head.as_ref().map_or_else(|| text.clone(), |h| Text::new(format!("{h}: {text}"), format!("{}: {}", h.get(Lang::En), text.get(Lang::En))));
            let mut add = |code, message: Text, value: f64, limit: f64| {
                self.report.findings.push(AcFinding { code, message, reference: reference.clone(), entity_id: *id, value, limit, weight: amps, core: core.clone() });
            };
            if *high <= 0.0 {
                continue;
            }
            match wire.limit {
                _ if *sq <= 0.0 => add(AcCode::WireUnchecked, headed(crate::verify::no_size_message()), amps, 0.0),
                Some(cap) if amps > cap + 1e-9 => {
                    let (note, note_en) = (crate::rating::AMPACITY_SHORT, crate::rating::AMPACITY_SHORT_EN);
                    let current = ampere(amps);
                    add(AcCode::WireAmpacity, Text::new(format!("{sized} の許容電流 {cap}A を、電流 {current} が超えています ({note})"), format!("The current {current} exceeds the ampacity {cap} A of {} ({note_en})", sized.get(Lang::En))), amps, cap);
                }
                Some(cap) if *high > cap + 1e-9 => {
                    wire.partial = true;
                    let why = within_rating(amps, *high, &Text::new("許容電流", "ampacity"), cap);
                    add(AcCode::NotJudged, Text::new(format!("{sized}: {why}"), format!("{}: {}", sized.get(Lang::En), why.get(Lang::En))), 0.0, 0.0);
                }
                Some(_) => {}
                None => add(AcCode::WireUnchecked, headed(crate::rating::unchecked_message(*sq, amps)), amps, 0.0),
            }
        }
        // ケーブルは、余裕の一番少ない芯で表す
        let mut shown: BTreeMap<EntityId, AcWire> = BTreeMap::new();
        for (_, wire, _) in wires.into_values() {
            match shown.get_mut(&wire.entity_id) {
                Some(found) => {
                    let partial = found.partial || wire.partial;
                    if tighter((wire.amps, wire.limit), (found.amps, found.limit)) {
                        *found = wire;
                    }
                    found.partial = partial;
                }
                None => {
                    shown.insert(wire.entity_id, wire);
                }
            }
        }
        self.report.wires = shown.into_values().collect();
    }

    /// 保護機器と接点。
    fn devices(&mut self, flow: &[Flow]) {
        let mut devices: BTreeMap<EntityId, (f64, f64, bool)> = BTreeMap::new();
        for (edge, f) in self.graph.edges.iter().zip(flow) {
            let (Some(id), Some(supply)) = (edge.device, f.supply) else { continue };
            let found = devices.entry(id).or_insert((0.0, 0.0, false));
            found.2 |= self.partial.contains(&supply) || f.shared_neutral();
            if !f.shared_neutral() {
                (found.0, found.1) = (found.0.max(f.amps), found.1.max(f.high));
            }
        }
        for (id, (amps, high, mut partial)) in devices {
            let Some(Entity::Symbol(s)) = self.sheet.entities.get(&id) else { continue };
            let Some(def) = self.defs.get(s).map(|d| d.into_owned()) else { continue };
            let role = crate::electrical::role_of(&def);
            let protective = role == Some(crate::electrical::Role::Protective);
            if !protective && role != Some(crate::electrical::Role::Contact) {
                continue;
            }
            let s = self.raw[&id];
            let reference = label_of(s).to_string();
            let rating = if protective {
                self.number(id, &["rating_a", "rated_a"], Some(Field::RatedA), Unit::Ampere)
                    .ok()
                    .flatten()
                    .or_else(|| crate::rating::rated_current(&s.value).ok().filter(|a| *a > 0.0))
            } else {
                self.number(id, &["contact_a"], Some(Field::ContactA), Unit::Ampere).ok().flatten()
            };
            let (code, what, what_en) = if protective { (AcCode::FuseRating, "保護機器", "protective device") } else { (AcCode::ContactRating, "接点", "contact") };
            let mut add = |code, message: Text, value: f64, limit: f64| {
                self.report.findings.push(AcFinding { code, message, reference: reference.clone(), entity_id: id, value, limit, weight: amps, core: None });
            };
            match rating {
                _ if high <= 0.0 => {}
                Some(limit) if amps > limit + 1e-9 => {
                    add(code, crate::t!("{reference}: {what}の定格 {limit}A を、電流 {} が超えています", "{reference}: the current {} exceeds the {what_en} rating of {limit} A"; ampere(amps)), amps, limit);
                }
                Some(limit) if high > limit + 1e-9 => {
                    partial = true;
                    let why = within_rating(amps, high, &crate::t!("{what}の定格", "{what_en} rating"), limit);
                    add(AcCode::NotJudged, Text::new(format!("{reference}: {why}"), format!("{reference}: {}", why.get(Lang::En))), 0.0, 0.0);
                }
                Some(_) => {}
                None => {
                    let message = crate::t!("{reference}: {what}の定格電流が未入力のため、電流 {} との比較は判定していません", "{reference}: the rated current of the {what_en} is empty, so it is not compared with the current {}"; ampere(amps));
                    add(AcCode::NotJudged, message, 0.0, 0.0);
                }
            }
            self.report.devices.push(AcDevice { entity_id: id, reference, symbol_id: s.symbol_id.clone(), amps, rating, partial });
        }
    }

    fn drops(&mut self, flow: &[Flow]) {
        let limit = self.sheet.electrical.voltage_drop_percent;
        let mut found = Vec::new();
        for run in &self.runs {
            // 端子ごとの Σ(長さ × 電流 ÷ 太さ)。変圧器の定格容量の電流まで見込んだ値も求める
            let sums: Result<Vec<(f64, f64)>, DropReason> = run
                .paths
                .iter()
                .map(|(_, path)| {
                    let mut sum = (0.0, 0.0);
                    let mut wired = false;
                    for &e in path {
                        let Some(c) = &self.graph.edges[e].conductor else { continue };
                        let Some(length) = c.length_m else { return Err(DropReason::NoLength) };
                        if c.sq <= 0.0 {
                            return Err(DropReason::NoSize);
                        }
                        if flow[e].shared_neutral() {
                            return Err(DropReason::SharedNeutral);
                        }
                        if run.three_phase && flow[e].single {
                            return Err(DropReason::Unbalanced);
                        }
                        wired = true;
                        sum = (sum.0 + length * flow[e].amps / c.sq, sum.1 + length * flow[e].high / c.sq);
                    }
                    if wired {
                        Ok(sum)
                    } else {
                        Err(DropReason::NoLength)
                    }
                })
                .collect();
            let drop = |sums: &mut dyn Iterator<Item = f64>| {
                if run.three_phase {
                    K_THREE_PHASE * sums.fold(0.0f64, f64::max) / 1000.0
                } else {
                    K_PER_CONDUCTOR * sums.sum::<f64>() / 1000.0
                }
            };
            let volts = sums.map(|s| (drop(&mut s.iter().map(|x| x.0)), drop(&mut s.iter().map(|x| x.1))));
            let sections = match self.detail {
                Some(id) if id == self.report.sinks[run.sink].entity_id && volts.is_ok() => self.sections(run, flow),
                _ => Vec::new(),
            };
            found.push((run.sink, run.volts, self.partial.contains(&run.supply), run.three_phase, volts, sections));
        }
        for (sink, circuit, partial, three_phase, result, sections) in found {
            let id = self.report.sinks[sink].entity_id;
            let reference = self.report.sinks[sink].reference.clone();
            let (volts, high) = match result {
                Ok(volts) => volts,
                Err(reason) => {
                    self.report.drops.add(LoadDrop::unjudged(id, &reference, Some(circuit), reason));
                    let text = match reason {
                        DropReason::NoSize => Text::new("太さが未入力の電線があるため", "A wire has no size"),
                        DropReason::SharedNeutral => Text::new("中性線を複数の相の負荷で使い、中性線の電流を計算しないため", "The neutral is shared by loads on several phases and its current is not calculated"),
                        DropReason::Unbalanced => Text::new("三相の電線に単相の負荷があり、平衡していないため", "A single-phase load is on the three-phase wires, so they are not balanced"),
                        _ if self.has_unmeasured(sink) => Text::new("長さが未入力の電線があるため", "A wire has no length"),
                        _ => Text::new("電源との間に長さを持つ電線がないため", "No wire with a length lies between the supply and the load"),
                    };
                    self.not_judged(id, Text::new(format!("{text}、電圧降下は判定していません"), format!("{}, so voltage drop is not judged", text.get(Lang::En))));
                    continue;
                }
            };
            let (percent, high) = (volts / circuit * 100.0, high / circuit * 100.0);
            let over = percent > limit + 1e-9;
            let mut record = if over || !(partial || high > limit + 1e-9) {
                LoadDrop::judged(id, &reference, circuit, volts, over)
            } else {
                let reason = if partial { DropReason::PartialCurrent } else { DropReason::TransformerCapacity };
                LoadDrop::unjudged(id, &reference, Some(circuit), reason)
            };
            record.three_phase = three_phase;
            record.sections = sections;
            self.report.drops.add(record);
            if over {
                self.report.findings.push(AcFinding {
                    code: AcCode::VoltageDrop,
                    message: crate::t!("{reference}: 電圧降下 {percent:.2}% ({volts:.2}V) が、上限 {limit}% を超えています", "{reference}: the voltage drop {percent:.2}% ({volts:.2} V) exceeds the limit of {limit}%"),
                    reference,
                    entity_id: id,
                    value: percent,
                    limit,
                    weight: percent,
                    core: None,
                });
            } else if partial {
                // 合計が足りない電流の電圧降下は、値として示さない (電源の指摘が理由を示す)
                continue;
            } else if high > limit + 1e-9 {
                self.not_judged(id, crate::t!("変圧器の定格容量の電流では電圧降下が {high:.2}% になり、上限 {limit}% を超えるため、電圧降下は判定していません", "At the rated capacity current of the transformer the voltage drop is {high:.2}%, which exceeds the limit of {limit}%, so voltage drop is not judged"));
                continue;
            }
            self.report.sinks[sink].drop_percent = Some(percent);
        }
    }

    /// 電圧降下を判定できなかった負荷の経路に、長さが未入力の電線がある。
    fn has_unmeasured(&self, sink: usize) -> bool {
        let edges = self.runs.iter().filter(|r| r.sink == sink).flat_map(|r| &r.paths).flat_map(|p| &p.1);
        edges.filter_map(|&e| self.graph.edges[e].conductor.as_ref()).any(|c| c.length_m.is_none())
    }

    /// 電源から負荷までの区間の内訳。三相は、合計が一番大きい相の経路。
    fn sections(&self, run: &Run, flow: &[Flow]) -> Vec<DropSection> {
        let k = if run.three_phase { K_THREE_PHASE } else { K_PER_CONDUCTOR };
        let drop = |e: usize| {
            self.graph.edges[e].conductor.as_ref().map_or(0.0, |c| k * c.length_m.unwrap_or(0.0) * flow[e].amps / c.sq / 1000.0)
        };
        let mut names: BTreeMap<usize, String> = BTreeMap::new();
        for ((id, pin), node) in &self.pins {
            if let Some(s) = self.raw.get(id) {
                names.entry(*node).or_insert_with(|| format!("{}:{pin}", label_of(s)));
            }
        }
        // 経路は、負荷の端子から電源の端子へ向かう辺の並び
        let load_nodes: Vec<usize> = {
            let id = self.report.sinks[run.sink].entity_id;
            self.pins.iter().filter(|((owner, _), _)| *owner == id).map(|(_, node)| *node).collect()
        };
        let routes: Vec<(&Vec<usize>, usize)> = run
            .paths
            .iter()
            .filter_map(|(_, path)| {
                let first = *path.first()?;
                let start = load_nodes.iter().copied().find(|n| self.graph.edges[first].a == *n || self.graph.edges[first].b == *n)?;
                Some((path, start))
            })
            .collect();
        let total = |path: &Vec<usize>| path.iter().map(|&e| drop(e)).sum::<f64>();
        let shown: Vec<&(&Vec<usize>, usize)> = if run.three_phase {
            routes.iter().max_by(|a, b| total(a.0).total_cmp(&total(b.0))).into_iter().collect()
        } else {
            routes.iter().collect()
        };
        let mut out = Vec::new();
        for (index, (path, start)) in shown.into_iter().enumerate() {
            let mut nodes = vec![*start];
            for &e in path.iter() {
                nodes.push(self.graph.other(e, *nodes.last().expect("起点がある")));
            }
            let mut edges: Vec<usize> = path.to_vec();
            // 1本目は電源から負荷へ、戻りは負荷から電源へ並べる
            if index == 0 {
                nodes.reverse();
                edges.reverse();
            }
            let pieces: Vec<Piece> = edges
                .iter()
                .enumerate()
                .filter_map(|(i, &e)| {
                    let c = self.graph.edges[e].conductor.as_ref()?;
                    Some(Piece {
                        wire: c.entity,
                        core: c.core.as_deref(),
                        drop: drop(e),
                        from: names.get(&nodes[i]).map(String::as_str),
                        to: names.get(&nodes[i + 1]).map(String::as_str),
                    })
                })
                .collect();
            out.extend(crate::voltage_drop::sections(self.sheet, &pieces));
        }
        out
    }

    fn assumptions(&mut self) {
        let contacts = if self.opts.contacts == ContactMode::AsDrawn {
            Text::new("交流の接点と開閉器は、図面の状態と操作の指定で計算しています。直流の回路で電圧がかかるコイルの接点は動作させ、交流のコイルの接点は操作の指定で動かします。", "AC contacts and switches are calculated as drawn and as operated. Contacts of coils energized in the DC circuit operate; contacts of AC coils move only when operated.")
        } else {
            Text::new("交流の接点と開閉器は、すべて閉じているとして計算しています。切り替え接点は両側を順に計算し、一番大きい電流を示します。", "AC contacts and switches are calculated as all closed. Changeover contacts are calculated on both sides in turn and the largest current is shown.")
        };
        self.report.assumptions = [
            Text::new("交流は、定常状態の単相と平衡した三相を式で計算しています。負荷はすべて同時に定格の電流が流れるとし、力率の違いは見込まず電流の大きさを足し合わせます。", "AC is calculated by formulas for steady-state single-phase and balanced three-phase circuits. All loads are assumed to draw rated current at the same time, and current magnitudes are added without considering differences in power factor."),
            contacts,
            Text::new("交流の電圧降下は e = K × 長さ(m) × 電流(A) ÷ (1000 × 太さ(mm2)) で求めます。Kは三相3線式が30.8、単相2線式が35.6 (電線1本あたり17.8) です。電源と変圧器の内部、変圧器より電源側の降下は含みません。", "AC voltage drop is e = K × length (m) × current (A) ÷ (1000 × size (mm2)). K is 30.8 for three-phase three-wire and 35.6 for single-phase two-wire (17.8 per wire). Drops inside supplies and transformers and upstream of transformers are not included."),
            Text::new("変圧器の一次電流は、二次側の負荷の電流を電圧の比で換算した値で、励磁電流を含みません。定格容量の電流にすると超過する電線、保護機器、接点は「判定していません」と示します。", "The primary current of a transformer is the secondary load current converted by the voltage ratio, without excitation current. Wires, protective devices and contacts that would be exceeded at the rated capacity current are shown as \"not judged\"."),
            Text::new("中性線を複数の相で使う場合の電流、突入電流、短絡電流、高調波は計算していません。", "Current in a neutral shared by several phases, inrush current, short-circuit current and harmonics are not calculated."),
            Text::new(AMPACITY_NOTE, AMPACITY_NOTE_EN),
        ]
        .to_vec();
    }
}

impl AcCode {
    fn name(self) -> &'static str {
        match self {
            Self::WireAmpacity => "wire_ampacity",
            Self::WireUnchecked => "wire_unchecked",
            Self::FuseRating => "fuse_rating",
            Self::ContactRating => "contact_rating",
            Self::TransformerRating => "transformer_rating",
            Self::VoltageDrop => "voltage_drop",
            Self::NotJudged => "not_judged",
        }
    }

    fn severity(self) -> Severity {
        match self {
            Self::WireAmpacity => Severity::Error,
            Self::FuseRating | Self::ContactRating | Self::TransformerRating | Self::VoltageDrop => Severity::Warning,
            Self::WireUnchecked | Self::NotJudged => Severity::Info,
        }
    }
}

/// シミュレーションの結果に載せる、交流の計算の要約。
#[derive(Debug, Clone, serde::Serialize, schemars::JsonSchema)]
pub struct AcSummary {
    /// 直流の回路も計算した。
    pub with_dc: bool,
    /// 交流の部品ごとの電流、回路の電圧、電圧降下。
    pub parts: Vec<AcSink>,
}

/// 検証の結果に交流の計算を反映する。`sheet` を指定すると、そのシートの指摘だけを足す。
pub(crate) fn apply_to_report(project: &Project, report: &mut VerifyReport, sheet: Option<SheetId>) {
    let ac = calculate(project, &DeckOptions { contacts: ContactMode::AllClosed { changeover: ContactPosition::Operated }, ..Default::default() });
    if !ac.active {
        return;
    }
    let owner: BTreeMap<EntityId, SheetId> =
        project.real_sheets().flat_map(|s| s.entities.keys().map(|id| (*id, s.id))).collect();
    let shown = |id: &EntityId| sheet.is_none_or(|s| owner.get(id) == Some(&s));
    if sheet.is_some() && !ac.handled.iter().chain(ac.wires.iter().map(|w| &w.entity_id)).any(shown) {
        return;
    }
    // 直流の計算が出す「交流のため判定していない」指摘は、式で計算した結果に置き換える。
    // 定格のない保護機器も、交流の計算が電流を添えて知らせるので、直流の指摘は重ねない
    let unrated: BTreeSet<EntityId> = ac.devices.iter().filter(|d| d.rating.is_none() && d.amps > 0.0).map(|d| d.entity_id).collect();
    report.diagnostics.retain(|d| {
        if d.code == NOT_JUDGED && !d.entity_ids.is_empty() && d.entity_ids.iter().all(|id| unrated.contains(id)) {
            return false;
        }
        let replaced = [NOT_JUDGED, "elec.unreachable_load", "elec.no_current_attr"].contains(&d.code.as_str())
            && !d.entity_ids.is_empty()
            && d.entity_ids.iter().all(|id| ac.handled.contains(id));
        !replaced
    });
    for f in ac.findings.iter().filter(|f| shown(&f.entity_id)) {
        let Some(&sheet_id) = owner.get(&f.entity_id) else { continue };
        report.diagnostics.push(Diagnostic {
            severity: f.code.severity(),
            code: format!("elec.{}", f.code.name()),
            message: f.message.clone(),
            sheet_id,
            entity_ids: vec![f.entity_id],
        });
    }
    for note in ac.contact_notes.iter().filter(|n| n.contacts.iter().any(shown)) {
        let Some(&sheet_id) = note.contacts.first().and_then(|id| owner.get(id)) else { continue };
        report.diagnostics.push(Diagnostic {
            severity: note.severity,
            code: crate::verify::EXCLUSIVE_CONTACTS.into(),
            message: note.message.clone(),
            sheet_id,
            entity_ids: note.contacts.clone(),
        });
    }
    if matches!(report.solve, SolveStatus::NotRun { cause: NotRunCause::NoSource, .. }) {
        report.solve = if ac.nothing_judged(shown) {
            SolveStatus::NotRun { reason: nothing_judged_reason().into(), cause: NotRunCause::NoSource }
        } else {
            SolveStatus::Solved
        };
        report.diagnostics.retain(|d| d.code != "elec.not_evaluated");
    }
    // 接点の定格と変圧器の容量は、交流の計算だけが比べる
    if report.checks.electrical > 0 {
        report.checks.electrical += 2;
    }
    report.assumptions.extend(ac.assumptions);
}

/// シミュレーションの結果に交流の計算を足す。`with_dc` は直流の回路も計算したか。
pub(crate) fn apply_to_simulation(ac: &AcReport, result: &mut SimOpResult, with_dc: bool) {
    let replaced = |ids: &[EntityId]| !ids.is_empty() && ids.iter().all(|id| ac.handled.contains(id));
    result.findings.retain(|f| !(f.code == "sim.not_judged" && replaced(&f.entity_ids)));
    result.findings.extend(ac.findings.iter().map(|f| SimFinding {
        code: format!("sim.{}", f.code.name()),
        severity: f.code.severity(),
        reference: f.reference.clone(),
        entity_ids: vec![f.entity_id],
        value: f.value,
        limit: f.limit,
        message: f.message.clone(),
    }));
    result.findings.sort_by_key(|f| match f.severity {
        Severity::Error => 0,
        Severity::Warning => 1,
        Severity::Info => 2,
    });
    for wire in &ac.wires {
        // 合計が足りない電線は、超過のときだけ値を出す
        let over = wire.limit.is_some_and(|l| wire.amps > l);
        let amps = (!wire.partial || over).then_some(wire.amps);
        let load = EntityLoad {
            entity_id: wire.entity_id,
            kind: LoadKind::Wire,
            amps,
            volts: vec![None, None],
            limit: wire.limit,
            limit_kind: wire.limit.map(|_| LimitKind::WireAmpacity),
            ratio: amps.zip(wire.limit).map(|(a, l)| a / l),
        };
        match result.loads.iter_mut().find(|l| l.entity_id == wire.entity_id) {
            Some(found) if found.amps.is_none_or(|a| a < 1e-6) => *found = load,
            // 直流と交流の芯が混ざるケーブルは、余裕の少ない芯で表す
            Some(found) if wire.cable && amps.is_some_and(|a| tighter((a, wire.limit), (found.amps.unwrap_or(0.0), found.limit))) => *found = load,
            Some(_) => {}
            None => result.loads.push(load),
        }
    }
    let device = |entity_id, reference: &str, symbol_id: &str, volts, amps: Option<f64>, rating: Option<f64>, partial: bool| DeviceResult {
        entity_id,
        reference: reference.to_string(),
        symbol_id: symbol_id.to_string(),
        volts,
        amps,
        rating,
        rating_unit: rating.map(|_| RatingUnit::A),
        unjudged: if amps.is_none() || partial {
            Some(Unjudged::NoCurrent)
        } else {
            rating.is_none().then_some(Unjudged::NoRating)
        },
    };
    // 直流の回路で電流を計算できた部品 (交流を入力とする電源装置の出力など) は、直流の結果を残す
    let calculated: BTreeSet<EntityId> =
        result.devices.iter().filter(|d| d.amps.is_some_and(|a| a.abs() > 1e-6)).map(|d| d.entity_id).collect();
    let replaced: BTreeSet<EntityId> = ac.sinks.iter().map(|s| s.entity_id).chain(ac.devices.iter().map(|d| d.entity_id)).collect();
    result.devices.retain(|d| calculated.contains(&d.entity_id) || !replaced.contains(&d.entity_id));
    result.devices.extend(ac.sinks.iter().filter(|s| !calculated.contains(&s.entity_id)).map(|s| {
        let volts = s.volts.zip(s.drop_percent).map(|(v, p)| v * (1.0 - p / 100.0));
        device(s.entity_id, &s.reference, &s.symbol_id, volts, s.amps, None, false)
    }));
    result.devices.extend(ac.devices.iter().filter(|d| !calculated.contains(&d.entity_id)).map(|d| device(d.entity_id, &d.reference, &d.symbol_id, None, (!d.partial || d.rating.is_some_and(|r| d.amps > r)).then_some(d.amps), d.rating, d.partial)));
    result.devices.sort_by(|a, b| crate::natural::natural_cmp(&a.reference, &b.reference));
    result.assumptions.extend(ac.assumptions.iter().cloned());
    result.ac = Some(AcSummary { with_dc, parts: ac.sinks.clone() });
}

/// 直流の回路がない図面の、交流の計算の結果。
pub(crate) fn simulation_of(ac: &AcReport) -> SimOpResult {
    let mut result = SimOpResult {
        voltage: ac.voltage,
        nets: Vec::new(),
        components: Vec::new(),
        warnings: Vec::new(),
        findings: Vec::new(),
        loads: Vec::new(),
        devices: Vec::new(),
        status: if ac.nothing_judged(|_| true) {
            SolveStatus::NotRun { reason: nothing_judged_reason().into(), cause: NotRunCause::NoSource }
        } else {
            SolveStatus::Solved
        },
        assumptions: Vec::new(),
        operated: Vec::new(),
        auto_operated: Vec::new(),
        ac: None,
        not_calculated: Vec::new(),
        unstable: None,
    };
    apply_to_simulation(ac, &mut result, false);
    result
}

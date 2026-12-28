//! 負荷ごとの電圧降下の値。検証 ([`crate::verify`]) と交流の計算 ([`crate::ac_calc`]) が指摘を作るときの値を
//! そのまま返すので、検証の指摘とシミュレーションの「電圧降下」の表は食い違わない。
//!
//! 直流は、接点を閉じた状態で計算した解の、負荷の両端と電源の電圧の差。交流は式の値。

use std::collections::{BTreeMap, VecDeque};

use serde::Serialize;

use crate::model::{Entity, Project, Sheet, SheetId};
use crate::spice::{ContactMode, DeckOptions, ElementKind, SpiceDeck, SpiceElement};
use crate::symbol::ContactPosition;
use crate::EntityId;

/// 電圧降下を判定していない理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DropReason {
    /// 経路に、長さが未入力の電線がある。
    NoLength,
    /// 経路に、太さが未入力の電線がある。
    NoSize,
    /// 負荷の電流が分からない。
    NoCurrent,
    /// 給電する電源を1つに決められない。
    NoSupply,
    /// この条件では電流が流れない。
    NotEnergized,
    /// 電源の電圧を読み取れない。
    UnreadableSupply,
    /// 電流の分からない負荷がある電源につながる (交流)。
    PartialCurrent,
    /// 中性線を複数の相の負荷で使う (交流)。
    SharedNeutral,
    /// 三相の電線に単相の負荷があり、平衡していない。
    Unbalanced,
    /// 変圧器の定格容量の電流では限度を超える。
    TransformerCapacity,
}

/// 電源から負荷までの経路の1区間。
#[derive(Debug, Clone, Serialize, schemars::JsonSchema)]
pub struct DropSection {
    /// 区間の両端 (`参照記号:ピン`)。
    pub from: String,
    pub to: String,
    pub color: String,
    pub sq: f64,
    /// 長さが未入力の電線があれば None。
    pub length_m: Option<f64>,
    pub drop: f64,
    /// 区間の電線 (図面で経路を示す)。
    pub wire_ids: Vec<EntityId>,
}

/// 負荷1つの電圧降下。
#[derive(Debug, Clone, Serialize, schemars::JsonSchema)]
pub struct LoadDrop {
    pub entity_id: EntityId,
    pub reference: String,
    pub supply_volts: Option<f64>,
    /// 判定していなければ、次の3つは None。
    pub load_volts: Option<f64>,
    pub drop: Option<f64>,
    pub percent: Option<f64>,
    /// 限度を超えている (検証の指摘と同じ)。
    pub over: bool,
    /// 三相 (値は線間)。
    pub three_phase: bool,
    /// 回路計算ができず、近似計算で求めた値。
    pub approximate: bool,
    pub reason: Option<DropReason>,
    /// 区間ごとの内訳 (求められた負荷だけ)。
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sections: Vec<DropSection>,
}

impl LoadDrop {
    pub(crate) fn unjudged(entity_id: EntityId, reference: &str, supply_volts: Option<f64>, reason: DropReason) -> Self {
        Self {
            entity_id,
            reference: reference.to_string(),
            supply_volts,
            load_volts: None,
            drop: None,
            percent: None,
            over: false,
            three_phase: false,
            approximate: false,
            reason: Some(reason),
            sections: Vec::new(),
        }
    }

    pub(crate) fn judged(entity_id: EntityId, reference: &str, supply_volts: f64, drop: f64, over: bool) -> Self {
        Self {
            entity_id,
            reference: reference.to_string(),
            supply_volts: Some(supply_volts),
            load_volts: Some(supply_volts - drop),
            drop: Some(drop),
            percent: Some(if supply_volts > 1e-9 { drop / supply_volts * 100.0 } else { 0.0 }),
            over,
            three_phase: false,
            approximate: false,
            reason: None,
            sections: Vec::new(),
        }
    }

    /// 重いほうを残すための順位。超過、判定していない、限度内、電流が流れない、の順。
    /// 接点のある状態だけで判定できないときも、ほかの状態の「限度内」で隠さない。
    fn rank(&self) -> (u8, f64) {
        let weight = match self.reason {
            _ if self.over => 3,
            Some(DropReason::NotEnergized) => 0,
            Some(_) => 2,
            None => 1,
        };
        (weight, self.percent.unwrap_or(-1.0))
    }
}

/// 集めている電圧降下の値。`detail` の負荷だけ、区間の内訳も作る。
#[derive(Debug, Default)]
pub(crate) struct Drops {
    /// 値を使わない検証では、経路をたどらない。
    pub unused: bool,
    pub detail: Option<EntityId>,
    pub loads: BTreeMap<EntityId, LoadDrop>,
}

impl Drops {
    pub(crate) fn of(detail: Option<EntityId>) -> Self {
        Self { detail, ..Default::default() }
    }

    /// 値を使わない検証に渡すもの。
    pub(crate) fn unused() -> Self {
        Self { unused: true, ..Default::default() }
    }

    /// 同じ条件の、空のもの。
    pub(crate) fn like(&self) -> Self {
        Self { unused: self.unused, detail: self.detail, loads: BTreeMap::new() }
    }

    /// 接点の状態ごとの値のうち、重いほうを残す。
    pub(crate) fn add(&mut self, load: LoadDrop) {
        if self.unused {
            return;
        }
        match self.loads.get_mut(&load.entity_id) {
            Some(kept) => {
                if load.rank().partial_cmp(&kept.rank()) == Some(std::cmp::Ordering::Greater) {
                    *kept = load;
                }
            }
            None => {
                self.loads.insert(load.entity_id, load);
            }
        }
    }

    pub(crate) fn merge(&mut self, other: Drops) {
        other.loads.into_values().for_each(|load| self.add(load));
    }
}

/// 1つの区間にまとめる前の、経路の電線1本分。
pub(crate) struct Piece<'a> {
    pub wire: EntityId,
    /// ケーブルなら、芯の呼び。
    pub core: Option<&'a str>,
    pub drop: f64,
    pub from: Option<&'a str>,
    pub to: Option<&'a str>,
}

fn with_wires((mut section, wire_ids): (DropSection, Vec<EntityId>)) -> DropSection {
    section.wire_ids = wire_ids;
    section
}

/// 端子の名前で区切りながら、電線を区間にまとめる。`pieces` は経路の順 (`from` から `to` へ)。
pub(crate) fn sections(sheet: &Sheet, pieces: &[Piece]) -> Vec<DropSection> {
    let mut out = Vec::new();
    let mut open: Option<(DropSection, Vec<EntityId>)> = None;
    for piece in pieces {
        let (color, sq, length) = match sheet.entities.get(&piece.wire) {
            Some(Entity::Wire(w)) => (w.color.clone(), w.sq, w.length_m),
            Some(Entity::Cable(c)) => (String::new(), piece.core.map_or(c.sq, |name| c.core_sq(name)), c.length_m),
            _ => continue,
        };
        let length = length.filter(|l| *l > 0.0);
        let (section, wires) = open.get_or_insert_with(|| {
            let from = piece.from.unwrap_or_default().to_string();
            (DropSection { from, to: String::new(), color, sq, length_m: Some(0.0), drop: 0.0, wire_ids: Vec::new() }, Vec::new())
        });
        section.drop += piece.drop;
        // 分かれた電線の区間は、長さを1回だけ数える
        if !wires.contains(&piece.wire) {
            wires.push(piece.wire);
            section.length_m = section.length_m.zip(length).map(|(a, b)| a + b);
        }
        if let Some(to) = piece.to {
            section.to = to.to_string();
            out.extend(open.take().map(with_wires));
        }
    }
    out.extend(open.map(with_wires));
    out
}

/// 直流の解の、導体でつながる道。
pub(crate) struct Routes<'a> {
    adjacent: BTreeMap<&'a str, Vec<(&'a str, &'a SpiceElement)>>,
    /// 起点の節点ごとの、各節点から起点へ向かう次の一歩。
    trees: BTreeMap<&'a str, BTreeMap<&'a str, (&'a str, &'a SpiceElement)>>,
    /// 素子の名前ごとの、同じ閉路に入る素子のまとまり。
    loop_of: BTreeMap<&'a str, usize>,
    /// まとまりごとの、長さか太さのない電線がある理由。
    gaps: BTreeMap<usize, DropReason>,
}

/// 電線かケーブルの芯に、長さか太さがない理由。
fn gap_of(sheet: &Sheet, el: &SpiceElement) -> Option<DropReason> {
    let (length, sq) = match (sheet.entities.get(&el.entity_id)?, &el.kind) {
        (Entity::Wire(w), _) => (w.length_m, w.sq),
        (Entity::Cable(c), ElementKind::CableCore(core)) => (c.length_m, c.core_sq(core)),
        _ => return None,
    };
    if length.is_none_or(|l| l <= 0.0) {
        Some(DropReason::NoLength)
    } else {
        (sq <= 0.0).then_some(DropReason::NoSize)
    }
}

/// 辺を、同じ閉路に入るものどうしのまとまりに分ける (関節点で分けた二重連結成分)。戻り値は辺ごとの番号。
fn loops(node_count: usize, edges: &[(usize, usize)]) -> Vec<usize> {
    let mut adjacent: Vec<Vec<(usize, usize)>> = vec![Vec::new(); node_count];
    for (e, &(a, b)) in edges.iter().enumerate().filter(|(_, (a, b))| a != b) {
        adjacent[a].push((b, e));
        adjacent[b].push((a, e));
    }
    let mut group = vec![usize::MAX; edges.len()];
    let (mut order, mut low) = (vec![0usize; node_count], vec![0usize; node_count]);
    let (mut clock, mut groups) = (0, 0);
    let mut open: Vec<usize> = Vec::new();
    for root in 0..node_count {
        if order[root] != 0 {
            continue;
        }
        clock += 1;
        (order[root], low[root]) = (clock, clock);
        // (節点, 来た辺, 次に見る隣)
        let mut stack = vec![(root, usize::MAX, 0usize)];
        while let Some(top) = stack.last_mut() {
            let (at, came) = (top.0, top.1);
            if let Some(&(to, e)) = adjacent[at].get(top.2) {
                top.2 += 1;
                if e == came {
                    continue;
                }
                if order[to] == 0 {
                    open.push(e);
                    clock += 1;
                    (order[to], low[to]) = (clock, clock);
                    stack.push((to, e, 0));
                } else if order[to] < order[at] {
                    open.push(e);
                    low[at] = low[at].min(order[to]);
                }
                continue;
            }
            stack.pop();
            let Some(&(parent, ..)) = stack.last() else { continue };
            low[parent] = low[parent].min(low[at]);
            if low[at] >= order[parent] {
                while let Some(e) = open.pop() {
                    group[e] = groups;
                    if e == came {
                        break;
                    }
                }
                groups += 1;
            }
        }
    }
    group
}

impl<'a> Routes<'a> {
    pub(crate) fn new(sheet: &Sheet, deck: &'a SpiceDeck) -> Self {
        let mut adjacent: BTreeMap<&str, Vec<(&str, &SpiceElement)>> = BTreeMap::new();
        for el in deck.wire_elements.iter().chain(&deck.cable_elements).chain(&deck.component_elements) {
            if el.kind.conducts() {
                adjacent.entry(el.node_a.as_str()).or_default().push((el.node_b.as_str(), el));
                adjacent.entry(el.node_b.as_str()).or_default().push((el.node_a.as_str(), el));
            }
        }
        // 電源の両端は電圧が決まっているので、並列の電源どうしも閉路になる
        let mut nodes: BTreeMap<&str, usize> = BTreeMap::new();
        let mut node = |name: &'a str| {
            let next = nodes.len();
            *nodes.entry(name).or_insert(next)
        };
        let elements = deck.wire_elements.iter().chain(&deck.cable_elements).chain(&deck.component_elements);
        let conductors: Vec<&SpiceElement> = elements.filter(|el| el.kind.conducts()).collect();
        let mut edges: Vec<(usize, usize)> = conductors.iter().map(|el| (node(&el.node_a), node(&el.node_b))).collect();
        edges.extend(deck.supplies.iter().map(|s| (node(&s.plus), node(&s.minus))));
        let group = loops(nodes.len(), &edges);
        let (mut loop_of, mut gaps) = (BTreeMap::new(), BTreeMap::new());
        for (el, &group) in conductors.iter().zip(&group).filter(|(_, group)| **group != usize::MAX) {
            loop_of.insert(el.name.as_str(), group);
            if let Some(gap) = gap_of(sheet, el) {
                let kept = gaps.entry(group).or_insert(gap);
                if gap == DropReason::NoLength {
                    *kept = gap;
                }
            }
        }
        Self { adjacent, trees: BTreeMap::new(), loop_of, gaps }
    }

    /// 電源 (`supply`) から負荷 (`load`) までの往復の素子と節点。行きは電源から、戻りは負荷から並べる。
    pub(crate) fn round_trip(&mut self, supply: (&'a str, &'a str), load: (&'a str, &'a str)) -> Vec<(Vec<&'a str>, Vec<&'a SpiceElement>)> {
        // 電源を起点にすると、同じ電源の負荷がたどった結果を使い回せる
        let out = self.path(load.0, supply.0).map(|(mut nodes, mut elements)| {
            nodes.reverse();
            elements.reverse();
            (nodes, elements)
        });
        out.into_iter().chain(self.path(load.1, supply.1)).collect()
    }

    /// 経路の電圧降下を決める電線 (経路と、それと並列の電線) に、長さか太さのないものがあればその理由。
    pub(crate) fn gap(&self, trip: &[(Vec<&'a str>, Vec<&'a SpiceElement>)]) -> Option<DropReason> {
        let groups = trip.iter().flat_map(|(_, elements)| elements).filter_map(|el| self.loop_of.get(el.name.as_str()));
        let found: Vec<DropReason> = groups.filter_map(|group| self.gaps.get(group).copied()).collect();
        found.iter().copied().find(|r| *r == DropReason::NoLength).or(found.first().copied())
    }

    /// `from` から `root` までの素子と、通る節点 (素子より1つ多い)。つながらなければ None。
    pub(crate) fn path(&mut self, from: &'a str, root: &'a str) -> Option<(Vec<&'a str>, Vec<&'a SpiceElement>)> {
        let adjacent = &self.adjacent;
        let tree = self.trees.entry(root).or_insert_with(|| {
            let mut next = BTreeMap::new();
            let mut queue = VecDeque::from([root]);
            while let Some(at) = queue.pop_front() {
                for &(to, el) in adjacent.get(at).into_iter().flatten() {
                    if to != root && !next.contains_key(to) {
                        next.insert(to, (at, el));
                        queue.push_back(to);
                    }
                }
            }
            next
        });
        let (mut nodes, mut elements) = (vec![from], Vec::new());
        let mut at = from;
        while at != root {
            let &(to, el) = tree.get(at)?;
            (at, _) = (to, nodes.push(to));
            elements.push(el);
        }
        Some((nodes, elements))
    }
}

/// 節点ごとの、部品の端子の名前 (`参照記号:ピン`)。
pub(crate) fn pin_names<'a>(sheet: &Sheet, deck: &'a SpiceDeck) -> BTreeMap<&'a str, String> {
    let name = |id: &EntityId, pin: &str| match sheet.entities.get(id) {
        Some(Entity::Symbol(s)) if !s.reference.is_empty() => Some(format!("{}:{pin}", s.reference)),
        _ => None,
    };
    let mut out = BTreeMap::new();
    for (id, pins) in &deck.pin_nodes {
        for (pin, node) in pins {
            if let Some(name) = name(id, pin) {
                out.entry(node.as_str()).or_insert(name);
            }
        }
    }
    // 端子台のように同じ番号が両側にある端子は、もう一方の節点にも名前を付ける
    for el in &deck.component_elements {
        if let ElementKind::Pin(pin) = &el.kind {
            if let Some(name) = name(&el.entity_id, pin) {
                out.entry(el.node_a.as_str()).or_insert_with(|| name.clone());
                out.entry(el.node_b.as_str()).or_insert(name);
            }
        }
    }
    out
}

/// 「電圧降下」の表。
#[derive(Debug, Clone, Serialize, schemars::JsonSchema)]
pub struct VoltageDrops {
    /// 限度 (電源電圧に対する割合、%)。
    pub limit_percent: f64,
    /// 割合の大きい順。判定していない負荷は後ろ (参照記号順)。
    pub loads: Vec<LoadDrop>,
}

/// 負荷ごとの電圧降下。`sheet` が整えバリアントならそのシート、それ以外はプロジェクト全体。
/// `overrides` は計算ケースの属性の置き換え。`detail` の負荷は、区間の内訳も返す。
pub fn voltage_drops(
    project: &Project,
    sheet: Option<SheetId>,
    overrides: &BTreeMap<String, BTreeMap<String, String>>,
    detail: Option<EntityId>,
) -> VoltageDrops {
    voltage_drops_with(crate::ngspice::find_ngspice().as_deref(), project, sheet, overrides, detail)
}

pub(crate) fn voltage_drops_with(
    exe: Option<&std::path::Path>,
    project: &Project,
    sheet: Option<SheetId>,
    overrides: &BTreeMap<String, BTreeMap<String, String>>,
    detail: Option<EntityId>,
) -> VoltageDrops {
    // 計算ケースの参照記号は、同じ記号のデバイスを区別した名前で書かれている
    let mut project = crate::device_view::distinct_view(project);
    if !overrides.is_empty() {
        for sheet in &mut project.to_mut().sheets {
            for entity in sheet.entities.values_mut() {
                if let Entity::Symbol(s) = entity {
                    if let Some(attrs) = overrides.get(&s.reference) {
                        s.attrs.extend(attrs.iter().map(|(k, v)| (k.clone(), v.clone())));
                    }
                }
            }
        }
    }
    let variant = sheet.and_then(|id| project.sheet(id)).filter(|s| s.is_variant()).map(|s| s.id);
    let mut drops = crate::verify::dc_drops(&project, variant, exe, detail);
    if variant.is_none() {
        // 検証が指摘を作る交流の計算と同じ条件
        let opts = DeckOptions { contacts: ContactMode::AllClosed { changeover: ContactPosition::Operated }, ..Default::default() };
        let ac = crate::ac_calc::calculate_with(&project, &opts, detail);
        for sink in ac.sinks.iter().filter(|s| s.amps.is_none()) {
            use crate::not_calculated::SkipReason;
            // 電流の分からない交流の負荷も、直流と同じく一覧に出す
            if matches!(ac.skipped.get(&sink.entity_id), Some((SkipReason::NoCurrent | SkipReason::NoPowerFactor, ..))) {
                drops.loads.insert(sink.entity_id, LoadDrop::unjudged(sink.entity_id, &sink.reference, None, DropReason::NoCurrent));
            }
        }
        for load in ac.drops.loads.into_values() {
            // 交流の負荷は、交流の計算の値にする
            drops.loads.insert(load.entity_id, load);
        }
    }
    let mut loads: Vec<LoadDrop> = drops.loads.into_values().collect();
    loads.sort_by(|a, b| {
        a.percent
            .is_none()
            .cmp(&b.percent.is_none())
            .then_with(|| b.percent.unwrap_or(0.0).total_cmp(&a.percent.unwrap_or(0.0)))
            .then_with(|| crate::natural::natural_cmp(&a.reference, &b.reference))
            .then(a.entity_id.cmp(&b.entity_id))
    });
    VoltageDrops { limit_percent: project.electrical.voltage_drop_percent, loads }
}

#[cfg(test)]
#[path = "voltage_drop_tests.rs"]
mod tests;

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
            reason: None,
            sections: Vec::new(),
        }
    }

    /// 重いほうを残すための順位。超過、判定できた値、判定していない、の順。
    fn rank(&self) -> (bool, bool, f64) {
        (self.over, self.reason.is_none(), self.percent.unwrap_or(-1.0))
    }
}

/// 集めている電圧降下の値。`detail` の負荷だけ、区間の内訳も作る。
#[derive(Debug, Default)]
pub(crate) struct Drops {
    pub detail: Option<EntityId>,
    pub loads: BTreeMap<EntityId, LoadDrop>,
}

impl Drops {
    pub(crate) fn of(detail: Option<EntityId>) -> Self {
        Self { detail, loads: BTreeMap::new() }
    }

    /// 接点の状態ごとの値のうち、重いほうを残す。
    pub(crate) fn add(&mut self, load: LoadDrop) {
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
}

impl<'a> Routes<'a> {
    pub(crate) fn new(deck: &'a SpiceDeck) -> Self {
        let mut adjacent: BTreeMap<&str, Vec<(&str, &SpiceElement)>> = BTreeMap::new();
        for el in deck.wire_elements.iter().chain(&deck.cable_elements).chain(&deck.component_elements) {
            if el.kind.conducts() {
                adjacent.entry(el.node_a.as_str()).or_default().push((el.node_b.as_str(), el));
                adjacent.entry(el.node_b.as_str()).or_default().push((el.node_a.as_str(), el));
            }
        }
        Self { adjacent, trees: BTreeMap::new() }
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
    let mut project = std::borrow::Cow::Borrowed(project);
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
        for load in crate::ac_calc::calculate_with(&project, &opts, detail).drops.loads.into_values() {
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

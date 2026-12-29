//! 保護の確認 (設計 `2026-12-25-electrical-model-design.md` 段階6、レベル5)。定格どうしの比較だけを行う。
//!
//! - 電線とケーブルの芯の許容電流と、一番近い上流の保護機器の定格
//! - 保護機器の遮断容量と、電源に入力した短絡電流
//! - 1つのネットでの直流と交流の混在、保護接地の有無
//!
//! 保護機器を取り除いてもつながったままの範囲を「区画」と呼ぶ。区画の上流の保護機器は、区画の境にあって、
//! 反対側が電源の端子に届くもの。電源の戻り側 (0V側、中性線側) の区画は、そこにつながる負荷に給電する
//! 保護機器で判定する。戻り側の極だけの保護機器では、電圧側の電線を適合としない。
//! 保護協調と動作特性曲線は判定しない。
//!
//! 比較できない電線 (電源から最初の保護機器まで、保護機器のない図面など) は、理由とシートごとに1件の
//! 「判定していません」にまとめる。黙って通さない。

use crate::lang::{Lang, Text};
use crate::t;
use std::collections::{BTreeMap, BTreeSet};

use crate::ac_calc::{Topology, TopoEdge};
use crate::diagnostic::{Diagnostic, Severity};
use crate::electrical::{role_of, Field, RatingValue, Role};
use crate::model::{Entity, Project, Sheet, SheetId, SymbolInstance};
use crate::potential::{Pole, PotentialKind};
use crate::rating::{ampacity, AMPACITY_SHORT, AMPACITY_SHORT_EN};
use crate::relay_xref::{relay_role, RelayRole};
use crate::spice::DeckOptions;
use crate::symbol::{DefIndex, SimRole, SymbolDef};
use crate::verify::{VerifyReport, NOT_JUDGED};
use crate::EntityId;

pub const EXCEEDS_WIRE: &str = "elec.protection_exceeds_wire";
pub const BREAKING_CAPACITY: &str = "elec.breaking_capacity";
pub const VOLTAGE_CLASS_MIXED: &str = "elec.voltage_class_mixed";
pub const PE_MISSING: &str = "elec.pe_missing";

/// 計算の前提に添える、保護の確認の範囲。
const ASSUMPTION: (&str, &str) = (
    "保護の確認は定格どうしの比較です。保護協調 (選択性)、動作特性曲線、短絡電流の計算は判定していません。遮断容量は、電源に入力した短絡電流と比べます。電圧の区分は直流と交流の違いを比べ、電圧の高さによる区分は判定していません。保護接地は、PEのピンがある部品の接続と、交流の電源がある図面に保護接地があるかを確認します。",
    "The protection check compares ratings. Coordination (selectivity), trip curves and short-circuit current calculation are not judged. Breaking capacity is compared with the short-circuit current entered on the supply. Voltage class compares DC and AC only; classes by voltage level are not judged. Protective earth is checked for the connection of parts with a PE pin and for the presence of protective earth on drawings with an AC supply.",
);

/// 判定の結果。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Verdict {
    Pass,
    NotJudged,
    Excess,
}

/// 保護機器1つ。
#[derive(Debug, Clone)]
pub(crate) struct Guard {
    pub id: EntityId,
    pub reference: String,
    pub kind: Option<String>,
    pub rating: Option<f64>,
    pub breaking_ka: Option<f64>,
    /// つながる電源に入力した短絡電流の最大。
    pub short_circuit_ka: Option<f64>,
    /// 判定に使う電線と芯の本数。
    pub wires: usize,
    /// 一番細い電線の太さ (sq) と、低減係数を掛けた許容電流 (表にない太さは None)。
    pub thinnest: Option<(f64, Option<f64>)>,
    pub wire_verdict: Verdict,
    /// 遮断容量の判定。None は対象外 (サーマルリレー)。
    pub breaking_verdict: Option<Verdict>,
    /// 超過と、判定していない理由。
    pub notes: BTreeSet<Text>,
}

#[derive(Debug, Clone)]
struct Finding {
    severity: Severity,
    code: &'static str,
    message: Text,
    entity_ids: Vec<EntityId>,
}

/// 「判定していません」は、理由とシートごとに1件にまとめる。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Reason {
    /// 図面に保護機器がない。
    NoDevice,
    /// 電源と最初の保護機器の間。
    Lead,
    Unprotected,
    /// PLCの出力など、部品を通して給電する。
    ThroughPart,
    /// 戻り側に、相手側の回路が分からないコネクタがつながる。
    Connector,
    NoLoad,
    NotFed,
    Unrated(usize),
    Merged(usize),
    /// 並列に使う極。
    Paralleled(usize),
    NoSize,
    NotInTable,
}

impl Reason {
    /// 保護機器一覧に載せる理由。
    fn note(self) -> Text {
        match self {
            Self::NoDevice | Self::Lead | Self::NotFed | Self::ThroughPart => Text::new("電源か負荷とのつながりをたどれない電線は判定していません", "Wires whose connection to a supply or load cannot be traced are not judged"),
            Self::NoLoad => Text::new("負荷が見つからない戻り側の電線は判定していません", "Return wires with no load found are not judged"),
            Self::Unprotected => Text::new("保護機器を通らない回路と共用する電線は判定していません", "Wires shared with a circuit that does not pass through a protective device are not judged"),
            Self::Connector => Text::new("コネクタの相手側の回路と共用する電線は判定していません", "Wires shared with the circuit on the other side of a connector are not judged"),
            Self::Unrated(_) => Text::new("定格電流が未入力か読み取れない保護機器があるため、電線は判定していません", "Wires are not judged because a protective device has an empty or unreadable rated current"),
            Self::Merged(_) => Text::new("ほかの保護機器と電流が合流する電線は判定していません", "Wires where current merges with other protective devices are not judged"),
            Self::Paralleled(_) => Text::new("極を並列に使う電線は判定していません", "Wires using poles in parallel are not judged"),
            Self::NoSize => Text::new("太さが未入力の電線は判定していません", "Wires with no size are not judged"),
            Self::NotInTable => Text::new("太さが許容電流の表の範囲外の電線は判定していません", "Wires with a size outside the ampacity table are not judged"),
        }
    }
}

/// 遮断容量を判定していない理由。シートと理由ごとに1件にまとめる。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum BreakingGap {
    NoCapacity,
    NoField,
    NoShortCircuit,
    SeveralSources,
}

impl BreakingGap {
    fn note(self) -> Text {
        match self {
            Self::NoCapacity => Text::new("遮断容量が未入力か読み取れないため、短絡電流との比較は判定していません", "The breaking capacity is empty or cannot be read, so it is not compared with the short-circuit current"),
            Self::NoField => Text::new("変圧器と電源装置の出力側は短絡電流を入力できないため、遮断容量は判定していません", "A short-circuit current cannot be entered for the output of transformers and power supplies, so the breaking capacity is not judged"),
            Self::NoShortCircuit => Text::new("電源の短絡電流が未入力か読み取れないため、遮断容量は判定していません", "The short-circuit current of the supply is empty or cannot be read, so the breaking capacity is not judged"),
            Self::SeveralSources => Text::new("複数の電源の短絡電流の合計は計算しないため、遮断容量は判定していません", "The total short-circuit current of several supplies is not calculated, so the breaking capacity is not judged"),
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct Analysis {
    pub guards: Vec<Guard>,
    findings: Vec<Finding>,
    /// 理由ごとの、判定していない電線。
    skipped: BTreeMap<Reason, BTreeSet<EntityId>>,
    /// 合流する保護機器の組。[`Reason::Merged`] の番号。
    merged: Vec<Vec<usize>>,
    /// 遮断容量を判定していない保護機器。
    breaking_gaps: BTreeMap<BreakingGap, Vec<usize>>,
    owner: BTreeMap<EntityId, SheetId>,
    /// 電源か保護機器がある。
    active: bool,
}

/// 保護機器として扱う部品。断路器は電流を遮断する保護をしないので含めない。
pub(crate) fn is_guard(def: &SymbolDef) -> bool {
    role_of(def) == Some(Role::Protective) && !def.id.starts_with("disconnector")
}

fn label(s: &SymbolInstance) -> &str {
    if s.reference.is_empty() {
        &s.symbol_id
    } else {
        &s.reference
    }
}

/// シンボルの属性、入力値、部品の値の順に読む (「電気特性」の表示と同じ順)。読めない属性は値なしとする。
fn number(topology: &Topology, s: &SymbolInstance, key: &str, field: Field) -> Option<f64> {
    if let Some(written) = s.attrs.get(key).filter(|t| !t.trim().is_empty()) {
        return match crate::electrical::parse_input(field, &RatingValue::Text(written.clone())) {
            Ok(RatingValue::Number(n)) => Some(n).filter(|n| n.is_finite() && *n > 0.0),
            _ => None,
        };
    }
    match topology.ratings.get(&s.id)?.get(&field)? {
        RatingValue::Number(n) => Some(*n),
        RatingValue::Text(t) => t.trim().parse().ok(),
    }
    .filter(|n| n.is_finite() && *n > 0.0)
}

fn text(topology: &Topology, s: &SymbolInstance, key: &str, field: Field) -> Option<String> {
    if let Some(found) = s.attrs.get(key).filter(|t| !t.trim().is_empty()) {
        return Some(found.clone());
    }
    match topology.ratings.get(&s.id)?.get(&field)? {
        RatingValue::Number(n) => Some(n.to_string()),
        RatingValue::Text(t) => Some(t.clone()),
    }
}

/// 電源の端子のピン番号と、戻り側 (0V側、中性線側) の端子か。
fn source_pins(def: &SymbolDef) -> Vec<(String, bool)> {
    let own = |numbers: &[&str]| numbers.iter().enumerate().map(|(i, n)| (n.to_string(), i == 1)).collect();
    match def.id.as_str() {
        "ac3_source" => ["L1", "L2", "L3", "N"].iter().map(|n| (n.to_string(), *n == "N")).collect(),
        "ac_source" => own(&["1", "2"]),
        "transformer" | "rectifier_bridge" => own(&["3", "4"]),
        "battery" => own(&def.pins.iter().map(|p| p.number.as_str()).collect::<Vec<_>>()),
        _ => match &def.sim {
            Some(sim) if sim.role == SimRole::Source => own(&sim.pins.iter().take(2).map(String::as_str).collect::<Vec<_>>()),
            Some(sim) if sim.role == SimRole::Converter => own(&sim.pins.iter().skip(2).map(String::as_str).collect::<Vec<_>>()),
            _ => Vec::new(),
        },
    }
}

/// 電源の端子1つ。
#[derive(Debug, Clone, Copy)]
struct Feed {
    node: usize,
    /// 0V側か中性線側。
    back: bool,
}

/// 相手側の回路が図面のつながりに入らないコネクタ。
fn open_connector(id: &str) -> bool {
    crate::mate::is_connector_instance(id) && id != "connector_contact"
}

fn symbols_of(topology: &Topology) -> impl Iterator<Item = &SymbolInstance> {
    topology.sheet.entities.values().filter_map(|e| match e {
        Entity::Symbol(s) => Some(s),
        _ => None,
    })
}

/// 区画の電線の限度。許容電流と比べる値と、判定できないときの理由。
struct Limit {
    /// 一覧で電線を数える保護機器。
    devices: Vec<usize>,
    /// この定格が許容電流を超えれば、超過といえる保護機器。
    over: Option<(usize, f64)>,
    /// 許容電流がこの値以上なら適合。
    bound: Option<f64>,
    /// どちらでもないときの理由。
    reason: Reason,
}

impl Limit {
    fn unjudged(reason: Reason) -> Self {
        Self { devices: Vec::new(), over: None, bound: None, reason }
    }
}

/// 負荷を通して見つけた、区画に電流を流す保護機器。
#[derive(Default)]
struct Feeders {
    ids: BTreeSet<usize>,
    /// 保護機器を通らずに電源につながる負荷がある。
    unprotected: bool,
    /// 相手側の分からないコネクタがある。
    unknown: bool,
}

#[derive(Default)]
struct Zones {
    of_node: Vec<usize>,
    supplied: Vec<bool>,
    earthed: Vec<bool>,
    /// 相手側の分からないコネクタがつながる。
    open: Vec<bool>,
    /// 保護機器をはさんで隣り合う区画と、その保護機器の番号。
    across: Vec<Vec<(usize, usize)>>,
    /// 負荷をはさんで隣り合う区画。
    loads: Vec<Vec<usize>>,
    /// 保護機器を通ると、電源の電圧側の端子に届く。
    live: Vec<bool>,
    /// 保護機器を通ると、電源の戻り側の端子に届く。
    back: Vec<bool>,
    /// 電源の端子までに通る保護機器の数。
    distance: Vec<usize>,
    /// 同じ2つの区画の間で並列になる極の数 (保護機器ごと)。
    poles: Vec<usize>,
}

impl Zones {
    /// `from` から `without` を通らずに、電源の端子のある区画へ届く。
    fn reaches_supply(&self, from: usize, without: usize) -> bool {
        // 電源に近い側は、`without` を通らない近道がある
        if self.distance[from] != usize::MAX && self.distance[from] <= self.distance[without] {
            return true;
        }
        let mut seen = BTreeSet::from([without, from]);
        let mut queue = vec![from];
        while let Some(z) = queue.pop() {
            if self.supplied[z] {
                return true;
            }
            for &(next, _) in &self.across[z] {
                if seen.insert(next) {
                    queue.push(next);
                }
            }
        }
        false
    }

    fn upstream(&self, zone: usize) -> BTreeSet<usize> {
        self.across[zone].iter().filter(|(far, _)| self.reaches_supply(*far, zone)).map(|&(_, device)| device).collect()
    }

    /// 区画につながる負荷に、電圧側から給電する保護機器。
    fn feeders(&self, zone: usize) -> Feeders {
        let mut found = Feeders { unknown: self.open[zone], ..Default::default() };
        let mut seen = BTreeSet::from([zone]);
        let mut queue = vec![zone];
        while let Some(at) = queue.pop() {
            for &next in &self.loads[at] {
                if !seen.insert(next) {
                    continue;
                }
                if self.live[next] {
                    if self.supplied[next] {
                        found.unprotected = true;
                    } else {
                        found.ids.extend(self.upstream(next));
                    }
                } else if !self.back[next] {
                    // 電源に直接届かない区画 (直列の負荷の間、PLCの出力など)
                    found.unknown |= self.open[next];
                    queue.push(next);
                }
            }
        }
        found
    }

    /// 定格の合計。定格の分からない機器があれば None。
    fn total(&self, ids: &BTreeSet<usize>, guards: &[Guard]) -> Option<f64> {
        ids.iter().map(|&i| Some(guards[i].rating? * self.poles[i] as f64)).sum()
    }

    /// 保護機器 `ids` の電流が流れる電線の限度。
    fn behind(&self, ids: &BTreeSet<usize>, over: bool, analysis: &mut Analysis) -> Limit {
        let guards = &analysis.guards;
        let bound = self.total(ids, guards);
        let largest = ids.iter().filter_map(|&i| Some((i, guards[i].rating?))).max_by(|a, b| a.1.total_cmp(&b.1));
        let reason = if let Some(&i) = ids.iter().find(|&&i| guards[i].rating.is_none()) {
            Reason::Unrated(i)
        } else if let (1, Some(&i)) = (ids.len(), ids.first()) {
            Reason::Paralleled(i)
        } else {
            let set: Vec<usize> = ids.iter().copied().collect();
            Reason::Merged(analysis.merged.iter().position(|m| *m == set).unwrap_or_else(|| {
                analysis.merged.push(set);
                analysis.merged.len() - 1
            }))
        };
        Limit { devices: ids.iter().copied().collect(), over: largest.filter(|_| over), bound, reason }
    }

    /// 区画の電線の限度。保護接地だけの区画は None。
    fn limit(&self, zone: usize, analysis: &mut Analysis) -> Option<Limit> {
        let connected = self.live[zone] || self.back[zone];
        if self.earthed[zone] && !connected {
            return None;
        }
        if analysis.guards.is_empty() {
            return Some(Limit::unjudged(Reason::NoDevice));
        }
        if self.supplied[zone] && self.loads[zone].is_empty() && !self.open[zone] && !self.across[zone].is_empty() {
            return Some(Limit::unjudged(Reason::Lead));
        }
        if self.live[zone] {
            if self.supplied[zone] {
                return Some(Limit::unjudged(Reason::Unprotected));
            }
            return Some(self.behind(&self.upstream(zone), true, analysis));
        }
        let found = self.feeders(zone);
        if !connected {
            // 部品を通した電流は部品が制限することがあるので、超過とはしない
            let judged = !found.unprotected && !found.unknown && !found.ids.is_empty();
            let reason = if found.unprotected || !found.ids.is_empty() { Reason::ThroughPart } else { Reason::NotFed };
            let bound = judged.then(|| self.total(&found.ids, &analysis.guards)).flatten();
            return Some(Limit { bound, ..Limit::unjudged(reason) });
        }
        // 戻り側。戻り側の極がある保護機器は、合計の電流の限度になる
        let own = if self.supplied[zone] { BTreeSet::new() } else { self.upstream(zone) };
        let own_total = if own.is_empty() { None } else { self.total(&own, &analysis.guards) };
        let every = |ids: &BTreeSet<usize>| ids.union(&own).copied().collect::<Vec<_>>();
        let open = if found.unknown { Some(Reason::Connector) } else if found.unprotected { Some(Reason::Unprotected) } else { None };
        if let Some(reason) = open {
            if reason == Reason::Unprotected && !own.is_empty() {
                let limit = self.behind(&own, true, analysis);
                return Some(Limit { devices: every(&found.ids), ..limit });
            }
            return Some(Limit { devices: every(&found.ids), over: None, bound: own_total, reason });
        }
        if found.ids.is_empty() {
            return Some(Limit { devices: every(&found.ids), over: None, bound: own_total, reason: Reason::NoLoad });
        }
        // 複数の保護機器の回路が共用する電線は、片方の定格だけでは超過といえない
        let limit = self.behind(&found.ids, found.ids.len() == 1, analysis);
        let bound = [limit.bound, own_total].into_iter().flatten().min_by(f64::total_cmp);
        Some(Limit { devices: every(&found.ids), bound, ..limit })
    }
}

/// `whole` はプロジェクト全体の図面か (シート1枚では、保護接地が別のシートにあるかもしれない)。
pub(crate) fn analyze(project: &Project, whole: bool) -> Analysis {
    let topology = crate::ac_calc::topology(project);
    let mut analysis = Analysis {
        owner: project.real_sheets().flat_map(|s| s.entities.keys().map(|id| (*id, s.id))).collect(),
        ..Default::default()
    };
    let defs = DefIndex::new(&topology.symbols);
    let opts = DeckOptions::default();
    let mut guard_of: BTreeMap<EntityId, usize> = BTreeMap::new();
    let mut sources: BTreeMap<EntityId, Vec<Feed>> = BTreeMap::new();
    let mut open_nodes: Vec<usize> = Vec::new();
    let mut load_nodes: Vec<Vec<usize>> = Vec::new();
    let mut earth_nodes: Vec<usize> = Vec::new();
    for s in symbols_of(&topology) {
        let Some(def) = defs.get(s) else { continue };
        let node = |no: &String| topology.pins.get(&(s.id, no.trim().to_string())).copied();
        if is_guard(&def) {
            guard_of.insert(s.id, analysis.guards.len());
            // サーマルリレーのヒータは、種類を入力しなければサーマルリレー
            let kind = text(&topology, s, "protective_kind", Field::ProtectiveKind)
                .or_else(|| (s.symbol_id == crate::device_table::OVERLOAD_HEATER_ID).then(|| "thermal".to_string()));
            analysis.guards.push(Guard {
                id: s.id,
                reference: label(s).to_string(),
                // サーマルリレーは短絡電流を遮断する機器ではない
                breaking_verdict: (kind.as_deref().map(str::trim) != Some("thermal")).then_some(Verdict::NotJudged),
                kind,
                rating: opts.fuse_rating(s).filter(|a| *a > 0.0),
                breaking_ka: number(&topology, s, "breaking_ka", Field::BreakingKa),
                short_circuit_ka: None,
                wires: 0,
                thinnest: None,
                wire_verdict: Verdict::NotJudged,
                notes: BTreeSet::new(),
            });
        }
        let supplies: Vec<Feed> = source_pins(&def)
            .iter()
            .filter_map(|(no, back)| {
                // 電圧側の2線から取る単相は、ネットに指定した相に従う
                let net = topology.net_of.get(&(s.id, no.trim().to_string())).and_then(|&n| topology.potentials.nets.get(n));
                let back = match net.and_then(|n| n.pole) {
                    Some(Pole::L | Pole::L1 | Pole::L2 | Pole::L3) => false,
                    Some(Pole::N) => true,
                    _ => *back,
                };
                Some(Feed { node: node(no)?, back })
            })
            .collect();
        if !supplies.is_empty() {
            sources.insert(s.id, supplies);
        }
        if open_connector(&def.id) {
            open_nodes.extend(def.pins.iter().filter_map(|p| node(&p.number)));
        } else {
            if let Some(numbers) = crate::ac_calc::sink_pins(&def) {
                load_nodes.push(numbers.iter().filter_map(node).collect());
            }
        }
        let earth = def.id == "earth_protective";
        for pin in def.pins.iter().filter(|p| earth || p.number == "PE" || p.name == "PE") {
            earth_nodes.extend(node(&pin.number));
        }
    }
    analysis.active = !sources.is_empty() || !analysis.guards.is_empty();

    let zones = zones(&topology, &guard_of, &sources, &load_nodes, &earth_nodes, &open_nodes);
    if analysis.active {
        judge_wires(&topology, &zones, &mut analysis);
    }
    judge_breaking(&topology, &defs, &zones, &sources, &mut analysis);
    judge_voltage_class(&topology, &defs, &mut analysis);
    judge_earth(&topology, &defs, whole, &mut analysis);
    analysis
}

fn zones(
    topology: &Topology,
    guard_of: &BTreeMap<EntityId, usize>,
    sources: &BTreeMap<EntityId, Vec<Feed>>,
    load_nodes: &[Vec<usize>],
    earth_nodes: &[usize],
    open_nodes: &[usize],
) -> Zones {
    let guard = |e: &TopoEdge| e.device.and_then(|id| guard_of.get(&id).copied());
    let mut groups: crate::spice::Groups<usize> = crate::spice::Groups::new();
    for e in topology.edges.iter().filter(|e| guard(e).is_none()) {
        groups.union(&e.a, &e.b);
    }
    let mut ids: BTreeMap<usize, usize> = BTreeMap::new();
    let of_node: Vec<usize> = (0..topology.nodes)
        .map(|n| {
            let root = groups.find(&n);
            let next = ids.len();
            *ids.entry(root).or_insert(next)
        })
        .collect();
    let count = ids.len();
    let mut zones = Zones {
        supplied: vec![false; count],
        earthed: vec![false; count],
        open: vec![false; count],
        across: vec![Vec::new(); count],
        loads: vec![Vec::new(); count],
        poles: vec![1; guard_of.len()],
        of_node,
        ..Default::default()
    };
    for &node in earth_nodes {
        zones.earthed[zones.of_node[node]] = true;
    }
    for &node in open_nodes {
        zones.open[zones.of_node[node]] = true;
    }
    let mut poles: BTreeMap<(usize, usize, usize), usize> = BTreeMap::new();
    for e in &topology.edges {
        let Some(device) = guard(e) else { continue };
        let (a, b) = (zones.of_node[e.a], zones.of_node[e.b]);
        if a != b {
            zones.across[a].push((b, device));
            zones.across[b].push((a, device));
            let count = poles.entry((device, a.min(b), a.max(b))).or_default();
            *count += 1;
            zones.poles[device] = zones.poles[device].max(*count);
        }
    }
    for nodes in load_nodes {
        let own: BTreeSet<usize> = nodes.iter().map(|&n| zones.of_node[n]).collect();
        for &a in &own {
            zones.loads[a].extend(own.iter().copied().filter(|&b| b != a));
        }
    }
    for loads in &mut zones.loads {
        loads.sort_unstable();
        loads.dedup();
    }
    let feeds = |back: bool| -> Vec<usize> {
        sources.values().flatten().filter(|f| f.back == back).map(|f| zones.of_node[f.node]).collect()
    };
    let (live, back) = (zones.distances(&feeds(false)), zones.distances(&feeds(true)));
    zones.distance = live.iter().zip(&back).map(|(a, b)| *a.min(b)).collect();
    zones.supplied = zones.distance.iter().map(|d| *d == 0).collect();
    zones.live = live.iter().map(|d| *d != usize::MAX).collect();
    zones.back = back.iter().map(|d| *d != usize::MAX).collect();
    zones
}

impl Zones {
    /// 区画 `from` から、保護機器をはさんで隣へ進んだ回数。届かなければ [`usize::MAX`]。
    fn distances(&self, from: &[usize]) -> Vec<usize> {
        let mut out = vec![usize::MAX; self.across.len()];
        let mut queue: std::collections::VecDeque<usize> = from.iter().copied().collect();
        for &z in from {
            out[z] = 0;
        }
        while let Some(z) = queue.pop_front() {
            for &(next, _) in &self.across[z] {
                if out[next] == usize::MAX {
                    out[next] = out[z] + 1;
                    queue.push_back(next);
                }
            }
        }
        out
    }
}

/// 掛け算の端数 (33×0.7 = 23.0999…) は、比較と表示に出さない。
fn rounded(amps: f64) -> f64 {
    (amps * 1e6).round() / 1e6
}

/// 電線と芯を、区画ごとに判定する。1本の電線は1つの区画に入る (途中に保護機器をはさまない)。
fn judge_wires(topology: &Topology, zones: &Zones, analysis: &mut Analysis) {
    let reduction = topology.sheet.electrical.reduction_factor;
    let mut by_zone: BTreeMap<usize, BTreeMap<(EntityId, Option<&str>), f64>> = BTreeMap::new();
    for edge in &topology.edges {
        let Some((id, core, sq)) = &edge.conductor else { continue };
        by_zone.entry(zones.of_node[edge.a]).or_default().insert((*id, core.as_deref()), *sq);
    }
    for (zone, wires) in by_zone {
        let Some(limit) = zones.limit(zone, analysis) else { continue };
        let rated = limit.over.is_some() || limit.bound.is_some();
        let mut reasons: BTreeSet<Reason> = BTreeSet::new();
        let mut thinnest: Option<(f64, Option<f64>)> = None;
        for (&(id, core), &sq) in &wires {
            let cap = ampacity(sq).map(|a| rounded(a * reduction));
            if sq > 0.0 && thinnest.is_none_or(|(least, _)| sq < least) {
                thinnest = Some((sq, cap));
            }
            let reason = match cap {
                _ if rated && sq <= 0.0 => Reason::NoSize,
                None if rated => Reason::NotInTable,
                Some(cap) if limit.bound.is_some_and(|b| b <= cap + 1e-9) => continue,
                Some(cap) if limit.over.is_some_and(|(_, r)| r > cap + 1e-9) => {
                    let (i, rating) = limit.over.expect("上で確かめた");
                    exceeds(topology, analysis, i, rating, (id, core, sq), cap);
                    continue;
                }
                _ => limit.reason,
            };
            reasons.insert(reason);
            analysis.skipped.entry(reason).or_default().insert(id);
        }
        for &i in &limit.devices {
            let guard = &mut analysis.guards[i];
            // 最初の電線で「未判定」から始める
            if guard.wires == 0 && guard.wire_verdict == Verdict::NotJudged {
                guard.wire_verdict = Verdict::Pass;
            }
            guard.wires += wires.len();
            if let Some(found) = thinnest.filter(|t| guard.thinnest.is_none_or(|own| t.0 < own.0)) {
                guard.thinnest = Some(found);
            }
            if !reasons.is_empty() {
                guard.wire_verdict = guard.wire_verdict.max(Verdict::NotJudged);
                guard.notes.extend(reasons.iter().map(|r| r.note()));
            }
        }
    }
}

/// 許容電流より定格の大きい保護機器の指摘。
fn exceeds(topology: &Topology, analysis: &mut Analysis, device: usize, rating: f64, wire: (EntityId, Option<&str>, f64), cap: f64) {
    let (id, core, sq) = wire;
    let name = match (core, topology.sheet.entities.get(&id)) {
        (Some(core), Some(Entity::Cable(c))) => t!("ケーブル {} の芯 {core} ({sq}sq)", "core {core} of cable {} ({sq} sq)"; c.reference),
        _ => t!("電線 {sq}sq", "{sq} sq wire"),
    };
    let guard = &mut analysis.guards[device];
    let message = Text::new(
        format!("{} の定格電流 {rating}A が、{name}の許容電流 {cap}A を超えています ({AMPACITY_SHORT})", guard.reference),
        format!("The rated current {rating} A of {} exceeds the ampacity {cap} A of {} ({AMPACITY_SHORT_EN})", guard.reference, name.get(Lang::En)),
    );
    guard.wire_verdict = Verdict::Excess;
    guard.notes.insert(Text::new(format!("定格電流が{name}の許容電流 {cap}A を超えています"), format!("The rated current exceeds the ampacity {cap} A of {}", name.get(Lang::En))));
    analysis.findings.push(Finding { severity: Severity::Warning, code: EXCEEDS_WIRE, message, entity_ids: vec![id, guard.id] });
}

fn judge_breaking(
    topology: &Topology,
    defs: &DefIndex,
    zones: &Zones,
    sources: &BTreeMap<EntityId, Vec<Feed>>,
    analysis: &mut Analysis,
) {
    let by_id: BTreeMap<EntityId, &SymbolInstance> = symbols_of(topology).map(|s| (s.id, s)).collect();
    // 区画ごとの、電源とその端子が戻り側か
    let mut feeds: BTreeMap<usize, Vec<(EntityId, bool)>> = BTreeMap::new();
    for (&id, terminals) in sources {
        for f in terminals {
            feeds.entry(zones.of_node[f.node]).or_default().push((id, f.back));
        }
    }
    let mut own: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); analysis.guards.len()];
    for (zone, next) in zones.across.iter().enumerate() {
        for &(_, device) in next {
            own[device].insert(zone);
        }
    }
    let mut visited = vec![usize::MAX; zones.across.len()];
    for i in 0..analysis.guards.len() {
        if analysis.guards[i].breaking_verdict.is_none() {
            continue;
        }
        let id = analysis.guards[i].id;
        // この機器を通らずに届く電源。0V側と中性線側は電源どうしで共用するので、電圧側で届く電源を先に採る
        let (mut live, mut back) = (BTreeSet::new(), BTreeSet::new());
        let mut queue: Vec<usize> = own[i].iter().copied().collect();
        for &z in &queue {
            visited[z] = i;
        }
        while let Some(z) = queue.pop() {
            for &(source, returns) in feeds.get(&z).into_iter().flatten() {
                if returns { back.insert(source) } else { live.insert(source) };
            }
            for &(next, device) in &zones.across[z] {
                if device != i && visited[next] != i {
                    visited[next] = i;
                    queue.push(next);
                }
            }
        }
        let feeding = if live.is_empty() { back } else { live };
        let values: Vec<(&SymbolInstance, Option<f64>)> =
            feeding.iter().map(|s| (by_id[s], number(topology, by_id[s], "short_circuit_ka", Field::ShortCircuitKa))).collect();
        let largest = values.iter().filter_map(|(s, v)| v.map(|v| (*s, v))).max_by(|a, b| a.1.total_cmp(&b.1));
        analysis.guards[i].short_circuit_ka = largest.map(|(_, v)| v);
        let Some(breaking) = analysis.guards[i].breaking_ka else {
            let written = text(topology, by_id[&id], "breaking_ka", Field::BreakingKa).is_some();
            if largest.is_some() || written {
                analysis.breaking_gaps.entry(BreakingGap::NoCapacity).or_default().push(i);
            }
            continue;
        };
        if values.is_empty() {
            continue;
        }
        if let Some((source, short)) = largest.filter(|(_, short)| *short > breaking) {
            let guard = &mut analysis.guards[i];
            let message = t!("{}: 遮断容量 {breaking}kA が、電源 {} の短絡電流 {short}kA より小さい値です", "{}: the breaking capacity {breaking} kA is lower than the short-circuit current {short} kA of supply {}"; guard.reference, label(source));
            guard.breaking_verdict = Some(Verdict::Excess);
            guard.notes.insert(Text::new("遮断容量が電源の短絡電流より小さい値です", "The breaking capacity is lower than the short-circuit current of the supply"));
            analysis.findings.push(Finding { severity: Severity::Error, code: BREAKING_CAPACITY, message, entity_ids: vec![id, source.id] });
            continue;
        }
        let without_field = |s: &SymbolInstance| defs.get(s).is_some_and(|d| role_of(&d) != Some(Role::Source));
        let gap = if values.iter().any(|(s, v)| v.is_none() && without_field(s)) {
            BreakingGap::NoField
        } else if values.iter().any(|(_, v)| v.is_none()) {
            BreakingGap::NoShortCircuit
        } else if values.len() > 1 {
            BreakingGap::SeveralSources
        } else {
            analysis.guards[i].breaking_verdict = Some(Verdict::Pass);
            continue;
        };
        analysis.breaking_gaps.entry(gap).or_default().push(i);
    }
}

/// 部品が使う電源の種類。書かれていなければ None。true は交流。
fn alternating_part(topology: &Topology, s: &SymbolInstance, def: &SymbolDef) -> Option<bool> {
    let coil = relay_role(&def.id) == Some(RelayRole::Coil);
    let consumes = coil || crate::verify::draws_current(def) || def.id.starts_with("motor");
    if !consumes || !source_pins(def).is_empty() {
        return None;
    }
    let (system, system_field, volts, volts_field) =
        if coil { ("coil_system", Field::CoilSystem, "coil_v", Field::CoilV) } else { ("system", Field::System, "rated_v", Field::RatedV) };
    match text(topology, s, system, system_field).as_deref().map(str::trim) {
        Some("dc") => return Some(false),
        Some("ac1" | "ac3") => return Some(true),
        _ => {}
    }
    if let Some(found) = text(topology, s, volts, volts_field).and_then(|t| crate::rating::marked_alternating(&t)) {
        return Some(found);
    }
    // コイルの値の欄に電流があれば、接点の定格とみなす
    let contact = coil && !matches!(crate::rating::written_current(&s.value), Ok(None));
    if let Some(found) = (!contact).then(|| crate::rating::marked_alternating(&s.value)).flatten() {
        return Some(found);
    }
    match def.id.as_str() {
        "motor_dc" => Some(false),
        "motor_1ph" | "motor_3ph" | crate::verify::SIX_LEAD_MOTOR_ID => Some(true),
        _ => None,
    }
}

/// ネットごとのピン。
fn pins_by_net(topology: &Topology) -> Vec<Vec<(EntityId, &str)>> {
    let mut nets: Vec<Vec<(EntityId, &str)>> = vec![Vec::new(); topology.potentials.nets.len()];
    for ((id, pin), &net) in &topology.net_of {
        if let Some(found) = nets.get_mut(net) {
            found.push((*id, pin.as_str()));
        }
    }
    nets
}

/// ネットに保護接地の印か端子、または指定がある。
fn on_earth(topology: &Topology, net: usize, pins: &[(EntityId, &str)]) -> bool {
    topology.potentials.nets[net].kind == PotentialKind::Pe
        || pins.iter().any(|(id, pin)| match topology.sheet.entities.get(id) {
            Some(Entity::Symbol(s)) => s.symbol_id == "earth_protective" || (s.symbol_id == "ac3_source" && *pin == "PE"),
            _ => false,
        })
}

fn judge_voltage_class(topology: &Topology, defs: &DefIndex, analysis: &mut Analysis) {
    let mut reported: BTreeSet<Vec<EntityId>> = BTreeSet::new();
    for (i, pins) in pins_by_net(topology).iter().enumerate() {
        let net = &topology.potentials.nets[i];
        // 電位の食い違いは、別の指摘が知らせる。接地した0Vと中性線は、同じ導体になることがある
        if net.conflicted || on_earth(topology, i, pins) {
            continue;
        }
        let mut parts: BTreeMap<EntityId, (bool, String)> = BTreeMap::new();
        for (id, pin) in pins {
            let Some(Entity::Symbol(s)) = topology.sheet.entities.get(id) else { continue };
            let Some(def) = defs.get(s).filter(|_| *pin != "PE") else { continue };
            if let Some(alternating) = alternating_part(topology, s, &def) {
                parts.insert(*id, (alternating, label(s).to_string()));
            }
        }
        let supplied = match net.kind {
            PotentialKind::Ac => Some(true),
            PotentialKind::Dc => Some(false),
            _ => None,
        };
        let has = |alternating: bool| supplied == Some(alternating) || parts.values().any(|p| p.0 == alternating);
        if !(has(true) && has(false)) {
            continue;
        }
        // ネットの電位と違う部品。電位がなければ、食い違う部品すべて
        let ids: Vec<EntityId> = parts.iter().filter(|(_, p)| supplied != Some(p.0)).map(|(id, _)| *id).collect();
        if !reported.insert(ids.clone()) {
            continue;
        }
        let side = |alternating: bool| {
            let mut names: Vec<&str> = parts.values().filter(|p| p.0 == alternating).map(|p| p.1.as_str()).collect();
            if supplied == Some(alternating) {
                names.extend(net.supplies.iter().map(String::as_str));
            }
            names.join(", ")
        };
        let message = t!("ネット「{}」に、交流と直流が混在しています (交流: {}、直流: {})", "Net \"{}\" has both AC and DC (AC: {}, DC: {})"; net.name, side(true), side(false));
        analysis.findings.push(Finding { severity: Severity::Warning, code: VOLTAGE_CLASS_MIXED, message, entity_ids: ids });
    }
}

fn judge_earth(topology: &Topology, defs: &DefIndex, whole: bool, analysis: &mut Analysis) {
    let nets = pins_by_net(topology);
    let opts = DeckOptions::default();
    let mut supply: Option<&SymbolInstance> = None;
    let mut present = false;
    for s in symbols_of(topology) {
        let Some(def) = defs.get(s) else { continue };
        present |= def.id == "earth_protective";
        if def.id == "ac_source" || def.id == "ac3_source" {
            supply = supply.or(Some(s));
        } else if def.id == "battery" || def.sim.as_ref().is_some_and(|sim| sim.role == SimRole::Source) {
            if opts.alternating_supply(s, "voltage") {
                supply = supply.or(Some(s));
            }
        }
        if !source_pins(&def).is_empty() {
            continue;
        }
        for pin in def.pins.iter().filter(|p| p.number == "PE" || p.name == "PE") {
            let net = topology.net_of.get(&(s.id, pin.number.trim().to_string())).copied();
            if net.is_some_and(|n| on_earth(topology, n, &nets[n])) {
                continue;
            }
            let mated = |n: usize| {
                nets[n].iter().any(|(id, _)| {
                    matches!(topology.sheet.entities.get(id), Some(Entity::Symbol(c)) if open_connector(&c.symbol_id))
                })
            };
            let name = label(s);
            let (severity, code, message) = if net.is_some_and(mated) {
                let message = t!("{name}: PEのピンがコネクタの相手側につながるため、保護接地は判定していません", "{name}: the PE pin connects to the other side of a connector, so protective earth is not judged");
                (Severity::Info, NOT_JUDGED, message)
            } else if net.is_some_and(|n| topology.potentials.nets[n].name.eq_ignore_ascii_case("PE")) {
                let message = t!("{name}: ネット名がPEですが、保護接地の印か電位の指定がないため、保護接地は判定していません", "{name}: the net is named PE but has no protective earth symbol or potential definition, so protective earth is not judged");
                (Severity::Info, NOT_JUDGED, message)
            } else {
                (Severity::Warning, PE_MISSING, t!("{name}: PEのピンが保護接地につながっていません", "{name}: the PE pin is not connected to protective earth"))
            };
            analysis.findings.push(Finding { severity, code, message, entity_ids: vec![s.id] });
        }
    }
    present |= nets.iter().enumerate().any(|(i, pins)| {
        on_earth(topology, i, pins) && (pins.len() > 1 || !topology.potentials.nets[i].labels.is_empty())
    });
    if let Some(s) = supply.filter(|_| whole && !present) {
        let message = t!("交流の電源 {} がありますが、図面に保護接地がありません。保護接地が必要か確認してください", "There is an AC supply {}, but the drawing has no protective earth. Check whether protective earth is required"; label(s));
        analysis.findings.push(Finding { severity: Severity::Warning, code: PE_MISSING, message, entity_ids: vec![s.id] });
    }
}

impl Analysis {
    /// 保護機器一覧に載せる、遮断容量を判定していない理由。
    pub(crate) fn breaking_note(&self, guard: usize) -> Text {
        self.breaking_gaps
            .iter()
            .find(|(_, guards)| guards.binary_search(&guard).is_ok())
            .map_or_else(|| Text::new("遮断容量と短絡電流が未入力です", "Breaking capacity and short-circuit current are empty"), |(gap, _)| gap.note())
    }

    fn skipped_message(&self, reason: Reason, count: usize) -> Text {
        match reason {
            Reason::NoDevice => t!("保護機器がないため、電線 {count}本は、許容電流と保護機器の定格との比較を判定していません", "There is no protective device, so {count} wires are not compared between ampacity and protective device rating"),
            Reason::Lead => t!("電源と最初の保護機器の間の電線 {count}本は、上流に保護機器がないため、保護機器の定格との比較を判定していません", "{count} wires between the supply and the first protective device have no protective device upstream, so they are not compared with a protective device rating"),
            Reason::Unprotected => t!("保護機器を通らずに電源の端子につながる電線 {count}本は、保護機器の定格との比較を判定していません (電源装置の出力の制限値は保護機器とみなしません)", "{count} wires connected to supply terminals without passing through a protective device are not compared with a protective device rating (the output limit of a power supply is not treated as a protective device)"),
            Reason::ThroughPart => t!("部品を通して電源につながる電線 {count}本 (PLCの出力など) は、保護機器の定格との比較を判定していません", "{count} wires connected to the supply through a part (such as PLC outputs) are not compared with a protective device rating"),
            Reason::Connector => t!("コネクタの相手側の回路の電流が流れる可能性がある戻り側の電線 {count}本は、保護機器の定格との比較を判定していません", "{count} return wires that may carry current of the circuit on the other side of a connector are not compared with a protective device rating"),
            Reason::NoLoad => t!("負荷が見つからない戻り側の電線 {count}本は、保護機器の定格との比較を判定していません", "{count} return wires with no load found are not compared with a protective device rating"),
            Reason::NotFed => t!("電源とのつながりをたどれない電線 {count}本は、保護機器の定格との比較を判定していません (コネクタの相手側から給電する回路を含みます)", "{count} wires whose connection to a supply cannot be traced are not compared with a protective device rating (including circuits fed from the other side of a connector)"),
            Reason::Unrated(i) => t!("{} の定格電流が未入力か読み取れないため、電線 {count}本は定格との比較を判定していません", "The rated current of {} is empty or cannot be read, so {count} wires are not compared with the rating"; self.guards[i].reference),
            Reason::Merged(at) => {
                let names = self.names(&self.merged[at]);
                Text::new(format!("{names} の電流が合流する電線 {count}本は、定格の合計が許容電流を超えるため、判定していません"), format!("{count} wires where the current of {} merges are not judged because the sum of ratings exceeds the ampacity", names.get(Lang::En)))
            }
            Reason::Paralleled(i) => t!("{} の極を並列に使う電線 {count}本は、定格の合計が許容電流を超えるため、判定していません", "{count} wires using poles of {} in parallel are not judged because the sum of ratings exceeds the ampacity"; self.guards[i].reference),
            Reason::NoSize => t!("太さ (sq) が未入力の電線 {count}本は、保護機器の定格との比較を判定していません", "{count} wires with no size (sq) are not compared with a protective device rating"),
            Reason::NotInTable => t!("太さが許容電流の表の範囲外の電線 {count}本は、保護機器の定格との比較を判定していません", "{count} wires with a size outside the ampacity table are not compared with a protective device rating"),
        }
    }

    /// 保護機器の参照記号。多いときは先頭だけを書く (指摘は全部の部品を示す)。
    fn names(&self, ids: &[usize]) -> Text {
        const SHOWN: usize = 5;
        let shown = ids.iter().take(SHOWN).map(|&i| self.guards[i].reference.as_str()).collect::<Vec<_>>().join(", ");
        if ids.len() > SHOWN {
            t!("{shown} ほか{}台", "{shown} and {} more"; ids.len() - SHOWN)
        } else {
            shown.into()
        }
    }

    fn add_assumptions(&self, assumptions: &mut Vec<Text>) {
        if !self.active {
            return;
        }
        assumptions.push(Text::new(ASSUMPTION.0, ASSUMPTION.1));
    }

    /// 指摘をシートごとに作る。`others` はほかの検査の指摘で、同じことを2回知らせないために使う。
    fn diagnostics(&self, others: &[Diagnostic]) -> Vec<Diagnostic> {
        // 太さの指摘が出た電線と、定格の指摘が出た機器
        let sized: BTreeSet<EntityId> =
            others.iter().filter(|d| d.code == "elec.wire_unchecked").flat_map(|d| d.entity_ids.iter().copied()).collect();
        let told: BTreeSet<EntityId> = others
            .iter()
            .filter(|d| d.code == NOT_JUDGED && d.entity_ids.len() == 1 && d.message.contains("定格"))
            .map(|d| d.entity_ids[0])
            .collect();
        let mut out = Vec::new();
        for f in &self.findings {
            let Some(&sheet_id) = f.entity_ids.iter().find_map(|id| self.owner.get(id)) else { continue };
            out.push(Diagnostic { severity: f.severity, code: f.code.into(), message: f.message.clone(), sheet_id, entity_ids: f.entity_ids.clone() });
        }
        for (&gap, guards) in &self.breaking_gaps {
            let mut sheets: BTreeMap<SheetId, Vec<usize>> = BTreeMap::new();
            for &i in guards {
                if let Some(&sheet) = self.owner.get(&self.guards[i].id) {
                    sheets.entry(sheet).or_default().push(i);
                }
            }
            for (sheet_id, found) in sheets {
                let (names, note) = (self.names(&found), gap.note());
                let message = Text::new(format!("{names}: {note}"), format!("{}: {}", names.get(Lang::En), note.get(Lang::En)));
                let entity_ids = found.iter().map(|&i| self.guards[i].id).collect();
                out.push(Diagnostic { severity: Severity::Info, code: NOT_JUDGED.into(), message, sheet_id, entity_ids });
            }
        }
        for (&reason, wires) in &self.skipped {
            if matches!(reason, Reason::Unrated(i) if told.contains(&self.guards[i].id)) {
                continue;
            }
            let repeated = matches!(reason, Reason::NoSize | Reason::NotInTable);
            let mut sheets: BTreeMap<SheetId, Vec<EntityId>> = BTreeMap::new();
            for id in wires.iter().filter(|id| !(repeated && sized.contains(id))) {
                if let Some(&sheet) = self.owner.get(id) {
                    sheets.entry(sheet).or_default().push(*id);
                }
            }
            for (sheet_id, entity_ids) in sheets {
                let message = self.skipped_message(reason, entity_ids.len());
                out.push(Diagnostic { severity: Severity::Info, code: NOT_JUDGED.into(), message, sheet_id, entity_ids });
            }
        }
        out
    }
}

/// プロジェクト全体で保護の確認をして、シート `sheet` の指摘を足す。
pub(crate) fn add_findings(project: &Project, diagnostics: &mut Vec<Diagnostic>, sheet: SheetId) {
    let found = analyze(project, true).diagnostics(diagnostics);
    diagnostics.extend(found.into_iter().filter(|d| d.sheet_id == sheet));
}

/// 検証の結果に保護の確認を足す。`sheet` を指定すると、そのシートの指摘を足す。
pub(crate) fn apply_to_report(project: &Project, report: &mut VerifyReport, sheet: Option<SheetId>) {
    if project.real_sheets().all(|s| s.is_panel()) {
        return;
    }
    let analysis = analyze(project, true);
    let found = analysis.diagnostics(&report.diagnostics);
    report.diagnostics.extend(found.into_iter().filter(|d| sheet.is_none_or(|s| d.sheet_id == s)));
    analysis.add_assumptions(&mut report.assumptions);
}

/// シート1枚だけの検証に保護の確認の指摘を足す。前提は、回路計算の前提だけを示す。
pub(crate) fn apply_to_sheet(sheet: &Sheet, report: &mut VerifyReport) {
    if sheet.is_panel() {
        return;
    }
    let mut alone = Project::new("");
    let mut own = sheet.clone();
    own.variant_of = None;
    alone.electrical = own.electrical.clone();
    alone.sheets = vec![own];
    let found = analyze(&alone, false).diagnostics(&report.diagnostics);
    report.diagnostics.extend(found.into_iter().map(|d| Diagnostic { sheet_id: sheet.id, ..d }));
}

#[cfg(test)]
#[path = "protection_tests.rs"]
mod tests;

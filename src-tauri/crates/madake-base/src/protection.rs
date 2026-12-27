//! 保護の確認 (設計 `2026-12-25-electrical-model-design.md` 段階6、レベル5)。定格どうしの比較だけを行う。
//!
//! - 電線とケーブルの芯の許容電流と、一番近い上流の保護機器の定格
//! - 保護機器の遮断容量と、電源に入力した短絡電流
//! - 1つのネットでの直流と交流の混在、保護接地の有無
//!
//! 保護機器を取り除いてもつながったままの範囲を「区画」と呼ぶ。区画の上流の保護機器は、区画の境にあって、
//! 反対側が電源の端子に届くもの。電源の端子につながる区画 (0V側、中性線側、最初の保護機器までの線) は、
//! そこにつながる負荷に給電する保護機器で判定する。保護協調と動作特性曲線は判定しない。
//!
//! 電源から保護機器までの線は、上流に保護機器がないので比較しない (計算の前提に書く)。図面に保護機器が
//! 1つもないときは、電線ごとの指摘は出さず、比較していないことを計算の前提に書く。

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::ac_calc::{Topology, TopoEdge};
use crate::diagnostic::{Diagnostic, Severity};
use crate::electrical::{role_of, Field, RatingValue, Role};
use crate::model::{Entity, Project, Sheet, SheetId, SymbolInstance};
use crate::potential::PotentialKind;
use crate::rating::{ampacity, AMPACITY_SHORT};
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
const ASSUMPTION: &str = "保護の確認は定格どうしの比較です。保護協調 (選択性)、動作特性曲線、短絡電流の計算は判定していません。遮断容量は、電源に入力した短絡電流と比べます。電圧の区分は直流と交流の違いを比べ、電圧の高さによる区分は判定していません。電源と保護機器の間の電線は、上流に保護機器がないため比較していません。保護接地は、PEのピンがある部品の接続と、交流の電源がある図面に保護接地があるかを確認します。";

/// 保護機器が1つもない図面の、計算の前提。
const NO_GUARD_ASSUMPTION: &str = "保護機器がないため、電線の許容電流と保護機器の定格は比較していません。";

/// 判定の結果。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Verdict {
    Pass,
    NotJudged,
    Excess,
}

/// 保護機器の下流の電線かケーブルの芯。
#[derive(Debug, Clone)]
pub(crate) struct ProtectedWire {
    pub id: EntityId,
    pub core: Option<String>,
    pub sq: f64,
    /// 低減係数を掛けた許容電流。表にない太さは None。
    pub ampacity: Option<f64>,
    pub verdict: Verdict,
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
    pub wires: Vec<ProtectedWire>,
    pub verdict: Verdict,
    /// 超過と、判定していない理由。
    pub notes: BTreeSet<String>,
}

#[derive(Debug, Clone)]
struct Finding {
    severity: Severity,
    code: &'static str,
    message: String,
    entity_ids: Vec<EntityId>,
}

/// 「判定していません」は、理由とシートごとに1件にまとめる。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Reason {
    Unprotected,
    NotFed,
    Unrated(usize),
    Merged(usize),
    NoSize,
    NotInTable,
}

#[derive(Debug, Default)]
pub(crate) struct Analysis {
    pub guards: Vec<Guard>,
    findings: Vec<Finding>,
    /// 理由ごとの、判定していない電線。
    skipped: BTreeMap<Reason, BTreeSet<EntityId>>,
    /// 合流する保護機器の組。[`Reason::Merged`] の番号。
    merged: Vec<Vec<usize>>,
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

fn number(topology: &Topology, id: EntityId, field: Field) -> Option<f64> {
    match topology.ratings.get(&id)?.get(&field)? {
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

/// 電源の端子のピン番号。
fn source_pins(def: &SymbolDef) -> Vec<String> {
    let own = |numbers: &[&str]| numbers.iter().map(|n| n.to_string()).collect();
    match def.id.as_str() {
        "ac3_source" => own(&["L1", "L2", "L3", "N"]),
        "ac_source" => own(&["1", "2"]),
        "transformer" | "rectifier_bridge" => own(&["3", "4"]),
        "battery" => def.pins.iter().map(|p| p.number.clone()).collect(),
        _ => match &def.sim {
            Some(sim) if sim.role == SimRole::Source => sim.pins.iter().take(2).cloned().collect(),
            Some(sim) if sim.role == SimRole::Converter => sim.pins.iter().skip(2).cloned().collect(),
            _ => Vec::new(),
        },
    }
}

fn symbols_of(topology: &Topology) -> impl Iterator<Item = &SymbolInstance> {
    topology.sheet.entities.values().filter_map(|e| match e {
        Entity::Symbol(s) => Some(s),
        _ => None,
    })
}

/// 区画の上流。
enum Upstream {
    /// 保護機器。`through_load` は、区画が電源の端子につながり、負荷を通して調べた。
    Devices { ids: BTreeSet<usize>, through_load: bool },
    Unprotected,
    NotFed,
    /// 電源から保護機器までの線。
    Lead,
    /// 電流の通り道ではない保護接地。
    Earth,
}

struct Zones {
    of_node: Vec<usize>,
    supplied: Vec<bool>,
    earthed: Vec<bool>,
    /// 保護機器をはさんで隣り合う区画と、その保護機器の番号。
    across: Vec<Vec<(usize, usize)>>,
    /// 負荷をはさんで隣り合う区画。
    loads: Vec<Vec<usize>>,
}

impl Zones {
    /// `from` から `without` を通らずに、電源の端子のある区画へ届く。
    fn reaches_supply(&self, from: usize, without: usize) -> bool {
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

    fn resolve(&self, zone: usize) -> Upstream {
        let direct = self.upstream(zone);
        if !self.supplied[zone] && !direct.is_empty() {
            return Upstream::Devices { ids: direct, through_load: false };
        }
        let mut seen = BTreeSet::from([zone]);
        let mut queue = VecDeque::from([zone]);
        let mut ids = BTreeSet::new();
        let mut unprotected = false;
        while let Some(at) = queue.pop_front() {
            for &next in &self.loads[at] {
                if !seen.insert(next) {
                    continue;
                }
                let found = self.upstream(next);
                if self.supplied[next] {
                    unprotected = true;
                } else if found.is_empty() {
                    queue.push_back(next);
                } else {
                    ids.extend(found);
                }
            }
        }
        if unprotected {
            Upstream::Unprotected
        } else if !ids.is_empty() {
            Upstream::Devices { ids, through_load: true }
        } else if self.supplied[zone] && self.loads[zone].is_empty() && !self.across[zone].is_empty() {
            Upstream::Lead
        } else if self.supplied[zone] {
            Upstream::Unprotected
        } else if self.earthed[zone] {
            Upstream::Earth
        } else {
            Upstream::NotFed
        }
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
    let mut sources: BTreeMap<EntityId, Vec<usize>> = BTreeMap::new();
    let mut load_nodes: Vec<Vec<usize>> = Vec::new();
    let mut earth_nodes: Vec<usize> = Vec::new();
    for s in symbols_of(&topology) {
        let Some(def) = defs.get(s) else { continue };
        let node = |no: &String| topology.pins.get(&(s.id, no.trim().to_string())).copied();
        if is_guard(&def) {
            guard_of.insert(s.id, analysis.guards.len());
            analysis.guards.push(Guard {
                id: s.id,
                reference: label(s).to_string(),
                kind: text(&topology, s, "protective_kind", Field::ProtectiveKind),
                rating: opts.fuse_rating(s).filter(|a| *a > 0.0),
                breaking_ka: number(&topology, s.id, Field::BreakingKa),
                short_circuit_ka: None,
                wires: Vec::new(),
                verdict: Verdict::Pass,
                notes: BTreeSet::new(),
            });
        }
        let supplies: Vec<usize> = source_pins(&def).iter().filter_map(node).collect();
        if !supplies.is_empty() {
            sources.insert(s.id, supplies);
        }
        if !crate::mate::is_mate_half(&def.id) {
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

    let zones = zones(&topology, &guard_of, &sources, &load_nodes, &earth_nodes);
    if !sources.is_empty() && !analysis.guards.is_empty() {
        judge_wires(&topology, &zones, &mut analysis);
    }
    judge_breaking(&topology, &defs, &sources, &mut analysis);
    judge_voltage_class(&topology, &defs, &mut analysis);
    judge_earth(&topology, &defs, whole, &mut analysis);
    analysis
}

fn zones(
    topology: &Topology,
    guard_of: &BTreeMap<EntityId, usize>,
    sources: &BTreeMap<EntityId, Vec<usize>>,
    load_nodes: &[Vec<usize>],
    earth_nodes: &[usize],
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
        across: vec![Vec::new(); count],
        loads: vec![Vec::new(); count],
        of_node,
    };
    for &node in sources.values().flatten() {
        zones.supplied[zones.of_node[node]] = true;
    }
    for &node in earth_nodes {
        zones.earthed[zones.of_node[node]] = true;
    }
    for e in &topology.edges {
        let Some(device) = guard(e) else { continue };
        let (a, b) = (zones.of_node[e.a], zones.of_node[e.b]);
        if a != b {
            zones.across[a].push((b, device));
            zones.across[b].push((a, device));
        }
    }
    for nodes in load_nodes {
        for &a in nodes {
            for &b in nodes {
                let (a, b) = (zones.of_node[a], zones.of_node[b]);
                if a != b {
                    zones.loads[a].push(b);
                }
            }
        }
    }
    zones
}

/// 掛け算の端数 (33×0.7 = 23.0999…) は、比較と表示に出さない。
fn rounded(amps: f64) -> f64 {
    (amps * 1e6).round() / 1e6
}

/// 電線・ケーブルの芯1本の、区間をまとめた判定。
#[derive(Default)]
struct Judged {
    sq: f64,
    cap: Option<f64>,
    devices: BTreeSet<usize>,
    /// 超過した保護機器。定格の一番大きいもの。
    excess: Option<(usize, f64)>,
    reasons: BTreeSet<Reason>,
}

fn judge_wires(topology: &Topology, zones: &Zones, analysis: &mut Analysis) {
    let reduction = topology.sheet.electrical.reduction_factor;
    let mut found: BTreeMap<(EntityId, Option<String>), Judged> = BTreeMap::new();
    let mut upstream: BTreeMap<usize, Upstream> = BTreeMap::new();
    for edge in &topology.edges {
        let Some((id, core, sq)) = &edge.conductor else { continue };
        let zone = zones.of_node[edge.a];
        let up = upstream.entry(zone).or_insert_with(|| zones.resolve(zone));
        if matches!(up, Upstream::Earth | Upstream::Lead) {
            continue;
        }
        let wire = found.entry((*id, core.clone())).or_default();
        wire.sq = *sq;
        wire.cap = ampacity(*sq).map(|a| rounded(a * reduction));
        let (ids, through_load) = match up {
            Upstream::Unprotected => {
                wire.reasons.insert(Reason::Unprotected);
                continue;
            }
            Upstream::NotFed => {
                wire.reasons.insert(Reason::NotFed);
                continue;
            }
            Upstream::Devices { ids, through_load } => (ids, *through_load),
            Upstream::Earth | Upstream::Lead => continue,
        };
        wire.devices.extend(ids.iter().copied());
        if *sq <= 0.0 {
            wire.reasons.insert(Reason::NoSize);
            continue;
        }
        let Some(cap) = wire.cap else {
            wire.reasons.insert(Reason::NotInTable);
            continue;
        };
        let ratings: Vec<(usize, Option<f64>)> = ids.iter().map(|&i| (i, analysis.guards[i].rating)).collect();
        // 負荷を通して複数の保護機器が見つかる電線は、どの電流が流れるかが分からないので超過としない
        let over = ratings
            .iter()
            .filter(|_| !through_load || ratings.len() == 1)
            .filter_map(|&(i, r)| r.filter(|r| *r > cap + 1e-9).map(|r| (i, r)))
            .max_by(|a, b| a.1.total_cmp(&b.1));
        if let Some(over) = over {
            if wire.excess.is_none_or(|(_, r)| over.1 > r) {
                wire.excess = Some(over);
            }
        } else if let Some(&(i, _)) = ratings.iter().find(|(_, r)| r.is_none()) {
            wire.reasons.insert(Reason::Unrated(i));
        } else if ratings.iter().filter_map(|(_, r)| *r).sum::<f64>() > cap + 1e-9 && ratings.len() > 1 {
            let set: Vec<usize> = ids.iter().copied().collect();
            let at = analysis.merged.iter().position(|m| *m == set).unwrap_or_else(|| {
                analysis.merged.push(set);
                analysis.merged.len() - 1
            });
            wire.reasons.insert(Reason::Merged(at));
        }
    }
    for ((id, core), wire) in found {
        let verdict = if wire.excess.is_some() {
            Verdict::Excess
        } else if wire.reasons.is_empty() {
            Verdict::Pass
        } else {
            Verdict::NotJudged
        };
        for &reason in wire.reasons.iter().filter(|_| wire.excess.is_none()) {
            analysis.skipped.entry(reason).or_default().insert(id);
        }
        for &i in &wire.devices {
            let guard = &mut analysis.guards[i];
            guard.wires.push(ProtectedWire { id, core: core.clone(), sq: wire.sq, ampacity: wire.cap, verdict });
        }
        if let (Some((i, rating)), Some(cap)) = (wire.excess, wire.cap) {
            let name = match (&core, topology.sheet.entities.get(&id)) {
                (Some(core), Some(Entity::Cable(c))) => format!("ケーブル {} の芯 {core} ({}sq)", c.reference, wire.sq),
                _ => format!("電線 {}sq", wire.sq),
            };
            let guard = &mut analysis.guards[i];
            let message = format!(
                "{} の定格電流 {rating}A が、{name}の許容電流 {cap}A を超えています ({AMPACITY_SHORT})",
                guard.reference
            );
            guard.verdict = Verdict::Excess;
            guard.notes.insert(format!("定格電流が{name}の許容電流 {cap}A を超えています"));
            analysis.findings.push(Finding { severity: Severity::Warning, code: EXCEEDS_WIRE, message, entity_ids: vec![id, guard.id] });
        }
    }
    let reasons: Vec<Reason> = analysis.skipped.keys().copied().collect();
    for reason in reasons {
        let (devices, note) = match reason {
            Reason::Unrated(i) => (vec![i], "定格電流が未入力か読み取れないため、下流の電線は判定していません"),
            Reason::Merged(at) => (analysis.merged[at].clone(), "ほかの保護機器と電流が合流する電線は判定していません"),
            _ => continue,
        };
        for i in devices {
            let guard = &mut analysis.guards[i];
            guard.verdict = guard.verdict.max(Verdict::NotJudged);
            guard.notes.insert(note.to_string());
        }
    }
    for guard in &mut analysis.guards {
        if guard.wires.iter().any(|w| w.verdict == Verdict::NotJudged) {
            guard.verdict = guard.verdict.max(Verdict::NotJudged);
        }
    }
}

/// 判定していない指摘を1件足す。
fn skip(analysis: &mut Analysis, guard: usize, note: &str) {
    let g = &mut analysis.guards[guard];
    g.verdict = g.verdict.max(Verdict::NotJudged);
    g.notes.insert(note.to_string());
    let message = format!("{}: {note}", g.reference);
    analysis.findings.push(Finding { severity: Severity::Info, code: NOT_JUDGED, message, entity_ids: vec![g.id] });
}

fn judge_breaking(
    topology: &Topology,
    defs: &DefIndex,
    sources: &BTreeMap<EntityId, Vec<usize>>,
    analysis: &mut Analysis,
) {
    let mut adjacent: Vec<Vec<usize>> = vec![Vec::new(); topology.nodes];
    for (i, e) in topology.edges.iter().enumerate() {
        adjacent[e.a].push(i);
        adjacent[e.b].push(i);
    }
    let by_id: BTreeMap<EntityId, &SymbolInstance> = symbols_of(topology).map(|s| (s.id, s)).collect();
    for i in 0..analysis.guards.len() {
        let id = analysis.guards[i].id;
        // この機器を通らずに届く節点
        let mut seen: BTreeSet<usize> = topology.pins.iter().filter(|((part, _), _)| *part == id).map(|(_, &n)| n).collect();
        let mut queue: Vec<usize> = seen.iter().copied().collect();
        while let Some(n) = queue.pop() {
            for &e in &adjacent[n] {
                let edge = &topology.edges[e];
                let next = if edge.a == n { edge.b } else { edge.a };
                if edge.device != Some(id) && seen.insert(next) {
                    queue.push(next);
                }
            }
        }
        let feeding: Vec<&SymbolInstance> = sources
            .iter()
            .filter(|(source, nodes)| **source != id && nodes.iter().any(|n| seen.contains(n)))
            .map(|(source, _)| by_id[source])
            .collect();
        let values: Vec<(&SymbolInstance, Option<f64>)> =
            feeding.iter().map(|s| (*s, number(topology, s.id, Field::ShortCircuitKa))).collect();
        let largest = values.iter().filter_map(|(s, v)| v.map(|v| (*s, v))).max_by(|a, b| a.1.total_cmp(&b.1));
        analysis.guards[i].short_circuit_ka = largest.map(|(_, v)| v);
        if values.is_empty() {
            continue;
        }
        let Some(breaking) = analysis.guards[i].breaking_ka else {
            if largest.is_some() {
                skip(analysis, i, "遮断容量が未入力のため、短絡電流との比較は判定していません");
            }
            continue;
        };
        if let Some((source, short)) = largest.filter(|(_, short)| *short > breaking) {
            let guard = &mut analysis.guards[i];
            let message = format!("{}: 遮断容量 {breaking}kA が、電源 {} の短絡電流 {short}kA より小さい値です", guard.reference, label(source));
            guard.verdict = Verdict::Excess;
            guard.notes.insert("遮断容量が電源の短絡電流より小さい値です".into());
            analysis.findings.push(Finding { severity: Severity::Error, code: BREAKING_CAPACITY, message, entity_ids: vec![id, source.id] });
            continue;
        }
        let without_field = |s: &SymbolInstance| defs.get(s).is_some_and(|d| role_of(&d) != Some(Role::Source));
        if values.iter().any(|(s, v)| v.is_none() && without_field(s)) {
            skip(analysis, i, "変圧器と電源装置の出力側は短絡電流を入力できないため、遮断容量は判定していません");
        } else if values.iter().any(|(_, v)| v.is_none()) {
            skip(analysis, i, "電源の短絡電流が未入力のため、遮断容量は判定していません");
        } else if values.len() > 1 {
            skip(analysis, i, "複数の電源の短絡電流の合計は計算しないため、遮断容量は判定していません");
        }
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
        "motor_1ph" | "motor_3ph" => Some(true),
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
        let message = format!("ネット「{}」に、交流と直流が混在しています (交流: {}、直流: {})", net.name, side(true), side(false));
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
                    matches!(topology.sheet.entities.get(id), Some(Entity::Symbol(c)) if crate::mate::is_mate_half(&c.symbol_id))
                })
            };
            let name = label(s);
            let (severity, code, message) = if net.is_some_and(mated) {
                let message = format!("{name}: PEのピンがコネクタの相手側につながるため、保護接地は判定していません");
                (Severity::Info, NOT_JUDGED, message)
            } else if net.is_some_and(|n| topology.potentials.nets[n].name.eq_ignore_ascii_case("PE")) {
                let message = format!("{name}: ネット名がPEですが、保護接地の印か電位の指定がないため、保護接地は判定していません");
                (Severity::Info, NOT_JUDGED, message)
            } else {
                (Severity::Warning, PE_MISSING, format!("{name}: PEのピンが保護接地につながっていません"))
            };
            analysis.findings.push(Finding { severity, code, message, entity_ids: vec![s.id] });
        }
    }
    present |= nets.iter().enumerate().any(|(i, pins)| {
        on_earth(topology, i, pins) && (pins.len() > 1 || !topology.potentials.nets[i].labels.is_empty())
    });
    if let Some(s) = supply.filter(|_| whole && !present) {
        let message = format!("交流の電源 {} がありますが、図面に保護接地がありません", label(s));
        analysis.findings.push(Finding { severity: Severity::Warning, code: PE_MISSING, message, entity_ids: vec![s.id] });
    }
}

impl Analysis {
    fn skipped_message(&self, reason: Reason, count: usize) -> String {
        let refs = |ids: &[usize]| ids.iter().map(|&i| self.guards[i].reference.as_str()).collect::<Vec<_>>().join(", ");
        match reason {
            Reason::Unprotected => format!("保護機器を通らずに電源の端子につながる電線 {count}本は、保護機器の定格との比較を判定していません (電源装置の出力の制限値は保護機器とみなしません)"),
            Reason::NotFed => format!("電源とのつながりをたどれない電線 {count}本は、保護機器の定格との比較を判定していません (コネクタの相手側から給電する回路を含みます)"),
            Reason::Unrated(i) => format!("{} の定格電流が未入力か読み取れないため、下流の電線 {count}本は定格との比較を判定していません", self.guards[i].reference),
            Reason::Merged(at) => format!("{} の電流が合流する電線 {count}本は、定格の合計が許容電流を超えるため、判定していません", refs(&self.merged[at])),
            Reason::NoSize => format!("太さ (sq) が未入力の電線 {count}本は、保護機器の定格との比較を判定していません"),
            Reason::NotInTable => format!("太さが許容電流の表の範囲外の電線 {count}本は、保護機器の定格との比較を判定していません"),
        }
    }

    fn add_assumptions(&self, assumptions: &mut Vec<String>) {
        if !self.active {
            return;
        }
        assumptions.push(ASSUMPTION.to_string());
        if self.guards.is_empty() {
            assumptions.push(NO_GUARD_ASSUMPTION.to_string());
        }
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

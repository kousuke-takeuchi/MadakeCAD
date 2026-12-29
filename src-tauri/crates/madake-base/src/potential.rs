//! ネットの電位 (設計 `2026-12-25-electrical-model-design.md` 段階4。電位の定義は
//! `2026-12-25-potential-wire-number-design.md` 段階5のうち、段階4に要る分)。
//!
//! 電位は2つから決まる。人がネットラベルや電源の印に指定した[`PotentialDef`] (属性 [`POTENTIAL_ATTR`]) と、
//! 電源の部品の端子。**ネット名からは推定しない** (`L1`や`P10`は、ふつうの名前や参照記号のことがある)。
//! 食い違い (`potential.conflict`) は、指定した電位と、電池・電源・変換器の出力・交流電源の端子の間だけで
//! 判定する。変圧器と整流器の端子は電位の手がかりにするだけで、食い違いにはしない。

use crate::lang::{Lang, Text};
use crate::t;
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::diagnostic::Severity;
use crate::model::{Entity, Project, Sheet, SheetId, SymbolInstance};
use crate::rating::{supply_voltage, SupplyKind};
use crate::spice::DeckOptions;
use crate::symbol::{sheet_symbol_defs, DefIndex, SimRole, SymbolDef};
use crate::verify::Diagnostic;
use crate::EntityId;

/// 電位の指定を持つ属性 (ネットラベルと、ネット名の印)。値は[`PotentialDef`]のJSON。
pub const POTENTIAL_ATTR: &str = "potential";
/// 電位の食い違いの指摘コード。
pub const CONFLICT: &str = "potential.conflict";

/// 電位の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PotentialKind {
    Dc,
    Ac,
    Pe,
    Signal,
    Unknown,
}

/// 極と相。`L`は、相を決めない単相の電圧側。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Pole {
    Plus,
    Minus,
    L,
    L1,
    L2,
    L3,
    N,
}

/// 供給方式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PowerSystem {
    Dc,
    Ac1,
    Ac3,
}

/// ネットラベルと印に指定する電位。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PotentialDef {
    pub kind: PotentialKind,
    /// 公称電圧 (V)。三相は線間電圧。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nominal_v: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pole: Option<Pole>,
}

impl PotentialDef {
    pub fn validate(&self) -> Result<(), Text> {
        use PotentialKind::*;
        let pole_fits = match (self.kind, self.pole) {
            (_, None) => true,
            (Dc, Some(p)) => matches!(p, Pole::Plus | Pole::Minus),
            (Ac, Some(p)) => !matches!(p, Pole::Plus | Pole::Minus),
            _ => false,
        };
        if !pole_fits {
            return Err(Text::new("電位の種類に合わない極(相)です", "The pole (phase) does not match the potential kind"));
        }
        match self.nominal_v {
            None => Ok(()),
            Some(_) if !matches!(self.kind, Dc | Ac) => Err(Text::new("電圧は直流と交流の電位にだけ指定できます", "A voltage can only be given to DC and AC potentials")),
            Some(v) if !v.is_finite() || (self.kind == Ac && v < 0.0) => Err(Text::new("電圧に使える範囲の値を指定してください", "Enter a voltage within the usable range")),
            Some(_) => Ok(()),
        }
    }

    /// 属性に指定した電位。指定が無ければ None、読み取れなければ Err。
    pub fn of(attrs: &BTreeMap<String, String>) -> Option<Result<Self, Text>> {
        let text = attrs.get(POTENTIAL_ATTR).filter(|t| !t.trim().is_empty())?;
        let read = serde_json::from_str::<Self>(text).map_err(|_| Text::new("電位の指定を読み取れません", "The potential definition cannot be read"));
        Some(read.and_then(|d| d.validate().map(|()| d)))
    }

    /// 属性に書く文字。
    pub fn attr_text(&self) -> String {
        serde_json::to_string(self).expect("電位はJSONにできる")
    }
}

/// 電位をどこから決めたか。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    /// ラベルや印の指定。
    Entered,
    /// ネットにつながる電源の端子。
    Supply,
    /// 保護機器や接点の先として、引き継いだもの。
    Followed,
    Unknown,
}

/// 電位を指定できる所 (ネットラベルとネット名の印)。
#[derive(Debug, Clone, PartialEq, Serialize, schemars::JsonSchema)]
pub struct LabelRef {
    pub sheet_id: SheetId,
    pub entity_id: EntityId,
}

/// ネット1つの電位。
#[derive(Debug, Clone, Serialize, schemars::JsonSchema)]
pub struct NetPotential {
    pub name: String,
    /// ネットが現れるシートの名前。
    pub sheets: Vec<String>,
    pub kind: PotentialKind,
    pub pole: Option<Pole>,
    /// 公称電圧 (V)。直流は電源の−側を0Vとした値、三相は線間電圧。
    pub nominal_v: Option<f64>,
    pub system: Option<PowerSystem>,
    /// この電位を与える電源の参照記号。
    pub supplies: Vec<String>,
    pub origin: Origin,
    pub labels: Vec<LabelRef>,
    /// 電位名: 電位を指定したラベルや印の名前 (接点や保護機器の先は、元の名前)。線番の書式の要素になる。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub potential_name: Option<String>,
    /// このネットに電位の食い違いがある。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub conflicted: bool,
}

#[derive(Debug, Clone, Serialize, schemars::JsonSchema)]
pub struct Potentials {
    pub nets: Vec<NetPotential>,
    /// 電位の食い違い (ネットごとに1件) と、読み取れない指定。
    pub conflicts: Vec<Diagnostic>,
}

/// 電位の手がかり1つ (指定か、電源の端子)。
#[derive(Debug, Clone)]
struct Fact {
    kind: PotentialKind,
    pole: Option<Pole>,
    volts: Option<f64>,
    system: Option<PowerSystem>,
    /// 食い違いの判定に使うか。変圧器と整流器の端子は使わない。
    strong: bool,
    entered: bool,
    entity_id: EntityId,
    sheet_id: SheetId,
    reference: String,
    /// 電源の端子のピン番号。指定なら空。
    pin: String,
    /// 指摘の文に使う場所。
    place: Text,
}

impl Fact {
    fn describe(&self) -> Text {
        let kind = match self.kind {
            PotentialKind::Dc => ("直流", "DC"),
            PotentialKind::Ac => ("交流", "AC"),
            PotentialKind::Pe => ("保護接地", "protective earth"),
            PotentialKind::Signal => ("信号", "signal"),
            PotentialKind::Unknown => ("不明", "unknown"),
        };
        let pole = match self.pole {
            Some(Pole::Plus) => " +",
            Some(Pole::Minus) => " −",
            Some(Pole::L) => " L",
            Some(Pole::L1) => " L1",
            Some(Pole::L2) => " L2",
            Some(Pole::L3) => " L3",
            Some(Pole::N) => " N",
            None => "",
        };
        let volts = self.volts.map(|v| format!(" {v} V")).unwrap_or_default();
        Text::new(format!("{}{pole}{volts} ({})", kind.0, self.place), format!("{}{pole}{volts} ({})", kind.1, self.place.get(Lang::En)))
    }

    /// 交流の電圧側と分かっているか。相の分からない端子 (交流を出力する変換器) は、中性線かもしれない。
    fn live(&self) -> bool {
        self.kind == PotentialKind::Ac && self.pole.map_or(self.volts.is_some_and(|v| v > 0.0), |p| p != Pole::N)
    }

    /// 接地できる側か (直流の0Vと、交流の中性線)。
    fn groundable(&self) -> bool {
        match self.kind {
            PotentialKind::Dc => self.pole == Some(Pole::Minus) || self.volts == Some(0.0),
            PotentialKind::Ac => self.pole == Some(Pole::N),
            _ => false,
        }
    }

    /// 1つの電源の違う端子が同じネットにあるか (短絡)。中性線と保護接地は、電源でつなぐことがある。
    fn shorts(&self, other: &Self) -> bool {
        use PotentialKind::Pe;
        !self.entered
            && !other.entered
            && self.entity_id == other.entity_id
            && self.pin != other.pin
            && !matches!((self.kind, other.kind), (Pe, _) if other.groundable())
            && !matches!((self.kind, other.kind), (_, Pe) if self.groundable())
    }

    /// 1本の導体に同時には持てない組か。直流の+と−は、直列の電源では同じネットになるので含めない。
    /// `earthed` は、そのネットに保護接地があるか。
    fn contradicts(&self, other: &Self, earthed: bool) -> bool {
        use PotentialKind::*;
        let differ = |a: Option<f64>, b: Option<f64>| a.zip(b).is_some_and(|(a, b)| (a - b).abs() > 1e-9);
        let both_entered = self.entered && other.entered;
        match (self.kind, other.kind) {
            (Unknown, _) | (_, Unknown) => false,
            // 接地した0Vと中性線は、同じ導体になることがある
            (Dc, Ac) | (Ac, Dc) => !(earthed && self.groundable() && other.groundable()),
            (Pe, Ac) => other.live(),
            (Ac, Pe) => self.live(),
            (Pe, Dc) => both_entered && other.volts.is_some_and(|v| v != 0.0),
            (Dc, Pe) => both_entered && self.volts.is_some_and(|v| v != 0.0),
            (Ac, Ac) => {
                let phases = match (self.pole, other.pole) {
                    (Some(a), Some(b)) if a != b => a == Pole::N || b == Pole::N || (a != Pole::L && b != Pole::L),
                    _ => false,
                };
                // 指定した電圧は、指定どうしと、電源の電圧側の端子の電圧と比べる
                let volts = both_entered || ((self.entered || other.entered) && self.live() && other.live());
                phases || (volts && differ(self.volts, other.volts))
            }
            (Dc, Dc) => {
                let poles = self.pole.zip(other.pole).is_some_and(|(a, b)| a != b);
                both_entered && (poles || differ(self.volts, other.volts))
            }
            _ => both_entered && self.kind != other.kind,
        }
    }
}

/// 電源の部品の端子が与える電位 (ピン番号と電位)。
struct Terminal {
    pin: String,
    kind: PotentialKind,
    pole: Option<Pole>,
    volts: Option<f64>,
    system: Option<PowerSystem>,
    strong: bool,
}

/// 交流の電圧の指定 (属性 `voltage`、空欄なら値の欄)。
fn written_volts(opts: &DeckOptions, s: &SymbolInstance, key: &str) -> Option<f64> {
    let text = opts.attr(s, key).filter(|t| !t.trim().is_empty()).unwrap_or(&s.value);
    if text.trim().is_empty() {
        return None;
    }
    supply_voltage(text, SupplyKind::Source).ok().filter(|v| *v >= 0.0)
}

fn terminals(s: &SymbolInstance, def: &SymbolDef, opts: &DeckOptions) -> Vec<Terminal> {
    use PotentialKind::{Ac, Dc, Pe};
    let t = |pin: &str, kind, pole, volts, system| Terminal { pin: pin.trim().into(), kind, pole, volts, system, strong: true };
    let weak = |pin: &str, kind, pole, volts| Terminal { pin: pin.into(), kind, pole, volts, system: None, strong: false };
    let (dc, ac1, ac3) = (Some(PowerSystem::Dc), Some(PowerSystem::Ac1), Some(PowerSystem::Ac3));
    match def.id.as_str() {
        "ac3_source" => {
            let v = written_volts(opts, s, "voltage");
            vec![
                t("L1", Ac, Some(Pole::L1), v, ac3),
                t("L2", Ac, Some(Pole::L2), v, ac3),
                t("L3", Ac, Some(Pole::L3), v, ac3),
                t("N", Ac, Some(Pole::N), Some(0.0), ac3),
                t("PE", Pe, None, None, None),
            ]
        }
        "ac_source" => {
            let v = written_volts(opts, s, "voltage");
            vec![t("1", Ac, Some(Pole::L), v, ac1), t("2", Ac, Some(Pole::N), Some(0.0), ac1)]
        }
        "earth_protective" => vec![t("1", Pe, None, None, None)],
        "rectifier_bridge" => vec![
            weak("1", Ac, None, None),
            weak("2", Ac, None, None),
            weak("3", Dc, Some(Pole::Plus), None),
            weak("4", Dc, Some(Pole::Minus), None),
        ],
        "transformer" => {
            let side = |key: &str| opts.number(s, key);
            let (primary, secondary) = (side("primary_v"), side("secondary_v"));
            vec![weak("1", Ac, None, primary), weak("2", Ac, None, primary), weak("3", Ac, None, secondary), weak("4", Ac, None, secondary)]
        }
        _ => {
            let pins: Vec<&str> = match &def.sim {
                Some(sim) if matches!(sim.role, SimRole::Source | SimRole::Converter) => sim.pins.iter().map(String::as_str).collect(),
                None if def.id == "battery" => def.pins.iter().map(|p| p.number.as_str()).collect(),
                _ => return Vec::new(),
            };
            match (def.sim.as_ref().map(|s| s.role), pins.as_slice()) {
                (Some(SimRole::Converter), [_, _, plus, minus]) => {
                    if opts.alternating_supply(s, "v_out") {
                        return vec![t(plus, Ac, None, None, None), t(minus, Ac, None, None, None)];
                    }
                    let v = opts.converter_volts(s);
                    vec![t(plus, Dc, Some(Pole::Plus), v, dc), t(minus, Dc, Some(Pole::Minus), Some(0.0), dc)]
                }
                (_, [plus, minus]) => {
                    if opts.alternating_supply(s, "voltage") {
                        let system = if opts.attr(s, "system").is_some_and(|v| v.trim() == "ac3") { ac3 } else { ac1 };
                        let v = written_volts(opts, s, "voltage");
                        return vec![t(plus, Ac, Some(Pole::L), v, system), t(minus, Ac, Some(Pole::N), Some(0.0), system)];
                    }
                    // 電圧の指定がない電源は、回路計算の既定値で動くが、電位の電圧としては決めない
                    let written = |key: &str| opts.attr(s, key).is_some_and(|t| !t.trim().is_empty());
                    let v = (written("voltage") || !s.value.trim().is_empty()).then(|| opts.source_volts(s)).flatten();
                    vec![t(plus, Dc, Some(Pole::Plus), v, dc), t(minus, Dc, Some(Pole::Minus), Some(0.0), dc)]
                }
                _ => Vec::new(),
            }
        }
    }
}

/// 接地のシンボルか。ネット名は持たないが、電源の印と同じように電位を指定できる。
fn is_earth(def: &SymbolDef) -> bool {
    matches!(def.id.as_str(), "ground" | "earth_protective" | "frame_ground")
}

/// 電位を指定できるシンボルか (ネット名の印と、接地のシンボル)。
fn takes_potential(def: &SymbolDef) -> bool {
    def.is_net_mark() || is_earth(def)
}

/// `id` のネットラベルか印に、電位の指定を書いた (None は消した) 写し。
pub(crate) fn with_potential(
    project: &Project,
    sheet_id: SheetId,
    id: EntityId,
    potential: Option<&PotentialDef>,
) -> crate::Result<Entity> {
    let invalid = crate::CoreError::InvalidCommand;
    if let Some(d) = potential {
        d.validate().map_err(|m| invalid(m.into()))?;
    }
    let sheet = project.sheet(sheet_id).ok_or(crate::CoreError::SheetNotFound(sheet_id))?;
    let mut entity = sheet.entities.get(&id).cloned().ok_or_else(|| invalid(format!("要素 {id} がありません")))?;
    let defs = sheet_symbol_defs(sheet);
    let attrs = match &mut entity {
        Entity::NetLabel(l) => &mut l.attrs,
        Entity::Symbol(s) if DefIndex::new(&defs).get(s).is_some_and(|d| takes_potential(&d)) => &mut s.attrs,
        _ => return Err(invalid("電位は、ネットラベルと電源や接地の印に指定できます".into())),
    };
    match potential {
        Some(d) => attrs.insert(POTENTIAL_ATTR.into(), d.attr_text()),
        None => attrs.remove(POTENTIAL_ATTR),
    };
    Ok(entity)
}

/// プロジェクト全体の電位。整えバリアントのシートは含めない。
pub fn project_potentials(project: &Project) -> Potentials {
    potentials_of(project, &sheet_symbol_defs, &crate::netlist::extract_netlist_project(project)).0
}

#[path = "potential_list.rs"]
mod list;
pub use list::{potential_list, FactSource, PotentialFact, PotentialList, PotentialRow};

/// 配線ごとの電位名 (名前のあるネットの配線だけ)。
pub(crate) fn wire_names(project: &Project) -> std::collections::HashMap<(SheetId, EntityId), String> {
    let netlist = crate::netlist::extract_netlist_project(project);
    let potentials = potentials_of(project, &sheet_symbol_defs, &netlist).0;
    let mut out = std::collections::HashMap::new();
    for (net, potential) in netlist.nets.iter().zip(potentials.nets) {
        let Some(name) = potential.potential_name else { continue };
        for member in &net.members {
            out.extend(member.net.wire_ids.iter().map(|id| ((member.sheet_id, *id), name.clone())));
        }
    }
    out
}

/// ネットリストに電位名を添える。
pub fn annotate_nets(project: &Project, sheet_id: SheetId, nets: &mut [crate::netlist::Net]) {
    let names = wire_names(project);
    for net in nets {
        net.potential = net.wire_ids.iter().find_map(|id| names.get(&(sheet_id, *id))).cloned();
    }
}

/// [`project_potentials`] の本体。シートごとのシンボル定義を `defs_for` で引く。
pub(crate) fn potentials_with(project: &Project, defs_for: &dyn Fn(&Sheet) -> Vec<SymbolDef>) -> Potentials {
    potentials_of(project, defs_for, &crate::netlist::extract_netlist_project_with(project, defs_for)).0
}

/// 2つ目は、ネットごと (`netlist`と同じ順) の電位の手がかり。
fn potentials_of(
    project: &Project,
    defs_for: &dyn Fn(&Sheet) -> Vec<SymbolDef>,
    netlist: &crate::xref::ProjectNetlist,
) -> (Potentials, Vec<Vec<Fact>>) {
    let sheets: Vec<Sheet> = project.real_sheets().map(|s| crate::electrical::resolved_sheet(project, s).into_owned()).collect();
    let defs: Vec<Vec<SymbolDef>> = sheets.iter().map(defs_for).collect();
    let opts = DeckOptions::default();
    let mut unreadable = Vec::new();
    // ネットラベルと印のエンティティ → その名前
    let mut label_names: BTreeMap<EntityId, String> = BTreeMap::new();
    // 接地のシンボル。ネット名の印ではないので、ピンのつながりで載っているネットを決める
    let mut earths: BTreeSet<EntityId> = BTreeSet::new();

    // エンティティ → 指定と、ピンごとの電源の端子
    let mut entered: BTreeMap<EntityId, Fact> = BTreeMap::new();
    let mut supplied: BTreeMap<(EntityId, String), Fact> = BTreeMap::new();
    let mut neutral_by_default: BTreeSet<(EntityId, String)> = BTreeSet::new();
    let mut poles: Vec<Vec<(EntityId, String)>> = Vec::new();
    for (sheet, defs) in sheets.iter().zip(&defs) {
        let index = DefIndex::new(defs);
        for e in sheet.entities.values() {
            let attrs = match e {
                Entity::NetLabel(l) => Some((l.id, &l.attrs, t!("ネットラベル「{}」", "net label \"{}\""; l.name))),
                Entity::Symbol(s) => index.get(s).filter(|d| takes_potential(d)).map(|d| {
                    if !d.is_net_mark() {
                        earths.insert(s.id);
                        return (s.id, &s.attrs, t!("接地の印「{}」", "earth symbol \"{}\""; if s.reference.is_empty() { &d.ref_prefix } else { &s.reference }));
                    }
                    (s.id, &s.attrs, t!("電源の印「{}」", "power symbol \"{}\""; s.value))
                }),
                _ => None,
            };
            let name = match e {
                Entity::NetLabel(l) => Some(l.name.trim().to_string()),
                Entity::Symbol(s) => index.get(s).and_then(|d| d.net_name().map(|n| n.trim().to_string())),
                _ => None,
            };
            if let Some(name) = name.filter(|n| !n.is_empty()) {
                label_names.insert(e.id(), name);
            }
            if let Some((id, attrs, what)) = attrs {
                let place = Text::new(format!("シート「{}」の{what}", sheet.name), format!("{} on sheet \"{}\"", what.get(Lang::En), sheet.name));
                match PotentialDef::of(attrs) {
                    Some(Ok(d)) => {
                        let fact = Fact {
                            kind: d.kind,
                            pole: d.pole,
                            volts: d.nominal_v,
                            system: None,
                            strong: true,
                            entered: true,
                            entity_id: id,
                            sheet_id: sheet.id,
                            reference: String::new(),
                            pin: String::new(),
                            place,
                        };
                        entered.insert(id, fact);
                    }
                    Some(Err(message)) => unreadable.push(Diagnostic {
                        severity: Severity::Error,
                        code: "elec.unreadable_value".into(),
                        message: Text::new(format!("{place}: {message}"), format!("{}: {}", place.get(Lang::En), message.get(Lang::En))),
                        sheet_id: sheet.id,
                        entity_ids: vec![id],
                    }),
                    None => {}
                }
            }
            let Entity::Symbol(s) = e else { continue };
            let Some(def) = index.get(s) else { continue };
            for t in terminals(s, &def, &opts) {
                let label = if s.reference.is_empty() { def.id.as_str() } else { s.reference.as_str() };
                let fact = Fact {
                    kind: t.kind,
                    pole: t.pole,
                    volts: t.volts,
                    system: t.system,
                    strong: t.strong,
                    entered: false,
                    entity_id: s.id,
                    sheet_id: sheet.id,
                    reference: s.reference.clone(),
                    pin: t.pin.clone(),
                    place: t!("シート「{}」の{label}のピン{}", "pin {1} of {label} on sheet \"{0}\""; sheet.name, t.pin),
                };
                if def.id == "ac_source" && t.pin == "2" {
                    neutral_by_default.insert((s.id, t.pin.clone()));
                }
                supplied.insert((s.id, t.pin), fact);
            }
            let switching = def.category == "switch"
                || def.category == "protection"
                || def.id.contains("contact")
                || def.sim.as_ref().is_some_and(|s| matches!(s.role, SimRole::Fuse | SimRole::Conductor));
            if switching {
                for group in crate::spice::potential_groups(&def) {
                    poles.push(group.iter().map(|no| (s.id, no.trim().to_string())).collect());
                }
            }
        }
    }

    // ネットごとの手がかり
    let mut facts: Vec<Vec<Fact>> = Vec::new();
    let mut pin_net: BTreeMap<(EntityId, String), usize> = BTreeMap::new();
    let mut nets = Vec::new();
    for (ni, net) in netlist.nets.iter().enumerate() {
        let mut own = Vec::new();
        let mut labels = Vec::new();
        let mut names: Vec<String> = Vec::new();
        for member in &net.members {
            if let Some(sheet) = project.sheet(member.sheet_id) {
                if !names.contains(&sheet.name) {
                    names.push(sheet.name.clone());
                }
            }
            for id in &member.label_ids {
                let at = LabelRef { sheet_id: member.sheet_id, entity_id: *id };
                if !labels.contains(&at) {
                    labels.push(at);
                    own.extend(entered.get(id).cloned());
                }
            }
            for pin in &member.net.pins {
                let key = (pin.entity_id, pin.pin.trim().to_string());
                pin_net.insert(key.clone(), ni);
                own.extend(supplied.get(&key).cloned());
                let at = LabelRef { sheet_id: member.sheet_id, entity_id: pin.entity_id };
                if earths.contains(&pin.entity_id) && !labels.contains(&at) {
                    own.extend(entered.get(&pin.entity_id).cloned());
                    labels.push(at);
                }
            }
        }
        facts.push(own);
        nets.push(NetPotential {
            name: net.name.clone(),
            sheets: names,
            kind: PotentialKind::Unknown,
            pole: None,
            nominal_v: None,
            system: None,
            supplies: Vec::new(),
            origin: Origin::Unknown,
            labels,
            conflicted: false,
            potential_name: None,
        });
    }
    // 単相電源の2番の端子は中性線とするが、そのネットに相を指定していれば指定に従う (線間につないだ電源)
    for (key, fact) in &mut supplied {
        let Some(&ni) = pin_net.get(key) else { continue };
        let phase = |f: &Fact| f.entered && matches!(f.pole, Some(Pole::L | Pole::L1 | Pole::L2 | Pole::L3));
        if neutral_by_default.contains(key) && facts[ni].iter().any(phase) {
            (fact.pole, fact.volts) = (None, None);
            for own in facts[ni].iter_mut().filter(|f| !f.entered && f.entity_id == key.0 && f.pin == key.1) {
                (own.pole, own.volts) = (None, None);
            }
        }
    }
    for (net, own) in nets.iter_mut().zip(&facts) {
        fill(net, own);
        net.potential_name =
            own.iter().filter(|f| f.entered).filter_map(|f| label_names.get(&f.entity_id)).min_by(|a, b| crate::natural::natural_cmp(a, b)).cloned();
    }

    let (clashed, mut conflicts) = conflicts(netlist, &facts, &supplied, &pin_net);
    for ni in clashed {
        nets[ni].conflicted = true;
    }
    conflicts.extend(unreadable);
    follow(&mut nets, &poles, &pin_net);
    (Potentials { nets, conflicts }, facts)
}

/// シート1枚の検証で指摘する、電位の食い違い。
pub(crate) fn sheet_conflicts(sheet: &Sheet, symbols: &[SymbolDef]) -> Vec<Diagnostic> {
    let mut alone = Project::new("");
    let mut own = sheet.clone();
    own.variant_of = None;
    alone.sheets = vec![own];
    potentials_with(&alone, &|_| symbols.to_vec()).conflicts
}

/// すべて同じ値なら、その値。
fn agreed<T: PartialEq + Copy>(values: impl Iterator<Item = T>) -> Option<T> {
    let mut values = values;
    let first = values.next()?;
    values.all(|v| v == first).then_some(first)
}

/// ネットの手がかりから、電位を決める。指定があれば指定を使い、足りない項目を電源の端子で補う。
fn fill(net: &mut NetPotential, facts: &[Fact]) {
    let pick = |strong: bool| facts.iter().filter(|f| !f.entered && f.strong == strong).collect::<Vec<_>>();
    let entered: Vec<&Fact> = facts.iter().filter(|f| f.entered).collect();
    let mut supply = pick(true);
    if supply.is_empty() {
        supply = pick(false);
    }
    net.supplies = supply.iter().map(|f| f.reference.clone()).filter(|r| !r.is_empty()).collect::<BTreeSet<_>>().into_iter().collect();
    let base = if entered.is_empty() { &supply } else { &entered };
    if base.is_empty() {
        return;
    }
    net.origin = if entered.is_empty() { Origin::Supply } else { Origin::Entered };
    let Some(kind) = agreed(base.iter().map(|f| f.kind)) else {
        // 保護接地は、直流の0Vや中性線と同じ導体になることがある。それ以外の食い違いは不明のままにする
        let earth = |f: &&Fact| f.kind == PotentialKind::Pe || f.groundable();
        if base.iter().any(|f| f.kind == PotentialKind::Pe) && base.iter().all(|f| earth(f)) {
            net.kind = PotentialKind::Pe;
        }
        return;
    };
    net.kind = kind;
    let matching: Vec<&&Fact> = supply.iter().filter(|f| f.kind == kind).collect();
    net.pole = agreed(entered.iter().filter_map(|f| f.pole)).or_else(|| agreed(matching.iter().map(|f| f.pole)).flatten());
    net.nominal_v = agreed(entered.iter().filter_map(|f| f.volts)).or_else(|| agreed(matching.iter().map(|f| f.volts)).flatten());
    net.system = agreed(matching.iter().filter_map(|f| f.system));
}

/// 食い違いの種類。
#[derive(Clone, Copy, PartialEq, Eq)]
enum Clash {
    /// 1つのネットに、同時には持てない電位がある。
    Conflict,
    /// 電圧の違う電源が並列につながっている。
    Parallel,
}

/// ネットごとに1件の食い違い。
fn conflicts(
    netlist: &crate::xref::ProjectNetlist,
    facts: &[Vec<Fact>],
    supplied: &BTreeMap<(EntityId, String), Fact>,
    pin_net: &BTreeMap<(EntityId, String), usize>,
) -> (Vec<usize>, Vec<Diagnostic>) {
    use Clash::{Conflict, Parallel};
    let mut found: BTreeMap<usize, (Fact, Fact, Clash)> = BTreeMap::new();
    // 電源の両側の指定の差が、電源の電圧と合わないネット → −側の指定
    let mut lows: BTreeMap<usize, Fact> = BTreeMap::new();
    let differ = |a: f64, b: f64| (a - b).abs() > a.abs().max(1.0) * 1e-6;
    for (ni, own) in facts.iter().enumerate() {
        let strong: Vec<&Fact> = own.iter().filter(|f| f.strong).collect();
        let earthed = strong.iter().any(|f| f.kind == PotentialKind::Pe);
        for (i, a) in strong.iter().enumerate() {
            if let Some(b) = strong[i + 1..].iter().find(|b| a.contradicts(b, earthed) || a.shorts(b)) {
                found.entry(ni).or_insert(((*a).clone(), (*b).clone(), Conflict));
                break;
            }
        }
    }

    // 2端子の電源のネット (+側か電圧側, −側か中性線側)
    let mut sources: BTreeMap<EntityId, [Option<(usize, &Fact)>; 2]> = BTreeMap::new();
    for (key, fact) in supplied.iter().filter(|(_, f)| f.strong) {
        let side = match fact.pole {
            Some(Pole::Plus | Pole::L) => 0,
            Some(Pole::Minus) => 1,
            Some(Pole::N) if fact.system != Some(PowerSystem::Ac3) => 1,
            _ => continue,
        };
        if let Some(ni) = pin_net.get(key) {
            sources.entry(fact.entity_id).or_default()[side] = Some((*ni, fact));
        }
    }
    let mut pairs: Vec<((usize, &Fact), (usize, &Fact))> = sources.values().filter_map(|s| Some((s[0]?, s[1]?))).collect();
    pairs.retain(|((plus, _), (minus, _))| plus != minus);
    let direct = pairs.iter().filter(|p| p.0 .1.kind == PotentialKind::Dc).count();
    let entered_volts = |ni: usize| facts[ni].iter().find(|f| f.entered && f.kind == PotentialKind::Dc && f.volts.is_some());
    for (i, ((plus, fact), (minus, _))) in pairs.iter().enumerate() {
        // 指定した電圧の差は、電源の電圧と合うはず。−側に指定がなければ 0V とみなす。電源が2つ以上あると直列の
        // 1つかもしれないので、電源の電圧のほうが高いときだけ比べる
        if let (PotentialKind::Dc, Some(e), Some(high)) = (fact.kind, fact.volts, entered_volts(*plus)) {
            let v = high.volts.unwrap_or(0.0);
            let wrong = match entered_volts(*minus) {
                Some(low) => differ(e, v - low.volts.unwrap_or(0.0)),
                None => v > 0.0 && differ(e, v) && (direct == 1 || e > v),
            };
            if wrong {
                if let (false, Some(low)) = (found.contains_key(plus), entered_volts(*minus)) {
                    lows.insert(*plus, low.clone());
                }
                found.entry(*plus).or_insert((high.clone(), (*fact).clone(), Conflict));
            }
        }
        for ((p2, f2), (m2, _)) in &pairs[i + 1..] {
            if p2 == minus && m2 == plus {
                // 逆向きの並列は短絡
                found.entry(*plus).or_insert(((*fact).clone(), (*f2).clone(), Conflict));
            } else if p2 == plus && m2 == minus && fact.kind == f2.kind && fact.volts.zip(f2.volts).is_some_and(|(a, b)| differ(a, b)) {
                found.entry(*plus).or_insert(((*fact).clone(), (*f2).clone(), Parallel));
            }
        }
    }

    let clashed = found.iter().filter(|(_, (_, _, clash))| *clash == Conflict).map(|(ni, _)| *ni).collect();
    let messages = found
        .into_iter()
        .map(|(ni, (a, b, clash))| {
            let name = &netlist.nets[ni].name;
            let low = lows.get(&ni);
            let (severity, message) = match clash {
                // aは+側の指定、bは電源の+側の端子
                Conflict if low.is_some() => {
                    let low = low.expect("直前に確かめた");
                    let difference = a.volts.unwrap_or(0.0) - low.volts.unwrap_or(0.0);
                    let source = b.volts.unwrap_or(0.0);
                    let (high, low) = (a.describe(), low.describe());
                    (Severity::Error, Text::new(
                        format!("ネット「{name}」に指定した電位が、電源{}の電圧と一致しません: 電源の電圧は {source} V、+側と−側の指定の差は {difference} V です。+側は {high}、−側は {low}", b.reference),
                        format!("The potential given to net \"{name}\" does not match the voltage of supply {}: the supply voltage is {source} V and the difference between the + and - definitions is {difference} V. The + side is {}, the - side is {}", b.reference, high.get(Lang::En), low.get(Lang::En)),
                    ))
                }
                Conflict => {
                    let (a, b) = (a.describe(), b.describe());
                    (Severity::Error, Text::new(format!("ネット「{name}」の電位が一致しません: {a} と {b}"), format!("The potentials of net \"{name}\" do not match: {} and {}", a.get(Lang::En), b.get(Lang::En))))
                }
                Parallel => {
                    let (a, b) = (a.describe(), b.describe());
                    (Severity::Warning, Text::new(format!("ネット「{name}」に、電圧の違う電源が並列につながっています: {a} と {b}"), format!("Supplies with different voltages are connected in parallel on net \"{name}\": {} and {}", a.get(Lang::En), b.get(Lang::En))))
                }
            };
            Diagnostic {
                severity,
                code: CONFLICT.into(),
                message,
                sheet_id: a.sheet_id,
                entity_ids: if a.entity_id == b.entity_id { vec![a.entity_id] } else { std::iter::once(a.entity_id).chain(low.map(|f| f.entity_id)).chain([b.entity_id]).collect() },
            }
        })
        .collect();
    (clashed, messages)
}

/// 手がかりの無いネットへ、接点と保護機器の先として電位を引き継ぐ。届く電位が2つ以上違えば不明のまま。
fn follow(nets: &mut [NetPotential], poles: &[Vec<(EntityId, String)>], pin_net: &BTreeMap<(EntityId, String), usize>) {
    let mut links: Vec<Vec<usize>> = vec![Vec::new(); nets.len()];
    for group in poles {
        let at: Vec<usize> = group.iter().filter_map(|key| pin_net.get(key).copied()).collect();
        for a in &at {
            links[*a].extend(at.iter().copied().filter(|b| b != a));
        }
    }
    let mut seen = vec![false; nets.len()];
    for start in 0..nets.len() {
        if nets[start].origin != Origin::Unknown || seen[start] {
            continue;
        }
        let (mut queue, mut group, mut from) = (vec![start], Vec::new(), BTreeSet::new());
        seen[start] = true;
        while let Some(ni) = queue.pop() {
            group.push(ni);
            for &next in &links[ni] {
                if nets[next].origin != Origin::Unknown && nets[next].origin != Origin::Followed {
                    from.insert(next);
                } else if !std::mem::replace(&mut seen[next], true) {
                    queue.push(next);
                }
            }
        }
        let Some(kind) = agreed(from.iter().map(|&i| nets[i].kind)).filter(|k| *k != PotentialKind::Unknown) else { continue };
        let pole = agreed(from.iter().map(|&i| nets[i].pole)).flatten();
        let nominal_v = agreed(from.iter().map(|&i| nets[i].nominal_v)).flatten();
        let system = agreed(from.iter().map(|&i| nets[i].system)).flatten();
        let supplies: BTreeSet<String> = from.iter().flat_map(|&i| nets[i].supplies.clone()).collect();
        let name = agreed(from.iter().map(|&i| nets[i].potential_name.as_deref())).flatten().map(str::to_string);
        for ni in group {
            let net = &mut nets[ni];
            (net.kind, net.pole, net.nominal_v, net.system, net.origin) = (kind, pole, nominal_v, system, Origin::Followed);
            net.supplies = supplies.iter().cloned().collect();
            net.potential_name = name.clone();
        }
    }
}

#[cfg(test)]
#[path = "potential_tests.rs"]
mod tests;

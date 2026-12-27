//! ネットの電位 (設計 `2026-12-25-electrical-model-design.md` 段階4。電位の定義は
//! `2026-12-25-potential-wire-number-design.md` 段階5のうち、段階4に要る分)。
//!
//! 電位は2つから決まる。人がネットラベルや電源の印に指定した[`PotentialDef`] (属性 [`POTENTIAL_ATTR`]) と、
//! 電源の部品の端子。**ネット名からは推定しない** (`L1`や`P10`は、ふつうの名前や参照記号のことがある)。
//! 食い違い (`potential.conflict`) は、指定した電位と、電池・電源・変換器の出力・交流電源の端子の間だけで
//! 判定する。変圧器と整流器の端子は電位の手がかりにするだけで、食い違いにはしない。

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
    pub fn validate(&self) -> Result<(), String> {
        use PotentialKind::*;
        let pole_fits = match (self.kind, self.pole) {
            (_, None) => true,
            (Dc, Some(p)) => matches!(p, Pole::Plus | Pole::Minus),
            (Ac, Some(p)) => !matches!(p, Pole::Plus | Pole::Minus),
            _ => false,
        };
        if !pole_fits {
            return Err("電位の種類に合わない極(相)です".into());
        }
        match self.nominal_v {
            None => Ok(()),
            Some(_) if !matches!(self.kind, Dc | Ac) => Err("電圧は直流と交流の電位にだけ指定できます".into()),
            Some(v) if !v.is_finite() || (self.kind == Ac && v < 0.0) => Err("電圧に使える範囲の値を指定してください".into()),
            Some(_) => Ok(()),
        }
    }

    /// 属性に指定した電位。指定が無ければ None、読み取れなければ Err。
    pub fn of(attrs: &BTreeMap<String, String>) -> Option<Result<Self, String>> {
        let text = attrs.get(POTENTIAL_ATTR).filter(|t| !t.trim().is_empty())?;
        let read = serde_json::from_str::<Self>(text).map_err(|_| "電位の指定を読み取れません".to_string());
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
    /// 指摘の文に使う場所。
    place: String,
}

impl Fact {
    fn describe(&self) -> String {
        let kind = match self.kind {
            PotentialKind::Dc => "直流",
            PotentialKind::Ac => "交流",
            PotentialKind::Pe => "保護接地",
            PotentialKind::Signal => "信号",
            PotentialKind::Unknown => "不明",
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
        format!("{kind}{pole}{volts} ({})", self.place)
    }

    fn live(&self) -> bool {
        self.kind == PotentialKind::Ac && self.pole != Some(Pole::N)
    }

    /// 1本の導体に同時には持てない組か。直流の+と−は、直列の電源では同じネットになるので含めない。
    fn contradicts(&self, other: &Self) -> bool {
        use PotentialKind::*;
        // 指定どうしは、種類・極(相)・電圧のどれが違ってもエラー
        if self.entered && other.entered {
            let both = |a: Option<bool>| a.unwrap_or(false);
            let known = self.kind != Unknown && other.kind != Unknown;
            return (known && self.kind != other.kind)
                || both(self.pole.zip(other.pole).map(|(a, b)| a != b))
                || both(self.volts.zip(other.volts).map(|(a, b)| (a - b).abs() > 1e-9));
        }
        match (self.kind, other.kind) {
            (Dc, Ac) | (Ac, Dc) => true,
            (Pe, Ac) => other.live(),
            (Ac, Pe) => self.live(),
            (Ac, Ac) => match (self.pole, other.pole) {
                (Some(a), Some(b)) if a != b => {
                    a == Pole::N || b == Pole::N || (a != Pole::L && b != Pole::L)
                }
                _ => false,
            },
            _ => false,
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

/// `id` のネットラベルか印に、電位の指定を書いた (None は消した) 写し。
pub(crate) fn with_potential(
    project: &Project,
    sheet_id: SheetId,
    id: EntityId,
    potential: Option<&PotentialDef>,
) -> crate::Result<Entity> {
    let invalid = crate::CoreError::InvalidCommand;
    if let Some(d) = potential {
        d.validate().map_err(invalid)?;
    }
    let sheet = project.sheet(sheet_id).ok_or(crate::CoreError::SheetNotFound(sheet_id))?;
    let mut entity = sheet.entities.get(&id).cloned().ok_or_else(|| invalid(format!("要素 {id} がありません")))?;
    let defs = sheet_symbol_defs(sheet);
    let attrs = match &mut entity {
        Entity::NetLabel(l) => &mut l.attrs,
        Entity::Symbol(s) if DefIndex::new(&defs).get(s).is_some_and(|d| d.is_net_mark()) => &mut s.attrs,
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
    potentials_with(project, &sheet_symbol_defs)
}

/// [`project_potentials`] の本体。シートごとのシンボル定義を `defs_for` で引く。
pub(crate) fn potentials_with(project: &Project, defs_for: &dyn Fn(&Sheet) -> Vec<SymbolDef>) -> Potentials {
    let netlist = crate::netlist::extract_netlist_project_with(project, defs_for);
    let sheets: Vec<Sheet> = project.real_sheets().map(|s| crate::electrical::resolved_sheet(project, s).into_owned()).collect();
    let defs: Vec<Vec<SymbolDef>> = sheets.iter().map(defs_for).collect();
    let opts = DeckOptions::default();
    let mut unreadable = Vec::new();

    // エンティティ → 指定と、ピンごとの電源の端子
    let mut entered: BTreeMap<EntityId, Fact> = BTreeMap::new();
    let mut supplied: BTreeMap<(EntityId, String), Fact> = BTreeMap::new();
    let mut poles: Vec<Vec<(EntityId, String)>> = Vec::new();
    for (sheet, defs) in sheets.iter().zip(&defs) {
        let index = DefIndex::new(defs);
        for e in sheet.entities.values() {
            let attrs = match e {
                Entity::NetLabel(l) => Some((l.id, &l.attrs, format!("ネットラベル「{}」", l.name))),
                Entity::Symbol(s) => index.get(s).filter(|d| d.is_net_mark()).map(|_| (s.id, &s.attrs, format!("電源の印「{}」", s.value))),
                _ => None,
            };
            if let Some((id, attrs, what)) = attrs {
                let place = format!("シート「{}」の{what}", sheet.name);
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
                            place,
                        };
                        entered.insert(id, fact);
                    }
                    Some(Err(message)) => unreadable.push(Diagnostic {
                        severity: Severity::Error,
                        code: "elec.unreadable_value".into(),
                        message: format!("{place}: {message}"),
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
                    place: format!("シート「{}」の{label}のピン{}", sheet.name, t.pin),
                };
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
        });
    }
    for (net, own) in nets.iter_mut().zip(&facts) {
        fill(net, own);
    }

    let mut conflicts = conflicts(&netlist, &facts, &supplied, &pin_net);
    conflicts.extend(unreadable);
    follow(&mut nets, &poles, &pin_net);
    Potentials { nets, conflicts }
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
    let Some(kind) = agreed(base.iter().map(|f| f.kind)) else {
        // 保護接地は、直流の0Vや中性線と同じ導体になることがある
        if base.iter().any(|f| f.kind == PotentialKind::Pe) {
            (net.kind, net.origin) = (PotentialKind::Pe, Origin::Supply);
        }
        return;
    };
    net.kind = kind;
    net.origin = if entered.is_empty() { Origin::Supply } else { Origin::Entered };
    let matching: Vec<&&Fact> = supply.iter().filter(|f| f.kind == kind).collect();
    net.pole = agreed(entered.iter().filter_map(|f| f.pole)).or_else(|| agreed(matching.iter().map(|f| f.pole)).flatten());
    net.nominal_v = agreed(entered.iter().filter_map(|f| f.volts)).or_else(|| agreed(matching.iter().map(|f| f.volts)).flatten());
    net.system = agreed(matching.iter().filter_map(|f| f.system));
}

/// ネットごとに1件の食い違い。
fn conflicts(
    netlist: &crate::xref::ProjectNetlist,
    facts: &[Vec<Fact>],
    supplied: &BTreeMap<(EntityId, String), Fact>,
    pin_net: &BTreeMap<(EntityId, String), usize>,
) -> Vec<Diagnostic> {
    let mut found: BTreeMap<usize, (Fact, Fact)> = BTreeMap::new();
    for (ni, own) in facts.iter().enumerate() {
        let strong: Vec<&Fact> = own.iter().filter(|f| f.strong).collect();
        for (i, a) in strong.iter().enumerate() {
            // 1つの電源の違う極が同じネットなら、短絡
            let against = strong[i + 1..]
                .iter()
                .find(|b| a.contradicts(b) || (!a.entered && !b.entered && a.entity_id == b.entity_id && a.pole != b.pole));
            if let Some(b) = against {
                found.entry(ni).or_insert(((*a).clone(), (*b).clone()));
                break;
            }
        }
    }

    // 電源の2つの端子のネット (+側, −側)
    let mut sources: BTreeMap<EntityId, [Option<(usize, &Fact)>; 2]> = BTreeMap::new();
    for (key, fact) in supplied.iter().filter(|(_, f)| f.strong && f.kind == PotentialKind::Dc) {
        let side = usize::from(fact.pole == Some(Pole::Minus));
        if let Some(ni) = pin_net.get(key) {
            sources.entry(fact.entity_id).or_default()[side] = Some((*ni, fact));
        }
    }
    let pairs: Vec<((usize, &Fact), (usize, &Fact))> = sources.values().filter_map(|s| Some((s[0]?, s[1]?))).collect();
    let entered_volts = |ni: usize| facts[ni].iter().find(|f| f.entered && f.kind == PotentialKind::Dc && f.volts.is_some());
    let differ = |a: f64, b: f64| (a - b).abs() > a.abs().max(1.0) * 1e-6;
    for (i, ((plus, fact), (minus, _))) in pairs.iter().enumerate() {
        if plus == minus {
            continue;
        }
        // 両側に指定した電圧の差は、電源の電圧と合うはず
        if let (Some(e), Some(high), Some(low)) = (fact.volts, entered_volts(*plus), entered_volts(*minus)) {
            if differ(e, high.volts.unwrap_or(0.0) - low.volts.unwrap_or(0.0)) {
                found.entry(*plus).or_insert(((*high).clone(), (*fact).clone()));
            }
        }
        // 逆向きの並列は短絡
        for ((p2, f2), (m2, _)) in &pairs[i + 1..] {
            if p2 == minus && m2 == plus {
                found.entry(*plus).or_insert(((*fact).clone(), (*f2).clone()));
            }
        }
    }

    found
        .into_iter()
        .map(|(ni, (a, b))| Diagnostic {
            severity: Severity::Error,
            code: CONFLICT.into(),
            message: format!("ネット「{}」の電位が一致しません: {} と {}", netlist.nets[ni].name, a.describe(), b.describe()),
            sheet_id: a.sheet_id,
            entity_ids: if a.entity_id == b.entity_id { vec![a.entity_id] } else { vec![a.entity_id, b.entity_id] },
        })
        .collect()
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
        let Some(kind) = agreed(from.iter().map(|&i| nets[i].kind)) else { continue };
        let pole = agreed(from.iter().map(|&i| nets[i].pole)).flatten();
        let nominal_v = agreed(from.iter().map(|&i| nets[i].nominal_v)).flatten();
        let system = agreed(from.iter().map(|&i| nets[i].system)).flatten();
        let supplies: BTreeSet<String> = from.iter().flat_map(|&i| nets[i].supplies.clone()).collect();
        for ni in group {
            let net = &mut nets[ni];
            (net.kind, net.pole, net.nominal_v, net.system, net.origin) = (kind, pole, nominal_v, system, Origin::Followed);
            net.supplies = supplies.iter().cloned().collect();
        }
    }
}

#[cfg(test)]
#[path = "potential_tests.rs"]
mod tests;

//! 画面の「電位の一覧」とプロパティの「電位」が使う内容。[`Potentials`](super::Potentials)に、
//! 図面で選ぶための場所、名前のないネットの見分け、食い違っている指定の内訳を添える。

use serde::Serialize;

use super::{potentials_of, Fact, LabelRef, NetPotential, Pole, PotentialKind};
use crate::geometry::Point;
use crate::model::{Entity, Project, SheetId};
use crate::symbol::sheet_symbol_defs;
use crate::EntityId;

/// 電位の手がかりがある所の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FactSource {
    NetLabel,
    /// 電源や接地の印。
    Mark,
    /// 電源の部品の端子。
    Pin,
}

/// 食い違っているネットの、指定か電源の端子の1つ。
#[derive(Debug, Clone, PartialEq, Serialize, schemars::JsonSchema)]
pub struct PotentialFact {
    pub kind: PotentialKind,
    pub pole: Option<Pole>,
    pub nominal_v: Option<f64>,
    /// ラベルや印に入力した指定 (false は電源の端子)。
    pub entered: bool,
    pub source: FactSource,
    /// ラベル名、印のネット名、または部品の参照記号。
    pub name: String,
    /// 電源の端子のピン番号。指定なら空。
    pub pin: String,
    pub sheet_id: SheetId,
    pub sheet_name: String,
    /// 図枠のゾーン (例 "B2")。
    pub zone: String,
    pub entity_id: EntityId,
}

/// ネット1つ分の行。
#[derive(Debug, Clone, Serialize, schemars::JsonSchema)]
pub struct PotentialRow {
    #[serde(flatten)]
    pub net: NetPotential,
    pub sheet_ids: Vec<SheetId>,
    /// このネットの配線。
    pub wires: Vec<LabelRef>,
    /// 行を選んだときに図面で選ぶもの。シートごとに1つ (指定のあるラベルと印、そのほかのラベルと印、配線、ピンの部品の順に優先)。
    pub targets: Vec<LabelRef>,
    /// ネットラベルも線番もないネット (`name`は自動の名前)。
    pub unnamed: bool,
    /// 名前のないネットを見分けるためのピン (例 "K1:13")。
    pub first_pin: Option<String>,
    /// 食い違いがあるネットだけの内訳。
    pub facts: Vec<PotentialFact>,
}

#[derive(Debug, Clone, Serialize, schemars::JsonSchema)]
pub struct PotentialList {
    pub nets: Vec<PotentialRow>,
}

fn described(project: &Project, fact: &Fact, names: &[String]) -> Option<PotentialFact> {
    let sheet = project.sheet(fact.sheet_id)?;
    let (source, name, at): (FactSource, String, Point) = match sheet.entities.get(&fact.entity_id)? {
        Entity::NetLabel(l) => (FactSource::NetLabel, l.name.clone(), l.at),
        Entity::Symbol(s) if fact.entered => {
            let name = if s.value.trim().is_empty() { names.first().cloned().unwrap_or_default() } else { s.value.clone() };
            (FactSource::Mark, name, s.at)
        }
        Entity::Symbol(s) => (FactSource::Pin, fact.reference.clone(), s.at),
        _ => return None,
    };
    Some(PotentialFact {
        kind: fact.kind,
        pole: fact.pole,
        nominal_v: fact.volts,
        entered: fact.entered,
        source,
        name,
        pin: fact.pin.clone(),
        sheet_id: sheet.id,
        sheet_name: sheet.name.clone(),
        zone: crate::xref::zone_at(sheet, at),
        entity_id: fact.entity_id,
    })
}

/// プロジェクト全体の電位の一覧。ネットの順は[`super::project_potentials`]と同じ。
pub fn potential_list(project: &Project) -> PotentialList {
    let netlist = crate::netlist::extract_netlist_project(project);
    let (potentials, facts) = potentials_of(project, &sheet_symbol_defs, &netlist);
    let nets = netlist
        .nets
        .iter()
        .zip(potentials.nets)
        .zip(facts)
        .map(|((net, potential), facts)| {
            let mut sheet_ids = Vec::new();
            let mut wires = Vec::new();
            let mut pins = Vec::new();
            // (優先順位, シート, 要素)
            let mut candidates: Vec<(u8, LabelRef)> = Vec::new();
            let entered = |id: &EntityId| facts.iter().any(|f| f.entered && f.entity_id == *id);
            for member in &net.members {
                let sheet_id = member.sheet_id;
                if !sheet_ids.contains(&sheet_id) {
                    sheet_ids.push(sheet_id);
                }
                let at = |entity_id: EntityId| LabelRef { sheet_id, entity_id };
                candidates.extend(member.label_ids.iter().map(|id| (if entered(id) { 0 } else { 1 }, at(*id))));
                for id in &member.net.wire_ids {
                    wires.push(at(*id));
                    candidates.push((2, at(*id)));
                }
                for pin in &member.net.pins {
                    pins.push(format!("{}:{}", pin.reference, pin.pin));
                    candidates.push((3, at(pin.entity_id)));
                }
            }
            candidates.sort_by_key(|(rank, _)| *rank);
            let mut targets: Vec<LabelRef> = Vec::new();
            for (_, at) in candidates {
                if !targets.iter().any(|t| t.sheet_id == at.sheet_id) {
                    targets.push(at);
                }
            }
            let unnamed = net.label_names.is_empty() && net.members.iter().all(|m| m.net.label.is_none() && m.net.wire_no.is_none());
            let first_pin = pins.into_iter().find(|p| !p.starts_with(':'));
            let facts = if potential.conflicted {
                facts.iter().filter(|f| f.strong).filter_map(|f| described(project, f, &net.label_names)).collect()
            } else {
                Vec::new()
            };
            PotentialRow { net: potential, sheet_ids, wires, targets, unnamed, first_pin, facts }
        })
        .collect();
    PotentialList { nets }
}

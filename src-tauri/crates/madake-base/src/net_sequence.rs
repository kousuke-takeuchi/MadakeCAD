//! ネットの接続順 (接続モデルの段階5): 指定と解除のコマンド、検証、画面に返す形。
//!
//! 順の当て方と使えない理由は接続の表が決める ([`crate::connection`])。保存するのは端子の並びだけで、端子は
//! 接続の鍵と同じ形 ([`EndRef`]) なので、参照記号の変更・端子番号の振り直し・移動・配線の引き直しをしても
//! 同じ端子を指す。使えなくなった指定は図面に残し、検証が知らせる。順を変えて接続でなくなった組の長さと
//! 端末処理は、接続がないデータになる (ほかの組には当てない)。

use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde::{Deserialize, Serialize};

use crate::command::{Command, PatchOp, WireLength};
use crate::connection::{connection_table, previewed_table, Conductor, ConnectionTable, OrderGroup, OrderProblem, ProblemKind, Unapplied};
use crate::connection_data::{self, ConnectionInfo, ConnectionKey, EndRef};
use crate::diagnostic::{Diagnostic, Severity};
use crate::model::{Entity, EntityId, LengthSource, Project, SheetId};
use crate::{CoreError, Result};

pub use crate::connection_content::{NetSequence, NET_SEQUENCE_FORMAT};

/// 検証: 指定した接続順を使っていない。
pub const CONN_SEQUENCE_STALE: &str = "conn.sequence_stale";

const ALL_TERMINALS: &str = "接続順には、同じネットの端子を1回ずつすべて指定してください";

fn invalid(message: impl Into<String>) -> CoreError {
    CoreError::InvalidCommand(message.into())
}

/// 端子の指し方 → 表の端点。
fn end_map(table: &ConnectionTable) -> HashMap<&EndRef, usize> {
    table.ends.iter().enumerate().flat_map(|(i, e)| e.refs.iter().map(move |r| (r, i))).collect()
}

fn resolved(map: &HashMap<&EndRef, usize>, refs: &[EndRef]) -> BTreeSet<usize> {
    refs.iter().filter_map(|r| map.get(r).copied()).collect()
}

/// `ends`の順を足した指定の並び。`ends`の端子を指す前の指定は置き換える。ネットを分けた後など、まだ指定の
/// ないほかのまとまりの端子を2個以上指すものは、そのまとまりを確認するまで残す。
fn with_sequence(project: &Project, table: &ConnectionTable, ends: &[EndRef]) -> Vec<NetSequence> {
    let map = end_map(table);
    let new = resolved(&map, ends);
    let mut list: Vec<NetSequence> = project
        .net_sequences
        .iter()
        .filter(|s| {
            let old = resolved(&map, &s.ends);
            let waits = |g: &OrderGroup| {
                g.sequence.is_none() && g.ends.iter().all(|e| !new.contains(e)) && g.ends.iter().filter(|e| old.contains(e)).count() > 1
            };
            old.is_disjoint(&new) || table.orders.iter().any(waits)
        })
        .cloned()
        .collect();
    list.push(NetSequence { ends: ends.to_vec() });
    list
}

/// `ends`のどれかの端子を指す指定を除いた並び。
fn without_sequences(project: &Project, table: &ConnectionTable, ends: &[EndRef]) -> Vec<NetSequence> {
    let map = end_map(table);
    let gone = resolved(&map, ends);
    project
        .net_sequences
        .iter()
        .filter(|s| resolved(&map, &s.ends).is_disjoint(&gone) && !s.ends.iter().any(|r| ends.contains(r)))
        .cloned()
        .collect()
}

fn ops(project: &Project) -> Vec<PatchOp> {
    vec![PatchOp::NetSequencesReplaced { sequences: project.net_sequences.clone() }]
}

/// 指定の並びを入れ替える (配線の長さは変えない)。
fn put(project: &mut Project, sequences: Vec<NetSequence>) -> (Vec<PatchOp>, Vec<Command>) {
    if project.net_sequences == sequences {
        return Default::default();
    }
    let old = std::mem::replace(&mut project.net_sequences, sequences);
    (ops(project), vec![Command::RestoreNetSequences { sequences: old }])
}

/// 長さを記録した接続のうち、道が配線1本まるごとのもの。
fn mirrored(project: &Project, table: &ConnectionTable) -> BTreeMap<ConnectionKey, ((SheetId, EntityId), f64, LengthSource)> {
    connection_data::assign(project, table)
        .into_iter()
        .zip(&table.connections)
        .filter_map(|(d, c)| {
            let (entry, _) = d?;
            Some((entry.key.clone(), (c.data.whole_wire?, entry.data.length_m?, entry.data.length_source)))
        })
        .collect()
}

/// 指定の並びを入れ替え、記録した長さを持たせた配線もそれに合わせる。接続でなくなった組の配線からは同じ長さを
/// 削除し、接続に戻った組の配線には記録した長さを入れる。
fn replace(project: &mut Project, sequences: Vec<NetSequence>) -> (Vec<PatchOp>, Vec<Command>) {
    if project.net_sequences == sequences {
        return Default::default();
    }
    let records = project.connection_data.iter().any(|e| e.data.length_m.is_some());
    let before = records.then(|| mirrored(project, &connection_table(project)));
    let (mut patch, mut inverse) = put(project, sequences);
    let Some(before) = before else { return (patch, inverse) };
    let after = mirrored(project, &connection_table(project));
    let mut writes: BTreeMap<SheetId, Vec<WireLength>> = BTreeMap::new();
    for (key, ((sheet, wire_id), length, _)) in &before {
        let held = match project.sheet(*sheet).and_then(|s| s.entities.get(wire_id)) {
            Some(Entity::Wire(w)) => w.length_m,
            _ => None,
        };
        if !after.contains_key(key) && held == Some(*length) {
            writes.entry(*sheet).or_default().push(WireLength { wire_id: *wire_id, length_m: None, source: LengthSource::Manual });
        }
    }
    for (key, ((sheet, wire_id), length, source)) in &after {
        if !before.contains_key(key) {
            writes.entry(*sheet).or_default().push(WireLength { wire_id: *wire_id, length_m: Some(*length), source: *source });
        }
    }
    for (sheet, lengths) in writes {
        let (more, back) = connection_data::write_wires(project, sheet, &lengths);
        patch.extend(more);
        inverse.extend(back);
    }
    (patch, inverse)
}

/// 順を指定できるかを調べ、指定の並びを返す。
fn checked(project: &mut Project, ends: &[EndRef]) -> Result<Vec<NetSequence>> {
    let table = connection_table(project);
    let map = end_map(&table);
    let new = resolved(&map, ends);
    let group = new.first().and_then(|e| table.orders.iter().find(|g| g.ends.contains(e)));
    let group: BTreeSet<usize> = group.map(|g| g.ends.iter().copied().collect()).unwrap_or_default();
    if new.len() != ends.len() || group.is_empty() {
        return Err(invalid(ALL_TERMINALS));
    }
    if group.len() < 3 {
        return Err(invalid("接続順は、端子が3個以上のネットで指定できます"));
    }
    if new != group {
        return Err(invalid(ALL_TERMINALS));
    }
    let list = with_sequence(project, &table, ends);
    let index = list.len() - 1;
    let old = std::mem::replace(&mut project.net_sequences, list);
    let problem = connection_table(project).unapplied.into_iter().find(|u| u.sequence == index);
    let list = std::mem::replace(&mut project.net_sequences, old);
    match problem {
        Some(u) => Err(invalid(format!("{}、この接続順は指定できません", u.problem.reason()))),
        None => Ok(list),
    }
}

/// [`Command::SetNetSequence`]。
pub(crate) fn set(project: &mut Project, ends: &[EndRef], skip_unfit: bool) -> Result<(Vec<PatchOp>, Vec<Command>)> {
    match checked(project, ends) {
        Ok(list) => Ok(replace(project, list)),
        Err(_) if skip_unfit => Ok(Default::default()),
        Err(e) => Err(e),
    }
}

/// [`Command::RemoveNetSequence`]。
pub(crate) fn remove(project: &mut Project, ends: &[EndRef]) -> (Vec<PatchOp>, Vec<Command>) {
    if project.net_sequences.is_empty() {
        return Default::default();
    }
    let list = without_sequences(project, &connection_table(project), ends);
    replace(project, list)
}

/// [`Command::RestoreNetSequences`]。調べずに書き戻す。
pub(crate) fn restore(project: &mut Project, sequences: &[NetSequence]) -> (Vec<PatchOp>, Vec<Command>) {
    put(project, sequences.to_vec())
}

/// シートの複製で、端子が全部複製元にある指定を複製先の id で足す。複製先で使えない指定は足さない。
pub(crate) fn duplicate(project: &mut Project, ids: &BTreeMap<EntityId, EntityId>) -> (Vec<PatchOp>, Vec<Command>) {
    let copies: Vec<NetSequence> = project
        .net_sequences
        .iter()
        .filter_map(|s| {
            let ends = s.ends.iter().map(|r| Some(EndRef { entity: *ids.get(&r.entity)?, ..r.clone() }));
            Some(NetSequence { ends: ends.collect::<Option<_>>()? })
        })
        .collect();
    if copies.is_empty() {
        return Default::default();
    }
    let old = project.net_sequences.clone();
    project.net_sequences.extend(copies);
    let used: BTreeSet<usize> = connection_table(project).orders.iter().filter_map(|g| g.sequence).collect();
    let mut list = std::mem::replace(&mut project.net_sequences, old.clone());
    let mut i = 0;
    list.retain(|_| {
        i += 1;
        i <= old.len() || used.contains(&(i - 1))
    });
    put(project, list)
}

/// 端子台の段数を変えたシンボルの、端子のピン番号を`rename`で付け替える。
pub(crate) fn rename_pins(project: &mut Project, entity: EntityId, rename: &BTreeMap<String, String>) -> (Vec<PatchOp>, Vec<Command>) {
    let map = rename.iter().map(|(old, new)| (old.clone(), (entity, new.clone()))).collect();
    move_pins(project, entity, &map)
}

/// `entity`のピンを指す指定を、対応表の先のシンボルとピン番号へ付け替える。
pub(crate) fn move_pins(
    project: &mut Project,
    entity: EntityId,
    map: &BTreeMap<String, (EntityId, String)>,
) -> (Vec<PatchOp>, Vec<Command>) {
    let mut list = project.net_sequences.clone();
    for end in list.iter_mut().flat_map(|s| &mut s.ends) {
        if let Some((owner, pin)) = map.get(&end.pin).filter(|_| end.entity == entity) {
            (end.entity, end.pin) = (*owner, pin.clone());
        }
    }
    put(project, list)
}

/// 指している端子が1つも残っていない指定を削除する ([`Command::PruneConnectionData`] の一部)。
pub(crate) fn prune(project: &mut Project) -> (Vec<PatchOp>, Vec<Command>) {
    if project.net_sequences.is_empty() {
        return Default::default();
    }
    let table = connection_table(project);
    let map = end_map(&table);
    let list = project.net_sequences.iter().filter(|s| !resolved(&map, &s.ends).is_empty()).cloned().collect();
    put(project, list)
}

/// 指定した順を使っているときの、計算の前提の文。計算は描いた配線をたどるので、順は電圧降下に現れない。
pub(crate) fn calculation_note(table: &ConnectionTable) -> Option<crate::lang::Text> {
    table.orders.iter().any(|g| g.sequence.is_some()).then_some(
        crate::lang::Text::new(
            "接続順を指定したネットも、図面に描いた配線の経路で計算しています。指定した接続順は、電圧降下に反映していません。",
            "Nets with a specified connection order are also calculated along the wire routes drawn. The specified order is not reflected in the voltage drop.",
        ),
    )
}

/// 使っていない指定の警告が指す、シートとシンボル。
fn finding_of(table: &ConnectionTable, u: &Unapplied) -> Option<(SheetId, Vec<EntityId>)> {
    let group = &table.orders[u.group];
    let sheet = table.ends[*group.ends.first()?].sheet;
    let mut entities: Vec<EntityId> = Vec::new();
    for end in group.ends.iter().map(|&e| &table.ends[e]).filter(|e| e.sheet == sheet) {
        if !entities.contains(&end.entity) {
            entities.push(end.entity);
        }
    }
    Some((*table.sheets.get(sheet)?, entities))
}

/// 使っていない指定の警告。
pub(crate) fn diagnostics(table: &ConnectionTable) -> Vec<Diagnostic> {
    table
        .unapplied
        .iter()
        .filter_map(|u| {
            let (sheet_id, entity_ids) = finding_of(table, u)?;
            Some(Diagnostic {
                severity: Severity::Warning,
                code: CONN_SEQUENCE_STALE.into(),
                message: {
                    let reason = u.problem.reason();
                    crate::lang::Text::new(
                        format!("{reason}、指定した接続順を使用していません"),
                        format!("The specified connection order is not used {}", reason.get(crate::lang::Lang::En)),
                    )
                },
                sheet_id,
                entity_ids,
            })
        })
        .collect()
}

/// 接続順の画面が尋ねる内容。
#[derive(Debug, Clone, Deserialize, schemars::JsonSchema)]
pub struct NetOrderRequest {
    pub sheet_id: SheetId,
    /// ネットの配線1本。
    #[serde(default)]
    pub wire_id: Option<EntityId>,
    /// 配線の代わりに、検証結果`conn.sequence_stale`の`entity_ids`。その指定のネットを開く (配線がなくてもよい)。
    #[serde(default)]
    pub terminals: Vec<EntityId>,
    /// この順にした場合を調べる (図面は変えない)。
    #[serde(default)]
    pub order: Option<Vec<EndRef>>,
    /// 図面の順に戻した場合を調べる。
    #[serde(default)]
    pub reset: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct NetOrderTerminal {
    pub end: EndRef,
    pub text: String,
    /// 部品の名前。
    pub part: String,
    pub part_ja: String,
    /// シート番号 (1から) とゾーン。
    pub sheet: usize,
    pub zone: String,
    /// 指定した順の後でネットに増えた端子。
    pub added: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct NetOrderView {
    pub net_name: String,
    pub numbers: Vec<String>,
    pub terminals: Vec<NetOrderTerminal>,
    /// 指定した順を使っている。
    pub custom: bool,
    /// このネットの端子を指す指定が図面にある (図面の順に戻せる)。
    pub stored: bool,
    /// 使っていない指定の理由。
    pub stale: Option<OrderProblem>,
    /// 使っていない指定があるとき、表示中の順をそのまま指定しても接続が変わらない。
    pub confirmable: bool,
    /// 尋ねた順を指定できない理由。
    pub error: Option<OrderProblem>,
    /// この順の接続 (順に並ぶ)。
    pub connections: Vec<ConnectionInfo>,
    /// 今の接続にない組の数。
    pub changed: usize,
    /// 記録した長さか端末処理がある今の接続のうち、この順で接続でなくなる数。
    pub lost: usize,
}

/// 配線が入っている順の単位の端点。
fn end_of_wire(table: &ConnectionTable, at: (SheetId, EntityId)) -> Option<usize> {
    let wired = |c: &Conductor| matches!(c, Conductor::Wire | Conductor::Core);
    let connected = table.connections.iter().find(|c| wired(&c.conductor) && c.data.wires.contains(&at));
    connected
        .map(|c| c.ends[0])
        .or_else(|| table.open.iter().find(|o| o.data.wires.contains(&at)).and_then(|o| o.ends.first().copied()))
}

/// 順の単位の、電線の接続の番号と端点の組。
fn rows(table: &ConnectionTable, members: &BTreeSet<usize>) -> Vec<(usize, (usize, usize))> {
    table
        .connections
        .iter()
        .enumerate()
        .filter(|(_, c)| matches!(c.conductor, Conductor::Wire | Conductor::Core))
        .filter(|(_, c)| c.ends.iter().all(|e| members.contains(e)))
        .map(|(i, c)| (i, (c.ends[0].min(c.ends[1]), c.ends[0].max(c.ends[1]))))
        .collect()
}

/// 尋ねた順の単位と、その端点の1つ。
fn asked_group(table: &ConnectionTable, request: &NetOrderRequest) -> Option<(usize, usize)> {
    if let Some(wire) = request.wire_id {
        let end = end_of_wire(table, (request.sheet_id, wire))?;
        return Some((table.orders.iter().position(|g| g.ends.contains(&end))?, end));
    }
    let named = |u: &&Unapplied| {
        finding_of(table, u).is_some_and(|(sheet, entities)| sheet == request.sheet_id && entities == request.terminals)
    };
    let group = table.unapplied.iter().find(named)?.group;
    Some((group, *table.orders[group].ends.first()?))
}

/// 接続順の画面の内容。配線がどの接続にもつながらなければNone。
pub fn view(project: &Project, request: &NetOrderRequest) -> Option<NetOrderView> {
    let current = connection_table(project);
    let (group, first) = asked_group(&current, request)?;
    let members: BTreeSet<usize> = current.orders[group].ends.iter().copied().collect();
    let map = end_map(&current);
    let stored = project.net_sequences.iter().any(|s| !resolved(&map, &s.ends).is_disjoint(&members));
    let refs_of = |list: &[usize]| list.iter().map(|&e| current.ends[e].refs[0].clone()).collect::<Vec<_>>();

    // 尋ねた順を当てた図面
    let mut asked = None;
    let candidate = if request.reset {
        Some((without_sequences(project, &current, &refs_of(&current.orders[group].ends)), None))
    } else {
        request.order.as_ref().map(|order| {
            let list = with_sequence(project, &current, order);
            let index = list.len() - 1;
            (list, Some(index))
        })
    };
    if let Some((sequences, forced)) = candidate {
        let mut preview = project.clone();
        preview.net_sequences = sequences;
        let table = previewed_table(&preview, forced);
        asked = Some((preview, table, forced));
    }
    let (shown, table, forced) = match &asked {
        Some((p, t, f)) => (p, t, *f),
        None => (project, &current, None),
    };
    let order = table.orders.iter().find(|g| g.ends.contains(&first))?;
    let error = forced.and_then(|i| {
        let found = table.unapplied.iter().find(|u| u.sequence == i).map(|u| u.problem.clone());
        let applied = order.sequence == Some(i);
        found.or_else(|| (!applied).then(|| OrderProblem { kind: ProblemKind::Changed, terminals: Vec::new() }))
    });
    let unapplied = current.unapplied.iter().find(|u| u.group == group);
    let known: BTreeSet<usize> =
        unapplied.map(|u| resolved(&map, &project.net_sequences[u.sequence].ends)).unwrap_or_default();

    let before = rows(&current, &members);
    let after = rows(table, &members);
    let now: BTreeSet<(usize, usize)> = before.iter().map(|r| r.1).collect();
    let then: BTreeSet<(usize, usize)> = after.iter().map(|r| r.1).collect();
    let recorded = connection_data::assign(project, &current);
    let lost = before.iter().filter(|(i, pair)| !then.contains(pair) && recorded[*i].is_some()).count();
    let infos = connection_data::infos(shown, table);
    // 接続は端子の順に並べる
    let position: HashMap<usize, usize> = order.ends.iter().enumerate().map(|(i, &e)| (e, i)).collect();
    let mut sorted = after.clone();
    sorted.sort_by_key(|(_, (a, b))| {
        let (a, b) = (position.get(a), position.get(b));
        (a.min(b), a.max(b))
    });
    let connections: Vec<ConnectionInfo> = sorted.iter().map(|r| infos[r.0].clone()).collect();

    let terminals = order
        .ends
        .iter()
        .map(|&e| {
            let end = &table.ends[e];
            let sheet_id = table.sheets[end.sheet];
            let number = shown.sheets.iter().position(|s| s.id == sheet_id).map(|i| i + 1).unwrap_or_default();
            let sheet = shown.sheet(sheet_id);
            let def = sheet.and_then(|s| match s.entities.get(&end.entity) {
                Some(Entity::Symbol(symbol)) => {
                    let defs = crate::symbol::sheet_symbol_defs(s);
                    crate::symbol::DefIndex::new(&defs).get(symbol).map(|d| (d.name.clone(), d.name_ja.clone()))
                }
                _ => None,
            });
            let (part, part_ja) = def.unwrap_or_default();
            NetOrderTerminal {
                end: end.refs[0].clone(),
                text: end.text.clone(),
                part,
                part_ja,
                sheet: number,
                zone: sheet.map(|s| crate::xref::zone_at(s, end.pos)).unwrap_or_default(),
                added: unapplied.is_some_and(|u| matches!(u.problem.kind, ProblemKind::Added | ProblemKind::Changed))
                    && !known.contains(&e),
            }
        })
        .collect();

    // 表示中の順をそのまま指定できるか
    let confirmable = unapplied.is_some() && request.order.is_none() && !request.reset && {
        let again = NetOrderRequest { order: Some(refs_of(&current.orders[group].ends)), ..request.clone() };
        members.len() > 2 && view(project, &again).is_some_and(|v| v.error.is_none() && v.changed == 0)
    };
    let row = connections.first();
    Some(NetOrderView {
        net_name: row.map(|c| c.net_name.clone()).unwrap_or_default(),
        numbers: row.map(|c| c.numbers.clone()).unwrap_or_default(),
        terminals,
        custom: order.sequence.is_some(),
        stored,
        stale: unapplied.map(|u| u.problem.clone()),
        confirmable,
        error,
        changed: then.difference(&now).count(),
        lost,
        connections,
    })
}

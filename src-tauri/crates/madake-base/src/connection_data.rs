//! 接続ごとのデータ (接続モデルの段階4): 長さと端末処理、端末処理のルール、端子に接続できる本数。
//!
//! 接続は保存せず図面から導くので ([`crate::connection`])、保存するのは接続の鍵と、図面に描けない内容だけ。
//! 鍵は接続の両端の端子で、端子はシンボルの id・シンボルのピン番号・シンボル内の接続点の番号・ポートの接点で
//! 表す。シンボルを移動・回転・名前変更・端子番号の振り直しをしても、配線を引き直しても分けても、鍵は変わらない。
//! 端子の組が接続でなくなったデータは図面に残し、検証が知らせ、[`Command::PruneConnectionData`] でだけ消す
//! (ほかの接続に当てることはしない)。
//!
//! 長さは「記録した値、無ければ配線1本まるごとの長さか、ケーブルの長さ」。配線1本まるごとの接続に長さを
//! 記録すると配線の長さも同じ値にし、配線の長さを編集すると記録も変える ([`Plan`])。計算と部品表は
//! [`with_connection_lengths`] の図面を読む。

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashSet};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::command::{Command, PatchOp};
use crate::connection::{connection_table, Conductor, ConnectionTable, WireData};
use crate::diagnostic::{Diagnostic, Severity};
use crate::{CoreError, Result};
use crate::model::{Entity, EntityId, LengthSource, Project, SheetId};
use crate::natural::natural_cmp;

/// 検証: 接続がないデータがある。
pub const CONN_DATA_ORPHANED: &str = "conn.data_orphaned";
/// 検証: 端子に、部品の端子に接続できる本数か線径を超える配線がある。
pub const CONN_TERMINAL_OVERFILLED: &str = "conn.terminal_overfilled";
/// 検証: 本数の登録がない端子に3本以上の配線がある (判定はしない)。
pub const CONN_TERMINAL_MANY_WIRES: &str = "conn.terminal_many_wires";

/// 部品の端子に接続できる本数・線径を持つシンボル属性 (部品DBの列から配置時に写す)。
pub const MAX_WIRES_ATTR: &str = "terminal_max_wires";
pub const MAX_SQ_ATTR: &str = "terminal_max_sq";

pub use crate::connection_content::{
    ConnectionData, ConnectionDataEntry, ConnectionKey, EndKind, EndRef, EndTreatment, TerminationRule, CONNECTION_DATA_FORMAT,
};

impl EndKind {
    pub fn label_ja(self) -> &'static str {
        match self {
            EndKind::None => "なし",
            EndKind::Ferrule => "棒端子",
            EndKind::TwinFerrule => "棒端子 (2線用)",
            EndKind::Ring => "丸形端子",
            EndKind::Fork => "Y形端子",
            EndKind::Pin => "ピン端子",
            EndKind::Other => "その他",
        }
    }
}

impl EndTreatment {
    /// 帳票に書く表記 (`棒端子 型番 8mm`)。
    pub fn text(&self) -> String {
        self.text_in(crate::lang::Lang::Ja)
    }

    /// [`Self::text`] の、言語を指定する版。型番は入力のまま。
    pub fn text_in(&self, lang: crate::lang::Lang) -> String {
        let en = match self.kind {
            EndKind::None => "None",
            EndKind::Ferrule => "Ferrule",
            EndKind::TwinFerrule => "Twin ferrule",
            EndKind::Ring => "Ring terminal",
            EndKind::Fork => "Fork terminal",
            EndKind::Pin => "Pin terminal",
            EndKind::Other => "Other",
        };
        let mut out = lang.pick(self.kind.label_ja(), en).to_string();
        if !self.part_no.trim().is_empty() {
            out.push(' ');
            out.push_str(self.part_no.trim());
        }
        if let Some(mm) = self.strip_mm {
            out.push_str(&format!(" {}mm", crate::reports::fmt_num(mm)));
        }
        out
    }
}

/// `set_connection_data` の1件。`data`が無ければ (または空なら) 消す。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct ConnectionDataChange {
    pub key: ConnectionKey,
    #[serde(default)]
    pub data: Option<ConnectionData>,
}

/// `set_connection_lengths` の1件。`length_m`が無ければ長さを消す。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct ConnectionLength {
    pub key: ConnectionKey,
    #[serde(default)]
    pub length_m: Option<f64>,
    #[serde(default)]
    pub source: LengthSource,
}

impl TerminationRule {
    fn matches(&self, sq: Option<f64>, kind: &str) -> bool {
        const EPS: f64 = crate::wire_parts::SQ_EPS;
        if !self.terminal_kind.is_empty() && self.terminal_kind != kind {
            return false;
        }
        if self.sq_min.is_none() && self.sq_max.is_none() {
            return true;
        }
        let Some(sq) = sq else { return false };
        self.sq_min.is_none_or(|min| sq >= min - EPS) && self.sq_max.is_none_or(|max| sq <= max + EPS)
    }
}

fn invalid(message: &str) -> CoreError {
    CoreError::InvalidCommand(message.to_string())
}

fn positive(value: Option<f64>, what: &str) -> Result<()> {
    match value {
        Some(v) if !(v.is_finite() && v > 0.0) => Err(invalid(&format!("{what}は0より大きい数値を指定してください: {v}"))),
        _ => Ok(()),
    }
}

fn check_treatment(t: &EndTreatment) -> Result<()> {
    positive(t.strip_mm, "ストリップ長")
}

fn check_data(data: &ConnectionData) -> Result<()> {
    positive(data.length_m, "長さ")?;
    data.a_end.iter().chain(&data.b_end).try_for_each(check_treatment)
}

/// 鍵の両端を順に並べる。入れ替えたときは端の処理も入れ替える。
fn normalized(key: &ConnectionKey, data: Option<ConnectionData>) -> (ConnectionKey, Option<ConnectionData>) {
    if key.a <= key.b {
        return (key.clone(), data);
    }
    let data = data.map(|mut d| {
        std::mem::swap(&mut d.a_end, &mut d.b_end);
        d
    });
    (ConnectionKey { a: key.b.clone(), b: key.a.clone() }, data)
}

/// 読み込んだ図面の並びを、鍵の順にそろえる。
pub(crate) fn normalize(project: &mut Project) {
    let mut entries: BTreeMap<ConnectionKey, ConnectionData> = BTreeMap::new();
    for entry in std::mem::take(&mut project.connection_data) {
        let (key, data) = normalized(&entry.key, Some(entry.data));
        entries.entry(key).or_insert_with(|| data.unwrap_or_default());
    }
    project.connection_data = entries.into_iter().map(|(key, data)| ConnectionDataEntry { key, data }).collect();
}

fn position(project: &Project, key: &ConnectionKey) -> std::result::Result<usize, usize> {
    project.connection_data.binary_search_by(|e| e.key.cmp(key))
}

/// 鍵の記録の内容。
pub(crate) fn get<'a>(project: &'a Project, key: &ConnectionKey) -> Option<&'a ConnectionData> {
    position(project, key).ok().map(|i| &project.connection_data[i].data)
}

/// 1件を書き換え、前の内容を返す (変わらなければNone)。
pub(crate) fn put(project: &mut Project, key: &ConnectionKey, data: Option<ConnectionData>) -> Option<ConnectionDataChange> {
    let data = data.filter(|d| !d.is_empty());
    let previous = match (position(project, key), data) {
        (Ok(i), Some(data)) => {
            if project.connection_data[i].data == data {
                return None;
            }
            Some(std::mem::replace(&mut project.connection_data[i].data, data))
        }
        (Ok(i), None) => Some(project.connection_data.remove(i).data),
        (Err(i), Some(data)) => {
            project.connection_data.insert(i, ConnectionDataEntry { key: key.clone(), data });
            None
        }
        (Err(_), None) => return None,
    };
    Some(ConnectionDataChange { key: key.clone(), data: previous })
}

pub(crate) fn restore_command(mut previous: Vec<ConnectionDataChange>) -> Vec<Command> {
    if previous.is_empty() {
        return Vec::new();
    }
    // 同じ鍵が2回あっても最初の値へ戻るよう、変えたのと逆の順に戻す
    previous.reverse();
    vec![Command::SetConnectionData { entries: previous, skip_missing: false }]
}

pub(crate) fn ops(project: &Project, changed: bool) -> Vec<PatchOp> {
    match changed {
        true => vec![PatchOp::ConnectionDataReplaced { entries: project.connection_data.clone() }],
        false => Vec::new(),
    }
}

/// 鍵が接続の表のどの接続か。
fn connection_of(table: &ConnectionTable, key: &ConnectionKey) -> Option<usize> {
    table.connections.iter().position(|c| {
        takes_data(c.conductor) && {
            let has = |end: usize, r: &EndRef| table.ends[c.ends[end]].refs.contains(r);
            (has(0, &key.a) && has(1, &key.b)) || (has(0, &key.b) && has(1, &key.a))
        }
    })
}

/// 書き込む鍵を、その接続に当たっている記録の鍵にそろえる。同じ端子を2つのシンボルが描いていると、1つの接続を
/// 違う鍵で指せるので、そろえないと新しい記録が前の記録に隠れる。向きが逆なら2つ目の値がtrue。
fn recorded_key(project: &Project, table: &ConnectionTable, connection: usize, key: &ConnectionKey) -> Option<(ConnectionKey, bool)> {
    let (entry, swapped) = assign(project, table).swap_remove(connection)?;
    if entry.key == *key {
        return None;
    }
    let from = &table.ends[table.connections[connection].ends[0]].refs;
    Some((entry.key.clone(), from.contains(&key.a) == swapped))
}

/// 長さや端末処理を持てる導体 (渡り・重ねた端子・コネクタのかみ合わせには電線が無い)。
fn takes_data(conductor: Conductor) -> bool {
    matches!(conductor, Conductor::Wire | Conductor::Core)
}

/// 接続ごとの、記録した内容 (添字は[`ConnectionTable::connections`]) と、From側が鍵の`b`かどうか。
pub(crate) fn assign<'a>(project: &'a Project, table: &ConnectionTable) -> Vec<Option<(&'a ConnectionDataEntry, bool)>> {
    let mut out = vec![None; table.connections.len()];
    if project.connection_data.is_empty() {
        return out;
    }
    let mut taken: HashSet<&ConnectionKey> = HashSet::new();
    for (i, c) in table.connections.iter().enumerate().filter(|(_, c)| takes_data(c.conductor)) {
        let [from, to] = c.ends.map(|e| &table.ends[e].refs);
        let found = from.iter().flat_map(|f| to.iter().map(move |t| (f, t))).find_map(|(f, t)| {
            let swapped = f > t;
            let key = if swapped { ConnectionKey { a: t.clone(), b: f.clone() } } else { ConnectionKey { a: f.clone(), b: t.clone() } };
            let entry = &project.connection_data[position(project, &key).ok()?];
            (!taken.contains(&entry.key)).then_some((entry, swapped))
        });
        if let Some((entry, _)) = found {
            taken.insert(&entry.key);
        }
        out[i] = found;
    }
    out
}

/// 知らせる接続のないデータ。自動の線番だけの記録は、次の採番で消えるので挙げない。
fn orphan_entries<'a>(project: &'a Project, table: &ConnectionTable) -> Vec<&'a ConnectionDataEntry> {
    let auto = |e: &&ConnectionDataEntry| {
        let only = ConnectionData { number: None, ..e.data.clone() }.is_empty();
        only && e.data.number.is_some_and(|id| project.wire_numbers.get(&id).is_none_or(|n| n.state == crate::wire_number::WireNumberState::Auto))
    };
    all_orphans(project, table).into_iter().filter(|e| !auto(e)).collect()
}

/// どの接続にも当たらないデータ。
pub(crate) fn all_orphans<'a>(project: &'a Project, table: &ConnectionTable) -> Vec<&'a ConnectionDataEntry> {
    if project.connection_data.is_empty() {
        return Vec::new();
    }
    let used: HashSet<&ConnectionKey> = assign(project, table).into_iter().flatten().map(|(e, _)| &e.key).collect();
    project.connection_data.iter().filter(|e| !used.contains(&e.key)).collect()
}

/// 内容 (長さ、端末処理、備考、線番) を記録した接続1件。
#[derive(Debug, Clone, PartialEq)]
pub struct RecordedConnection {
    pub from: String,
    pub to: String,
    /// 道にある配線 (シート, 配線)。
    pub wires: Vec<(SheetId, EntityId)>,
}

/// 記録した内容が当たっている接続。配線の作り直しで接続の組み合わせが変わり、記録が
/// どの接続にも当たらなくなるかを、作り直す前と後のこの表を比べて調べる。
pub fn recorded(project: &Project) -> BTreeMap<ConnectionKey, RecordedConnection> {
    if project.connection_data.is_empty() {
        return BTreeMap::new();
    }
    let table = connection_table(project);
    let entries = assign(project, &table);
    let connections = table.connections.iter().zip(entries);
    connections
        .filter_map(|(c, entry)| {
            let [from, to] = c.ends.map(|e| table.ends[e].text.clone());
            Some((entry?.0.key.clone(), RecordedConnection { from, to, wires: c.data.wires.clone() }))
        })
        .collect()
}

/// [`Command::SetConnectionData`]。`restoring`なら接続があるかを調べない。
pub(crate) fn set(
    project: &mut Project,
    changes: &[ConnectionDataChange],
    skip_missing: bool,
    restoring: bool,
) -> Result<(Vec<PatchOp>, Vec<Command>)> {
    write(project, changes, skip_missing, restoring, &[])
}

/// [`set`]の中身。`emptied`の接続は、記録が無くても配線の長さを削除する。
fn write(
    project: &mut Project,
    changes: &[ConnectionDataChange],
    skip_missing: bool,
    restoring: bool,
    emptied: &[ConnectionKey],
) -> Result<(Vec<PatchOp>, Vec<Command>)> {
    let mut table = None;
    let mut plan: Vec<(ConnectionKey, Option<ConnectionData>, Option<usize>, bool)> = Vec::new();
    for change in changes {
        let (mut key, mut data) = normalized(&change.key, change.data.clone());
        // 線番は線番のコマンドだけが書き換える
        if let Some(d) = data.as_mut().filter(|_| !restoring) {
            d.number = None;
        }
        let mut data = data.filter(|d| !d.is_empty());
        let mut connection = None;
        if let Some(data) = data.as_ref().filter(|_| !restoring) {
            check_data(data)?;
            let table = table.get_or_insert_with(|| connection_table(project));
            connection = connection_of(table, &key);
            if connection.is_none() {
                if skip_missing {
                    continue;
                }
                return Err(invalid("この2つの端子は接続されていません"));
            }
        }
        // 記録がない鍵の削除は、同じ接続に当たっている記録を削除する
        if !restoring && data.is_none() && !project.connection_data.is_empty() && position(project, &key).is_err() {
            let table = table.get_or_insert_with(|| connection_table(project));
            connection = connection_of(table, &key);
        }
        if let Some((other, flipped)) =
            connection.zip(table.as_ref()).and_then(|(i, table)| recorded_key(project, table, i, &key))
        {
            key = other;
            if let Some(d) = data.as_mut().filter(|_| flipped) {
                std::mem::swap(&mut d.a_end, &mut d.b_end);
            }
        }
        // 記録した長さを削除する接続は、配線に持たせた長さも削除する
        let recorded = || position(project, &key).is_ok_and(|i| project.connection_data[i].data.length_m.is_some());
        let clear = !restoring && data.as_ref().is_none_or(|d| d.length_m.is_none()) && (emptied.contains(&key) || recorded());
        if clear && connection.is_none() {
            let table = table.get_or_insert_with(|| connection_table(project));
            connection = connection_of(table, &key);
        }
        plan.push((key, data, connection, clear));
    }
    let mut previous = Vec::new();
    let mut wires: BTreeMap<SheetId, Vec<crate::command::WireLength>> = BTreeMap::new();
    for (key, data, connection, clear) in plan {
        // 配線1本まるごとの接続は、記録した長さを配線にも持たせる
        if let Some((sheet, wire)) = connection.zip(table.as_ref()).and_then(|(i, t)| t.connections[i].data.whole_wire) {
            let length = data.as_ref().and_then(|d| Some((d.length_m?, d.length_source)));
            // 記録と違う長さが配線にあれば、記録とは別に入力した値なので消さない
            let same = || {
                let recorded = position(project, &key).ok().and_then(|i| project.connection_data[i].data.length_m);
                matches!(project.sheet(sheet).and_then(|s| s.entities.get(&wire)), Some(Entity::Wire(w)) if w.length_m == recorded)
            };
            if length.is_some() || (clear && (emptied.contains(&key) || same())) {
                wires.entry(sheet).or_default().push(crate::command::WireLength {
                    wire_id: wire,
                    length_m: length.map(|l| l.0),
                    source: length.map(|l| l.1).unwrap_or(LengthSource::Manual),
                });
            }
        }
        let held = position(project, &key).ok().and_then(|i| project.connection_data[i].data.number);
        let data = match held.filter(|_| !restoring) {
            Some(number) => Some(ConnectionData { number: Some(number), ..data.unwrap_or_default() }),
            None => data,
        };
        previous.extend(put(project, &key, data));
    }
    let mut patch = ops(project, !previous.is_empty());
    let mut inverse = restore_command(previous);
    for (sheet_id, lengths) in wires {
        let (more, back) = write_wires(project, sheet_id, &lengths);
        patch.extend(more);
        inverse.extend(back);
    }
    Ok((patch, inverse))
}

/// 配線の長さを書き、差分と戻すコマンドを返す。
pub(crate) fn write_wires(project: &mut Project, sheet_id: SheetId, lengths: &[crate::command::WireLength]) -> (Vec<PatchOp>, Vec<Command>) {
    let Some(sheet) = project.sheet_mut(sheet_id) else { return Default::default() };
    let (mut patch, mut old) = (Vec::new(), Vec::new());
    for l in lengths {
        let Some(Entity::Wire(w)) = sheet.entities.get_mut(&l.wire_id) else { continue };
        if w.length_m == l.length_m && w.length_source == l.source {
            continue;
        }
        old.push(crate::command::WireLength { wire_id: l.wire_id, length_m: w.length_m, source: w.length_source });
        (w.length_m, w.length_source) = (l.length_m, l.source);
        patch.push(PatchOp::EntityUpserted { sheet_id, entity: Entity::Wire(w.clone()) });
    }
    old.reverse();
    let inverse = match old.is_empty() {
        true => Vec::new(),
        false => vec![Command::SetWireLengths { sheet_id, lengths: old }],
    };
    (patch, inverse)
}

/// [`Command::SetConnectionLengths`]。長さと出所だけを変え、端末処理とメモは残す。
pub(crate) fn set_lengths(project: &mut Project, lengths: &[ConnectionLength], restoring: bool) -> Result<(Vec<PatchOp>, Vec<Command>)> {
    let mut table = None;
    let changes: Vec<ConnectionDataChange> = lengths
        .iter()
        .map(|l| {
            let (mut key, _) = normalized(&l.key, None);
            if !restoring && !project.connection_data.is_empty() {
                let table = table.get_or_insert_with(|| connection_table(project));
                let recorded = connection_of(table, &key).and_then(|i| recorded_key(project, table, i, &key));
                key = recorded.map_or(key, |r| r.0);
            }
            let mut data = position(project, &key).map(|i| project.connection_data[i].data.clone()).unwrap_or_default();
            data.length_m = l.length_m;
            data.length_source = if l.length_m.is_some() { l.source } else { LengthSource::Manual };
            ConnectionDataChange { key, data: Some(data) }
        })
        .collect();
    let emptied: Vec<ConnectionKey> = changes
        .iter()
        .filter(|c| c.data.as_ref().is_some_and(|d| d.length_m.is_none()))
        .map(|c| c.key.clone())
        .collect();
    write(project, &changes, false, restoring, &emptied)
}

/// [`Command::PruneConnectionData`]。
pub(crate) fn prune(project: &mut Project) -> (Vec<PatchOp>, Vec<Command>) {
    let table = connection_table(project);
    let keys: Vec<ConnectionKey> = all_orphans(project, &table).into_iter().map(|e| e.key.clone()).collect();
    let previous: Vec<_> = keys.iter().filter_map(|key| put(project, key, None)).collect();
    (ops(project, !previous.is_empty()), restore_command(previous))
}

/// [`Command::SetTerminationRules`]。
pub(crate) fn set_rules(project: &mut Project, rules: &[TerminationRule], restoring: bool) -> Result<(Vec<PatchOp>, Vec<Command>)> {
    if !restoring {
        for rule in rules {
            check_treatment(&rule.treatment)?;
            for sq in rule.sq_min.iter().chain(&rule.sq_max) {
                if !(sq.is_finite() && *sq >= 0.0) {
                    return Err(invalid("線径の範囲は0以上の数値を指定してください"));
                }
            }
            if rule.sq_min.zip(rule.sq_max).is_some_and(|(min, max)| min > max) {
                return Err(invalid("線径の下限が上限を超えています"));
            }
        }
    }
    if project.termination_rules == rules {
        return Ok(Default::default());
    }
    let old = std::mem::replace(&mut project.termination_rules, rules.to_vec());
    Ok((
        vec![PatchOp::TerminationRulesReplaced { rules: project.termination_rules.clone() }],
        vec![Command::SetTerminationRules { rules: old }],
    ))
}

/// シートの複製で、両端が複製元にある接続の内容を複製先の id で足す。戻すコマンドは足した分を消す。
/// 複製先で接続でない組 (複製元で接続がないデータや、ラベルでつながる順が変わった組) は足さない。
pub(crate) fn duplicate(project: &mut Project, ids: &BTreeMap<EntityId, EntityId>) -> (Vec<PatchOp>, Vec<Command>) {
    let copies: Vec<ConnectionDataEntry> = project
        .connection_data
        .iter()
        .filter_map(|e| {
            let end = |r: &EndRef| Some(EndRef { entity: *ids.get(&r.entity)?, ..r.clone() });
            let (key, data) = normalized(&ConnectionKey { a: end(&e.key.a)?, b: end(&e.key.b)? }, Some(e.data.clone()));
            // 線番は複写しない (配線の線番と同じ)
            let data = ConnectionData { number: None, ..data.unwrap_or_default() };
            (!data.is_empty()).then_some(ConnectionDataEntry { key, data })
        })
        .collect();
    if copies.is_empty() {
        return Default::default();
    }
    let table = connection_table(project);
    let previous: Vec<_> = copies
        .into_iter()
        .filter(|e| connection_of(&table, &e.key).is_some())
        .filter_map(|e| put(project, &e.key, Some(e.data)))
        .collect();
    (ops(project, !previous.is_empty()), restore_command(previous))
}

/// 端子台の段数を変えたシンボルの、端子を指す鍵のピン番号を`rename`で付け替える。
pub(crate) fn rename_pins(project: &mut Project, entity: EntityId, rename: &BTreeMap<String, String>) -> (Vec<PatchOp>, Vec<Command>) {
    let map = rename.iter().map(|(old, new)| (old.clone(), (entity, new.clone()))).collect();
    move_pins(project, entity, &map)
}

/// `entity`のピンを指すデータを、対応表の先のシンボルとピン番号へ付け替える。
pub(crate) fn move_pins(
    project: &mut Project,
    entity: EntityId,
    map: &BTreeMap<String, (EntityId, String)>,
) -> (Vec<PatchOp>, Vec<Command>) {
    let renamed = |r: &EndRef| match map.get(&r.pin).filter(|_| r.entity == entity) {
        Some((entity, pin)) => EndRef { entity: *entity, pin: pin.clone(), ..r.clone() },
        None => r.clone(),
    };
    let moved: Vec<(ConnectionDataEntry, ConnectionKey)> = project
        .connection_data
        .iter()
        .map(|e| (e.clone(), ConnectionKey { a: renamed(&e.key.a), b: renamed(&e.key.b) }))
        .filter(|(e, key)| e.key != *key)
        .collect();
    let mut previous: Vec<ConnectionDataChange> = moved.iter().filter_map(|(e, _)| put(project, &e.key, None)).collect();
    for (e, key) in moved {
        let (key, data) = normalized(&key, Some(e.data));
        previous.extend(put(project, &key, data));
    }
    (ops(project, !previous.is_empty()), restore_command(previous))
}

/// 配線の長さを直接変える編集が、接続に記録した長さを一緒に変えるための、編集前の控え。
#[derive(Default)]
pub(crate) struct Plan {
    /// (シート, 配線, 編集前の長さと出所, 接続の鍵)
    watched: Vec<(SheetId, EntityId, (Option<f64>, LengthSource), ConnectionKey)>,
    /// 配線の形も変える編集か。編集のあとも同じ接続の配線かを確かめる。
    reshaped: bool,
}

impl Plan {
    /// `cmd`が長さを変える配線のうち、長さを記録した接続の道がその配線1本だけのもの。
    pub(crate) fn before(project: &Project, cmd: &Command) -> Self {
        if project.connection_data.iter().all(|e| e.data.length_m.is_none()) {
            return Self::default();
        }
        let now = |sheet: SheetId, id: EntityId| match project.sheet(sheet)?.entities.get(&id)? {
            Entity::Wire(w) => Some((w.length_m, w.length_source)),
            _ => None,
        };
        let changed: Vec<(SheetId, EntityId)> = match cmd {
            Command::SetWireLengths { sheet_id, lengths } => lengths
                .iter()
                .filter(|l| now(*sheet_id, l.wire_id).is_some_and(|old| old != (l.length_m, l.source)))
                .map(|l| (*sheet_id, l.wire_id))
                .collect(),
            Command::UpdateEntity { sheet_id, entity: Entity::Wire(w) }
                if now(*sheet_id, w.id).is_some_and(|old| old != (w.length_m, w.length_source)) =>
            {
                vec![(*sheet_id, w.id)]
            }
            _ => Vec::new(),
        };
        if changed.is_empty() {
            return Self::default();
        }
        let table = connection_table(project);
        let data = assign(project, &table);
        let watched = changed
            .into_iter()
            .filter_map(|(sheet, wire)| {
                let entry = table.connections.iter().zip(&data).find_map(|(c, d)| {
                    let (entry, _) = (*d)?;
                    (c.data.whole_wire == Some((sheet, wire)) && entry.data.length_m.is_some()).then_some(entry)
                })?;
                Some((sheet, wire, now(sheet, wire)?, entry.key.clone()))
            })
            .collect();
        let reshaped = matches!(cmd, Command::UpdateEntity { sheet_id, entity: Entity::Wire(new) }
            if matches!(project.sheet(*sheet_id).and_then(|s| s.entities.get(&new.id)), Some(Entity::Wire(w)) if w.points != new.points));
        Self { watched, reshaped }
    }

    /// 編集のあとの配線の長さを、接続の記録にも入れる。
    pub(crate) fn after(self, project: &mut Project, patch: &mut Vec<PatchOp>, inverse: &mut Vec<Command>) {
        let mut previous = Vec::new();
        let table = (self.reshaped && !self.watched.is_empty()).then(|| connection_table(project));
        for (sheet, wire, old, key) in self.watched {
            let still = |t: &ConnectionTable| {
                connection_of(t, &key).is_some_and(|i| t.connections[i].data.whole_wire == Some((sheet, wire)))
            };
            // 別の端子へ移した配線の長さは、元の接続の記録に入れない
            if table.as_ref().is_some_and(|t| !still(t)) {
                continue;
            }
            let Some(Entity::Wire(w)) = project.sheet(sheet).and_then(|s| s.entities.get(&wire)) else { continue };
            let new = (w.length_m, w.length_source);
            let Ok(i) = position(project, &key) else { continue };
            if new == old {
                continue;
            }
            let mut data = project.connection_data[i].data.clone();
            (data.length_m, data.length_source) = new;
            previous.extend(put(project, &key, Some(data)));
        }
        if previous.is_empty() {
            return;
        }
        patch.extend(ops(project, true));
        inverse.splice(0..0, restore_command(previous));
    }
}

/// 端の処理と、その出どころ。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ProposedEnd {
    pub treatment: EndTreatment,
    /// `stored` (この接続に記録した) か `rule` (ルールの提案)。
    pub source: String,
}

/// 接続1件 (Link API・MCP・CLI・画面に返す形)。
#[derive(Debug, Clone, Serialize)]
pub struct ConnectionInfo {
    pub key: ConnectionKey,
    pub from: String,
    pub to: String,
    pub from_reference: String,
    pub to_reference: String,
    /// 鍵の`a`がTo側 (画面とAPIは、書くときにこの順で`a_end`/`b_end`を選ぶ)。
    pub swapped: bool,
    /// 電気的なまとまりの番号 (この一覧の中だけで使う)。
    pub net: usize,
    pub net_name: String,
    pub numbers: Vec<String>,
    /// `wire` / `core` / `jumper` / `direct` / `internal`
    pub conductor: &'static str,
    pub colors: Vec<String>,
    pub sqs: Vec<f64>,
    pub cores: Vec<String>,
    pub length_m: Option<f64>,
    /// 長さの出所: `manual` / `freecad` / `cable`
    pub length_source: Option<String>,
    pub from_end: Option<ProposedEnd>,
    pub to_end: Option<ProposedEnd>,
    /// この接続に記録した内容 (鍵の`a`と`b`の順)。
    pub data: ConnectionData,
    /// 道にある配線 (シート, 配線)。
    pub wires: Vec<(SheetId, EntityId)>,
    pub sheet_id: Option<SheetId>,
}

/// 接続がないデータ1件。
#[derive(Debug, Clone, Serialize)]
pub struct OrphanInfo {
    pub key: ConnectionKey,
    pub from: String,
    pub to: String,
    pub data: ConnectionData,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct ConnectionListing {
    pub connections: Vec<ConnectionInfo>,
    pub orphans: Vec<OrphanInfo>,
    /// 図面に書く長さが、配線の`length_m`と違う配線 (画面の配線注記と凡例が使う)。
    pub printed_lengths: Vec<PrintedLength>,
}

/// 配線1本の、図面に書く長さ。`null`なら書かない (同じ接続のほかの配線に書く)。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PrintedLength {
    pub sheet_id: SheetId,
    pub wire_id: EntityId,
    pub length_m: Option<f64>,
}

/// 端子台の端子の種類 (部品DBから写した属性)。
fn terminal_kind(project: &Project, entity: EntityId) -> &str {
    project
        .sheets
        .iter()
        .find_map(|s| match s.entities.get(&entity) {
            Some(Entity::Symbol(s)) => s.attrs.get("terminal_kind"),
            _ => None,
        })
        .map(String::as_str)
        .unwrap_or_default()
}

/// 接続`i`の、From側とTo側の端の処理 (記録、無ければルールの提案)。
fn treatments(
    project: &Project,
    table: &ConnectionTable,
    i: usize,
    stored: Option<(&ConnectionDataEntry, bool)>,
) -> [Option<ProposedEnd>; 2] {
    let c = &table.connections[i];
    if !takes_data(c.conductor) {
        return [None, None];
    }
    [0, 1].map(|side| {
        let of_a = |swapped: bool| (side == 0) != swapped;
        let recorded = stored.and_then(|(e, swapped)| if of_a(swapped) { e.data.a_end.clone() } else { e.data.b_end.clone() });
        if let Some(treatment) = recorded {
            return Some(ProposedEnd { treatment, source: "stored".into() });
        }
        let treatment = ruled_treatment(project, table, &c.data, c.ends[side])?.clone();
        Some(ProposedEnd { treatment, source: "rule".into() })
    })
}

/// 電線の仕様`data`の、端点`end`の端末処理 (ルールの提案)。
fn ruled_treatment<'a>(project: &'a Project, table: &ConnectionTable, data: &WireData, end: usize) -> Option<&'a EndTreatment> {
    // 線径が食い違う接続は、ルールを決められない
    let sq = match data.sqs.as_slice() {
        [sq] => Some(*sq),
        _ => None,
    };
    let kind = terminal_kind(project, table.ends[end].entity);
    project.termination_rules.iter().find(|r| r.matches(sq, kind)).map(|r| &r.treatment)
}

/// 接続の記録を持たない電線 (同じ端子間の2本目の配線など) の端末処理の表記。
pub(crate) fn ruled_treatment_text(project: &Project, table: &ConnectionTable, data: &WireData, end: usize) -> String {
    ruled_treatment(project, table, data, end).map(|t| t.text_in(project.lang)).unwrap_or_default()
}

/// 電線リストの端末処理の表記 (From, To)。接続ごと。1つも無ければ空の一覧。
pub(crate) fn treatment_texts(project: &Project, table: &ConnectionTable) -> Vec<[String; 2]> {
    if project.termination_rules.is_empty()
        && project.connection_data.iter().all(|e| e.data.a_end.is_none() && e.data.b_end.is_none())
    {
        return Vec::new();
    }
    let data = assign(project, table);
    let out: Vec<[String; 2]> = data
        .into_iter()
        .enumerate()
        .map(|(i, d)| treatments(project, table, i, d).map(|e| e.map(|e| e.treatment.text_in(project.lang)).unwrap_or_default()))
        .collect();
    match out.iter().all(|t| t[0].is_empty() && t[1].is_empty()) {
        true => Vec::new(),
        false => out,
    }
}

/// 記録した長さを接続の表に入れる。
pub(crate) fn apply_lengths(project: &Project, table: &mut ConnectionTable) {
    if project.connection_data.iter().all(|e| e.data.length_m.is_none()) {
        return;
    }
    let lengths: Vec<Option<f64>> = assign(project, table).into_iter().map(|d| d.and_then(|d| d.0.data.length_m)).collect();
    for (c, length) in table.connections.iter_mut().zip(lengths) {
        if length.is_some() {
            c.data.length_m = length;
        }
    }
}

/// 1つの接続の長さを、その配線にどう持たせるか。
#[derive(Clone, Copy, PartialEq)]
enum Share {
    /// 描いた長さの割合で分ける (計算と部品表)。
    ByDrawnLength,
    /// 一番長い配線がまとめて持ち、ほかの配線は長さを持たない (図面の注記と凡例。電線1本の長さを1回だけ書く)。
    Longest,
}

/// 接続に記録した長さを使うと、配線の長さがどうなるか (変わる配線だけ)。
///
/// 配線は最初にそこを通る接続のもの。道の配線が全部ほかの接続のものなら (1本の配線が端子を通り抜けるなど)、
/// その配線へ長さを足す。長さの記録がない接続も通っている配線に、配線全体の長さが入力してあれば変えない。
/// 区間ケーブルの芯の長さはケーブルが持つので、分岐の配線には入れない。
fn wire_lengths(project: &Project, share: Share) -> BTreeMap<(SheetId, EntityId), (Option<f64>, LengthSource)> {
    if project.connection_data.iter().all(|e| e.data.length_m.is_none()) {
        return BTreeMap::new();
    }
    let table = connection_table(project);
    let data = assign(project, &table);
    let wire_of = |(sheet, id): &(SheetId, EntityId)| match project.sheet(*sheet).and_then(|s| s.entities.get(id)) {
        Some(Entity::Wire(w)) => Some(w),
        _ => None,
    };
    let drawn = |at: &(SheetId, EntityId)| {
        wire_of(at).map_or(0.0, |w| w.points.windows(2).map(|s| s[0].distance_to(&s[1])).sum::<f64>())
    };
    let breakouts: BTreeSet<EntityId> = project.sheets.iter().flat_map(crate::cable::breakout_wire_ids).collect();
    let mut claimed: BTreeSet<(SheetId, EntityId)> = BTreeSet::new();
    let mut unknown: BTreeSet<(SheetId, EntityId)> = BTreeSet::new();
    let mut lengths: BTreeMap<(SheetId, EntityId), (Option<f64>, LengthSource)> = BTreeMap::new();
    for (c, d) in table.connections.iter().zip(data) {
        let wires = || c.data.wires.iter().copied().filter(|w| !breakouts.contains(&w.1));
        let mut own: Vec<(SheetId, EntityId)> = wires().filter(|w| claimed.insert(*w)).collect();
        if own.is_empty() {
            own = wires().collect();
        }
        let Some((length, source)) = d.and_then(|(e, _)| Some((e.data.length_m?, e.data.length_source))) else {
            unknown.extend(own);
            continue;
        };
        let total: f64 = own.iter().map(drawn).sum();
        if total <= 0.0 {
            continue;
        }
        let longest = own.iter().copied().reduce(|a, b| if drawn(&b) > drawn(&a) { b } else { a });
        for wire in own {
            let part = match share {
                Share::ByDrawnLength => Some(length * drawn(&wire) / total),
                Share::Longest => (Some(wire) == longest).then_some(length),
            };
            let slot = lengths.entry(wire).or_insert((None, source));
            if let Some(part) = part {
                *slot = (Some(slot.0.unwrap_or(0.0) + part), source);
            }
        }
    }
    lengths.retain(|at, (length, _)| {
        wire_of(at).is_some_and(|w| w.length_m != *length && !(w.length_m.is_some() && unknown.contains(at)))
    });
    lengths
}

fn put_lengths(sheet: &mut crate::model::Sheet, lengths: &BTreeMap<(SheetId, EntityId), (Option<f64>, LengthSource)>) {
    let id = sheet.id;
    for ((_, wire), value) in lengths.iter().filter(|((sheet, _), _)| *sheet == id) {
        if let Some(Entity::Wire(w)) = sheet.entities.get_mut(wire) {
            (w.length_m, w.length_source) = *value;
        }
    }
}

/// 計算と部品表が読む図面: 接続に記録した長さを、その接続の配線に持たせる。2本以上の配線の接続は描いた
/// 長さの割合で分ける。記録が無ければ元の図面のまま。
pub fn with_connection_lengths(project: &Project) -> Cow<'_, Project> {
    let lengths = wire_lengths(project, Share::ByDrawnLength);
    if lengths.is_empty() {
        return Cow::Borrowed(project);
    }
    let mut out = project.clone();
    for sheet in &mut out.sheets {
        put_lengths(sheet, &lengths);
    }
    Cow::Owned(out)
}

/// 図面に書く長さ (配線注記と電線品番の凡例) を、電線リストと同じ記録した長さにしたシート。
pub fn printed_lengths<'a>(project: &Project, mut sheet: Cow<'a, crate::model::Sheet>) -> Cow<'a, crate::model::Sheet> {
    let lengths = wire_lengths(project, Share::Longest);
    if lengths.keys().any(|(id, _)| *id == sheet.id) {
        put_lengths(sheet.to_mut(), &lengths);
    }
    sheet
}

/// 接続の一覧を絞り込む条件 (Link API・MCP・CLI)。指定した条件の全部に合う接続を返す。
#[derive(Debug, Clone, Default, serde::Deserialize, schemars::JsonSchema)]
pub struct ConnectionFilter {
    /// 機器の参照記号 (どちらかの端)。
    pub device: Option<String>,
    /// 端子台の参照記号 (どちらかの端)。
    pub strip: Option<String>,
    /// ケーブルの参照記号 (芯を通る接続)。
    pub cable: Option<String>,
    /// ネット名か線番。
    pub net: Option<String>,
}

impl ConnectionFilter {
    fn matches(&self, c: &ConnectionInfo) -> bool {
        let at = |tag: &Option<String>| tag.as_ref().is_none_or(|t| c.from_reference == *t || c.to_reference == *t);
        at(&self.device)
            && at(&self.strip)
            && self.cable.as_ref().is_none_or(|w| c.cores.iter().any(|core| core.split_once('/').is_some_and(|(r, _)| r == w)))
            && self.net.as_ref().is_none_or(|n| c.net_name == *n || c.numbers.iter().any(|x| x == n))
    }
}

/// 条件に合う接続の一覧。接続がないデータは絞り込まない。
pub fn filtered(project: &Project, filter: &ConnectionFilter) -> ConnectionListing {
    let mut out = listing(project);
    out.connections.retain(|c| filter.matches(c));
    out
}

/// 図面の接続と、接続がないデータの一覧。
pub fn listing(project: &Project) -> ConnectionListing {
    let table = connection_table(project);
    let connections = infos(project, &table);
    // 接続は表の順 (読み順、接続順を指定したネットはその順)。保存データは内部のidの順なので並べ直す。
    // 表記が同じ (参照記号が空か重複の) 端子は、シートと位置の順
    let mut entries = orphan_entries(project, &table);
    entries.sort_by_cached_key(|e| [end_place(project, &e.key.a), end_place(project, &e.key.b)]);
    let mut orphans: Vec<OrphanInfo> = entries
        .into_iter()
        .map(|e| OrphanInfo {
            key: e.key.clone(),
            from: end_name(project, &e.key.a),
            to: end_name(project, &e.key.b),
            data: e.data.clone(),
        })
        .collect();
    orphans.sort_by(|a, b| natural_cmp(&a.from, &b.from).then_with(|| natural_cmp(&a.to, &b.to)));
    let printed_lengths = wire_lengths(project, Share::Longest)
        .into_iter()
        .map(|((sheet_id, wire_id), (length_m, _))| PrintedLength { sheet_id, wire_id, length_m })
        .collect();
    ConnectionListing { connections, orphans, printed_lengths }
}

/// 接続の表の接続ごとの内容 (添字は[`ConnectionTable::connections`])。
pub(crate) fn infos(project: &Project, table: &ConnectionTable) -> Vec<ConnectionInfo> {
    let data = assign(project, table);
    table
        .connections
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let stored = data[i];
            let ends = c.ends.map(|e| &table.ends[e]);
            let swapped = stored.map(|s| s.1).unwrap_or_else(|| ends[0].refs.first() > ends[1].refs.first());
            let key = stored.map(|s| s.0.key.clone()).unwrap_or_else(|| {
                let [a, b] = ends.map(|e| e.refs[0].clone());
                normalized(&ConnectionKey { a, b }, None).0
            });
            let [from_end, to_end] = treatments(project, table, i, stored);
            let length_source = c.data.length_m.map(|_| {
                let recorded = stored.filter(|s| s.0.data.length_m.is_some()).map(|s| s.0.data.length_source);
                let wire = c.data.whole_wire.and_then(|(sheet, id)| match project.sheet(sheet)?.entities.get(&id)? {
                    Entity::Wire(w) => Some(w.length_source),
                    _ => None,
                });
                match recorded.or(wire) {
                    Some(LengthSource::Freecad) => "freecad",
                    Some(LengthSource::Manual) => "manual",
                    None => "cable",
                }
                .to_string()
            });
            ConnectionInfo {
                key,
                from: ends[0].text.clone(),
                to: ends[1].text.clone(),
                from_reference: ends[0].reference.clone(),
                to_reference: ends[1].reference.clone(),
                swapped,
                net: table.net_of(c.ends[0]),
                net_name: c.data.net_name.clone(),
                numbers: c.data.numbers.clone(),
                conductor: match c.conductor {
                    Conductor::Wire => "wire",
                    Conductor::Core => "core",
                    Conductor::Jumper => "jumper",
                    Conductor::Direct => "direct",
                    Conductor::Internal => "internal",
                },
                colors: c.data.colors.clone(),
                sqs: c.data.sqs.clone(),
                cores: c.data.cores.clone(),
                length_m: c.data.length_m,
                length_source,
                from_end,
                to_end,
                data: stored.map(|s| s.0.data.clone()).unwrap_or_default(),
                wires: c.data.wires.clone(),
                sheet_id: table.sheets.get(c.data.sheet).copied(),
            }
        })
        .collect()
}

/// 端子の表記。シンボルが削除されていれば空。
/// 端子の場所: シート、位置 (上から、左から。1/1000mm)、ピン、接続点、接点。シンボルが無ければ後ろ。
type EndPlace<'a> = (usize, i64, i64, &'a str, Option<u8>, Option<&'a str>);

fn end_place<'a>(project: &Project, end: &'a EndRef) -> EndPlace<'a> {
    let at = project.sheets.iter().enumerate().find_map(|(i, s)| match s.entities.get(&end.entity) {
        Some(Entity::Symbol(s)) => Some((i, (s.at.y * 1000.0).round() as i64, (s.at.x * 1000.0).round() as i64)),
        _ => None,
    });
    let (sheet, y, x) = at.unwrap_or((usize::MAX, 0, 0));
    (sheet, y, x, &end.pin, end.side, end.contact.as_deref())
}

fn end_name(project: &Project, end: &EndRef) -> String {
    project
        .sheets
        .iter()
        .find_map(|s| match s.entities.get(&end.entity) {
            Some(Entity::Symbol(s)) => Some(s),
            _ => None,
        })
        .map(|s| {
            let def = crate::symbol::resolve_symbol(&s.symbol_id);
            let label = crate::conn::PinLabels::of(&project.devices, s, def.as_ref()).display(&end.pin);
            crate::conn::end_text(&s.reference, &label, end.contact.as_deref())
        })
        .unwrap_or_default()
}

/// 端子に接続できる本数と線径の検証、接続がないデータの通知。
pub(crate) fn diagnostics(project: &Project, table: &ConnectionTable) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for (end, sqs) in table.conductors().into_iter().enumerate() {
        let e = &table.ends[end];
        let Some(sheet_id) = table.sheets.get(e.sheet).copied() else { continue };
        let attr = |key: &str| match project.sheet(sheet_id).and_then(|s| s.entities.get(&e.entity)) {
            Some(Entity::Symbol(s)) => s.attrs.get(key).and_then(|v| v.trim().parse::<f64>().ok()).filter(|v| *v > 0.0),
            _ => None,
        };
        let diag = |severity, code: &str, message| Diagnostic {
            severity,
            code: code.into(),
            message,
            sheet_id,
            entity_ids: vec![e.entity],
        };
        let max_wires = attr(MAX_WIRES_ATTR);
        let noun = if max_wires == Some(1.0) { "wire" } else { "wires" };
        match max_wires {
            Some(max) if sqs.len() as f64 > max => out.push(diag(
                Severity::Warning,
                CONN_TERMINAL_OVERFILLED,
                crate::t!("{} に接続できる電線は{}本ですが、{}本接続されています", "{} accepts {} {noun}, but {} wires are connected"; e.text, crate::reports::fmt_num(max), sqs.len()),
            )),
            None if sqs.len() > 2 => out.push(diag(
                Severity::Info,
                CONN_TERMINAL_MANY_WIRES,
                crate::t!("{} に電線が{}本接続されています。部品に接続できる本数がないため、判定していません", "{1} wires are connected to {0}. The part has no maximum wire count, so it is not judged"; e.text, sqs.len()),
            )),
            _ => {}
        }
        if let Some(max) = attr(MAX_SQ_ATTR) {
            let largest = sqs.iter().copied().fold(0.0, f64::max);
            if largest > max + crate::wire_parts::SQ_EPS {
                out.push(diag(
                    Severity::Warning,
                    CONN_TERMINAL_OVERFILLED,
                    crate::t!("{} に接続できる線径は{} sqまでですが、{} sqの電線が接続されています", "{} accepts wires up to {} sq, but a {} sq wire is connected"; e.text,
                        crate::reports::fmt_num(max),
                        crate::reports::fmt_num(largest)),
                ));
            }
        }
    }
    out.extend(crate::net_sequence::diagnostics(table));
    let orphans = orphan_entries(project, table).len();
    if let (true, Some(sheet_id)) = (orphans > 0, table.sheets.first()) {
        let items = crate::lang::counted(orphans, "item", "items");
        out.push(Diagnostic {
            severity: Severity::Warning,
            code: CONN_DATA_ORPHANED.into(),
            message: crate::t!("長さ、端末処理、線番のいずれかのデータが{orphans}件残っています", "Length, termination or wire number data without a connection is left over ({items})"),
            sheet_id: *sheet_id,
            entity_ids: Vec::new(),
        });
    }
    out
}

/// 端子の接続点の番号を入れた端子。
pub(crate) fn end_ref(entity: Uuid, pin: &str, side: Option<u8>, contact: Option<&str>) -> EndRef {
    EndRef { entity, pin: pin.to_string(), side, contact: contact.map(str::to_string) }
}

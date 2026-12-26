//! 線番の表 ([`Project::wire_numbers`]) の読み書き。表を変えるのはこのモジュールだけ。
//!
//! 配線の `net` / `net_fixed` は表の写しで、図面の読み手 (ネットリスト・帳票・出力) はこの写しを読む。
//! 写しを作るのは [`sync`]、写しの書き換え (追加・更新のコマンドや採番) を表へ反映するのは
//! [`reconcile`]、線番の無い配線が同じ図面のまとまりの線番を借りて帳票に出すのは [`shown`]。

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::command::{Command, PatchOp};
use crate::model::{Entity, EntityId, Project, Sheet, SheetId, Wire};
use crate::netlist::{extract_wire_nets_without_jumpers, join_sheets, sheet_netlist, wire_no_order};
use crate::symbol::{sheet_symbol_defs, SymbolDef};
use crate::wire_number::{
    WireNumberEntry, WireNumberFields, WireNumberId, WireNumberSlot, WireNumberState,
};

/// 配線の場所。
pub type WireKey = (SheetId, EntityId);

/// 配線に書いてある線番の文字 (前後の空白なし。空なら無し)。
fn text_of(w: &Wire) -> Option<&str> {
    w.net.as_deref().map(str::trim).filter(|n| !n.is_empty())
}

fn wire<'a>(project: &'a Project, key: WireKey) -> Option<&'a Wire> {
    match project.sheet(key.0)?.entities.get(&key.1)? {
        Entity::Wire(w) => Some(w),
        _ => None,
    }
}

fn wire_mut(project: &mut Project, key: WireKey) -> Option<&mut Wire> {
    match project.sheet_mut(key.0)?.entities.get_mut(&key.1)? {
        Entity::Wire(w) => Some(w),
        _ => None,
    }
}

fn all_wires(project: &Project) -> impl Iterator<Item = (WireKey, &Wire)> {
    project.sheets.iter().flat_map(|s| {
        s.entities.values().filter_map(move |e| match e {
            Entity::Wire(w) => Some(((s.id, w.id), w)),
            _ => None,
        })
    })
}

fn next_seq(project: &Project) -> u64 {
    project.wire_numbers.values().map(|e| e.seq).max().map_or(1, |n| n + 1)
}

/// 配線ごとのネット。同じ名前のラベルでつながるシートは1つのネット ([`join_sheets`])。
/// 整えバリアントの複製シートは、ほかのシートと結ばずに1枚ずつ調べる。
fn wire_groups(sheets: &[&Sheet]) -> Vec<Vec<WireKey>> {
    let netlists: Vec<_> =
        sheets.iter().map(|s| (s, sheet_netlist(s, &sheet_symbol_defs(s), false))).collect();
    let (real, variants): (Vec<_>, Vec<_>) = netlists.iter().partition(|(s, _)| !s.is_variant());
    let mut out = Vec::new();
    let mut push = |group: Vec<WireKey>| {
        if !group.is_empty() {
            out.push(group);
        }
    };
    for joined in join_sheets(&real.iter().map(|(_, n)| n).collect::<Vec<_>>()) {
        push(joined.iter().flat_map(|(i, net, _)| net.wire_ids.iter().map(|id| (real[*i].0.id, *id))).collect());
    }
    for (sheet, netlist) in variants {
        for net in &netlist.nets {
            push(net.wire_ids.iter().map(|id| (sheet.id, *id)).collect());
        }
    }
    out
}

/// シートに置いたネット名 (ネットラベルと、ネット名を持つ印のシンボル)。
fn sheet_names(sheet: &Sheet) -> BTreeSet<String> {
    let defs = sheet_symbol_defs(sheet);
    let index = crate::symbol::DefIndex::new(&defs);
    sheet
        .entities
        .values()
        .filter_map(|e| match e {
            Entity::NetLabel(l) => Some(l.name.trim().to_string()),
            Entity::Symbol(s) => index.get(s).and_then(|d| d.net_name().map(|n| n.trim().to_string())),
            _ => None,
        })
        .filter(|n| !n.is_empty())
        .collect()
}

/// 配線 `key` を含むプロジェクトのネットの配線。ラベルでつながるシートだけを調べる。
pub(crate) fn net_of(project: &Project, key: WireKey) -> Vec<WireKey> {
    let Some(start) = project.sheet(key.0) else { return Vec::new() };
    let mut sheets: Vec<&Sheet> = vec![start];
    let mut names: Option<Vec<(SheetId, BTreeSet<String>)>> = None;
    loop {
        let group = wire_groups(&sheets).into_iter().find(|g| g.contains(&key)).unwrap_or_default();
        if start.is_variant() {
            return group;
        }
        // このネットの配線があるシートの名前を持つシートを足して、増えなくなるまで繰り返す
        let names = names.get_or_insert_with(|| {
            project.sheets.iter().filter(|s| !s.is_variant()).map(|s| (s.id, sheet_names(s))).collect()
        });
        let wanted: BTreeSet<&String> = names
            .iter()
            .filter(|(id, _)| sheets.iter().any(|s| s.id == *id))
            .flat_map(|(_, n)| n)
            .collect();
        let more: Vec<&Sheet> = names
            .iter()
            .filter(|(id, n)| !sheets.iter().any(|s| s.id == *id) && n.iter().any(|x| wanted.contains(x)))
            .filter_map(|(id, _)| project.sheet(*id))
            .collect();
        if more.is_empty() {
            return group;
        }
        sheets.extend(more);
    }
}

/// 変更の控え。表と配線の番号の項目は、必ずこれを通して書き換える。
#[derive(Default)]
pub(crate) struct Journal {
    wires: BTreeMap<WireKey, WireNumberFields>,
    slots: BTreeMap<WireNumberId, Option<WireNumberEntry>>,
}

fn fields(key: WireKey, w: &Wire) -> WireNumberFields {
    WireNumberFields {
        sheet_id: key.0,
        wire_id: key.1,
        net: w.net.clone(),
        net_fixed: w.net_fixed,
        number: w.number,
        net_name: w.net_name.clone(),
    }
}

impl Journal {
    fn set_entry(&mut self, project: &mut Project, id: WireNumberId, entry: Option<WireNumberEntry>) {
        let old = match entry {
            Some(e) => project.wire_numbers.insert(id, e),
            None => project.wire_numbers.remove(&id),
        };
        self.slots.entry(id).or_insert(old);
    }

    fn set_wire(&mut self, project: &mut Project, new: WireNumberFields) {
        let key = (new.sheet_id, new.wire_id);
        let Some(w) = wire_mut(project, key) else { return };
        let old = fields(key, w);
        if (&old.net, old.net_fixed, old.number, &old.net_name) == (&new.net, new.net_fixed, new.number, &new.net_name) {
            // 優先順だけの写し直し
            w.number = new.number;
            return;
        }
        (w.net, w.net_fixed, w.number, w.net_name) = (new.net, new.net_fixed, new.number, new.net_name);
        self.wires.entry(key).or_insert(old);
    }

    /// 線番 `entry` を `key` の配線に指させる (`None` は線番なし)。
    fn point(&mut self, project: &mut Project, key: WireKey, entry: Option<&WireNumberEntry>) {
        let Some(w) = wire(project, key) else { return };
        let mut new = fields(key, w);
        // 番号を写しただけの名前は、番号が変われば消す (別に付けた名前は残す)
        if new.net_name.as_deref() == text_of(w) && new.net_name.as_deref() != entry.map(|e| e.text.as_str()) {
            new.net_name = None;
        }
        match entry {
            Some(e) => {
                if text_of(w) != Some(e.text.as_str()) {
                    new.net = Some(e.text.clone());
                }
                new.net_fixed = e.state == WireNumberState::Issued;
                new.number = Some(e.reference());
            }
            None => (new.net, new.net_fixed, new.number) = (None, false, None),
        }
        self.set_wire(project, new);
    }

    /// 控えから、差分 (patch) と元に戻すコマンドを作る。何も変えていなければ空。
    pub(crate) fn finish(self, project: &Project) -> (Vec<PatchOp>, Vec<Command>) {
        if self.wires.is_empty() && self.slots.is_empty() {
            return (Vec::new(), Vec::new());
        }
        let mut ops = Vec::new();
        for (id, _) in &self.slots {
            ops.push(match project.wire_numbers.get(id) {
                Some(number) => PatchOp::WireNumberUpserted { number: number.clone() },
                None => PatchOp::WireNumberRemoved { id: *id },
            });
        }
        for key in self.wires.keys() {
            if let Some(w) = wire(project, *key) {
                ops.push(PatchOp::EntityUpserted { sheet_id: key.0, entity: Entity::Wire(w.clone()) });
            }
        }
        let inverse = Command::RestoreWireNumbers {
            numbers: self.slots.into_iter().map(|(id, entry)| WireNumberSlot { id, entry }).collect(),
            wires: self.wires.into_values().collect(),
        };
        (ops, vec![inverse])
    }
}

/// [`Command::RestoreWireNumbers`] の中身。控えた値をそのまま書き戻す。
pub(crate) fn restore(
    project: &mut Project,
    numbers: &[WireNumberSlot],
    wires: &[WireNumberFields],
) -> (Vec<PatchOp>, Vec<Command>) {
    let mut journal = Journal::default();
    for slot in numbers {
        journal.set_entry(project, slot.id, slot.entry.clone());
    }
    for new in wires {
        let mut new = new.clone();
        if let Some(r) = &mut new.number {
            r.rank = project.wire_numbers.get(&r.id).map(WireNumberEntry::rank);
        }
        journal.set_wire(project, new);
    }
    journal.finish(project)
}

/// 新しい線番のid。配線のid・文字・発行順から決めるので、同じ図面への同じ操作は同じidになる
/// (デモデータの作り直しや、採番のプレビューの反映が同じ結果になる)。
fn new_id(first: Option<EntityId>, text: &str, seq: u64) -> WireNumberId {
    // FNV-1a (128bit)
    let mut hash: u128 = 0x6c62272e07bb014262b821756295c58d;
    let bytes = first.unwrap_or_default().into_bytes().into_iter().chain(seq.to_le_bytes()).chain(text.bytes());
    for byte in bytes {
        hash = (hash ^ u128::from(byte)).wrapping_mul(0x0000000001000000000000000000013b);
    }
    uuid::Builder::from_random_bytes(hash.to_be_bytes()).into_uuid()
}

/// 表を何度も書き換えるあいだ持つ索引 (配線全部を毎回数え直さない)。
pub(crate) struct Index {
    users: HashMap<WireNumberId, HashSet<WireKey>>,
    next_seq: u64,
}

impl Index {
    pub(crate) fn new(project: &Project) -> Self {
        let mut users: HashMap<WireNumberId, HashSet<WireKey>> = HashMap::new();
        for (key, w) in all_wires(project) {
            if let Some(r) = w.number {
                users.entry(r.id).or_default().insert(key);
            }
        }
        Self { users, next_seq: next_seq(project) }
    }

    fn point(&mut self, project: &mut Project, journal: &mut Journal, key: WireKey, entry: Option<&WireNumberEntry>) {
        if let Some(old) = wire(project, key).and_then(|w| w.number) {
            if let Some(set) = self.users.get_mut(&old.id) {
                set.remove(&key);
            }
        }
        if let Some(e) = entry {
            self.users.entry(e.id).or_default().insert(key);
        }
        journal.point(project, key, entry);
    }
}

/// 配線の集まり (1つのネット) に線番を1つ付ける。`text` が空なら線番を消す。
///
/// この配線だけが指している線番があれば、その番号を書き換えて使う (idと発行順は変わらない)。
/// ほかのネットも指している番号は書き換えず、新しい番号を作る。
pub(crate) fn assign(
    project: &mut Project,
    journal: &mut Journal,
    index: &mut Index,
    wires: &[WireKey],
    text: &str,
    state: WireNumberState,
) {
    let text = text.trim();
    if text.is_empty() {
        for key in wires {
            index.point(project, journal, *key, None);
        }
        return;
    }
    let inside: HashSet<WireKey> = wires.iter().copied().collect();
    let entry = wires
        .iter()
        .filter_map(|k| wire(project, *k)?.number)
        .filter(|r| index.users.get(&r.id).is_some_and(|u| u.iter().all(|k| inside.contains(k))))
        .filter_map(|r| project.wire_numbers.get(&r.id))
        .min_by_key(|e| (e.text != text, e.rank()))
        .cloned();
    let entry = match entry {
        Some(e) => WireNumberEntry { text: text.to_string(), state, ..e },
        None => {
            index.next_seq += 1;
            let seq = index.next_seq - 1;
            let id = new_id(wires.iter().map(|k| k.1).min(), text, seq);
            WireNumberEntry { id, text: text.to_string(), state, seq }
        }
    };
    journal.set_entry(project, entry.id, Some(entry.clone()));
    for key in wires {
        index.point(project, journal, *key, Some(&entry));
    }
}

fn find_wire(project: &Project, id: EntityId) -> Option<WireKey> {
    project.sheets.iter().find(|s| matches!(s.entities.get(&id), Some(Entity::Wire(_)))).map(|s| (s.id, id))
}

/// [`Command::SetWireNumber`] の中身: `anchors` の配線があるネットの配線すべてに、1つの線番を付ける。
pub(crate) fn set_number(
    project: &mut Project,
    anchors: &[EntityId],
    text: &str,
    state: Option<WireNumberState>,
    allow_duplicate: bool,
) -> crate::Result<(Vec<PatchOp>, Vec<Command>)> {
    let invalid = |message: &str| Err(crate::CoreError::InvalidCommand(message.to_string()));
    let mut keys = Vec::new();
    for id in anchors {
        keys.push(find_wire(project, *id).ok_or(crate::CoreError::EntityNotFound(*id))?);
    }
    let Some(&first) = keys.first() else { return invalid("線番を付ける配線がありません") };
    let net = net_of(project, first);
    if !keys.iter().all(|k| net.contains(k)) {
        return invalid("指定した配線が別々のネットにあります");
    }
    let text = text.trim();
    if text.is_empty() && state == Some(WireNumberState::Issued) {
        return invalid("線番の無い配線は固定できません");
    }
    let state = state.unwrap_or(WireNumberState::Manual);
    if !text.is_empty() && !allow_duplicate {
        let inside: HashSet<WireKey> = net.iter().copied().collect();
        let used = all_wires(project).any(|(k, w)| {
            !inside.contains(&k) && text_of(w) == Some(text) && !project.sheet(k.0).is_some_and(Sheet::is_variant)
        });
        if used {
            return invalid(&format!("線番 {text} は別のネットで使われています"));
        }
    }
    let ids: BTreeSet<Option<WireNumberId>> =
        net.iter().map(|k| wire(project, *k).and_then(|w| w.number.map(|r| r.id))).collect();
    let unchanged = match ids.into_iter().collect::<Vec<_>>().as_slice() {
        [None] => text.is_empty(),
        [Some(id)] => project.wire_numbers.get(id).is_some_and(|e| e.text == text && e.state == state),
        _ => false,
    };
    let mut journal = Journal::default();
    if !unchanged {
        let mut index = Index::new(project);
        assign(project, &mut journal, &mut index, &net, text, state);
    }
    Ok(journal.finish(project))
}

/// [`Command::SetWireNumbers`] の中身 (旧形式の指定): 配線1本への指定を、その配線のネット全体に付ける。
/// ネットに2種類以上の番号があるときは、指定した配線と同じ番号を持つ配線だけに付ける (ほかの番号は
/// 消さない)。今の値と同じ指定は何もしない。
pub(crate) fn set_numbers_of_nets(
    project: &mut Project,
    sheet_id: SheetId,
    numbers: &[crate::model::WireNumber],
) -> (Vec<PatchOp>, Vec<Command>) {
    let mut journal = Journal::default();
    let mut index = Index::new(project);
    let mut nets: Vec<Vec<WireKey>> = Vec::new();
    for edit in numbers {
        let key = (sheet_id, edit.wire_id);
        let Some(w) = wire(project, key) else { continue };
        let text = edit.number.as_deref().map(str::trim).unwrap_or_default().to_string();
        let fixed = !text.is_empty() && edit.fixed.unwrap_or(w.net_fixed);
        let current = text_of(w).map(str::to_string);
        if current.as_deref().unwrap_or_default() == text && w.net_fixed == fixed {
            continue;
        }
        let at = match nets.iter().position(|n| n.contains(&key)) {
            Some(at) => at,
            None => {
                nets.push(net_of(project, key));
                nets.len() - 1
            }
        };
        let present: BTreeSet<&str> = nets[at].iter().filter_map(|k| wire(project, *k).and_then(text_of)).collect();
        let targets: Vec<WireKey> = if present.len() < 2 {
            nets[at].clone()
        } else {
            nets[at]
                .iter()
                .copied()
                .filter(|k| {
                    *k == key || current.is_some() && wire(project, *k).and_then(text_of) == current.as_deref()
                })
                .collect()
        };
        let state = if fixed { WireNumberState::Issued } else { WireNumberState::Manual };
        assign(project, &mut journal, &mut index, &targets, &text, state);
    }
    journal.finish(project)
}

fn consistent(project: &Project, w: &Wire) -> bool {
    match (text_of(w), w.number) {
        (None, None) => true,
        (Some(text), Some(r)) => project
            .wire_numbers
            .get(&r.id)
            .is_some_and(|e| e.text == text && (e.state == WireNumberState::Issued) == w.net_fixed),
        _ => false,
    }
}

/// 追加・更新のコマンドや採番が書き換えた配線の `net` / `net_fixed` を表へ反映する。
///
/// 同じネットで同じ文字を持つ配線は1つの線番を指す。ネットにその文字の線番があればそれを使い、
/// なければ、書き換えた配線だけが指していた線番の文字を変える (どちらもなければ新しい番号)。
/// 新しい番号と文字を変えた番号の状態は `state` (固定の印があれば発行済み)。
/// `orphans` なら、どの配線も指さなくなった線番を表から消す。
pub(crate) fn reconcile(
    project: &mut Project,
    journal: &mut Journal,
    touched: &[WireKey],
    state: WireNumberState,
    orphans: bool,
) {
    let mut seen = HashSet::new();
    let mut pending: Vec<WireKey> = Vec::new();
    for &key in touched {
        if !seen.insert(key) {
            continue;
        }
        let Some(w) = wire(project, key) else { continue };
        if consistent(project, w) {
            let rank = w.number.and_then(|r| project.wire_numbers.get(&r.id)).map(WireNumberEntry::rank);
            if let Some(r) = wire_mut(project, key).and_then(|w| w.number.as_mut()) {
                r.rank = rank;
            }
        } else if text_of(w).is_none() {
            let mut new = fields(key, w);
            new.number = None;
            journal.set_wire(project, new);
        } else {
            pending.push(key);
        }
    }
    if !pending.is_empty() {
        apply_pending(project, journal, &pending, state);
    }
    if orphans && !project.wire_numbers.is_empty() {
        let used: HashSet<WireNumberId> = all_wires(project).filter_map(|(_, w)| w.number.map(|r| r.id)).collect();
        let unused: Vec<WireNumberId> = project.wire_numbers.keys().copied().filter(|id| !used.contains(id)).collect();
        for id in unused {
            journal.set_entry(project, id, None);
        }
    }
}

fn apply_pending(project: &mut Project, journal: &mut Journal, pending: &[WireKey], state: WireNumberState) {
    let sheet_ids: BTreeSet<SheetId> = pending.iter().map(|k| k.0).collect();
    let sheets: Vec<&Sheet> = project.sheets.iter().filter(|s| sheet_ids.contains(&s.id)).collect();
    let groups = wire_groups(&sheets);
    let group_of: HashMap<WireKey, usize> =
        groups.iter().enumerate().flat_map(|(i, g)| g.iter().map(move |k| (*k, i))).collect();
    // (ネット, 文字) ごと。並びは書き換えた順 (採番の発行順が番号の発行順になる)
    let mut buckets: Vec<((Option<usize>, String), Vec<WireKey>)> = Vec::new();
    for &key in pending {
        let Some(text) = wire(project, key).and_then(text_of) else { continue };
        let slot = (group_of.get(&key).copied(), text.to_string());
        match buckets.iter_mut().find(|(s, _)| *s == slot) {
            Some((_, list)) => list.push(key),
            None => buckets.push((slot, vec![key])),
        }
    }
    let waiting: HashSet<WireKey> = pending.iter().copied().collect();
    let mut index = Index::new(project);
    for ((group, text), wires) in buckets {
        let fixed = wires.iter().any(|k| wire(project, *k).is_some_and(|w| w.net_fixed));
        let existing = group
            .into_iter()
            .flat_map(|i| &groups[i])
            .filter(|k| !waiting.contains(k))
            .filter_map(|k| project.wire_numbers.get(&wire(project, *k)?.number?.id))
            .filter(|e| e.text == text)
            .min_by_key(|e| e.rank())
            .cloned();
        match existing {
            Some(mut entry) => {
                if fixed && entry.state != WireNumberState::Issued {
                    entry.state = WireNumberState::Issued;
                    journal.set_entry(project, entry.id, Some(entry.clone()));
                    for key in index.users.get(&entry.id).cloned().unwrap_or_default() {
                        index.point(project, journal, key, Some(&entry));
                    }
                }
                for key in wires {
                    index.point(project, journal, key, Some(&entry));
                }
            }
            None => {
                let new_state = if fixed { WireNumberState::Issued } else { state };
                assign(project, journal, &mut index, &wires, &text, new_state);
            }
        }
    }
}

/// 表の値を配線へ写す。表に無い番号を指す配線は、指すのをやめる (`net` は残し、[`adopt`] が拾う)。
pub(crate) fn sync(project: &mut Project) {
    let table = &project.wire_numbers;
    for entity in project.sheets.iter_mut().flat_map(|s| s.entities.values_mut()) {
        let Entity::Wire(w) = entity else { continue };
        let Some(r) = w.number else { continue };
        match table.get(&r.id) {
            Some(e) => {
                if text_of(w) != Some(e.text.as_str()) {
                    w.net = Some(e.text.clone());
                }
                w.net_fixed = e.state == WireNumberState::Issued;
                w.number = Some(e.reference());
            }
            None => w.number = None,
        }
    }
}

/// 表を指していない線番 (形式34以前のファイル、DXFの読み込み、プログラムが組み立てた図面) を表へ移す。
/// 文字は変えない。ネットごと・文字ごとに1つの線番を作り、固定の印があれば発行済み、なければ手入力。
/// 1つのネットに2種類の文字があれば2つの線番になり、これまで線番に使っていた文字 ([`wire_no_order`])
/// を先に発行する。`keep_names` なら、数字でない番号をネットの名前 ([`Wire::net_name`]) にも残す。
pub(crate) fn adopt(project: &mut Project, keep_names: bool) {
    sync(project);
    let raw = |w: &Wire| w.number.is_none() && text_of(w).is_some();
    if !all_wires(project).any(|(_, w)| raw(w)) {
        return;
    }
    let sheets: Vec<&Sheet> = project.sheets.iter().collect();
    let mut groups = wire_groups(&sheets);
    // 発行順は、シートの順、上→下、左→右 (採番と同じ)。複製シートは元のシートの番号を使うので後
    let place = |key: &WireKey| {
        let index = project.sheets.iter().position(|s| s.id == key.0).unwrap_or(usize::MAX);
        let variant = project.sheet(key.0).is_some_and(Sheet::is_variant);
        let top = wire(project, *key)
            .and_then(|w| w.points.iter().map(|p| (p.y, p.x)).min_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal)))
            .unwrap_or((f64::MAX, f64::MAX));
        (variant, index, top)
    };
    let mut ordered: Vec<_> = groups
        .drain(..)
        .filter_map(|g| {
            let first = g.iter().map(place).min_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal))?;
            Some((first, g))
        })
        .collect();
    ordered.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let mut seq = next_seq(project);
    for (_, group) in ordered {
        let mut texts: Vec<String> = group.iter().filter_map(|k| wire(project, *k).filter(|w| raw(w)).and_then(text_of)).map(str::to_string).collect();
        texts.sort_by(|a, b| wire_no_order(a, b));
        texts.dedup();
        for text in texts {
            let same: Vec<WireKey> =
                group.iter().copied().filter(|k| wire(project, *k).and_then(text_of) == Some(text.as_str())).collect();
            // 複製シート (整えの比較用) は、元のシートと同じ番号を指す
            let original = project.sheet(group[0].0).and_then(|s| s.variant_of);
            let shared = original.and_then(|id| project.sheet(id)).and_then(|s| {
                s.entities.values().find_map(|e| match e {
                    Entity::Wire(w) if text_of(w) == Some(text.as_str()) => w.number.map(|r| r.id),
                    _ => None,
                })
            });
            let present = same.iter().find_map(|k| wire(project, *k)?.number.map(|r| r.id));
            let fixed = same.iter().any(|k| wire(project, *k).is_some_and(|w| w.net_fixed));
            let mut entry = present.or(shared).and_then(|id| project.wire_numbers.get(&id).cloned()).unwrap_or_else(|| {
                seq += 1;
                let id = new_id(same.iter().map(|k| k.1).min(), &text, seq - 1);
                WireNumberEntry { id, text: text.clone(), state: WireNumberState::Manual, seq: seq - 1 }
            });
            if fixed {
                entry.state = WireNumberState::Issued;
            }
            project.wire_numbers.insert(entry.id, entry.clone());
            let name = keep_names && !crate::wire_no::is_generated_number(&text);
            for key in same {
                if let Some(w) = wire_mut(project, key) {
                    w.number = Some(entry.reference());
                    w.net_fixed = entry.state == WireNumberState::Issued;
                    if name {
                        w.net_name = Some(text.clone());
                    }
                }
            }
        }
    }
    sync(project);
}

/// 線番の無い配線のうち、端子台の渡りを越えずに直接つながる配線に線番があるものと、その文字。
/// 2種類以上あるときは、状態・発行順で勝つ番号。
fn borrowed(sheet: &Sheet, symbols: &[SymbolDef]) -> Vec<(EntityId, String)> {
    let wires = || sheet.entities.values().filter_map(|e| match e {
        Entity::Wire(w) => Some(w),
        _ => None,
    });
    if !wires().any(|w| text_of(w).is_some()) || wires().all(|w| text_of(w).is_some()) {
        return Vec::new();
    }
    let number = |id: &EntityId| match sheet.entities.get(id) {
        Some(Entity::Wire(w)) => text_of(w).map(|t| (w.number.and_then(|r| r.rank).unwrap_or((u8::MAX, u64::MAX)), t)),
        _ => None,
    };
    let mut out = Vec::new();
    for net in extract_wire_nets_without_jumpers(sheet, symbols) {
        let winner = net
            .wire_ids
            .iter()
            .filter_map(number)
            .min_by(|a, b| a.0.cmp(&b.0).then_with(|| wire_no_order(a.1, b.1)));
        let Some((_, text)) = winner else { continue };
        out.extend(net.wire_ids.iter().filter(|id| number(id).is_none()).map(|id| (*id, text.to_string())));
    }
    out
}

/// 帳票に出す形のシート。線番の無い配線に、同じまとまりの線番を写す。写すものが無ければそのまま返す。
pub fn shown_sheet<'a>(sheet: &'a Sheet, symbols: &[SymbolDef]) -> Cow<'a, Sheet> {
    let list = borrowed(sheet, symbols);
    if list.is_empty() {
        return Cow::Borrowed(sheet);
    }
    let mut out = sheet.clone();
    for (id, text) in list {
        if let Some(Entity::Wire(w)) = out.entities.get_mut(&id) {
            w.net = Some(text);
        }
    }
    Cow::Owned(out)
}

/// 帳票に出す形の図面 ([`shown_sheet`] を全シートに)。
pub fn shown(project: &Project) -> Cow<'_, Project> {
    let mut out = Cow::Borrowed(project);
    for (i, sheet) in project.sheets.iter().enumerate() {
        if let Cow::Owned(sheet) = shown_sheet(sheet, &sheet_symbol_defs(sheet)) {
            out.to_mut().sheets[i] = sheet;
        }
    }
    out
}

/// 画面に描く線番1件。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct WireNumberLabel {
    pub number: String,
    /// この番号を書いた配線 (線番の文字はこの中の一番長い線分に描く)。
    pub wire_ids: Vec<EntityId>,
    /// 線番を持たないが、このまとまりの番号が帳票とプロパティに出る配線。
    pub borrowing_wire_ids: Vec<EntityId>,
}

/// シートに描く線番 (印刷と同じまとまり: [`crate::svg::wires_by_number`])。
pub fn number_labels(sheet: &Sheet, symbols: &[SymbolDef]) -> Vec<WireNumberLabel> {
    let borrowed = borrowed(sheet, symbols);
    let nets = if borrowed.is_empty() { Vec::new() } else { extract_wire_nets_without_jumpers(sheet, symbols) };
    crate::svg::wires_by_number(sheet, symbols)
        .into_iter()
        .map(|(number, wire_ids)| {
            let borrowing_wire_ids = nets
                .iter()
                .filter(|n| n.wire_ids.iter().any(|id| wire_ids.contains(id)))
                .flat_map(|n| n.wire_ids.iter())
                .filter(|id| borrowed.iter().any(|(b, t)| b == *id && t == number))
                .copied()
                .collect();
            WireNumberLabel { number: number.to_string(), wire_ids, borrowing_wire_ids }
        })
        .collect()
}

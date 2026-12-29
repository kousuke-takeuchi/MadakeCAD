//! 線番の表 ([`Project::wire_numbers`]) の読み書き。表を変えるのはこのモジュールだけ。
//!
//! 配線の `net` / `net_fixed` は表の写しで、図面の読み手 (ネットリスト・帳票・出力) はこの写しを読む。
//! 写しを作るのは [`sync`]、写しの書き換え (追加・更新のコマンドや採番) を表へ反映するのは
//! [`reconcile`]、線番の無い配線が同じ図面のまとまりの線番を借りて帳票に出すのは [`shown`]。

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::numbering_rule::{Scope, Show, ThroughTerminal};
use crate::cable_cross::CrossCores;
use crate::command::{Command, PatchOp};
use crate::geometry::Point;
use crate::model::{Entity, EntityId, Project, Sheet, SheetId, Wire};
use crate::netlist::{
    extract_wire_nets_without_jumpers, join_sheets, merge_by_name, sheet_netlist,
    wire_no_order, Net,
};
use crate::supply_net::{is_supply_name, mark_names, supply_name};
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

pub(crate) fn next_seq(project: &Project) -> u64 {
    project.wire_numbers.values().map(|e| e.seq).max().map_or(1, |n| n.saturating_add(1))
}

/// シートごとの調べものを、コアの数だけ並べて実行する (結果はシートの順)。図面全体を調べる採番と、線番の表の
/// 無いファイルを開くときに使う。スレッドを作れなければ、呼んだスレッドだけで続ける。
pub(crate) fn per_sheet<T: Send>(sheets: &[&Sheet], work: impl Fn(&Sheet) -> T + Sync) -> Vec<T> {
    let threads = std::thread::available_parallelism().map_or(1, usize::from).min(sheets.len());
    if threads < 2 || sheets.len() < 4 {
        return sheets.iter().map(|s| work(s)).collect();
    }
    let next = AtomicUsize::new(0);
    let run = || {
        let mut out = Vec::new();
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            let Some(sheet) = sheets.get(i) else { break out };
            out.push((i, work(sheet)));
        }
    };
    let mut done: Vec<(usize, T)> = std::thread::scope(|scope| {
        let helpers: Vec<_> =
            (1..threads).filter_map(|_| std::thread::Builder::new().spawn_scoped(scope, run).ok()).collect();
        let mut done = run();
        for helper in helpers {
            done.extend(helper.join().unwrap_or_else(|e| std::panic::resume_unwind(e)));
        }
        done
    });
    done.sort_by_key(|(i, _)| *i);
    done.into_iter().map(|(_, value)| value).collect()
}

/// 配線ごとのネット。同じ名前のラベルでつながるシートは1つのネット ([`join_sheets`])。
/// 整えバリアントの複製シートは、ほかのシートと結ばずに1枚ずつ調べる。
pub(crate) fn wire_groups(sheets: &[&Sheet], through: ThroughTerminal) -> Vec<Vec<WireKey>> {
    let cross = CrossCores::collect(sheets.iter().copied().filter(|s| !s.is_variant()));
    let alone = CrossCores::default();
    let lists = per_sheet(sheets, |s| if s.is_variant() { &alone } else { &cross }.netlist(s, false));
    let netlists: Vec<_> = sheets.iter().zip(lists).collect();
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
    numbering_groups(through, sheets, out)
}

/// 配線 → 端子台の端子と渡りを越えないまとまりの番号。
pub(crate) type Sides = HashMap<WireKey, usize>;

/// 端子台の端子で番号を変える書式なら、まとまりを端子の両側と渡りの先に分ける。
pub(crate) fn numbering_groups(through: ThroughTerminal, sheets: &[&Sheet], groups: Vec<Vec<WireKey>>) -> Vec<Vec<WireKey>> {
    if through == ThroughTerminal::Keep {
        return groups;
    }
    split_by_side(&crate::connection::wire_sides(sheets), groups)
}

/// まとまりを、`sides` ([`crate::connection::wire_sides`]) の番号ごとに分ける。
pub(crate) fn split_by_side(sides: &Sides, groups: Vec<Vec<WireKey>>) -> Vec<Vec<WireKey>> {
    groups
        .into_iter()
        .flat_map(|group| {
            let mut parts: BTreeMap<Option<usize>, Vec<WireKey>> = BTreeMap::new();
            for key in group {
                parts.entry(sides.get(&key).copied()).or_default().push(key);
            }
            parts.into_values()
        })
        .collect()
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

/// シート1枚のネット (配線と、名前)。ラベルだけの端子のまとまりは配線が空。
type SheetNets = Vec<(Vec<EntityId>, BTreeSet<String>)>;

fn sheet_nets(sheet: &Sheet, cross: &CrossCores) -> SheetNets {
    let alone = CrossCores::default();
    let list = if sheet.is_variant() { &alone } else { cross }.netlist(sheet, false);
    let drawn = list.nets.into_iter().zip(list.names);
    drawn.chain(list.loose).map(|(net, names)| (net.wire_ids, names.names)).collect()
}

/// 名前の置いてあるシート (複製シートを除く)。シートをまたぐ芯の名前 `cross` も含む。
fn name_holders(project: &Project, cross: &CrossCores) -> HashMap<String, Vec<SheetId>> {
    let mut out: HashMap<String, Vec<SheetId>> = HashMap::new();
    for sheet in project.real_sheets() {
        for name in sheet_names(sheet) {
            out.entry(name).or_default().push(sheet.id);
        }
    }
    for (name, sheet) in cross.holders(project.real_sheets()) {
        out.entry(name).or_default().push(sheet);
    }
    out
}

/// 配線のネットを調べた結果の控え。つながりを変える編集のたびに捨てる
/// ([`crate::command::Engine`])。同じ図面で多数の線番を付けるとき、調べ直さないため。
#[derive(Default)]
pub(crate) struct NetCache {
    /// 名前の置いてあるシート (複製シートを除く)。
    sheets_with: Option<HashMap<String, Vec<SheetId>>>,
    /// シートをまたぐケーブルの芯 (複製シートを除く)。
    cross: Option<Arc<CrossCores>>,
    sheets: HashMap<SheetId, Arc<SheetNets>>,
    nets: HashMap<WireKey, Arc<Vec<WireKey>>>,
    /// 端子で番号を変える書式の、配線の側 (複製シートはその1枚、ほかは図面全体)。
    sides: HashMap<Option<SheetId>, Arc<Sides>>,
    /// 線番ごとの配線。線番を付けるコマンドだけが続くあいだ使い回す。
    index: Option<Index>,
    /// まだ表へ反映していない配線 ([`unsettled`])。
    unsettled: Option<Vec<WireKey>>,
}

impl NetCache {
    /// 線番の表か配線の指し先を、線番を付けるコマンド以外が変えた。
    pub(crate) fn forget_numbers(&mut self) {
        self.index = None;
        self.unsettled = None;
    }

    fn take_index(&mut self, project: &Project) -> Index {
        self.index.take().unwrap_or_else(|| Index::all(project))
    }

    fn cross(&mut self, project: &Project) -> Arc<CrossCores> {
        Arc::clone(self.cross.get_or_insert_with(|| Arc::new(CrossCores::collect(project.real_sheets()))))
    }

    fn sheet(&mut self, project: &Project, id: SheetId) -> Arc<SheetNets> {
        let cross = self.cross(project);
        let nets = || Arc::new(project.sheet(id).map(|s| sheet_nets(s, &cross)).unwrap_or_default());
        let known = self.sheets.entry(id).or_insert_with(nets);
        Arc::clone(known)
    }

    /// `ids` のシートの中だけで分けた配線のまとまり (ほかのシートを通るつながりは調べない)。
    fn nets_within(&mut self, project: &Project, ids: &BTreeSet<SheetId>) -> Vec<Vec<WireKey>> {
        let sheets: Vec<&Sheet> = project.sheets.iter().filter(|s| ids.contains(&s.id)).collect();
        let new: Vec<&Sheet> = sheets.iter().copied().filter(|s| !self.sheets.contains_key(&s.id)).collect();
        let cross = self.cross(project);
        for (sheet, nets) in new.iter().zip(per_sheet(&new, |s| sheet_nets(s, &cross))) {
            self.sheets.insert(sheet.id, Arc::new(nets));
        }
        let lists: Vec<(&Sheet, Arc<SheetNets>)> =
            sheets.into_iter().map(|s| (s, Arc::clone(&self.sheets[&s.id]))).collect();
        let none = BTreeSet::new();
        // 複製シートのまとまりは、名前でほかと結ばない
        let nets: Vec<(SheetId, &Vec<EntityId>, &BTreeSet<String>)> = lists
            .iter()
            .flat_map(|(s, list)| list.iter().map(|(wires, names)| (s.id, wires, if s.is_variant() { &none } else { names })))
            .collect();
        let roots = merge_by_name(&nets.iter().map(|n| n.2).collect::<Vec<_>>());
        let mut out: Vec<Vec<WireKey>> = vec![Vec::new(); nets.len()];
        for ((sheet, wires, _), root) in nets.iter().zip(roots) {
            out[root].extend(wires.iter().map(|id| (*sheet, *id)));
        }
        out.retain(|wires| !wires.is_empty());
        out
    }

    /// 配線 `key` を含むプロジェクトのネットの配線 (idの順)。同じ名前のラベルがあるシートをたどる。
    /// 複製シートの配線は、そのシートの中だけを調べる。
    pub(crate) fn net_of(&mut self, project: &Project, key: WireKey) -> Arc<Vec<WireKey>> {
        if let Some(net) = self.nets.get(&key) {
            return Arc::clone(net);
        }
        let mut wires = BTreeSet::from([key]);
        let mut names: BTreeSet<String> = BTreeSet::new();
        let mut waiting: Vec<String> = Vec::new();
        let start = self.sheet(project, key.0);
        if let Some((ids, own)) = start.iter().find(|(ids, _)| ids.contains(&key.1)) {
            wires.extend(ids.iter().map(|id| (key.0, *id)));
            names.extend(own.iter().cloned());
            waiting.extend(own.iter().cloned());
        }
        let alone = project.sheet(key.0).is_none_or(Sheet::is_variant);
        while let Some(name) = waiting.pop().filter(|_| !alone) {
            let cross = self.cross(project);
            let holders = self.sheets_with.get_or_insert_with(|| name_holders(project, &cross));
            for id in holders.get(&name).cloned().unwrap_or_default() {
                for (ids, own) in self.sheet(project, id).iter().filter(|(_, own)| own.contains(&name)) {
                    wires.extend(ids.iter().map(|w| (id, *w)));
                    waiting.extend(own.iter().filter(|n| names.insert((*n).clone())).cloned());
                }
            }
        }
        let mut net: Vec<WireKey> = wires.into_iter().collect();
        if project.wire_numbering.through_terminal == ThroughTerminal::Change {
            let sides = self.sides.entry(alone.then_some(key.0)).or_insert_with(|| {
                let sheets: Vec<&Sheet> = match alone {
                    true => project.sheet(key.0).into_iter().collect(),
                    false => project.real_sheets().collect(),
                };
                Arc::new(crate::connection::wire_sides(&sheets))
            });
            net.retain(|w| sides.get(w) == sides.get(&key));
        }
        let net = Arc::new(net);
        for wire in net.iter() {
            self.nets.insert(*wire, Arc::clone(&net));
        }
        net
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
    pub(crate) fn set_entry(&mut self, project: &mut Project, id: WireNumberId, entry: Option<WireNumberEntry>) {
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
    pub(crate) fn point(&mut self, project: &mut Project, key: WireKey, entry: Option<&WireNumberEntry>) {
        let Some(w) = wire(project, key) else { return };
        let mut new = fields(key, w);
        // 番号を写しただけの名前は、番号が変われば消す (別に付けた名前は残す)
        if new.net_name.is_some() && new.net_name.as_deref() == text_of(w) && new.net_name.as_deref() != entry.map(|e| e.text.as_str()) {
            new.net_name = None;
        }
        match entry {
            Some(e) => {
                new.net = Some(e.text.clone());
                new.net_fixed = e.state == WireNumberState::Issued;
                new.number = Some(e.reference());
            }
            None => (new.net, new.net_fixed, new.number) = (None, false, None),
        }
        self.set_wire(project, new);
    }

    /// 控えた配線が前に指していた線番。
    fn left(&self) -> impl Iterator<Item = WireNumberId> + '_ {
        self.wires.values().filter_map(|w| Some(w.number?.id))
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

/// 配線の優先順の写しを、表の今の値に合わせる。
pub(crate) fn refresh_ranks(project: &mut Project) {
    let table = &project.wire_numbers;
    for entity in project.sheets.iter_mut().flat_map(|s| s.entities.values_mut()) {
        if let Entity::Wire(Wire { number: Some(r), .. }) = entity {
            r.rank = table.get(&r.id).map(WireNumberEntry::rank);
        }
    }
}

/// 新しい線番のid。配線のid・文字・発行順から決めるので、同じ図面への同じ操作は同じidになる
/// (デモデータの作り直しや、採番のプレビューの反映が同じ結果になる)。
pub(crate) fn new_id(first: Option<EntityId>, text: &str, seq: u64) -> WireNumberId {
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
    /// 全部の配線の索引。
    pub(crate) fn all(project: &Project) -> Self {
        let mut users: HashMap<WireNumberId, HashSet<WireKey>> = HashMap::new();
        for (key, w) in all_wires(project) {
            if let Some(r) = w.number {
                users.entry(r.id).or_default().insert(key);
            }
        }
        Self { users, next_seq: next_seq(project) }
    }

    /// `wires` の配線が指している線番だけの索引。
    fn new<'a>(project: &Project, wires: impl IntoIterator<Item = &'a WireKey>) -> Self {
        let mut users: HashMap<WireNumberId, HashSet<WireKey>> =
            wires.into_iter().filter_map(|k| Some((wire(project, *k)?.number?.id, HashSet::new()))).collect();
        if !users.is_empty() {
            for (key, w) in all_wires(project) {
                if let Some(set) = w.number.and_then(|r| users.get_mut(&r.id)) {
                    set.insert(key);
                }
            }
        }
        Self { users, next_seq: next_seq(project) }
    }

    pub(crate) fn point(&mut self, project: &mut Project, journal: &mut Journal, key: WireKey, entry: Option<&WireNumberEntry>) {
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
    let held: HashSet<WireNumberId> = connection_numbers(project).collect();
    let entry = wires
        .iter()
        .filter_map(|k| wire(project, *k)?.number)
        .filter(|r| !held.contains(&r.id) && index.users.get(&r.id).is_some_and(|u| u.iter().all(|k| inside.contains(k))))
        .filter_map(|r| project.wire_numbers.get(&r.id))
        .min_by_key(|e| (e.text != text, e.rank()))
        .cloned();
    let entry = match entry {
        Some(e) => WireNumberEntry { text: text.to_string(), state, ..e },
        None => {
            let seq = index.next_seq;
            index.next_seq = seq.saturating_add(1);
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

/// [`Command::SetWireNumber`] で人が認めたこと。
#[derive(Clone, Copy)]
pub(crate) struct Allowed {
    /// ほかのネットで使っている文字を付ける。
    pub duplicate: bool,
    /// 確定した線番を変更・削除する。
    pub issued: bool,
}

/// [`Command::SetWireNumber`] の中身: `anchors` の配線があるネットの配線すべてに、1つの線番を付ける。
pub(crate) fn set_number(
    project: &mut Project,
    nets: &mut NetCache,
    anchors: &[EntityId],
    text: &str,
    state: Option<WireNumberState>,
    allowed: Allowed,
) -> crate::Result<(Vec<PatchOp>, Vec<Command>)> {
    let invalid = |message: &str| Err(crate::CoreError::InvalidCommand(message.to_string()));
    let mut keys = Vec::new();
    for id in anchors {
        keys.push(find_wire(project, *id).ok_or(crate::CoreError::EntityNotFound(*id))?);
    }
    let Some(&first) = keys.first() else { return invalid("線番を付ける配線がありません") };
    let net = nets.net_of(project, first);
    let inside: HashSet<WireKey> = net.iter().copied().collect();
    if !keys.iter().all(|k| inside.contains(k)) {
        return invalid("指定した配線が別々のネットにあります");
    }
    let text = text.trim();
    if text.is_empty() && state == Some(WireNumberState::Issued) {
        return invalid("線番の無い配線は確定できません");
    }
    let issued: Vec<&WireNumberEntry> = net
        .iter()
        .filter_map(|k| project.wire_numbers.get(&wire(project, *k)?.number?.id))
        .filter(|e| e.state == WireNumberState::Issued)
        .collect();
    if let Some(lost) = issued.iter().find(|e| e.text != text).filter(|_| !allowed.issued) {
        return invalid(&format!(
            "線番 {} は確定しています。変更するには change_issued を true にするか、先に確定を解除してください",
            lost.text
        ));
    }
    // 状態を指定せずに確定した線番と同じ文字を付けても、確定は外さない
    let state = state.unwrap_or(match issued.is_empty() || issued.iter().any(|e| e.text != text) {
        true => WireNumberState::Manual,
        false => WireNumberState::Issued,
    });
    if !text.is_empty() && !allowed.duplicate {
        let index = nets.take_index(project);
        // 重複の禁止がシートごとなら、このネットがあるシートの番号だけを見る
        let everywhere = project.wire_numbering.unique_in == Scope::Project;
        let outside = |k: &WireKey| {
            wire(project, *k).and_then(text_of) == Some(text)
                && !inside.contains(k)
                && (everywhere || inside.iter().any(|own| own.0 == k.0))
                && !project.sheet(k.0).is_some_and(Sheet::is_variant)
        };
        // 同じまとまりの前の編集で書いた番号は、まだ表に無い
        let written = nets.unsettled.get_or_insert_with(|| unsettled(project));
        let used = project
            .wire_numbers
            .values()
            .filter(|e| e.text == text)
            .any(|e| index.users.get(&e.id).is_some_and(|users| users.iter().any(outside)))
            || written.iter().any(outside);
        nets.index = Some(index);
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
        let mut index = nets.take_index(project);
        assign(project, &mut journal, &mut index, &net, text, state);
        nets.index = Some(index);
    }
    Ok(journal.finish(project))
}

/// [`Command::SetWireNumbers`] の中身 (旧形式の指定): 配線1本への指定を、その配線のネット全体に付ける。
/// ネットに2種類以上の番号があるときは、指定した配線と同じ番号を持つ (番号の無い配線なら、表示に借りている
/// 番号を持つ) 配線だけに付ける (ほかの番号は消さない)。同じコマンドで別に指定した配線は、その指定に従う。
/// 今の値と同じ指定は何もしない。
pub(crate) fn set_numbers_of_nets(
    project: &mut Project,
    nets: &mut NetCache,
    sheet_id: SheetId,
    numbers: &[crate::model::WireNumber],
) -> (Vec<PatchOp>, Vec<Command>) {
    let mut journal = Journal::default();
    let named: HashSet<WireKey> = numbers.iter().map(|n| (sheet_id, n.wire_id)).collect();
    // このコマンドですでに番号を付けた配線
    let mut done: HashSet<WireKey> = HashSet::new();
    let mut index: Option<Index> = None;
    for edit in numbers {
        let key = (sheet_id, edit.wire_id);
        let Some(w) = wire(project, key) else { continue };
        let text = edit.number.as_deref().map(str::trim).unwrap_or_default().to_string();
        let fixed = !text.is_empty() && edit.fixed.unwrap_or(w.net_fixed);
        let mut current = text_of(w).map(str::to_string);
        if current.as_deref().unwrap_or_default() == text && w.net_fixed == fixed {
            continue;
        }
        let net = nets.net_of(project, key);
        let present: BTreeSet<&str> = net.iter().filter_map(|k| wire(project, *k).and_then(text_of)).collect();
        let whole = present.len() < 2;
        if !whole && current.is_none() {
            current = project.sheet(sheet_id).and_then(|sheet| {
                let find = |list: Vec<Loan>| on_own_side(project, sheet, list).into_iter().find(|loan| loan.wire == key.1);
                find(borrowed(sheet, &sheet_symbol_defs(sheet)))
                    .or_else(|| find(lend(project, |l| l.borrowed(sheet))))
                    .map(|loan| loan.text)
            });
        }
        let targets: Vec<WireKey> = net
            .iter()
            .copied()
            .filter(|k| {
                let same = || current.is_some() && wire(project, *k).and_then(text_of) == current.as_deref();
                *k == key || !named.contains(k) && !done.contains(k) && (whole || same())
            })
            .collect();
        let state = if fixed { WireNumberState::Issued } else { WireNumberState::Manual };
        let index = index.get_or_insert_with(|| nets.take_index(project));
        // 同じネットの残りの配線がその文字の番号を持っていれば、同じ番号にそろえる
        let chosen: HashSet<WireKey> = targets.iter().copied().collect();
        let shared = net
            .iter()
            .filter(|k| !text.is_empty() && !chosen.contains(k))
            .filter_map(|k| project.wire_numbers.get(&wire(project, *k)?.number?.id))
            .filter(|e| e.text == text)
            .min_by_key(|e| e.rank())
            .cloned();
        match shared {
            Some(entry) => {
                let entry = if entry.state == state { entry } else { change_state(project, &mut journal, index, entry, state) };
                for key in &targets {
                    index.point(project, &mut journal, *key, Some(&entry));
                }
            }
            None => assign(project, &mut journal, index, &targets, &text, state),
        }
        done.extend(targets);
    }
    // このコマンドの途中で付けて、後の指定で外した番号
    let unused: Vec<WireNumberId> = journal
        .slots
        .keys()
        .copied()
        .filter(|id| index.as_ref().is_some_and(|i| i.users.get(id).is_none_or(HashSet::is_empty)))
        .collect();
    if unused.is_empty() {
        nets.index = index.or(nets.index.take());
    }
    for id in unused {
        journal.set_entry(project, id, None);
    }
    journal.finish(project)
}

/// 線番の状態を変え、指している配線すべてへ写す。
fn change_state(
    project: &mut Project,
    journal: &mut Journal,
    index: &mut Index,
    entry: WireNumberEntry,
    state: WireNumberState,
) -> WireNumberEntry {
    let entry = WireNumberEntry { state, ..entry };
    journal.set_entry(project, entry.id, Some(entry.clone()));
    for key in index.users.get(&entry.id).cloned().unwrap_or_default() {
        index.point(project, journal, key, Some(&entry));
    }
    entry
}

/// 「すべて」の採番で振り直した配線の番号を「自動」にする。新しい番号が前と同じ文字でも、
/// 手動のままにしない。`fixed` の番号と確定の番号は変えない。
pub(crate) fn mark_renumbered(project: &mut Project, touched: &[WireKey], fixed: &BTreeSet<String>) -> Journal {
    let mut journal = Journal::default();
    let ids: BTreeSet<WireNumberId> =
        touched.iter().filter_map(|k| wire(project, *k)?.number.map(|r| r.id)).collect();
    let manual: Vec<WireNumberEntry> = ids
        .iter()
        .filter_map(|id| project.wire_numbers.get(id))
        .filter(|e| e.state == WireNumberState::Manual && !fixed.contains(&e.text))
        .cloned()
        .collect();
    if !manual.is_empty() {
        let mut index = Index::all(project);
        for entry in manual {
            change_state(project, &mut journal, &mut index, entry, WireNumberState::Auto);
        }
    }
    journal
}

/// [`Command::SetWireNumberState`] の中身: 選んだ線番の状態を変え、指している配線へ写す。
pub(crate) fn set_state(
    project: &mut Project,
    ids: &[WireNumberId],
    state: WireNumberState,
) -> crate::Result<(Vec<PatchOp>, Vec<Command>)> {
    if let Some(id) = ids.iter().find(|id| !project.wire_numbers.contains_key(id)) {
        return Err(crate::CoreError::InvalidCommand(format!("線番の表に無いidです: {id}")));
    }
    let mut journal = Journal::default();
    let mut index = Index::all(project);
    for id in ids {
        let entry = project.wire_numbers[id].clone();
        if entry.state != state {
            change_state(project, &mut journal, &mut index, entry, state);
        }
    }
    Ok(journal.finish(project))
}

fn consistent(project: &Project, w: &Wire) -> bool {
    match (text_of(w), w.number) {
        (None, None) => true,
        (Some(_), Some(r)) => project.wire_numbers.get(&r.id).is_some_and(|e| {
            w.net.as_ref() == Some(&e.text) && (e.state == WireNumberState::Issued) == w.net_fixed
        }),
        _ => false,
    }
}

/// 表と合っていない配線 (まだ [`reconcile`] していない書き換え)。
pub(crate) fn unsettled(project: &Project) -> Vec<WireKey> {
    all_wires(project).filter(|(_, w)| !consistent(project, w)).map(|(key, _)| key).collect()
}

/// 接続のデータが持つ線番 (接続ごとの採番)。
pub(crate) fn connection_numbers(project: &Project) -> impl Iterator<Item = WireNumberId> + '_ {
    project.connection_data.iter().filter_map(|e| e.data.number)
}

/// 表にある線番をすべて、使われているか調べる対象にするときの一覧。
pub(crate) fn all_numbers(project: &Project) -> HashSet<WireNumberId> {
    project.wire_numbers.keys().copied().collect()
}

/// 逆コマンドが覚えている配線のうち、いまは無いか別の番号になったものが指していた線番。
/// 編集で指されなくなった可能性があるのはこれだけ。
pub(crate) fn numbers_left(project: &Project, inverse: &[Command]) -> HashSet<WireNumberId> {
    let mut out = HashSet::new();
    let mut add = |sheet_id: SheetId, id: EntityId, number: Option<crate::wire_number::NumberRef>| {
        if let Some(r) = number {
            if wire(project, (sheet_id, id)).and_then(|w| w.number).map(|n| n.id) != Some(r.id) {
                out.insert(r.id);
            }
        }
    };
    for command in inverse {
        match command {
            Command::AddEntity { sheet_id, entity: Entity::Wire(w) }
            | Command::UpdateEntity { sheet_id, entity: Entity::Wire(w) } => add(*sheet_id, w.id, w.number),
            Command::RestoreSheet { sheet, .. } => {
                for e in sheet.entities.values() {
                    if let Entity::Wire(w) = e {
                        add(sheet.id, w.id, w.number);
                    }
                }
            }
            Command::RestoreWireNumbers { wires, .. } => wires.iter().for_each(|w| add(w.sheet_id, w.wire_id, w.number)),
            _ => {}
        }
    }
    out
}

/// 追加・更新のコマンドや採番が書き換えた配線の `net` / `net_fixed` を表へ反映する。
///
/// 同じネットで同じ文字を持つ配線は1つの線番を指す。ネットにその文字の線番があればそれを使い、
/// なければ、書き換えた配線だけが指していた線番の文字を変える (どちらもなければ新しい番号)。
/// 新しい番号と文字を変えた番号の状態は `state` (確定の印があれば発行済み)。
/// `left` の線番とこの処理で指されなくなった線番のうち、どの配線も指さないものを表から消す。
pub(crate) fn reconcile(
    project: &mut Project,
    nets: &mut NetCache,
    journal: &mut Journal,
    touched: &[WireKey],
    state: WireNumberState,
    mut left: HashSet<WireNumberId>,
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
            continue;
        }
        // 前の番号を写しただけの名前は、番号と一緒に消す
        let old = w.number.and_then(|r| project.wire_numbers.get(&r.id)).map(|e| e.text.as_str());
        let copied = w.net_name.is_some() && w.net_name.as_deref() == old && text_of(w) != old;
        let blank = text_of(w).is_none();
        if copied || blank {
            let mut new = fields(key, w);
            if copied {
                new.net_name = None;
            }
            if blank {
                new.number = None;
            }
            journal.set_wire(project, new);
        }
        if !blank {
            pending.push(key);
        }
    }
    if !pending.is_empty() {
        apply_pending(project, nets, journal, &pending, state);
    }
    left.extend(journal.left());
    if left.is_empty() {
        return;
    }
    for id in connection_numbers(project) {
        left.remove(&id);
    }
    for (_, w) in all_wires(project) {
        if w.number.is_some_and(|r| left.remove(&r.id)) && left.is_empty() {
            return;
        }
    }
    for id in left.into_iter().filter(|id| project.wire_numbers.contains_key(id)).collect::<BTreeSet<_>>() {
        journal.set_entry(project, id, None);
    }
}

fn apply_pending(
    project: &mut Project,
    nets: &mut NetCache,
    journal: &mut Journal,
    pending: &[WireKey],
    state: WireNumberState,
) {
    // まず書き換えた配線のあるシートだけを調べる
    let own: BTreeSet<SheetId> = pending.iter().map(|k| k.0).collect();
    let mut groups = nets.nets_within(project, &own);
    let mut group_of: HashMap<WireKey, usize> =
        groups.iter().enumerate().flat_map(|(i, g)| g.iter().map(move |k| (*k, i))).collect();
    let waiting: HashSet<WireKey> = pending.iter().copied().collect();
    // 同じ文字の線番が表にあるのに、そこのまとまりに見つからない配線と、同じ文字を2つのまとまりに書いた配線は、
    // ほかのシートを通ってつながっているかもしれない。そのネットだけを、ラベルをたどって調べる
    let texts: HashSet<&str> = project.wire_numbers.values().map(|e| e.text.as_str()).collect();
    let mut written: HashMap<&str, Option<usize>> = HashMap::new();
    let mut twice: HashSet<&str> = HashSet::new();
    for key in pending {
        let Some(text) = wire(project, *key).and_then(text_of) else { continue };
        let group = group_of.get(key).copied();
        if *written.entry(text).or_insert(group) != group {
            twice.insert(text);
        }
    }
    let elsewhere: Vec<WireKey> = pending
        .iter()
        .copied()
        .filter(|key| {
            let Some(text) = wire(project, *key).and_then(text_of) else { return false };
            let here = || {
                group_of.get(key).is_some_and(|&i| {
                    groups[i].iter().filter(|k| !waiting.contains(k)).any(|k| {
                        let entry = wire(project, *k).and_then(|w| w.number).and_then(|r| project.wire_numbers.get(&r.id));
                        entry.is_some_and(|e| e.text == text)
                    })
                })
            };
            twice.contains(text) || texts.contains(text) && !here()
        })
        .collect();
    drop((texts, written, twice));
    let mut walked: HashSet<WireKey> = HashSet::new();
    for key in elsewhere {
        if walked.contains(&key) {
            continue;
        }
        let net = nets.net_of(project, key);
        walked.extend(net.iter().copied());
        if group_of.get(&key).is_some_and(|&i| groups[i].len() == net.len()) {
            continue;
        }
        group_of.extend(net.iter().map(|k| (*k, groups.len())));
        groups.push(net.to_vec());
    }
    // (ネット, 文字) ごと。並びは書き換えた順 (採番の発行順が番号の発行順になる)
    let mut buckets: Vec<((Option<usize>, String), Vec<WireKey>)> = Vec::new();
    let mut place: HashMap<(Option<usize>, String), usize> = HashMap::new();
    for &key in pending {
        let Some(text) = wire(project, key).and_then(text_of) else { continue };
        let slot = (group_of.get(&key).copied(), text.to_string());
        match place.get(&slot) {
            Some(at) => buckets[*at].1.push(key),
            None => {
                place.insert(slot.clone(), buckets.len());
                buckets.push((slot, vec![key]));
            }
        }
    }
    let groups_used: BTreeSet<usize> = pending.iter().filter_map(|k| group_of.get(k).copied()).collect();
    let mut index = Index::new(project, groups_used.iter().flat_map(|i| &groups[*i]).chain(pending));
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
                    entry = change_state(project, journal, &mut index, entry, WireNumberState::Issued);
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

/// ファイルに残っている線番の抜け: 表に無い番号を指し、文字も書いていない配線。そのまま開くと、線番が
/// 知らないうちに消える。あれば、シートの名前と配線のidを挙げる。
pub(crate) fn missing_numbers(project: &Project) -> Option<String> {
    let lost: Vec<String> = project
        .sheets
        .iter()
        .flat_map(|s| s.entities.values().map(move |e| (s, e)))
        .filter_map(|(s, e)| match e {
            Entity::Wire(w) if text_of(w).is_none() => {
                w.number.filter(|r| !project.wire_numbers.contains_key(&r.id)).map(|_| format!("{} ({})", s.name, w.id))
            }
            _ => None,
        })
        .collect();
    let first = lost.first()?;
    Some(format!("ファイルが壊れています。{}本の配線の線番が、線番の表にありません (シートと配線: {first})", lost.len()))
}

/// 表の1件ずつを決まりに合わせる: idは表のキー、文字は前後の空白なし。文字の無い1件は捨てる。
fn repair_entries(project: &mut Project) {
    if project.wire_numbers.iter().all(|(id, e)| *id == e.id && !e.text.is_empty() && e.text.trim() == e.text) {
        return;
    }
    project.wire_numbers = std::mem::take(&mut project.wire_numbers)
        .into_iter()
        .map(|(id, e)| (id, WireNumberEntry { id, text: e.text.trim().to_string(), ..e }))
        .filter(|(_, e)| !e.text.is_empty())
        .collect();
}

/// 表の値を配線へ写す。表に無い番号を指す配線と、表と違う文字を書いた配線は、指すのをやめる
/// (`net` は残し、[`adopt`] が別の番号として拾う)。
pub(crate) fn sync(project: &mut Project) {
    let table = &project.wire_numbers;
    for entity in project.sheets.iter_mut().flat_map(|s| s.entities.values_mut()) {
        let Entity::Wire(w) = entity else { continue };
        let Some(r) = w.number else { continue };
        match table.get(&r.id).filter(|e| text_of(w).is_none_or(|t| t == e.text)) {
            Some(e) => {
                if w.net.as_ref() != Some(&e.text) {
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
/// 文字は変えない。ネットごと・文字ごとに1つの線番を作り、確定の印があれば発行済み、なければ手動。
/// 1つのネットに2種類の文字があれば2つの線番になり、これまで線番に使っていた文字 ([`wire_no_order`])
/// を先に発行する。`keep_names` なら、数字でない番号をネットの名前 ([`Wire::net_name`]) にも残す。
pub(crate) fn adopt(project: &mut Project, keep_names: bool) {
    repair_entries(project);
    sync(project);
    let raw = |w: &Wire| w.number.is_none() && text_of(w).is_some();
    if all_wires(project).any(|(_, w)| raw(w)) {
        adopt_raw(project, keep_names, raw);
        sync(project);
    }
    if !project.wire_numbers.is_empty() {
        let used: HashSet<WireNumberId> =
            all_wires(project).filter_map(|(_, w)| Some(w.number?.id)).chain(connection_numbers(project)).collect();
        project.wire_numbers.retain(|id, _| used.contains(id));
    }
}

fn adopt_raw(project: &mut Project, keep_names: bool, raw: impl Fn(&Wire) -> bool) {
    let sheets: Vec<&Sheet> = project.sheets.iter().collect();
    let mut groups = wire_groups(&sheets, project.wire_numbering.through_terminal);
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
    // 元のシートの線番: (シート, 文字) ごとに1件。複製シートは最後に調べるので、そのときに作れば足りる
    let mut originals: HashMap<SheetId, HashMap<String, WireNumberId>> = HashMap::new();
    for (_, group) in ordered {
        let mut texts: Vec<String> = group.iter().filter_map(|k| wire(project, *k).filter(|w| raw(w)).and_then(text_of)).map(str::to_string).collect();
        texts.sort_by(|a, b| wire_no_order(a, b));
        texts.dedup();
        for text in texts {
            let same: Vec<WireKey> =
                group.iter().copied().filter(|k| wire(project, *k).and_then(text_of) == Some(text.as_str())).collect();
            // 複製シート (整えの比較用) は、元のシートと同じ番号を指す
            let original = project.sheet(group[0].0).and_then(|s| s.variant_of);
            let shared = original.and_then(|id| {
                let numbers = originals.entry(id).or_insert_with(|| {
                    let mut numbers = HashMap::new();
                    for e in project.sheet(id).into_iter().flat_map(|s| s.entities.values()) {
                        if let Entity::Wire(w) = e {
                            if let (Some(text), Some(r)) = (text_of(w), w.number) {
                                numbers.entry(text.to_string()).or_insert(r.id);
                            }
                        }
                    }
                    numbers
                });
                numbers.get(&text).copied()
            });
            let present = same.iter().find_map(|k| wire(project, *k)?.number.map(|r| r.id));
            let fixed = same.iter().any(|k| wire(project, *k).is_some_and(|w| w.net_fixed));
            let mut entry = present.or(shared).and_then(|id| project.wire_numbers.get(&id).cloned()).unwrap_or_else(|| {
                let id = new_id(same.iter().map(|k| k.1).min(), &text, seq);
                let entry = WireNumberEntry { id, text: text.clone(), state: WireNumberState::Manual, seq };
                seq = seq.saturating_add(1);
                entry
            });
            if fixed {
                entry.state = WireNumberState::Issued;
            }
            project.wire_numbers.insert(entry.id, entry.clone());
            let name = keep_names && !crate::wire_no::is_generated_number(&text);
            for key in same {
                if let Some(w) = wire_mut(project, key) {
                    w.net = Some(text.clone());
                    w.number = Some(entry.reference());
                    w.net_fixed = entry.state == WireNumberState::Issued;
                    if name {
                        w.net_name = Some(text.clone());
                    }
                }
            }
        }
    }
}

/// 線番の無い配線が、同じネットのほかの配線から借りて表示する線番。
#[derive(Clone)]
struct Loan {
    wire: EntityId,
    text: String,
    /// 貸している線番 (表に無い番号ならNone)。
    number: Option<WireNumberId>,
}

/// 書いてある番号の中で勝つもの。
#[derive(Clone)]
pub(crate) struct Best {
    rank: (u8, u64),
    text: String,
    number: Option<WireNumberId>,
}

impl Best {
    fn beats(&self, other: &Best) -> bool {
        self.rank.cmp(&other.rank).then_with(|| wire_no_order(&self.text, &other.text)).is_lt()
    }

    fn lend(&self, wire: EntityId) -> Loan {
        Loan { wire, text: self.text.clone(), number: self.number }
    }
}

/// 線番の無い配線のうち、端子台の渡りを越えずに直接つながる配線に線番があるものと、その文字。
/// 2種類以上あるときは、状態・発行順で勝つ番号。
fn borrowed(sheet: &Sheet, symbols: &[SymbolDef]) -> Vec<Loan> {
    let wires = || sheet.entities.values().filter_map(|e| match e {
        Entity::Wire(w) => Some(w),
        _ => None,
    });
    if !wires().any(|w| text_of(w).is_some()) || wires().all(|w| text_of(w).is_some()) {
        return Vec::new();
    }
    let nets = extract_wire_nets_without_jumpers(sheet, symbols);
    nets.iter()
        .filter_map(|net| Some((net, best(sheet, net)?)))
        .flat_map(|(net, best)| blanks(sheet, net).map(|id| best.lend(id)).collect::<Vec<_>>())
        .collect()
}

fn sheet_wire<'a>(sheet: &'a Sheet, id: &EntityId) -> Option<&'a Wire> {
    match sheet.entities.get(id) {
        Some(Entity::Wire(w)) => Some(w),
        _ => None,
    }
}

/// ネットの配線のうち、線番の無いもの。
fn blanks<'a>(sheet: &'a Sheet, net: &'a Net) -> impl Iterator<Item = EntityId> + 'a {
    net.wire_ids.iter().copied().filter(|id| sheet_wire(sheet, id).and_then(text_of).is_none())
}

/// ネットの線番 (状態・発行順で勝つもの)。
fn best(sheet: &Sheet, net: &Net) -> Option<Best> {
    net.wire_ids
        .iter()
        .filter_map(|id| {
            best_of(sheet_wire(sheet, id)?)
        })
        .reduce(|held, next| if next.beats(&held) { next } else { held })
}

/// 配線に書いてある番号。
fn best_of(w: &Wire) -> Option<Best> {
    let rank = w.number.and_then(|r| r.rank).unwrap_or((u8::MAX, u64::MAX));
    Some(Best { rank, text: text_of(w)?.to_string(), number: w.number.map(|r| r.id) })
}

/// 渡りを越えないまとまりのうち、名前のあるもの。
struct NamedNet {
    names: BTreeSet<String>,
    wire_ids: Vec<EntityId>,
    best: Option<Best>,
}

fn named_nets(sheet: &Sheet, cross: &CrossCores) -> Vec<NamedNet> {
    let list = cross.netlist_without_jumpers(sheet);
    list.named()
        .filter(|(_, names)| !names.names.is_empty())
        .map(|(net, names)| NamedNet {
            names: names.names.clone(),
            wire_ids: net.wire_ids.clone(),
            best: best(sheet, net),
        })
        .collect()
}

/// ラベルでつながる別のシートから借りる線番。シート上で番号が1つも無いまとまりだけが借りる
/// (番号のあるまとまりは、ほかのシートを編集しても印字が変わらない)。
struct Lender<'a> {
    project: &'a Project,
    known: Lent,
}

/// [`Lender`] が調べたことの控え。同じ図面のシートを続けて描くあいだ使い回す ([`crate::derived`])。
#[derive(Clone, Default)]
pub(crate) struct Lent {
    /// 図面のどれかのシートでネット名の印が付ける名前。
    marks: Option<Arc<BTreeSet<String>>>,
    holders: Option<Arc<HashMap<String, Vec<SheetId>>>>,
    cross: Option<Arc<CrossCores>>,
    sheets: HashMap<SheetId, Arc<Vec<NamedNet>>>,
}

fn lend<R>(project: &Project, run: impl FnOnce(&mut Lender) -> R) -> R {
    crate::derived::with_lent(project, |known| {
        let mut lender = Lender { project, known: std::mem::take(known) };
        let out = run(&mut lender);
        *known = lender.known;
        out
    })
}

impl Lender<'_> {
    /// 図面のどれかのシート (と `sheet`) で、ネット名の印が付ける名前。
    fn marks(&mut self, sheet: &Sheet, symbols: &[SymbolDef]) -> BTreeSet<String> {
        let project = self.project;
        let all = self.known.marks.get_or_insert_with(|| {
            Arc::new(project.real_sheets().flat_map(|s| mark_names(s, &sheet_symbol_defs(s))).collect())
        });
        let mut out = mark_names(sheet, symbols);
        if !sheet.is_variant() {
            out.extend(all.iter().cloned());
        }
        out
    }

    fn sheet(&mut self, sheet: &Sheet) -> Arc<Vec<NamedNet>> {
        let cross = self.cross();
        Arc::clone(self.known.sheets.entry(sheet.id).or_insert_with(|| Arc::new(named_nets(sheet, &cross))))
    }

    /// シートをまたぐケーブルの芯。
    fn cross(&mut self) -> Arc<CrossCores> {
        let project = self.project;
        Arc::clone(self.known.cross.get_or_insert_with(|| Arc::new(CrossCores::collect(project.real_sheets()))))
    }

    /// `sheet` の配線と、借りる線番の文字。
    fn borrowed(&mut self, sheet: &Sheet) -> Vec<Loan> {
        let project = self.project;
        let blank = |e: &Entity| matches!(e, Entity::Wire(w) if text_of(w).is_none());
        if project.wire_numbers.is_empty()
            || sheet.is_variant()
            || !project.real_sheets().any(|s| s.id != sheet.id)
            || !sheet.entities.values().any(blank)
            || sheet_names(sheet).is_empty() && !self.cross().touches(sheet)
        {
            return Vec::new();
        }
        let own = self.sheet(sheet);
        let waiting: Vec<usize> =
            (0..own.len()).filter(|&i| own[i].best.is_none() && !own[i].wire_ids.is_empty()).collect();
        if waiting.is_empty() {
            return Vec::new();
        }
        // 借りたいまとまりの名前から、届くシートをすべて調べる
        let mut lists = vec![Arc::clone(&own)];
        let mut visited = BTreeSet::from([sheet.id]);
        let mut seen: BTreeSet<String> = BTreeSet::new();
        let mut names: Vec<String> = waiting.iter().flat_map(|&i| own[i].names.iter().cloned()).collect();
        let cross = self.cross();
        while !names.is_empty() {
            let holders = Arc::clone(self.known.holders.get_or_insert_with(|| Arc::new(name_holders(project, &cross))));
            // 名前の一覧で届くシートをまとめて調べる (電源のラベルは全シートにあることが多い)
            let mut reached: Vec<&Sheet> = Vec::new();
            for name in names.drain(..).filter(|name| seen.insert(name.clone())) {
                let ids = holders.get(&name).into_iter().flatten();
                reached.extend(ids.filter_map(|id| project.sheet(*id)).filter(|s| visited.insert(s.id)));
            }
            let unknown: Vec<&Sheet> = reached.iter().copied().filter(|s| !self.known.sheets.contains_key(&s.id)).collect();
            for (sheet, nets) in unknown.iter().zip(per_sheet(&unknown, |s| named_nets(s, &cross))) {
                self.known.sheets.insert(sheet.id, Arc::new(nets));
            }
            for other in reached {
                let list = self.sheet(other);
                names.extend(list.iter().flat_map(|n| n.names.iter().cloned()));
                lists.push(list);
            }
        }
        let nets: Vec<&NamedNet> = lists.iter().flat_map(|l| l.iter()).collect();
        let roots = merge_by_name(&nets.iter().map(|n| &n.names).collect::<Vec<_>>());
        let mut winners: HashMap<usize, &Best> = HashMap::new();
        for (net, root) in nets.iter().zip(&roots) {
            let Some(candidate) = &net.best else { continue };
            let held = winners.entry(*root).or_insert(candidate);
            if candidate.beats(held) {
                *held = candidate;
            }
        }
        // このシートのまとまりは `nets` の先頭に同じ順で並ぶ
        waiting
            .iter()
            .filter_map(|&i| Some((i, winners.get(&roots[i])?)))
            .flat_map(|(i, won)| own[i].wire_ids.iter().map(|id| won.lend(*id)))
            .collect()
    }
}

/// 線番の無い配線が表示に借りている線番のうち、編集のあとも残すもの ([`heirs`])。
#[derive(Default)]
pub(crate) struct Heirs {
    loans: Vec<(WireKey, WireNumberId)>,
    /// シートを削除する編集。貸している配線が残っていても、つながりが消えて表示できなくなれば引き継ぐ。
    sheet_removed: bool,
}

/// シート `ids` の線番の無い配線と、借りている線番。
fn loans(project: &Project, ids: &BTreeSet<SheetId>) -> Vec<(WireKey, WireNumberId)> {
    lend(project, |lender| {
        let mut out = Vec::new();
        for sheet in project.sheets.iter().filter(|s| ids.contains(&s.id)) {
            let own = borrowed(sheet, &sheet_symbol_defs(sheet));
            let list = on_own_side(project, sheet, own.into_iter().chain(lender.borrowed(sheet)).collect());
            out.extend(list.into_iter().filter_map(|loan| Some(((sheet.id, loan.wire), loan.number?))));
        }
        out
    })
}

/// 配線 `removed` を消すと図面から消えてしまう線番を、表示に借りている残りの配線。編集の前に調べる。
/// 番号を書いた配線がほかに残るなら (`sheet_removed` を除いて) 調べない。
pub(crate) fn heirs(project: &Project, removed: &HashSet<WireKey>, sheet_removed: bool) -> Heirs {
    if removed.is_empty() || project.wire_numbers.is_empty() {
        return Heirs::default();
    }
    let mut last: HashSet<WireNumberId> = removed.iter().filter_map(|k| Some(wire(project, *k)?.number?.id)).collect();
    // 接続が持つ番号は、その接続のもの。ネットの残りの配線へは移さない
    let held: HashSet<WireNumberId> = connection_numbers(project).collect();
    last.retain(|id| !held.contains(id));
    if last.is_empty() && !sheet_removed {
        return Heirs::default();
    }
    let mut blank: BTreeSet<SheetId> = BTreeSet::new();
    for (key, w) in all_wires(project).filter(|(key, _)| !removed.contains(key)) {
        match w.number {
            Some(r) => {
                last.remove(&r.id);
            }
            None if text_of(w).is_none() => {
                blank.insert(key.0);
            }
            None => {}
        }
    }
    if blank.is_empty() || last.is_empty() && !sheet_removed {
        return Heirs::default();
    }
    let mut loans = loans(project, &blank);
    loans.retain(|(key, id)| !removed.contains(key) && !held.contains(id) && (sheet_removed || last.contains(id)));
    Heirs { loans, sheet_removed }
}

/// [`heirs`] の配線のうち、番号を表示できなくなったものに、その番号を書く。編集のあとに呼ぶ。
pub(crate) fn inherit(project: &mut Project, journal: &mut Journal, heirs: &Heirs) {
    if heirs.loans.is_empty() {
        return;
    }
    let still: HashSet<(WireKey, WireNumberId)> = if heirs.sheet_removed {
        let sheets = heirs.loans.iter().map(|(key, _)| key.0).collect();
        loans(project, &sheets).into_iter().collect()
    } else {
        // 同じ編集で引き直した配線が、番号を引き継いでいることがある
        let used: HashSet<WireNumberId> = all_wires(project).filter_map(|(_, w)| Some(w.number?.id)).collect();
        heirs.loans.iter().copied().filter(|(_, id)| used.contains(id)).collect()
    };
    for (key, id) in heirs.loans.iter().filter(|loan| !still.contains(loan)) {
        let blank = wire(project, *key).is_some_and(|w| w.number.is_none() && text_of(w).is_none());
        if let Some(entry) = project.wire_numbers.get(id).filter(|_| blank).cloned() {
            journal.point(project, *key, Some(&entry));
        }
    }
}

/// 端子台の端子で番号を変える書式では、端子の反対側の番号を借りない。同じ側に番号があれば、それを借りる。
fn on_own_side(project: &Project, sheet: &Sheet, list: Vec<Loan>) -> Vec<Loan> {
    if list.is_empty() || project.wire_numbering.through_terminal == ThroughTerminal::Keep {
        return list;
    }
    let best = crate::derived::side_numbers(project, sheet.is_variant().then_some(sheet.id), || side_numbers(project, sheet));
    let own = |loan: &Loan| best.get(&(sheet.id, loan.wire)).map(|b| b.lend(loan.wire));
    list.iter().filter_map(own).collect()
}

/// 番号のある側の配線 → その側の番号のうち勝つもの。
pub(crate) type SideNumbers = HashMap<WireKey, Best>;

fn side_numbers(project: &Project, sheet: &Sheet) -> SideNumbers {
    let sheets: Vec<&Sheet> = match sheet.is_variant() {
        true => vec![sheet],
        false => project.real_sheets().collect(),
    };
    let sides = crate::connection::wire_sides(&sheets);
    let mut best: HashMap<usize, Best> = HashMap::new();
    for (key, side) in &sides {
        let Some(found) = wire(project, *key).and_then(best_of) else { continue };
        let held = best.entry(*side).or_insert_with(|| found.clone());
        if found.beats(held) {
            *held = found;
        }
    }
    sides.into_iter().filter_map(|(key, side)| Some((key, best.get(&side)?.clone()))).collect()
}

fn written<'a>(sheet: Cow<'a, Sheet>, list: Vec<Loan>) -> Cow<'a, Sheet> {
    if list.is_empty() {
        return sheet;
    }
    let mut out = sheet.into_owned();
    for loan in list {
        if let Some(Entity::Wire(w)) = out.entities.get_mut(&loan.wire) {
            w.net = Some(loan.text);
        }
    }
    Cow::Owned(out)
}

/// 番号が1つも無い電源・接地のまとまりの配線に、番号の代わりに書く名前を写す。番号は持たせない。
/// 名前は番号を書く所に出すものなので、線番が1つも無い図面には写さない。
fn supply_named<'a>(project: &Project, sheet: Cow<'a, Sheet>, symbols: &[SymbolDef]) -> Cow<'a, Sheet> {
    if project.wire_numbers.is_empty()
        || !sheet.entities.values().any(|e| matches!(e, Entity::Wire(w) if text_of(w).is_none()))
    {
        return sheet;
    }
    let own_marks = !mark_names(&sheet, symbols).is_empty();
    let marks = lend(project, |l| l.marks(&sheet, symbols));
    let labelled = |e: &Entity| matches!(e, Entity::NetLabel(l) if is_supply_name(&l.name) || marks.contains(l.name.trim()));
    if !own_marks && !sheet.entities.values().any(labelled) {
        return sheet;
    }
    // 採番と同じく、端子台の渡りの先も同じ電源のネット
    let named = sheet_netlist(&sheet, symbols, false);
    let names: HashMap<EntityId, &String> = named
        .named()
        .filter_map(|(net, names)| Some((net, supply_name(&names.names, &marks)?)))
        .flat_map(|(net, name)| net.wire_ids.iter().map(move |id| (*id, name)))
        .collect();
    let list = extract_wire_nets_without_jumpers(&sheet, symbols);
    let loans: Vec<Loan> = list
        .iter()
        .filter_map(|net| {
            let name = *names.get(net.wire_ids.first()?)?;
            net.wire_ids.iter().all(|id| sheet_wire(&sheet, id).and_then(text_of).is_none()).then_some((net, name))
        })
        .flat_map(|(net, name)| net.wire_ids.iter().map(|id| Loan { wire: *id, text: name.clone(), number: None }))
        .collect();
    written(sheet, loans)
}

/// 図面に描く形のシート。番号が1つも無いまとまりに、ラベルでつながる別のシートの番号を写す。
/// 画面・SVG・PDF・DXF・KiCad・ネットリストが使う。写すものが無ければそのまま返す。
/// 番号の無い電源・接地のまとまりには名前を写す。
pub fn printed_sheet<'a>(project: &Project, sheet: &'a Sheet) -> Cow<'a, Sheet> {
    printed_with(project, sheet, &crate::connection_number::drawn(project))
}

fn printed_with<'a>(project: &Project, sheet: &'a Sheet, drawn: &crate::connection_number::Drawn) -> Cow<'a, Sheet> {
    let loans = on_own_side(project, sheet, lend(project, |l| l.borrowed(sheet)));
    let mine = |id: EntityId| drawn.placed.contains(&(sheet.id, id)) || drawn.unnumbered.contains(&(sheet.id, id));
    let numbered = written(Cow::Borrowed(sheet), loans.into_iter().filter(|loan| !mine(loan.wire)).collect());
    let mut printed = shown_by_rule(project, supply_named(project, numbered, &sheet_symbol_defs(sheet)));
    // 番号を持つ接続の配線には、電源・接地の名前を重ねて書かない
    let named = |key: &&WireKey| {
        key.0 == sheet.id && sheet_wire(&printed, &key.1).and_then(text_of).is_some() && wire(project, **key).and_then(text_of).is_none()
    };
    let bare: Vec<EntityId> = drawn.bare.iter().filter(named).map(|key| key.1).collect();
    for id in bare {
        if let Some(Entity::Wire(w)) = printed.to_mut().entities.get_mut(&id) {
            w.net = None;
        }
    }
    if drawn.placements.iter().any(|p| p.sheet_id == sheet.id) {
        printed.to_mut().connection_numbers = drawn.placements.iter().filter(|p| p.sheet_id == sheet.id).cloned().collect();
    }
    printed
}

/// 線番を配線ごとに描く書式なら、印刷する写しに印を付ける。
fn shown_by_rule<'a>(project: &Project, mut sheet: Cow<'a, Sheet>) -> Cow<'a, Sheet> {
    if project.wire_numbering.show == Show::EveryWire {
        sheet.to_mut().every_wire_number = true;
    }
    sheet
}

/// [`printed_sheet`] と同じ形を、まだ図面へ書いていないシート (引き直し・並べ直し・下書きの案) で作る。
/// 同じidの元のシートを調べた結果は使わない。
pub fn printed_plan<'a>(project: &Project, sheet: &'a Sheet) -> Cow<'a, Sheet> {
    let loans = on_own_side(project, sheet, Lender { project, known: Default::default() }.borrowed(sheet));
    shown_by_rule(project, supply_named(project, written(Cow::Borrowed(sheet), loans), &sheet_symbol_defs(sheet)))
}

/// 古い形式のファイルを開いたときの知らせ: 線番の無い配線に、ほかのシートの線番を印字するシートと、その番号。
/// 前の版では何も印字しなかった所なので、配った図面と見比べられるように挙げる。
pub(crate) fn borrowing_note(project: &Project) -> Option<crate::lang::Text> {
    let sheets: Vec<String> = lend(project, |lender| {
        let mut out = Vec::new();
        for sheet in project.real_sheets() {
            let mut texts: Vec<String> = lender.borrowed(sheet).into_iter().map(|loan| loan.text).collect();
            texts.sort_by(|a, b| wire_no_order(a, b));
            texts.dedup();
            if !texts.is_empty() {
                out.push(format!("{} ({})", sheet.name, texts.join(", ")));
            }
        }
        out
    });
    (!sheets.is_empty()).then(|| {
        crate::lang::Text::new(
            format!("ネットラベルでつながるほかのシートの線番を、線番の無い配線にも印字します: {}。配線には線番を保存していません", sheets.join("、")),
            format!("Wire numbers from other sheets connected by net labels are also printed on wires with no number: {}. The numbers are not stored on the wires", sheets.join(", ")),
        )
    })
}

/// 画面に描く線番 ([`number_labels`]) を、別のシートから借りる番号も含めて返す。
pub fn project_number_labels(project: &Project, sheet: &Sheet) -> Vec<WireNumberLabel> {
    let list = on_own_side(project, sheet, lend(project, |l| l.borrowed(sheet)));
    let drawn = crate::connection_number::drawn(project);
    let printed = printed_with(project, sheet, &drawn);
    let blank = |id: &EntityId| sheet_wire(sheet, id).and_then(text_of).is_none();
    let lent: HashSet<EntityId> = list
        .iter()
        .map(|loan| loan.wire)
        .chain(printed.entities.keys().copied().filter(|id| sheet_wire(&printed, id).and_then(text_of).is_some() && blank(id)))
        .collect();
    let mut labels = number_labels(&printed, &sheet_symbol_defs(&printed));
    for label in labels.iter_mut().filter(|l| l.wire_ids.iter().all(|id| lent.contains(id))) {
        label.borrowing_wire_ids = label.wire_ids.clone();
    }
    if project.wire_numbering.through_terminal == ThroughTerminal::Change {
        // 端子の同じ側の配線だけが、番号を借りる
        let nets = extract_wire_nets_without_jumpers(&printed, &sheet_symbol_defs(&printed));
        for label in labels.iter_mut().filter(|l| !l.wire_ids.iter().all(|id| lent.contains(id))) {
            let net = nets.iter().find(|n| label.wire_ids.first().is_some_and(|id| n.wire_ids.contains(id)));
            let loans = net.into_iter().flat_map(|n| blanks(&printed, n));
            let loans = loans.map(|id| Loan { wire: id, text: label.number.clone(), number: None }).collect();
            let own = on_own_side(project, sheet, loans).into_iter().filter(|l| l.text == label.number).map(|l| l.wire);
            label.borrowing_wire_ids = own.collect();
        }
    }
    // 自分の番号を持つ接続の配線と、番号の無い接続の配線は、まとまりのほかの番号を使わない
    if !drawn.bare.is_empty() || !drawn.unnumbered.is_empty() {
        for label in &mut labels {
            let own = |id: &EntityId| {
                let key = (sheet.id, *id);
                drawn.bare.contains(&key) || drawn.unnumbered.contains(&key) && !label.wire_ids.contains(id)
            };
            let kept = label.borrowing_wire_ids.iter().copied().filter(|id| !own(id)).collect();
            label.borrowing_wire_ids = kept;
        }
    }
    labels.extend(printed.connection_numbers.iter().map(|p| WireNumberLabel {
        number: p.text.clone(),
        wire_ids: p.wire_ids.clone(),
        borrowing_wire_ids: Vec::new(),
        segment: Some([p.a, p.b]),
        number_id: Some(p.number),
    }));
    labels
}

/// 帳票に出す形のシート。線番の無い配線に、同じまとまりの線番を写す。写すものが無ければそのまま返す。
pub fn shown_sheet<'a>(sheet: &'a Sheet, symbols: &[SymbolDef]) -> Cow<'a, Sheet> {
    written(Cow::Borrowed(sheet), borrowed(sheet, symbols))
}

/// 帳票に出す形の図面 ([`shown_sheet`] を全シートに。番号の無いまとまりはラベルでつながるシートから借りる)。
pub fn shown(project: &Project) -> Cow<'_, Project> {
    crate::derived::shared(project, || shown_in(project))
}

fn shown_in(project: &Project) -> Cow<'_, Project> {
    let mut out = Cow::Borrowed(project);
    let lent: Vec<Vec<Loan>> = lend(project, |l| project.sheets.iter().map(|s| l.borrowed(s)).collect());
    for ((i, sheet), lent) in project.sheets.iter().enumerate().zip(lent) {
        let symbols = sheet_symbol_defs(sheet);
        let own = on_own_side(project, sheet, borrowed(sheet, &symbols));
        let numbered = written(written(Cow::Borrowed(sheet), own), on_own_side(project, sheet, lent));
        if let Cow::Owned(sheet) = supply_named(project, numbered, &symbols) {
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
    /// 接続ごとの線番を描く線分 (両端)。無ければ`wire_ids`の一番長い線分に描く。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub segment: Option<[Point; 2]>,
    /// `segment` に描く番号のid (配線は番号を指していない)。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number_id: Option<WireNumberId>,
}

/// シートに描く線番 (印刷と同じまとまり: [`crate::svg::wires_by_number`])。
pub fn number_labels(sheet: &Sheet, symbols: &[SymbolDef]) -> Vec<WireNumberLabel> {
    if !sheet.entities.values().any(|e| matches!(e, Entity::Wire(w) if text_of(w).is_some())) {
        return Vec::new();
    }
    let nets = extract_wire_nets_without_jumpers(sheet, symbols);
    // 配線 → それを含むネット
    let net_of: HashMap<EntityId, &Net> = nets.iter().flat_map(|n| n.wire_ids.iter().map(move |id| (*id, n))).collect();
    crate::svg::group_by_number(sheet, &nets)
        .into_iter()
        .map(|(number, wire_ids)| {
            let net = wire_ids.first().and_then(|id| net_of.get(id)).copied();
            let borrowing_wire_ids = net
                .filter(|net| best(sheet, net).is_some_and(|b| b.text == number))
                .map(|net| blanks(sheet, net).collect())
                .unwrap_or_default();
            WireNumberLabel { number: number.to_string(), wire_ids, borrowing_wire_ids, segment: None, number_id: None }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sheets(count: usize) -> Vec<Sheet> {
        let template = Project::new("t").sheets.remove(0);
        (0..count).map(|n| Sheet { name: n.to_string(), ..template.clone() }).collect()
    }

    /// The sheets of a large drawing are examined side by side, and the results always come back in the order of the sheets.
    /// 枚数の多い図面のシートは並べて調べますが、結果は必ずシートの順に戻ります。
    #[test]
    fn sheets_examined_side_by_side_come_back_in_order() {
        let sheets = sheets(40);
        let names = per_sheet(&sheets.iter().collect::<Vec<_>>(), |s| {
            // 先のシートほど時間をかける
            let turn: u64 = s.name.parse().unwrap();
            std::thread::sleep(std::time::Duration::from_micros(400 - 10 * turn));
            s.name.clone()
        });
        assert_eq!(names, sheets.iter().map(|s| s.name.clone()).collect::<Vec<_>>());
    }

    /// When examining one sheet fails, the whole examination fails instead of returning a drawing with a missing sheet.
    /// 1枚のシートの調べが失敗したら、そのシートを抜かした結果を返さず、全体が失敗します。
    #[test]
    fn a_failure_on_one_sheet_is_not_hidden() {
        let sheets = sheets(8);
        let list: Vec<&Sheet> = sheets.iter().collect();
        let run = || per_sheet(&list, |s| assert_ne!(s.name, "5"));
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)).is_err());
    }
}

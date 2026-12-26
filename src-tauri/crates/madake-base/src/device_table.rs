//! 機器表を保つ処理 (設計 `2026-12-25-device-model-design.md`)。型は [`crate::device`]。
//!
//! 参照記号のあるシンボル (ネットの印を除く) は必ず1台の機器を指し、参照記号はその機器のタグの写しになる。
//! 参照記号だけを送る利用側のために、編集のあとに [`reconcile`] が機器を付け替える。1つの機器を分け合える
//! シンボルは、参照記号の重複の検査 ([`crate::verify`]) と同じ組だけ ([`ShareClass`])。

use std::collections::{BTreeMap, BTreeSet, HashMap};

use uuid::Uuid;

use crate::command::{Command, PatchOp};
use crate::device::*;
use crate::model::*;
use crate::symbol::SymbolDef;
use crate::Result;

/// 機器のidをシンボルのidから作るときに混ぜる値 (シンボルと同じidにしないため)。
const DEVICE_ID_MASK: u128 = 0x6d64_6b64_6576_6963_6500_0000_0000_0001;

// ---------------------------------------------------------------------------
// 導き出すもの

/// 機器を描いているシンボル1個。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placement {
    pub sheet_id: SheetId,
    pub entity_id: EntityId,
    pub function: Option<String>,
    /// 整え案 (比較用) のシートにある。数えるときは飛ばす。
    pub variant: bool,
}

/// 機器ごとの配置と、タグからの引き当て。プロジェクトだけから決まる (保存しない)。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeviceIndex {
    /// すべての機器。配置の無い機器は空の一覧。一覧はシートの並び順、同じシートではエンティティid順。
    pub placements: BTreeMap<DeviceId, Vec<Placement>>,
    /// タグ (製品の側面) → 機器。移行した図面では1つのタグに複数台あることがある。
    pub by_tag: BTreeMap<String, Vec<DeviceId>>,
}

impl DeviceIndex {
    /// そのタグの機器が1台だけならそのid。
    pub fn only(&self, tag: &str) -> Option<DeviceId> {
        only(&self.by_tag, tag)
    }
}

fn only(by_tag: &BTreeMap<String, Vec<DeviceId>>, tag: &str) -> Option<DeviceId> {
    match by_tag.get(tag.trim()).map(Vec::as_slice) {
        Some([id]) => Some(*id),
        _ => None,
    }
}

fn tags(project: &Project) -> BTreeMap<String, Vec<DeviceId>> {
    let mut by_tag: BTreeMap<String, Vec<DeviceId>> = BTreeMap::new();
    for device in project.devices.values() {
        by_tag.entry(device.tag.product.clone()).or_default().push(device.id);
    }
    by_tag
}

/// プロジェクトの機器の索引を作る。
pub fn device_index(project: &Project) -> DeviceIndex {
    let mut index = DeviceIndex {
        placements: project.devices.keys().map(|id| (*id, Vec::new())).collect(),
        by_tag: tags(project),
    };
    for sheet in &project.sheets {
        for entity in sheet.entities.values() {
            let Entity::Symbol(s) = entity else { continue };
            let Some(list) = s.device.and_then(|d| index.placements.get_mut(&d)) else { continue };
            list.push(Placement {
                sheet_id: sheet.id,
                entity_id: s.id,
                function: s.function.clone(),
                variant: sheet.is_variant(),
            });
        }
    }
    index
}

// ---------------------------------------------------------------------------
// シンボルの分類

/// 1つの機器を分け合える種類。
#[derive(Debug, Clone, PartialEq, Eq)]
enum ShareClass {
    /// リレー (コイル1個までと接点)。
    Relay { coil: bool },
    /// かみ合わせの片側。
    Mate,
    /// 部分表示のブロック。
    View,
    /// PLCモジュール (別々のモジュールは分け合えない)。
    Plc,
    /// 貫通のシンボル (同じ種類どうし)。
    Through(String),
    /// それ以外は1台に1個。
    Single,
}

#[derive(Debug, Clone, Default)]
struct Info {
    net_mark: bool,
    through: bool,
    category: String,
}

/// シンボル定義の引き当て (1回の処理の間だけ覚える)。
struct Defs {
    /// 移行では同梱と動的生成の定義だけを使う (どの端末でも同じ結果になるように)。
    bundled_only: bool,
    builtin: Option<Vec<SymbolDef>>,
    cache: HashMap<String, Info>,
}

impl Defs {
    fn new(bundled_only: bool) -> Self {
        Self { bundled_only, builtin: None, cache: HashMap::new() }
    }

    fn info(&mut self, symbol_id: &str) -> Info {
        if let Some(info) = self.cache.get(symbol_id) {
            return info.clone();
        }
        let builtin = self.builtin.get_or_insert_with(crate::symbol::builtin_symbols);
        let of = |d: &SymbolDef| Info { net_mark: d.is_net_mark(), through: d.through, category: d.category.clone() };
        let info = builtin
            .iter()
            .find(|d| d.id == symbol_id)
            .map(of)
            .or_else(|| crate::symbol::dynamic_symbol(symbol_id).as_ref().map(of))
            .or_else(|| (!self.bundled_only).then(|| crate::symbol_library::find(symbol_id)).flatten().as_ref().map(of))
            .unwrap_or_default();
        self.cache.insert(symbol_id.to_string(), info.clone());
        info
    }

    /// 機器を持つべき参照記号 (前後の空白を除く)。空の参照記号とネットの印はNone。
    fn tag_of<'a>(&mut self, s: &'a SymbolInstance) -> Option<&'a str> {
        let tag = s.reference.trim();
        (!tag.is_empty() && !self.info(&s.symbol_id).net_mark).then_some(tag)
    }

    fn class(&mut self, s: &SymbolInstance) -> ShareClass {
        if crate::plc::is_plc_module(&s.symbol_id) {
            return ShareClass::Plc;
        }
        if crate::block::is_view(s) {
            return ShareClass::View;
        }
        if crate::mate::is_mate_half(&s.symbol_id) {
            return ShareClass::Mate;
        }
        let info = self.info(&s.symbol_id);
        if info.through {
            ShareClass::Through(s.symbol_id.clone())
        } else if info.category == "relay" {
            let coil = crate::relay_xref::relay_role(&s.symbol_id) == Some(crate::relay_xref::RelayRole::Coil);
            ShareClass::Relay { coil }
        } else {
            ShareClass::Single
        }
    }

    fn kind(&mut self, s: &SymbolInstance) -> DeviceKind {
        let id = s.symbol_id.as_str();
        if crate::plc::is_plc_module(id) {
            DeviceKind::PlcModule
        } else if id == crate::block::BLOCK_SYMBOL_ID {
            DeviceKind::Block
        } else if id.starts_with("terminal_block") {
            DeviceKind::TerminalStrip
        } else if id.starts_with("connector_") {
            DeviceKind::Connector
        } else if id.contains("contactor") {
            DeviceKind::Contactor
        } else if id.contains("breaker") {
            DeviceKind::Breaker
        } else {
            let info = self.info(id);
            match info.category.as_str() {
                _ if info.through => DeviceKind::Connector,
                "relay" => DeviceKind::Relay,
                "switch" => DeviceKind::Switch,
                _ => DeviceKind::General,
            }
        }
    }

    /// これらのシンボルが1台の機器を分け合えるか。
    fn compatible(&mut self, members: &[&SymbolInstance]) -> bool {
        let [first, _, ..] = members else { return true };
        let class = self.class(first);
        let classes: Vec<ShareClass> = members.iter().map(|s| self.class(s)).collect();
        match class {
            ShareClass::Single => false,
            ShareClass::Relay { .. } => {
                classes.iter().all(|c| matches!(c, ShareClass::Relay { .. }))
                    && classes.iter().filter(|c| matches!(c, ShareClass::Relay { coil: true })).count() <= 1
            }
            ShareClass::Plc => {
                classes.iter().all(|c| *c == ShareClass::Plc)
                    && !members.iter().enumerate().any(|(i, a)| {
                        members[i + 1..].iter().any(|b| crate::plc::separate_modules(a, b))
                    })
            }
            class => classes.iter().all(|c| *c == class),
        }
    }
}

fn mate_function(symbol_id: &str) -> Option<&'static str> {
    match symbol_id {
        "connector_plug" => Some(PLUG_FUNCTION),
        "connector_socket" => Some(SOCKET_FUNCTION),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// 図面の中のシンボルの場所

/// (シートの位置, エンティティid)。並びは「シートの並び順、同じシートではid順」。
type Loc = (usize, EntityId);

fn symbol(project: &Project, (sheet, id): Loc) -> &SymbolInstance {
    match &project.sheets[sheet].entities[&id] {
        Entity::Symbol(s) => s,
        _ => unreachable!("シンボルの場所だけを覚える"),
    }
}

fn symbol_mut(project: &mut Project, (sheet, id): Loc) -> &mut SymbolInstance {
    match project.sheets[sheet].entities.get_mut(&id) {
        Some(Entity::Symbol(s)) => s,
        _ => unreachable!("シンボルの場所だけを覚える"),
    }
}

fn symbols(project: &Project) -> impl Iterator<Item = (Loc, &SymbolInstance)> {
    project.sheets.iter().enumerate().flat_map(|(i, sheet)| {
        sheet.entities.iter().filter_map(move |(id, e)| match e {
            Entity::Symbol(s) => Some(((i, *id), s)),
            _ => None,
        })
    })
}

/// 機器 → 描いているシンボルの場所 (`skip`のシンボルは数えない)。
fn occupancy(project: &Project, skip: &BTreeSet<EntityId>) -> HashMap<DeviceId, Vec<Loc>> {
    let mut out: HashMap<DeviceId, Vec<Loc>> = HashMap::new();
    for (loc, s) in symbols(project) {
        if let Some(device) = s.device.filter(|_| !skip.contains(&loc.1)) {
            out.entry(device).or_default().push(loc);
        }
    }
    out
}

/// 機器の表と、分け合いの判定に使うもの。
struct Table<'a> {
    project: &'a mut Project,
    defs: Defs,
    occupants: HashMap<DeviceId, Vec<Loc>>,
    by_tag: BTreeMap<String, Vec<DeviceId>>,
    /// 触った機器の、触る前の状態 (無かった機器はNone)。
    before: BTreeMap<DeviceId, Option<Device>>,
}

impl<'a> Table<'a> {
    fn new(project: &'a mut Project, defs: Defs, skip: &BTreeSet<EntityId>) -> Self {
        let occupants = occupancy(project, skip);
        let by_tag = tags(project);
        Self { project, defs, occupants, by_tag, before: BTreeMap::new() }
    }

    fn touch(&mut self, id: DeviceId) {
        let devices = &self.project.devices;
        self.before.entry(id).or_insert_with(|| devices.get(&id).cloned());
    }

    fn tag_matches(&self, id: DeviceId, tag: &str) -> bool {
        self.project.devices.get(&id).is_some_and(|d| d.tag.product == tag)
    }

    /// 機器を作る。idは最初に描くシンボル`first`のidから作る (同じ図面の移行が毎回同じidになるように)。
    fn create(&mut self, tag: &str, kind: DeviceKind, first: Loc) -> DeviceId {
        // ponytail: 作るたびにdevicesを引くだけ。取り除いた機器のidは再び使われ得る
        let mut n = first.1.as_u128() ^ DEVICE_ID_MASK;
        while self.project.devices.contains_key(&Uuid::from_u128(n)) {
            n = n.wrapping_add(1);
        }
        let id = Uuid::from_u128(n);
        self.touch(id);
        let tag = DeviceTag { product: tag.to_string(), ..Default::default() };
        self.by_tag.entry(tag.product.clone()).or_default().push(id);
        let device = Device {
            id,
            tag,
            tag_fixed: false,
            kind,
            parts: Vec::new(),
            description: String::new(),
            attrs: BTreeMap::new(),
            functions: Vec::new(),
        };
        self.project.devices.insert(id, device);
        id
    }

    fn rename(&mut self, id: DeviceId, tag: &str) {
        self.touch(id);
        let Some(device) = self.project.devices.get_mut(&id) else { return };
        let old = std::mem::replace(&mut device.tag.product, tag.to_string());
        if let Some(list) = self.by_tag.get_mut(&old) {
            list.retain(|d| *d != id);
        }
        self.by_tag.entry(tag.to_string()).or_default().push(id);
    }

    /// 機器`id`が`members`を受け入れられるか (整え案のシンボルは数えない)。
    fn accepts(&mut self, id: DeviceId, members: &[Loc]) -> bool {
        let real = |project: &Project, locs: &[Loc]| -> Vec<Loc> {
            locs.iter().copied().filter(|loc| !project.sheets[loc.0].is_variant()).collect()
        };
        let new = real(self.project, members);
        if new.is_empty() {
            return true;
        }
        let occupants = self.occupants.get(&id).cloned().unwrap_or_default();
        if occupants.is_empty() {
            // 配置の無い機器 (部品だけ残した機器) は、同じ種類のシンボルだけが引き継ぐ
            let kind = self.project.devices.get(&id).map(|d| d.kind);
            if kind != Some(self.defs.kind(symbol(self.project, new[0]))) {
                return false;
            }
        }
        let mut all = real(self.project, &occupants);
        all.extend(new);
        let project: &Project = self.project;
        let all: Vec<&SymbolInstance> = all.iter().map(|loc| symbol(project, *loc)).collect();
        self.defs.compatible(&all)
    }

    /// タグが`tag`で`members`を受け入れられる機器 (`prefer`を先に調べる)。
    fn find(&mut self, tag: &str, members: &[Loc], prefer: &[DeviceId]) -> Option<DeviceId> {
        let candidates: Vec<DeviceId> =
            prefer.iter().chain(self.by_tag.get(tag).into_iter().flatten()).copied().collect();
        candidates.into_iter().find(|id| self.tag_matches(*id, tag) && self.accepts(*id, members))
    }

    /// シンボルを機器へ付ける (`None`は機器なし)。
    fn link(&mut self, loc: Loc, device: Option<DeviceId>) {
        let s = symbol_mut(self.project, loc);
        s.device = device;
        let function = mate_function(&s.symbol_id);
        match (device, function) {
            (None, _) => s.function = None,
            (Some(_), Some(key)) => s.function = Some(key.to_string()),
            (Some(_), None) => {
                if matches!(s.function.as_deref(), Some(PLUG_FUNCTION | SOCKET_FUNCTION)) {
                    s.function = None;
                }
            }
        }
        if let Some(id) = device {
            self.touch(id);
            self.occupants.entry(id).or_default().push(loc);
        }
    }

    /// 機器の種類・部品・機能を、描いているシンボルに合わせる。`value_removed`は、値を持つシンボルが
    /// 無くなったか値が変わったとき真 (偽なら、値がどこにも無くても部品を残す)。
    fn refresh(&mut self, id: DeviceId, value_removed: bool) {
        let mut all = self.occupants.get(&id).cloned().unwrap_or_default();
        all.sort();
        if all.is_empty() {
            return;
        }
        let real: Vec<Loc> = all.iter().copied().filter(|l| !self.project.sheets[l.0].is_variant()).collect();
        let list = if real.is_empty() { all } else { real };
        let kind = self.defs.kind(symbol(self.project, list[0]));
        let project: &Project = self.project;
        let value = list
            .iter()
            .map(|loc| symbol(project, *loc))
            .filter(|s| !s.value.trim().is_empty() && !self.defs.info(&s.symbol_id).through)
            .map(|s| s.value.trim().to_string())
            .next();
        let mut keys: BTreeSet<&str> = list.iter().filter_map(|l| mate_function(&symbol(project, *l).symbol_id)).collect();
        let functions: Vec<Function> = [PLUG_FUNCTION, SOCKET_FUNCTION]
            .into_iter()
            .filter(|k| keys.remove(k))
            .map(|k| Function {
                key: k.to_string(),
                kind: FunctionKind::Pin,
                terminals: Vec::new(),
                origin: FunctionOrigin::Generated,
            })
            .collect();
        let Some(device) = self.project.devices.get_mut(&id) else { return };
        device.kind = kind;
        match value {
            Some(part_no) => {
                if device.parts.first().map(|p| &p.part_no) != Some(&part_no) {
                    device.parts = vec![DevicePart { part_no, quantity: 1 }];
                }
            }
            None if value_removed => device.parts.clear(),
            None => {}
        }
        // 段階1で持つ機能はかみ合わせの両側だけ
        let mate = |f: &Function| f.key == PLUG_FUNCTION || f.key == SOCKET_FUNCTION;
        if !functions.is_empty() || device.functions.iter().any(mate) {
            device.functions = functions;
        }
    }
}

// ---------------------------------------------------------------------------
// 移行と読み込みの直し

/// 機器を持たないシンボルに機器を付ける (移行の規則)。同じタグのシンボルが全部1台を分け合えれば1台に、
/// 分け合えなければ1個ずつ別の機器にする。整え案のシンボルは元のシンボルの機器に入る。
fn attach_unlinked(project: &mut Project, mut defs: Defs) {
    let mut groups: BTreeMap<String, (Vec<Loc>, Vec<Loc>)> = BTreeMap::new();
    let mut strays = Vec::new();
    for (loc, s) in symbols(project) {
        if s.device.is_some() {
            continue;
        }
        match defs.tag_of(s) {
            Some(tag) => {
                let group = groups.entry(tag.to_string()).or_default();
                let list = if project.sheets[loc.0].is_variant() { &mut group.1 } else { &mut group.0 };
                list.push(loc);
            }
            None if s.function.is_some() => strays.push(loc),
            None => {}
        }
    }
    for loc in strays {
        symbol_mut(project, loc).function = None;
    }
    if groups.is_empty() {
        return;
    }
    let mut table = Table::new(project, defs, &BTreeSet::new());
    for (tag, (real, variants)) in groups {
        if !real.is_empty() {
            let joined = table.find(&tag, &real, &[]);
            let together = joined.is_some() || {
                let project: &Project = table.project;
                let members: Vec<&SymbolInstance> = real.iter().map(|l| symbol(project, *l)).collect();
                table.by_tag.get(&tag).is_none_or(Vec::is_empty) && table.defs.compatible(&members)
            };
            if together {
                let id = joined.unwrap_or_else(|| {
                    let kind = table.defs.kind(symbol(table.project, real[0]));
                    table.create(&tag, kind, real[0])
                });
                for loc in &real {
                    table.link(*loc, Some(id));
                }
            } else {
                for loc in &real {
                    let kind = table.defs.kind(symbol(table.project, *loc));
                    let id = table.create(&tag, kind, *loc);
                    table.link(*loc, Some(id));
                }
            }
        }
        for loc in variants {
            let id = original_device(&table, &tag, loc).unwrap_or_else(|| {
                table.find(&tag, &[loc], &[]).unwrap_or_else(|| {
                    let kind = table.defs.kind(symbol(table.project, loc));
                    table.create(&tag, kind, loc)
                })
            });
            table.link(loc, Some(id));
        }
    }
    let touched: Vec<DeviceId> = table.before.keys().copied().collect();
    for id in touched {
        table.refresh(id, false);
    }
}

/// 整え案のシンボル`copy`の元になったシンボルの機器。元のシートの同じタグのシンボルのうち、
/// 種類と値が同じもの、その中で位置が近いものを選ぶ。
fn original_device(table: &Table, tag: &str, copy: Loc) -> Option<DeviceId> {
    let project: &Project = table.project;
    let original = project.sheets[copy.0].variant_of?;
    let of = symbol(project, copy);
    let sheet = project.sheet(original)?;
    sheet
        .entities
        .values()
        .filter_map(|e| match e {
            Entity::Symbol(s) if s.reference.trim() == tag && s.device.is_some() => Some(s),
            _ => None,
        })
        .min_by(|a, b| {
            let key = |s: &SymbolInstance| {
                let distance = (s.at.x - of.at.x).hypot(s.at.y - of.at.y);
                (s.symbol_id != of.symbol_id, s.value != of.value, distance)
            };
            let (x, y) = (key(a), key(b));
            x.0.cmp(&y.0).then(x.1.cmp(&y.1)).then(x.2.total_cmp(&y.2))
        })
        .and_then(|s| s.device)
}

/// 版を上げるときの変換 ([`crate::io::MIGRATION_STEPS`])。参照記号から機器表を作る。
pub(crate) fn migrate(project: &mut Project, _notes: &mut Vec<String>) -> Result<()> {
    attach_unlinked(project, Defs::new(true));
    sync_links(project, &mut Vec::new());
    Ok(())
}

/// 読み込んだ図面の機器表を合わせる (何度行っても同じ結果)。無い機器を指すシンボルは外して付け直し、
/// 機器のタグと違う参照記号の写しは機器のタグに直し、機器の無い参照記号には機器を付ける。
pub fn normalize(project: &mut Project) {
    let devices = std::mem::take(&mut project.devices);
    for sheet in &mut project.sheets {
        for entity in sheet.entities.values_mut() {
            let Entity::Symbol(s) = entity else { continue };
            let Some(id) = s.device else { continue };
            match devices.get(&id) {
                Some(device) if device.tag.product != s.reference.trim() => {
                    s.reference = device.tag.product.clone();
                }
                Some(_) => {}
                None => s.device = None,
            }
        }
    }
    project.devices = devices;
    attach_unlinked(project, Defs::new(false));
    sync_links(project, &mut Vec::new());
}

// ---------------------------------------------------------------------------
// 編集のあとの付け替え

/// 編集で触ったシンボル。
struct Change {
    loc: Loc,
    /// 編集の前の状態 (新しく入ったシンボルはNone)。
    old: Option<SymbolInstance>,
}

/// 逆コマンドから、触ったシンボルの編集の前の状態を集める。同じ要素が2回あれば古い方 (列の後ろ) が残る。
fn previous(project: &Project, inverse: &[Command]) -> HashMap<EntityId, Option<SymbolInstance>> {
    let mut old: HashMap<EntityId, Option<SymbolInstance>> = HashMap::new();
    let put = |old: &mut HashMap<EntityId, Option<SymbolInstance>>, e: &Entity| {
        if let Entity::Symbol(s) = e {
            old.insert(s.id, Some(s.clone()));
        }
    };
    for command in inverse {
        match command {
            Command::AddEntity { entity, .. } | Command::UpdateEntity { entity, .. } => put(&mut old, entity),
            Command::RestoreSheet { sheet, .. } => sheet.entities.values().for_each(|e| put(&mut old, e)),
            Command::RestoreMoved { old: entities, .. } => entities.iter().for_each(|e| put(&mut old, e)),
            Command::DeleteEntities { ids, .. } => old.extend(ids.iter().map(|id| (*id, None))),
            Command::RemoveSheet { sheet_id } => {
                if let Some(sheet) = project.sheet(*sheet_id) {
                    old.extend(sheet.entities.keys().map(|id| (*id, None)));
                }
            }
            _ => {}
        }
    }
    old
}

fn link_fields_differ(a: &SymbolInstance, b: &SymbolInstance) -> bool {
    a.device != b.device
        || a.function != b.function
        || a.reference != b.reference
        || a.value != b.value
        || a.symbol_id != b.symbol_id
        || crate::block::is_view(a) != crate::block::is_view(b)
}

/// 編集 (`ops`と、それを戻す`inverse`) のあとで、触ったシンボルの機器を付け替える。
/// 機器表の変更は`ops`へ足し、戻すコマンドを`inverse`の先頭へ入れる。`removals`は巻き戻しで
/// 取り除くと決まった機器 (ほかに使われていなければ取り除く)。
///
/// 元に戻す・やり直すでは呼ばない (覚えた値をそのまま戻すため)。
pub(crate) fn reconcile(
    project: &mut Project,
    ops: &mut Vec<PatchOp>,
    inverse: &mut Vec<Command>,
    removals: &BTreeSet<DeviceId>,
) {
    let mut touched: BTreeSet<EntityId> = BTreeSet::new();
    for op in ops.iter() {
        match op {
            PatchOp::EntityUpserted { entity: Entity::Symbol(s), .. } => {
                touched.insert(s.id);
            }
            PatchOp::EntityRemoved { id, .. } => {
                touched.insert(*id);
            }
            PatchOp::SheetAdded { sheet, .. } => {
                touched.extend(sheet.entities.values().filter(|e| matches!(e, Entity::Symbol(_))).map(Entity::id));
            }
            _ => {}
        }
    }
    if ops.is_empty() && inverse.is_empty() && removals.is_empty() {
        return;
    }
    let mut old = previous(project, inverse);
    if ops.iter().any(|op| matches!(op, PatchOp::SheetRemoved { .. })) {
        touched.extend(old.keys().copied());
    }

    // いまの図面にある触ったシンボルと、無くなったシンボル
    let mut present: Vec<Loc> = Vec::new();
    let mut remaining = touched.clone();
    if !remaining.is_empty() {
        for (i, sheet) in project.sheets.iter().enumerate() {
            remaining.retain(|id| match sheet.entities.get(id) {
                Some(Entity::Symbol(_)) => {
                    present.push((i, *id));
                    false
                }
                Some(_) => false,
                None => true,
            });
        }
    }
    present.sort();
    let gone: Vec<SymbolInstance> = remaining.iter().filter_map(|id| old.remove(id).flatten()).collect();

    // 付け替えを考えるシンボルだけを残す (部品を動かすだけの編集では何もしない)
    let mut defs = Defs::new(false);
    let changes: Vec<Change> = present
        .into_iter()
        .filter_map(|loc| {
            let now = symbol(project, loc);
            // 逆コマンドに現れないシンボルは、端子番号の編集などでリンクの欄が変わっていないもの
            let before = old.remove(&now.id).unwrap_or_else(|| Some(now.clone()));
            let change = Change { loc, old: before };
            let unchanged = change.old.as_ref().is_some_and(|b| !link_fields_differ(b, now));
            let linked = match defs.tag_of(now) {
                Some(tag) => now.device.and_then(|d| project.devices.get(&d)).is_some_and(|d| d.tag.product == tag),
                None => now.device.is_none(),
            };
            (!(unchanged && linked)).then_some(change)
        })
        .collect();
    // 巻き戻しで書き戻された機器。指すシンボルが戻らなければ片づける (部品があれば残す)
    let restored: Vec<DeviceId> = ops
        .iter()
        .filter_map(|op| match op {
            PatchOp::DeviceUpserted { device } => Some(device.id),
            _ => None,
        })
        .collect();
    if changes.is_empty() && gone.is_empty() && removals.is_empty() && restored.is_empty() {
        return;
    }

    let pending: BTreeSet<EntityId> = changes.iter().map(|c| c.loc.1).collect();
    let mut table = Table::new(project, defs, &pending);
    let entities_before: Vec<(Loc, SymbolInstance)> =
        changes.iter().map(|c| (c.loc, symbol(table.project, c.loc).clone())).collect();
    // 値が無くなった・変わった機器、シンボルを削除で失った機器、付け替える前に指していた機器
    let mut value_removed: BTreeSet<DeviceId> = BTreeSet::new();
    let mut deleted_from: BTreeSet<DeviceId> = BTreeSet::new();
    let mut left: BTreeSet<DeviceId> = BTreeSet::new();
    deleted_from.extend(restored);
    for s in &gone {
        let Some(id) = s.device else { continue };
        deleted_from.insert(id);
        if !s.value.trim().is_empty() {
            value_removed.insert(id);
        }
    }
    for change in &changes {
        let Some(before) = &change.old else { continue };
        let Some(id) = before.device else { continue };
        left.insert(id);
        if !before.value.trim().is_empty() && before.value.trim() != symbol(table.project, change.loc).value.trim() {
            value_removed.insert(id);
        }
    }

    // 1. 指す先が変わらないものを先に決める。ほかは (指していた機器, タグ) の組にまとめる
    let mut moving: BTreeMap<(Loc, String), Vec<Loc>> = BTreeMap::new();
    let mut arriving: BTreeMap<(Option<DeviceId>, String), Vec<Loc>> = BTreeMap::new();
    let mut groups: BTreeMap<(Option<DeviceId>, String), Loc> = BTreeMap::new();
    for change in &changes {
        let now = symbol(table.project, change.loc);
        let Some(tag) = table.defs.tag_of(now).map(str::to_string) else {
            table.link(change.loc, None);
            continue;
        };
        match &change.old {
            Some(before) => {
                let now_device = now.device.filter(|d| table.project.devices.contains_key(d));
                // 機器idを落として送る利用側 (画面・MCP・Link API) では、前の機器を引き継ぐ
                let kept = before.device.filter(|d| table.project.devices.contains_key(d));
                let same_tag = before.reference.trim() == tag;
                let target = now_device.or(kept.filter(|_| same_tag));
                match target.filter(|d| table.tag_matches(*d, &tag)) {
                    Some(id) if same_tag && before.device == Some(id) => table.link(change.loc, Some(id)),
                    Some(id) if before.device != Some(id) && table.accepts(id, &[change.loc]) => {
                        table.link(change.loc, Some(id))
                    }
                    _ => {
                        let first = *groups.entry((before.device, tag.clone())).or_insert(change.loc);
                        moving.entry((first, tag)).or_default().push(change.loc);
                    }
                }
            }
            None => arriving.entry((now.device, tag)).or_default().push(change.loc),
        }
    }

    // 2. 参照記号の変わったシンボル
    for ((first, tag), members) in moving {
        let from = changes
            .iter()
            .find(|c| c.loc == first)
            .and_then(|c| c.old.as_ref())
            .and_then(|b| b.device)
            .filter(|d| table.project.devices.contains_key(d));
        if let Some(id) = table.find(&tag, &members, &[]) {
            members.iter().for_each(|loc| table.link(*loc, Some(id)));
        } else if let Some(id) = from.filter(|d| table.occupants.get(d).is_none_or(Vec::is_empty)) {
            // 機器を描くシンボルが全部同じ参照記号へ変わったら、機器の名前を変える (部品とidを残す)
            table.rename(id, &tag);
            members.iter().for_each(|loc| table.link(*loc, Some(id)));
        } else {
            join_each(&mut table, &tag, &members);
        }
    }

    // 3. 新しく入ったシンボル (貼り付け・複製・マクロ・取り込み)
    for ((incoming, tag), members) in arriving {
        let carried = incoming.filter(|d| table.tag_matches(*d, &tag) && table.accepts(*d, &members));
        match carried.or_else(|| table.find(&tag, &members, &[])) {
            Some(id) => members.iter().for_each(|loc| table.link(*loc, Some(id))),
            None => join_each(&mut table, &tag, &members),
        }
    }

    // 4. 触った機器を合わせ、描くシンボルの無くなった機器を片づける
    let mut affected: BTreeSet<DeviceId> = table.before.keys().copied().collect();
    affected.extend(left);
    affected.extend(deleted_from.iter().copied());
    affected.extend(removals.iter().copied());
    for id in affected {
        if !table.project.devices.contains_key(&id) {
            continue;
        }
        table.touch(id);
        if table.occupants.get(&id).is_some_and(|l| !l.is_empty()) {
            table.refresh(id, value_removed.contains(&id));
        } else if removals.contains(&id)
            || !deleted_from.contains(&id)
            || table.project.devices[&id].parts.is_empty()
        {
            // 削除で配置の無くなった機器は、部品があれば残す (部品は買う)。参照記号の付け替えでは残さない
            table.project.devices.remove(&id);
        }
    }

    // 変わった内容をpatchと逆コマンドにする
    let Table { project, before, .. } = table;
    let mut restore = Vec::new();
    let mut remove = Vec::new();
    for (id, was) in before {
        let now = project.devices.get(&id);
        if now == was.as_ref() {
            continue;
        }
        match now {
            Some(device) => ops.push(PatchOp::DeviceUpserted { device: device.clone() }),
            None => ops.push(PatchOp::DeviceRemoved { id }),
        }
        match was {
            Some(device) => restore.push(device),
            None => remove.push(id),
        }
    }
    if !restore.is_empty() || !remove.is_empty() {
        inverse.insert(0, Command::RestoreDevices { devices: restore, remove });
    }
    let changed: Vec<(SheetId, Entity)> = entities_before
        .into_iter()
        .filter_map(|(loc, was)| {
            let now = symbol(project, loc);
            (now.device != was.device || now.function != was.function)
                .then(|| (project.sheets[loc.0].id, Entity::Symbol(now.clone())))
        })
        .collect();
    patch_entities(ops, changed);
}

/// まとめて受け入れる機器が無いとき、1個ずつ受け入れる機器へ入れる (無ければ作る)。コイルを先に決め、
/// 同じ組の接点は同じ機器へ寄せる。
fn join_each(table: &mut Table, tag: &str, members: &[Loc]) {
    let mut order = members.to_vec();
    order.sort_by_key(|loc| table.defs.class(symbol(table.project, *loc)) != ShareClass::Relay { coil: true });
    let mut chosen = Vec::new();
    for loc in order {
        let id = table.find(tag, &[loc], &chosen).unwrap_or_else(|| {
            let kind = table.defs.kind(symbol(table.project, loc));
            table.create(tag, kind, loc)
        });
        table.link(loc, Some(id));
        chosen.push(id);
    }
}

/// `changed`の内容を、patchの同じ要素 (無ければ末尾) に反映する。
fn patch_entities(ops: &mut Vec<PatchOp>, changed: Vec<(SheetId, Entity)>) {
    if changed.is_empty() {
        return;
    }
    let mut upserts: HashMap<EntityId, usize> = HashMap::new();
    let mut added: HashMap<SheetId, usize> = HashMap::new();
    for (i, op) in ops.iter().enumerate() {
        match op {
            PatchOp::EntityUpserted { entity, .. } => {
                upserts.insert(entity.id(), i);
            }
            PatchOp::SheetAdded { sheet, .. } => {
                added.insert(sheet.id, i);
            }
            _ => {}
        }
    }
    for (sheet_id, new) in changed {
        let id = new.id();
        if let Some(&i) = upserts.get(&id) {
            if let PatchOp::EntityUpserted { entity, .. } = &mut ops[i] {
                *entity = new;
            }
        } else if let Some(&i) = added.get(&sheet_id) {
            if let PatchOp::SheetAdded { sheet, .. } = &mut ops[i] {
                sheet.entities.insert(id, new);
            }
        } else {
            ops.push(PatchOp::EntityUpserted { sheet_id, entity: new });
        }
    }
}

/// フットプリントとPLC割付の機器idを、同じタグの機器に合わせる (1台に決まらなければ無し)。
/// 図面の内容だけから決まるので、戻すコマンドは作らない (戻したあとに合わせ直せば同じになる)。
pub(crate) fn sync_links(project: &mut Project, ops: &mut Vec<PatchOp>) {
    let by_tag = tags(project);
    let mut changed = Vec::new();
    for sheet in &mut project.sheets {
        for entity in sheet.entities.values_mut() {
            let Entity::Footprint(f) = entity else { continue };
            let device = only(&by_tag, &f.reference);
            if f.device != device {
                f.device = device;
                changed.push((sheet.id, entity.clone()));
            }
        }
    }
    patch_entities(ops, changed);
    let mut assigned = false;
    for a in &mut project.plc_assignments {
        let device = only(&by_tag, &a.module_ref);
        assigned |= a.device != device;
        a.device = device;
    }
    let mut replaced = false;
    for op in ops.iter_mut() {
        if let PatchOp::PlcAssignmentsReplaced { assignments } = op {
            assignments.clone_from(&project.plc_assignments);
            replaced = true;
        }
    }
    if assigned && !replaced {
        ops.push(PatchOp::PlcAssignmentsReplaced { assignments: project.plc_assignments.clone() });
    }
}

/// この編集でフットプリント・PLC割付の機器idが変わり得るか。
pub(crate) fn links_may_change(ops: &[PatchOp]) -> bool {
    ops.iter().any(|op| {
        matches!(
            op,
            PatchOp::DeviceUpserted { .. }
                | PatchOp::DeviceRemoved { .. }
                | PatchOp::SheetAdded { .. }
                | PatchOp::PlcAssignmentsReplaced { .. }
                | PatchOp::EntityUpserted { entity: Entity::Footprint(_), .. }
        )
    })
}

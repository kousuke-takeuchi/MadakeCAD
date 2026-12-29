//! 機器表を保つ処理 (設計 `2026-12-25-device-model-design.md`)。型は [`crate::device`]。
//!
//! 参照記号のあるシンボル (ネットの印を除く) は必ず1台の機器を指し、参照記号はその機器のタグの写しになる。
//! 参照記号だけを送る利用側のために、編集のあとに [`reconcile`] が機器を付け替える。1つの機器を分け合える
//! シンボルは、参照記号の重複の検査 ([`crate::verify`]) と同じ組だけ ([`ShareClass`])。

use std::collections::{BTreeMap, BTreeSet, HashMap};

use uuid::Uuid;

use crate::command::{Command, PatchOp};
use crate::device::*;
use crate::device_function::{self, Member};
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

/// 機能と位置 (`=`、`+`の値)。
pub(crate) type Place = (String, String);

pub(crate) fn place_of(tag: &DeviceTag) -> Place {
    (tag.function.clone(), tag.location.clone())
}

/// 機能と位置の指定が無い参照記号が指す機器。同じ参照記号の機器`holders`のうち、元のシンボルと同じ機能と位置
/// `near`のもの、機能も位置も無いもの、1台だけのときのその機器、の順。どれでもなければ1台に決まらないので空
/// (どれかを黙って選ぶと、別の盤の機器につながる)。
fn unnamed<'a>(holders: &[&'a Device], near: Option<&Place>) -> Vec<&'a Device> {
    let at = |f: &str, l: &str| -> Vec<&'a Device> {
        holders.iter().copied().filter(|d| d.tag.function == f && d.tag.location == l).collect()
    };
    let near = near.map(|(f, l)| at(f, l)).filter(|found| !found.is_empty());
    let found = near.unwrap_or_else(|| at("", ""));
    match holders {
        [one] if found.is_empty() => vec![one],
        _ => found,
    }
}

/// 同じ参照記号の機器`holders`のうち、送られた機能と位置`aspects`に当たるもの (指定が無ければ[`unnamed`])。
pub(crate) fn pick<'a>(holders: &[&'a Device], aspects: Option<&Place>, near: Option<&Place>) -> Option<&'a Device> {
    match aspects {
        Some((f, l)) => holders.iter().find(|d| d.tag.function == *f && d.tag.location == *l).copied(),
        None => unnamed(holders, near).first().copied(),
    }
}

/// 図面の文字を読む ([`parse_tag`])。「参照記号だけ」の形式でも、帳票に出る`+MP1-K1`がある機器を指すなら、
/// 機能と位置に分ける (帳票や端子の一覧の文字を、そのまま指定できるように)。
pub(crate) fn read_tag(project: &Project, text: &str) -> (Option<Place>, String) {
    let text = text.trim();
    if project.tag_style == TagStyle::Plain && text.starts_with(['=', '+', '-']) {
        let (aspects, product) = parse_tag(TagStyle::Aspects, text);
        let named = |d: &Device| {
            d.kind != DeviceKind::Cable && d.tag.product == product && Some(place_of(&d.tag)) == aspects
        };
        // `-K1`は、機能か位置の違うK1があるときだけの書き方
        let split = project.devices.values().any(|d| d.tag.product == product && d.tag.has_aspects());
        if split && project.devices.values().any(named) {
            return (aspects, product);
        }
    }
    parse_tag(project.tag_style, text)
}

/// 図面の文字 (表示) → 機器。参照記号だけを書いた文字は、1台に決まればその機器。
pub(crate) fn only_text(project: &Project, by_tag: &BTreeMap<String, Vec<DeviceId>>, text: &str) -> Option<DeviceId> {
    let (aspects, product) = read_tag(project, text);
    let mut found = by_tag.get(&product).into_iter().flatten().filter(|id| {
        let tag = &project.devices[*id].tag;
        aspects.as_ref().is_none_or(|(f, l)| tag.function == *f && tag.location == *l)
    });
    let first = found.next()?;
    found.next().is_none().then_some(*first)
}

fn only(by_tag: &BTreeMap<String, Vec<DeviceId>>, tag: &str) -> Option<DeviceId> {
    match by_tag.get(tag.trim()).map(Vec::as_slice) {
        Some([id]) => Some(*id),
        _ => None,
    }
}

pub(crate) fn tags(project: &Project) -> BTreeMap<String, Vec<DeviceId>> {
    let mut by_tag: BTreeMap<String, Vec<DeviceId>> = BTreeMap::new();
    // ケーブルは部品のシンボルも盤の外形も持たないので、同じ参照記号の部品を探すときの候補にしない
    for device in project.devices.values().filter(|d| d.kind != DeviceKind::Cable) {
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
    /// 端子台 (描く極が重ならないシンボルどうしは1つの端子台)。
    Strip,
    /// 部分表示のブロック。
    View,
    /// PLCモジュール (別々のモジュールは分け合えない)。
    Plc,
    /// 遮断器 (本体1個と、コイルの無い補助接点)。
    Breaker,
    /// 押しボタン。`blocks`は接点構成を持つ (接点ブロックのある部品)。
    Button { blocks: bool },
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

/// 補助接点を持てる遮断器のシンボルか。
pub(crate) fn is_breaker(symbol_id: &str) -> bool {
    matches!(symbol_id, "breaker_1p" | "breaker_2p" | "breaker_3p")
}

/// サーマルリレーのヒータ (主回路) のシンボル。
pub(crate) const OVERLOAD_HEATER_ID: &str = "thermal_overload_3p";

/// サーマルリレーの接点のシンボルか。
pub(crate) fn is_overload_contact(symbol_id: &str) -> bool {
    matches!(symbol_id, "thermal_overload_contact_nc" | "thermal_overload_contact_no")
}

/// 別のシンボルで描く接点を持つ本体 (補助接点を持てる遮断器、サーマルリレーのヒータ) か。
pub(crate) fn has_aux_contacts(symbol_id: &str) -> bool {
    is_breaker(symbol_id) || symbol_id == OVERLOAD_HEATER_ID
}

/// 接点ブロックを持てる押しボタンのシンボルか。
pub(crate) fn is_push_button(symbol_id: &str) -> bool {
    matches!(symbol_id, "pushbutton_no" | "pushbutton_nc" | "emergency_stop")
}

/// 同じタグの機器をまとめる候補の組。遮断器は、コイルが無ければ補助接点 (リレー接点) と同じ組。
fn family(class: ShareClass, has_coil: bool) -> ShareClass {
    match class {
        ShareClass::Relay { .. } => ShareClass::Relay { coil: false },
        ShareClass::Breaker if !has_coil => ShareClass::Relay { coil: false },
        ShareClass::Button { .. } => ShareClass::Button { blocks: false },
        class => class,
    }
}

/// シンボル定義の引き当て (1回の処理の間だけ覚える)。
struct Defs {
    /// 移行では同梱と動的生成の定義だけを使う (どの端末でも同じ結果になるように)。
    bundled_only: bool,
    builtin: Option<Vec<SymbolDef>>,
    user: Option<Vec<SymbolDef>>,
    cache: HashMap<String, Info>,
}

impl Defs {
    fn new(bundled_only: bool) -> Self {
        Self { bundled_only, builtin: None, user: None, cache: HashMap::new() }
    }

    fn info(&mut self, symbol_id: &str) -> Info {
        if let Some(info) = self.cache.get(symbol_id) {
            return info.clone();
        }
        let of = |d: &SymbolDef| Info {
            net_mark: d.is_net_mark(),
            through: d.through,
            category: d.category.clone(),
        };
        let builtin = self.builtin.get_or_insert_with(crate::symbol::builtin_symbols);
        let mut info = builtin
            .iter()
            .find(|d| d.id == symbol_id)
            .map(of)
            .or_else(|| crate::symbol::dynamic_symbol(symbol_id).as_ref().map(of));
        if info.is_none() && !self.bundled_only {
            // 利用者のシンボルはフォルダを読むので、1回の処理で1度だけにする
            let user = self.user.get_or_insert_with(|| crate::symbol_library::list().symbols);
            info = user.iter().find(|d| d.id == symbol_id).map(of);
        }
        let info = info.unwrap_or_default();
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
        if crate::terminal_chart::is_terminal_block(&s.symbol_id) {
            return ShareClass::Strip;
        }
        if crate::block::is_view(s) || crate::block::is_unit(s) {
            return ShareClass::View;
        }
        if crate::mate::is_mate_half(&s.symbol_id) {
            return ShareClass::Mate;
        }
        if has_aux_contacts(&s.symbol_id) {
            return ShareClass::Breaker;
        }
        if is_push_button(&s.symbol_id) {
            let blocks = s.attrs.get(crate::relay_xref::CONTACT_CONFIG_ATTR).is_some_and(|v| !v.trim().is_empty());
            return ShareClass::Button { blocks };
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
        let classes: Vec<ShareClass> = members.iter().map(|s| self.class(s)).collect();
        if classes.contains(&ShareClass::Breaker) {
            // 遮断器1個と補助接点 (コイルは無い)
            return classes.iter().filter(|c| **c == ShareClass::Breaker).count() == 1
                && classes.iter().all(|c| matches!(c, ShareClass::Breaker | ShareClass::Relay { coil: false }));
        }
        if classes.iter().all(|c| matches!(c, ShareClass::Button { .. })) {
            return classes.iter().any(|c| matches!(c, ShareClass::Button { blocks: true }));
        }
        match self.class(first) {
            ShareClass::Single | ShareClass::Breaker | ShareClass::Button { .. } => false,
            ShareClass::Strip => {
                let mut taken = BTreeSet::new();
                classes.iter().all(|c| *c == ShareClass::Strip)
                    && members.iter().all(|s| {
                        crate::symbol::resolve_symbol(&s.symbol_id).is_some_and(|def| {
                            // 段の違いは区別せず、極が重ならないこと
                            crate::strip::symbol_poles(s, &def).into_iter().all(|p| taken.insert(p))
                        })
                    })
            }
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

/// このシンボルを描く機器の種類。
pub(crate) fn kind_of(s: &SymbolInstance) -> DeviceKind {
    Defs::new(false).kind(s)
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
    /// 付け替えたシンボルの、付け替える前の (機器, 機能)。
    links: BTreeMap<Loc, (Option<DeviceId>, Option<String>)>,
    /// 描いていたシンボルが全部ほかの参照記号へ移る機器。名前が変わるか無くなるので、前のタグの
    /// 機器として選ばない (選ぶと、入れ替えや振り直しで別の部品の型番が付く)。
    vacated: BTreeSet<DeviceId>,
    /// この編集で入ったか、指し先が変わったシンボル (同じ機能を求めたら、前からあるシンボルが優先)。
    newcomers: BTreeSet<Loc>,
    /// この編集で削除した、整え案でないシートのシンボル。
    deleted: Vec<SymbolInstance>,
}

impl<'a> Table<'a> {
    fn new(project: &'a mut Project, defs: Defs, skip: &BTreeSet<EntityId>) -> Self {
        let occupants = occupancy(project, skip);
        let by_tag = tags(project);
        Self {
            project,
            defs,
            occupants,
            by_tag,
            before: BTreeMap::new(),
            links: BTreeMap::new(),
            vacated: BTreeSet::new(),
            newcomers: BTreeSet::new(),
            deleted: Vec::new(),
        }
    }

    fn is_variant(&self, loc: Loc) -> bool {
        self.project.sheets[loc.0].is_variant()
    }

    fn has_real(&self, id: DeviceId) -> bool {
        self.occupants.get(&id).into_iter().flatten().any(|l| !self.is_variant(*l))
    }

    /// 機器を描いている、整え案でないシートのシンボル。
    fn real(&self, id: DeviceId) -> Vec<Loc> {
        self.occupants.get(&id).into_iter().flatten().copied().filter(|l| !self.is_variant(*l)).collect()
    }

    fn touch(&mut self, id: DeviceId) {
        let devices = &self.project.devices;
        self.before.entry(id).or_insert_with(|| devices.get(&id).cloned());
    }

    /// 図面の文字`text`がこの機器を指すか (機能と位置の指定が無い文字は、参照記号が同じならよい)。
    fn tag_matches(&self, id: DeviceId, text: &str) -> bool {
        let (aspects, product) = read_tag(self.project, text);
        self.project.devices.get(&id).is_some_and(|d| {
            d.tag.product == product && aspects.is_none_or(|(f, l)| d.tag.function == f && d.tag.location == l)
        })
    }

    /// 機器を作る。idは最初に描くシンボル`first`のidから作る (同じ図面の移行が毎回同じidになるように)。
    /// 機能と位置の指定が無ければ、元のシンボルの機能と位置`near`を引き継ぐ (盤MP1の部品の写しはMP1の部品)。
    fn create(&mut self, tag: &str, first: Loc, near: Option<&Place>) -> DeviceId {
        let kind = self.defs.kind(symbol(self.project, first));
        // ponytail: 作るたびにdevicesを引くだけ。取り除いた機器のidは再び使われ得る
        let mut n = first.1.as_u128() ^ DEVICE_ID_MASK;
        while self.project.devices.contains_key(&Uuid::from_u128(n)) {
            n = n.wrapping_add(1);
        }
        let id = Uuid::from_u128(n);
        self.touch(id);
        let (aspects, product) = read_tag(self.project, tag);
        let (function, location) = aspects.or_else(|| near.cloned()).unwrap_or_default();
        let tag = DeviceTag { function, location, product };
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
            electrical: Default::default(),
            content: Default::default(),
        };
        self.project.devices.insert(id, device);
        id
    }

    /// 機器の名前を変える。前の名前のまま残るシンボル (整え案の写し) は、機器から外して返す。
    fn rename(&mut self, id: DeviceId, tag: &str) -> Vec<Loc> {
        self.vacated.remove(&id);
        if self.tag_matches(id, tag) {
            return Vec::new();
        }
        let (aspects, product) = read_tag(self.project, tag);
        self.touch(id);
        let Some(device) = self.project.devices.get_mut(&id) else { return Vec::new() };
        if let Some((function, location)) = aspects {
            (device.tag.function, device.tag.location) = (function, location);
        }
        let old = std::mem::replace(&mut device.tag.product, product.clone());
        self.untag(&old, id);
        self.by_tag.entry(product).or_default().push(id);
        self.occupants.remove(&id).unwrap_or_default()
    }

    fn untag(&mut self, tag: &str, id: DeviceId) {
        if let Some(list) = self.by_tag.get_mut(tag) {
            list.retain(|d| *d != id);
        }
    }

    /// 配置の無い機器 (削除した部品の型番だけを残した機器) へ、新しく置くシンボルが入る前に、前の部品に
    /// 入力した電気特性を消す。新しい部品は自分の値で始まる (元に戻すと、機器ごと元の内容が戻る)。
    /// リレーの接点はその機器の値を使うので、接点だけを置いたときは残す。同じ編集で削除した同じ部品を
    /// 置き直すとき (ほかのシートへの移動など) も残す。
    fn forget_inputs(&mut self, id: DeviceId, members: &[Loc]) {
        let borrows = members.iter().all(|l| {
            self.is_variant(*l) || self.defs.class(symbol(self.project, *l)) == ShareClass::Relay { coil: false }
        });
        if self.has_real(id) || borrows {
            return;
        }
        if self.project.devices.get(&id).is_none_or(|d| d.electrical.is_empty()) {
            return;
        }
        let moved = members.iter().map(|l| symbol(self.project, *l)).any(|s| {
            self.deleted.iter().any(|d| d.device == Some(id) && d.symbol_id == s.symbol_id && d.value.trim() == s.value.trim())
        });
        if moved {
            return;
        }
        self.touch(id);
        if let Some(device) = self.project.devices.get_mut(&id) {
            device.electrical.clear();
        }
    }

    /// 機器`id`が`members`を受け入れられるか (整え案のシンボルは数えない)。
    fn accepts(&mut self, id: DeviceId, members: &[Loc]) -> bool {
        let new: Vec<Loc> = members.iter().copied().filter(|loc| !self.is_variant(*loc)).collect();
        let Some(first) = new.first() else { return true };
        let mut all = self.real(id);
        let project: &Project = self.project;
        if all.is_empty() {
            // 配置の無い機器 (部品だけ残した機器) は、同じ種類のシンボルだけが引き継ぐ
            let family = |kind: DeviceKind| match kind {
                DeviceKind::Contactor | DeviceKind::Breaker => DeviceKind::Relay,
                kind => kind,
            };
            let kind = project.devices.get(&id).map(|d| family(d.kind));
            if kind != Some(family(self.defs.kind(symbol(project, *first)))) {
                return false;
            }
        }
        all.extend(new);
        let all: Vec<&SymbolInstance> = all.iter().map(|loc| symbol(project, *loc)).collect();
        self.defs.compatible(&all)
    }

    /// タグが`tag`で`members`を受け入れられる機器 (`prefer`を先に調べる)。
    fn find(&mut self, tag: &str, members: &[Loc], prefer: &[DeviceId], near: Option<&Place>) -> Option<DeviceId> {
        // 分け合えないシンボルは空いている機器にしか入らない。先に外す (同じ参照記号が多い図面で効く)
        let single = !members.iter().all(|l| self.is_variant(*l))
            && self.defs.class(symbol(self.project, members[0])) == ShareClass::Single;
        let (aspects, product) = read_tag(self.project, tag);
        let holders: Vec<&Device> =
            self.by_tag.get(&product).into_iter().flatten().filter_map(|id| self.project.devices.get(id)).collect();
        let named: Vec<DeviceId> = match aspects {
            // 機能と位置は下の`tag_matches`が調べる
            Some(_) => holders.iter().map(|d| d.id).collect(),
            None => unnamed(&holders, near).iter().map(|d| d.id).collect(),
        };
        let candidates: Vec<DeviceId> = prefer
            .iter()
            .chain(&named)
            .copied()
            .filter(|id| !single || !self.has_real(*id))
            .collect();
        candidates
            .into_iter()
            .find(|id| self.tag_matches(*id, tag) && !self.vacated.contains(id) && self.accepts(*id, members))
    }

    /// シンボルを機器へ付ける (`None`は機器なし)。
    fn link(&mut self, loc: Loc, device: Option<DeviceId>) {
        let s = symbol_mut(self.project, loc);
        self.links.entry(loc).or_insert_with(|| (s.device, s.function.clone()));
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

    /// 同じタグで分かれている機器のうち、いまは1台を分け合えるものをまとめる。まとめるのを妨げていた
    /// 重複 (2つ目のコイルなど) が無くなったときや、利用者のシンボルの定義が見つかったときに働く。
    /// シンボルから作れない内容 (説明など) を持つ機器は無くさない。
    fn regroup(&mut self, tag: &str) {
        let ids = match self.by_tag.get(tag) {
            Some(ids) if ids.len() > 1 => ids.clone(),
            _ => return,
        };
        // 機能か位置の違う機器は別の機器なので、まとめない
        let mut places: BTreeMap<String, Vec<DeviceId>> = BTreeMap::new();
        for id in ids {
            places.entry(self.project.devices[&id].tag.designation()).or_default().push(id);
        }
        places.into_values().filter(|ids| ids.len() > 1).for_each(|ids| self.regroup_ids(tag, ids));
    }

    fn regroup_ids(&mut self, tag: &str, ids: Vec<DeviceId>) {
        let has_coil = ids.iter().flat_map(|id| self.real(*id)).collect::<Vec<_>>().into_iter()
            .any(|l| self.defs.class(symbol(self.project, l)) == ShareClass::Relay { coil: true });
        let mut same: Vec<(ShareClass, Vec<DeviceId>)> = Vec::new();
        for id in ids {
            let Some(first) = self.real(id).into_iter().min() else { continue };
            let class = match self.defs.class(symbol(self.project, first)) {
                ShareClass::Single => continue,
                class => family(class, has_coil),
            };
            match same.iter_mut().find(|(c, _)| *c == class) {
                Some((_, list)) => list.push(id),
                None => same.push((class, vec![id])),
            }
        }
        for (_, mut ids) in same {
            if ids.len() < 2 {
                continue;
            }
            let locs: Vec<Loc> = ids.iter().flat_map(|id| self.real(*id)).collect();
            let project: &Project = self.project;
            let members: Vec<&SymbolInstance> = locs.iter().map(|l| symbol(project, *l)).collect();
            if !self.defs.compatible(&members) {
                continue;
            }
            // 残す機器: 固有の内容のあるもの、コイルのあるもの、並びの早いものの順
            ids.sort_by_cached_key(|id| {
                let real = self.real(*id);
                let coil = real.iter().any(|l| {
                    self.defs.class(symbol(self.project, *l)) == ShareClass::Relay { coil: true }
                });
                (!has_own_content(&self.project.devices[id]), !coil, real.into_iter().min())
            });
            let keep = ids[0];
            for id in &ids[1..] {
                if has_own_content(&self.project.devices[id]) {
                    continue;
                }
                self.touch(keep);
                self.touch(*id);
                self.untag(tag, *id);
                let gone = self.project.devices.remove(id).expect("タグの一覧は機器表と同じ");
                let kept = self.project.devices.get_mut(&keep).expect("残す機器");
                if kept.parts.is_empty() {
                    kept.parts = gone.parts;
                }
                for loc in self.occupants.remove(id).unwrap_or_default() {
                    self.link(loc, Some(keep));
                }
            }
        }
    }

    /// 主な部品が、描いているシンボルのどの値とも違う機器 (値だけがアプリの外で変わったもの)。
    fn stale_parts(&mut self) -> Vec<DeviceId> {
        let mut values: HashMap<DeviceId, Vec<&str>> = HashMap::new();
        let project: &Project = self.project;
        for (loc, s) in symbols(project) {
            let Some(id) = s.device else { continue };
            if !s.value.trim().is_empty() && !project.sheets[loc.0].is_variant() && !self.defs.info(&s.symbol_id).through {
                values.entry(id).or_default().push(s.value.trim());
            }
        }
        let part = |id: &DeviceId| project.devices.get(id).and_then(|d| d.parts.first()).map(|p| p.part_no.as_str());
        let stale = values.iter().filter(|(id, list)| part(id).is_none_or(|p| !list.contains(&p)));
        stale.map(|(id, _)| *id).collect()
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
        // 主接点のある電磁接触器は、コイルや補助接点の並び順によらず電磁接触器
        let kinds: Vec<DeviceKind> = list.iter().map(|l| self.defs.kind(symbol(self.project, *l))).collect();
        // 補助接点が先に並んでいても、本体が種類を決める
        // サーマルリレーは、接点が先に並んでいてもリレーにしない (主回路のヒータが本体)
        let overload = list.iter().any(|l| symbol(self.project, *l).symbol_id == OVERLOAD_HEATER_ID);
        let kind = [DeviceKind::Contactor, DeviceKind::Breaker]
            .into_iter()
            .find(|k| kinds.contains(k))
            .unwrap_or(if overload { DeviceKind::General } else { kinds[0] });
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
                delay: Default::default(),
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
        // かみ合わせの両側。リレーの機能は下の sync_functions が持つ
        let mate = |f: &Function| f.key == PLUG_FUNCTION || f.key == SOCKET_FUNCTION;
        if !functions.is_empty() || device.functions.iter().any(mate) {
            device.functions = functions;
        }
        self.sync_functions(id);
    }

    /// リレーと電磁接触器の機能の一覧と、描いているシンボルの置き場を合わせる ([`crate::device_function`])。
    fn sync_functions(&mut self, id: DeviceId) {
        let project: &Project = self.project;
        let mut locs: Vec<Loc> = self
            .occupants
            .get(&id)
            .into_iter()
            .flatten()
            .copied()
            .filter(|l| device_function::use_of(&symbol(project, *l).symbol_id).is_some())
            .collect();
        if locs.is_empty() {
            return;
        }
        // 読み順: シート → ゾーン → 上から下 → 左から右 → id (接点表と同じ)
        locs.sort_by_cached_key(|loc| {
            let s = symbol(project, *loc);
            let zone = crate::xref::zone_key(&crate::xref::zone_at(&project.sheets[loc.0], s.at));
            (loc.0, zone, float_order(s.at.y), float_order(s.at.x), relay_order(&s.symbol_id), loc.1)
        });
        let members: Vec<Member> = locs
            .iter()
            .map(|loc| {
                let s = symbol(project, *loc);
                Member {
                    symbol: s,
                    used: device_function::use_of(&s.symbol_id).expect("上で絞った"),
                    delay: crate::timer::delay_of(&s.symbol_id),
                    layer: project.sheets[loc.0].is_variant().then_some(loc.0),
                    newcomer: self.newcomers.contains(loc),
                }
            })
            .collect();
        let Some(device) = project.devices.get(&id) else { return };
        let (functions, keys) = device_function::assign(&device.functions, &members);
        let changed = functions != device.functions;
        for (loc, key) in locs.iter().zip(keys) {
            let s = symbol_mut(self.project, *loc);
            if s.function != key {
                self.links.entry(*loc).or_insert_with(|| (s.device, s.function.clone()));
                s.function = key;
            }
        }
        if changed {
            self.touch(id);
            if let Some(device) = self.project.devices.get_mut(&id) {
                device.functions = functions;
            }
        }
    }
}

/// [`f64::total_cmp`]と同じ順になる整数 (負の値は、ビット列の大小が逆になる)。
fn float_order(v: f64) -> i64 {
    let bits = v.to_bits() as i64;
    bits ^ (((bits >> 63) as u64) >> 1) as i64
}

/// 同じ場所に重なったシンボルの順 (接点表の並びと同じ: コイル、a接点、b接点、c接点)。
fn relay_order(symbol_id: &str) -> Option<crate::relay_xref::RelayRole> {
    crate::relay_xref::relay_role(symbol_id)
}

/// 手で指定する機能の一覧を確かめ、手で指定した印を付ける。
pub(crate) fn check_functions(project: &Project, id: DeviceId, functions: &mut [Function]) -> Result<()> {
    let invalid = |m: String| Err(crate::CoreError::InvalidCommand(m));
    let mut keys = BTreeSet::new();
    for f in functions.iter_mut() {
        f.origin = FunctionOrigin::Manual;
        if f.key.trim().is_empty() || !keys.insert(f.key.clone()) {
            return invalid(format!("機能の鍵が空か重なっています: {}", f.key));
        }
        if !device_function::valid_terminals(f) {
            return invalid(format!("機能 {} の端子の数が種類に合いません", f.key));
        }
    }
    if device_function::repeats_terminals(functions) {
        return invalid("同じ端子の機能が2つあります".into());
    }
    if functions.is_empty() {
        return Ok(());
    }
    for (loc, s) in symbols(project) {
        if s.device != Some(id) || project.sheets[loc.0].is_variant() {
            continue;
        }
        if let Some(key) = s.function.as_deref().filter(|k| !keys.contains(*k)) {
            return invalid(format!("{} が使っている機能 {key} は取り除けません", s.reference));
        }
    }
    Ok(())
}

/// シンボルを機能へ置けるか。
pub(crate) fn check_place(project: &Project, sheet_id: SheetId, entity_id: EntityId, key: Option<&str>) -> Result<()> {
    let invalid = |m: String| Err(crate::CoreError::InvalidCommand(m));
    let sheet = project.sheet(sheet_id).ok_or(crate::CoreError::SheetNotFound(sheet_id))?;
    let Some(Entity::Symbol(s)) = sheet.entities.get(&entity_id) else {
        return invalid(format!("シンボルがありません: {entity_id}"));
    };
    let (Some(used), Some(device)) =
        (device_function::use_of(&s.symbol_id), s.device.and_then(|d| project.devices.get(&d)))
    else {
        return invalid(format!("機能へ置けないシンボルです: {}", s.reference));
    };
    let Some(key) = key else { return Ok(()) };
    if !device.functions.iter().any(|f| f.key == key && used.fits(f, false)) {
        return invalid(format!("{} にこのシンボルを置ける機能 {key} はありません", device.tag.product));
    }
    let taken = symbols(project).any(|(loc, o)| {
        !project.sheets[loc.0].is_variant()
            && !sheet.is_variant()
            && o.id != entity_id
            && o.device == s.device
            && o.function.as_deref() == Some(key)
    });
    if taken {
        return invalid(format!("機能 {key} はほかのシンボルが使っています"));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 移行と読み込みの直し

/// シンボルから作り直せない内容を持つ機器か。
fn has_own_content(device: &Device) -> bool {
    device.tag_fixed
        || !device.description.is_empty()
        || !device.attrs.is_empty()
        || !device.electrical.is_empty()
        || device.functions.iter().any(|f| f.origin == FunctionOrigin::Manual)
}

/// 機器を持たないシンボルに機器を付ける (移行の規則)。同じタグのシンボルを分け合える種類ごとに分け、
/// その全部が1台を分け合えれば1台に、分け合えなければ1個ずつ別の機器にする。無関係のシンボルが
/// 同じタグを使っていても、リレーのコイルと接点は分かれない。整え案のシンボルは元のシンボルの機器に入る。
fn attach_unlinked(table: &mut Table) {
    let mut groups: BTreeMap<String, (Vec<Loc>, Vec<Loc>)> = BTreeMap::new();
    let mut strays = Vec::new();
    for (loc, s) in symbols(table.project) {
        if s.device.is_some() {
            continue;
        }
        match table.defs.tag_of(s) {
            Some(tag) => {
                let group = groups.entry(tag.to_string()).or_default();
                let list = if table.project.sheets[loc.0].is_variant() { &mut group.1 } else { &mut group.0 };
                list.push(loc);
            }
            None if s.function.is_some() => strays.push(loc),
            None => {}
        }
    }
    for loc in strays {
        symbol_mut(table.project, loc).function = None;
    }
    for (tag, (real, variants)) in groups {
        let mut classes: Vec<(ShareClass, Vec<Loc>)> = Vec::new();
        let has_coil = real.iter().any(|l| table.defs.class(symbol(table.project, *l)) == ShareClass::Relay { coil: true });
        for loc in real {
            let class = family(table.defs.class(symbol(table.project, loc)), has_coil);
            match classes.iter_mut().find(|(c, _)| *c == class && class != ShareClass::Single) {
                Some((_, list)) => list.push(loc),
                None => classes.push((class, vec![loc])),
            }
        }
        for (_, members) in classes {
            let project: &Project = table.project;
            let list: Vec<&SymbolInstance> = members.iter().map(|l| symbol(project, *l)).collect();
            if table.defs.compatible(&list) {
                attach(table, &tag, &members);
            } else {
                for loc in &members {
                    let id = table.create(&tag, *loc, None);
                    table.link(*loc, Some(id));
                }
            }
        }
        for loc in variants {
            match original_device(table, &tag, loc) {
                Some(id) => table.link(loc, Some(id)),
                None => attach(table, &tag, &[loc]),
            }
        }
    }
}

/// `members`を、まとめて受け入れる機器へ付ける (無ければ1台作る)。
fn attach(table: &mut Table, tag: &str, members: &[Loc]) {
    let id = table.find(tag, members, &[], None).unwrap_or_else(|| table.create(tag, members[0], None));
    members.iter().for_each(|loc| table.link(*loc, Some(id)));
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
pub(crate) fn migrate(project: &mut Project, _notes: &mut Vec<crate::conversion::Note>) -> Result<()> {
    let mut table = Table::new(project, Defs::new(true), &BTreeSet::new());
    attach_unlinked(&mut table);
    let touched: Vec<DeviceId> = table.before.keys().copied().collect();
    touched.into_iter().for_each(|id| table.refresh(id, false));
    sync_links(project, &mut Vec::new());
    Ok(())
}

/// 版を上げるときの変換: 接点に端子番号を割り当て、印字する番号が変わったリレーを`notes`へ書く。
///
/// 知らせに挙げる参照記号は[`NOTED_RELAYS`]個までで、残りは数で書く。
pub(crate) fn migrate_functions(project: &mut Project, notes: &mut Vec<crate::conversion::Note>) -> Result<()> {
    let mut table = Table::new(project, Defs::new(true), &BTreeSet::new());
    let devices: Vec<DeviceId> = table.occupants.keys().copied().collect();
    devices.into_iter().for_each(|id| table.sync_functions(id));
    // 参照記号 → 番号の変わった最初のピンの (元の番号, 新しい番号)。接点構成を超えた接点は別に挙げる
    let mut changed: BTreeMap<String, (String, String)> = BTreeMap::new();
    let mut beyond: BTreeSet<String> = BTreeSet::new();
    for sheet in project.real_sheets() {
        for entity in sheet.entities.values() {
            let Entity::Symbol(s) = entity else { continue };
            let Some(role) = crate::relay_xref::relay_role(&s.symbol_id) else { continue };
            let reference = s.reference.trim().to_string();
            match device_function::pin_labels(&project.devices, s) {
                Some(labels) => {
                    if let Some((raw, label)) = labels.into_iter().find(|(raw, label)| raw != label) {
                        let first = (raw.to_string(), label);
                        let shown = changed.entry(reference).or_insert_with(|| first.clone());
                        *shown = first.min(shown.clone());
                    }
                }
                None if role != crate::relay_xref::RelayRole::Coil
                    && device_function::contact_text(&project.devices, s).is_some() =>
                {
                    beyond.insert(reference);
                }
                None => {}
            }
        }
    }
    let listed = |names: Vec<&String>| {
        let head = names.iter().take(NOTED_RELAYS).map(|n| n.as_str()).collect::<Vec<_>>().join(", ");
        match names.len().saturating_sub(NOTED_RELAYS) {
            0 => crate::lang::Text::from(head),
            rest => crate::t!("{head} ほか{rest}台", "{head} and {rest} more"),
        }
    };
    if let Some((reference, (raw, label))) = changed.first_key_value() {
        let list = listed(changed.keys().collect());
        notes.push(crate::conversion::Note::check(crate::lang::Text::new(
            format!("接点構成から端子番号を割り当てたリレー: {}。電線リスト、端子台の帳票、盤内配線図、書き出したファイルでは、接点の番号が接点表と同じ端子番号に変わります (例: {reference}:{raw} は {reference}:{label})。部品の端子番号と異なる場合があるため、部品の仕様書で確認してください", list.get(crate::lang::Lang::Ja)),
            format!("Relays given terminal numbers from their contact configuration: {}. In the wire list, terminal block reports, panel wiring diagram and exported files, contact numbers change to the same terminal numbers as in the contact table (e.g. {reference}:{raw} becomes {reference}:{label}). They may differ from the terminal numbers of the part, so check the part data sheet", list.get(crate::lang::Lang::En)),
        )));
    }
    if !beyond.is_empty() {
        let list = listed(beyond.iter().collect());
        notes.push(crate::conversion::Note::check(crate::lang::Text::new(
            format!("接点構成の数を超えた接点があるリレー: {}。超えた接点には端子番号を割り当てず、接点表に「—」と表示します", list.get(crate::lang::Lang::Ja)),
            format!("Relays with more contacts than their configuration: {}. The extra contacts get no terminal number and show \"—\" in the contact table", list.get(crate::lang::Lang::En)),
        )));
    }
    Ok(())
}

/// 移行の知らせに挙げる参照記号の数。
const NOTED_RELAYS: usize = 20;

/// 読み込んだ図面の機器表を合わせる (何度行っても同じ結果)。
///
/// エンジンの書いたファイルでは参照記号と機器のタグは必ず合っているので、違っていればアプリの外
/// (スクリプト・手での編集) で変えたもの。図面に印刷される参照記号を正とし、編集で参照記号が
/// 変わったときと同じ規則で機器の側を合わせる。参照記号は書き換えない。
pub fn normalize(project: &mut Project) {
    crate::strip::fill_views(project);
    normalize_links(project);
    crate::strip::adopt(project, false);
    crate::cable_device::normalize(project);
    // アプリの外で加えた対応付けも、デバイスを鍵にする
    crate::mech::rekey(project);
}

fn normalize_links(project: &mut Project) {
    let mut defs = Defs::new(false);
    let mut changes = Vec::new();
    let mut unlink = Vec::new();
    for (loc, s) in symbols(project) {
        let Some(id) = s.device else { continue };
        match (project.devices.get(&id), defs.tag_of(s)) {
            (Some(device), Some(tag)) if device.tag.text(project.tag_style) != tag => {
                let old = SymbolInstance { reference: device.tag.text(project.tag_style), ..s.clone() };
                changes.push(Change { loc, old: Some(old) });
            }
            (Some(_), Some(_)) => {}
            // 無い機器、参照記号の無いシンボル、利用者のシンボルの定義でネットの印と分かったもの
            _ => unlink.push((loc, id)),
        }
    }
    let mut emptied: BTreeSet<DeviceId> = unlink.iter().map(|(_, id)| *id).collect();
    emptied.extend(changes.iter().filter_map(|c| c.old.as_ref()?.device));
    for (loc, _) in unlink {
        let s = symbol_mut(project, loc);
        (s.device, s.function) = (None, None);
    }
    let pending = changes.iter().map(|c| c.loc.1).collect();
    let mut table = Table::new(project, defs, &pending);
    relink(&mut table, &changes);
    attach_unlinked(&mut table);
    canonicalize(&mut table);
    let repeated: Vec<String> =
        table.by_tag.iter().filter(|(_, ids)| ids.len() > 1).map(|(tag, _)| tag.clone()).collect();
    repeated.iter().for_each(|tag| table.regroup(tag));
    let mut touched: BTreeSet<DeviceId> = table.before.keys().copied().collect();
    touched.extend(emptied.iter().copied());
    touched.extend(table.stale_parts());
    for id in touched {
        if table.occupants.get(&id).is_some_and(|l| !l.is_empty()) {
            table.refresh(id, false);
        } else if emptied.contains(&id) {
            table.project.devices.remove(&id);
        }
    }
    // 機能の無いまま保存されたファイル (段階3より前) は、ここで読み順の番号が入る
    let devices: Vec<DeviceId> = table.occupants.keys().copied().collect();
    devices.into_iter().for_each(|id| table.sync_functions(id));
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

/// 編集の前のシンボルと、それが整え案のシートにあったか。
pub(crate) struct Previous {
    /// 編集で新しく入ったシンボルはNone。
    pub(crate) symbol: Option<SymbolInstance>,
    pub(crate) variant: bool,
}

/// 逆コマンドから、触ったシンボルの編集の前の状態を集める。同じ要素が2回あれば古い方 (列の後ろ) が残る。
pub(crate) fn previous(project: &Project, inverse: &[Command]) -> HashMap<EntityId, Previous> {
    let mut old: HashMap<EntityId, Previous> = HashMap::new();
    // 同じ編集で取り除いたシートは、列の前の方の`RestoreSheet`から分かる
    let mut variants: HashMap<SheetId, bool> = project.sheets.iter().map(|s| (s.id, s.is_variant())).collect();
    let put = |old: &mut HashMap<EntityId, Previous>, e: &Entity, variant: Option<&bool>| {
        if let Entity::Symbol(s) = e {
            old.insert(s.id, Previous { symbol: Some(s.clone()), variant: variant.copied().unwrap_or(false) });
        }
    };
    let absent = |id: &EntityId| (*id, Previous { symbol: None, variant: false });
    for command in inverse {
        match command {
            Command::AddEntity { sheet_id, entity } | Command::UpdateEntity { sheet_id, entity } => {
                put(&mut old, entity, variants.get(sheet_id))
            }
            Command::RestoreMoved { sheet_id, old: entities, .. } => {
                entities.iter().for_each(|e| put(&mut old, e, variants.get(sheet_id)))
            }
            Command::RestoreSheet { sheet, .. } => {
                variants.insert(sheet.id, sheet.is_variant());
                sheet.entities.values().for_each(|e| put(&mut old, e, Some(&sheet.is_variant())));
            }
            Command::DeleteEntities { ids, .. } => old.extend(ids.iter().map(absent)),
            Command::RemoveSheet { sheet_id } => {
                if let Some(sheet) = project.sheet(*sheet_id) {
                    old.extend(sheet.entities.keys().map(absent));
                }
            }
            _ => {}
        }
    }
    old
}

/// 1台を分け合えるかを決める欄が変わったか。
fn class_changed(a: &SymbolInstance, b: &SymbolInstance) -> bool {
    let ladder = |s: &SymbolInstance| s.attrs.contains_key(crate::plc::PLC_LADDER_ATTR);
    a.symbol_id != b.symbol_id
        || crate::block::is_view(a) != crate::block::is_view(b)
        || crate::block::is_unit(a) != crate::block::is_unit(b)
        || crate::terminal_chart::is_terminal_block(&b.symbol_id)
            && a.attrs.get(crate::strip::POLES_ATTR) != b.attrs.get(crate::strip::POLES_ATTR)
        || crate::plc::is_plc_module(&b.symbol_id) && (a.value != b.value || ladder(a) != ladder(b))
}

fn link_fields_differ(a: &SymbolInstance, b: &SymbolInstance) -> bool {
    let template = |key: &str| {
        (device_function::use_of(&b.symbol_id).is_some() || is_push_button(&b.symbol_id)) && a.attrs.get(key) != b.attrs.get(key)
    };
    template(crate::relay_xref::CONTACT_CONFIG_ATTR)
        || template(device_function::TEMPLATE_ATTR)
        || a.device != b.device
        || a.function != b.function
        || a.reference != b.reference
        || a.value != b.value
        || class_changed(a, b)
}

/// 触ったシンボルを、いまの参照記号に合う機器へ付ける。
fn relink(table: &mut Table, changes: &[Change]) {
    // 1. 同じ機器に残るものを先に決める。ほかは (指していた機器, タグ) の組にまとめる
    // (最後の要素は、機能と位置の指定が無いときに使う、元の機器の機能と位置)
    type Group = (Option<DeviceId>, String, Option<Place>);
    let mut moving: BTreeMap<Group, Vec<Loc>> = BTreeMap::new();
    let mut arriving: BTreeMap<Group, Vec<Loc>> = BTreeMap::new();
    let mut undecided: Vec<(Loc, DeviceId, bool, Option<DeviceId>, String)> = Vec::new();
    for change in changes {
        // 機器idと機能を落として送る利用側では、機能も引き継ぐ (端子番号を変えない)
        if let Some(before) = change.old.as_ref().filter(|b| b.function.is_some()) {
            let s = symbol_mut(table.project, change.loc);
            if s.device.is_none() && s.function.is_none() && before.reference.trim() == s.reference.trim() {
                table.links.entry(change.loc).or_insert((None, None));
                s.function = before.function.clone();
            }
        }
        let now = symbol(table.project, change.loc);
        let Some(tag) = table.defs.tag_of(now).map(str::to_string) else {
            table.link(change.loc, None);
            continue;
        };
        let near = |id: Option<DeviceId>| id.and_then(|d| table.project.devices.get(&d)).map(|d| place_of(&d.tag));
        let Some(before) = &change.old else {
            arriving.entry((now.device, tag, near(now.device))).or_default().push(change.loc);
            continue;
        };
        let exists = |d: &DeviceId| table.project.devices.contains_key(d);
        // 機器idを落として送る利用側 (画面・MCP・Link API) では、前の機器を引き継ぐ
        let same_tag = before.reference.trim() == tag;
        let target = now.device.filter(exists).or(before.device.filter(exists).filter(|_| same_tag));
        match target.filter(|d| table.tag_matches(*d, &tag)) {
            Some(id) if same_tag && before.device == Some(id) && !class_changed(before, now) => {
                table.link(change.loc, Some(id))
            }
            Some(id) => undecided.push((change.loc, id, before.device == Some(id), before.device, tag)),
            None => moving.entry((before.device, tag, near(before.device))).or_default().push(change.loc),
        }
    }
    // 種類が変わったシンボルと、利用側が別の機器を指したシンボルは、受け入れられるときだけ
    undecided.sort_by_key(|(_, _, stays, ..)| !stays);
    let left: BTreeSet<DeviceId> = changes.iter().filter_map(|c| c.old.as_ref()?.device).collect();
    for (loc, id, stays, from, tag) in undecided {
        if table.accepts(id, &[loc]) && (stays || !left.contains(&id) || table.has_real(id)) {
            table.link(loc, Some(id));
        } else {
            // 指した機器に入れなければ、同じ機能と位置で作る (使用中として断られる)
            let near = place_of(&table.project.devices[&id].tag);
            moving.entry((from, tag, Some(near))).or_default().push(loc);
        }
    }
    table.vacated = left
        .into_iter()
        .filter(|id| table.project.devices.contains_key(id) && !table.has_real(*id))
        .collect();

    // 2. 参照記号の変わったシンボル。コイルのある組が機器を引き継ぐように先にする
    let mut moving: Vec<(Group, Vec<Loc>)> = moving.into_iter().collect();
    moving.sort_by_cached_key(|(_, members)| {
        let coil = members
            .iter()
            .any(|l| table.defs.class(symbol(table.project, *l)) == ShareClass::Relay { coil: true });
        (members.iter().all(|l| table.is_variant(*l)), !coil, members[0])
    });
    let mut leftovers: Vec<(String, Place, Vec<Loc>)> = Vec::new();
    for ((from, tag, near), members) in moving {
        let own = from.filter(|d| table.vacated.contains(d) && !members.iter().all(|l| table.is_variant(*l)));
        // 部品だけを残した機器には、機器ごと改名したシンボルを入れない (別の部品の型番が付く)
        let joined = table.find(&tag, &members, &[], near.as_ref()).filter(|id| own.is_none() || table.has_real(*id));
        let inputs = from.and_then(|d| table.project.devices.get(&d)).map(|d| d.electrical.clone()).unwrap_or_default();
        if let Some(id) = joined {
            table.forget_inputs(id, &members);
            members.iter().for_each(|loc| table.link(*loc, Some(id)));
            // 接点は、入った先の機器の値を使う
            let owners: Vec<Loc> =
                members.iter().copied().filter(|l| !crate::electrical::is_contact(symbol(table.project, *l))).collect();
            carry_inputs(table, &inputs, &owners);
        } else if let Some(id) = own {
            // 機器を描くシンボルが全部同じ参照記号へ変わったら、機器の名前を変える (部品とidを残す)
            let old_tag = table.project.devices[&id].tag.product.clone();
            let old_place = place_of(&table.project.devices[&id].tag);
            let rest = table.rename(id, &tag);
            leftovers.push((old_tag, old_place, rest));
            members.iter().for_each(|loc| table.link(*loc, Some(id)));
        } else {
            join_each_with(table, &tag, &members, &inputs, near.as_ref());
        }
    }

    // 3. 新しく入ったシンボル (貼り付け・複製・マクロ・取り込み)
    for ((incoming, tag, near), members) in arriving {
        let carried = incoming
            .filter(|d| table.tag_matches(*d, &tag) && !table.vacated.contains(d) && table.accepts(*d, &members));
        let found = carried.or_else(|| {
            let found = table.find(&tag, &members, &[], near.as_ref());
            if let Some(id) = found {
                table.forget_inputs(id, &members);
            }
            found
        });
        match found {
            Some(id) => members.iter().for_each(|loc| table.link(*loc, Some(id))),
            None => {
                let source = incoming.and_then(|d| table.project.devices.get(&d)).map(|d| d.electrical.clone());
                join_each_with(table, &tag, &members, &source.unwrap_or_default(), near.as_ref());
            }
        }
    }
    // 4. 機器の名前が変わったあとも前の参照記号のまま残る、整え案の写し
    for (tag, place, members) in leftovers.into_iter().filter(|(.., members)| !members.is_empty()) {
        join_each(table, &tag, &members, Some(&place));
    }
    for change in changes {
        let now = symbol(table.project, change.loc);
        let kept = change.old.as_ref().is_some_and(|b| b.device == now.device && b.function == now.function);
        if !kept {
            table.newcomers.insert(change.loc);
        }
    }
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
    let gone: Vec<(SymbolInstance, bool)> = remaining
        .iter()
        .filter_map(|id| old.remove(id))
        .filter_map(|p| p.symbol.map(|s| (s, p.variant)))
        .collect();

    // 形式の変更は指し先を変えず、文字を形式に合わせて書き直すだけ
    let style = project.tag_style;
    let restyled = ops.iter().any(|op| matches!(op, PatchOp::TagSettingsChanged { .. }));

    // 付け替えを考えるシンボルだけを残す (部品を動かすだけの編集では、定義も機器表も調べない)
    let changes: Vec<Change> = present
        .into_iter()
        .filter_map(|loc| {
            let now = symbol(project, loc);
            // 逆コマンドに現れないシンボルは、端子番号の編集などでリンクの欄が変わっていないもの
            let before = old.remove(&now.id).map_or_else(|| Some(now.clone()), |p| p.symbol);
            let unchanged = before.as_ref().is_some_and(|b| !link_fields_differ(b, now));
            let linked = now.device.is_none_or(|d| {
                project.devices.get(&d).is_some_and(|d| d.tag.text(style) == now.reference.trim())
            });
            let rewritten = restyled
                && linked
                && before.as_ref().is_some_and(|b| {
                    !link_fields_differ(b, &SymbolInstance { reference: b.reference.clone(), ..now.clone() })
                });
            (!((unchanged || rewritten) && linked)).then_some(Change { loc, old: before })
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
    let mut table = Table::new(project, Defs::new(false), &pending);
    table.deleted = gone.iter().filter(|(_, variant)| !variant).map(|(s, _)| s.clone()).collect();
    // 値が無くなった・変わった機器、シンボルを削除で失った機器、シンボルを失い得る機器の全部
    let mut value_removed: BTreeSet<DeviceId> = BTreeSet::new();
    let mut deleted_from: BTreeSet<DeviceId> = restored.into_iter().collect();
    let mut affected: BTreeSet<DeviceId> = removals.union(&deleted_from).copied().collect();
    for (s, variant) in &gone {
        let Some(id) = s.device else { continue };
        affected.insert(id);
        // 整え案のシートだけにあった機器は、買う部品ではないので残さない
        if !variant {
            deleted_from.insert(id);
        }
        if !s.value.trim().is_empty() {
            value_removed.insert(id);
        }
    }
    for change in &changes {
        let Some(before) = &change.old else { continue };
        let Some(id) = before.device else { continue };
        affected.insert(id);
        if !before.value.trim().is_empty() && before.value.trim() != symbol(table.project, change.loc).value.trim() {
            value_removed.insert(id);
        }
    }

    relink(&mut table, &changes);

    // 触ったタグの機器をまとめ直す
    affected.extend(table.before.keys().copied());
    let mut tags: BTreeSet<String> = BTreeSet::new();
    for id in &affected {
        let was = table.before.get(id).and_then(Option::as_ref);
        tags.extend(was.into_iter().chain(table.project.devices.get(id)).map(|d| d.tag.product.clone()));
    }
    tags.iter().for_each(|tag| table.regroup(tag));
    affected.extend(table.before.keys().copied());

    // 触った機器を合わせ、描くシンボルの無くなった機器を片づける
    for id in affected {
        if !table.project.devices.contains_key(&id) {
            continue;
        }
        table.touch(id);
        // ケーブルの図が指す機器は、シンボルが無くても残す ([`crate::cable_device`] が合わせる)
        let cable = table
            .project
            .sheets
            .iter()
            .flat_map(|s| s.entities.values())
            .any(|e| matches!(e, Entity::Cable(c) if c.device == Some(id)));
        if table.occupants.get(&id).is_some_and(|l| !l.is_empty()) {
            table.refresh(id, value_removed.contains(&id));
        } else if cable {
            continue;
        } else if removals.contains(&id)
            || !deleted_from.contains(&id)
            || table.project.devices[&id].parts.is_empty()
        {
            // 削除で配置の無くなった機器は、部品があれば残す (部品は買う)。参照記号の付け替えでは残さない
            table.project.devices.remove(&id);
        }
    }

    let rewritten = canonicalize(&mut table);

    // 変わった内容をpatchと逆コマンドにする
    let Table { project, before, links, .. } = table;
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
    let mut changed = Vec::new();
    let mut other_links = Vec::new();
    for (loc, (device, function)) in links {
        let now = symbol(project, loc);
        if now.device == device && now.function == function {
            continue;
        }
        let sheet_id = project.sheets[loc.0].id;
        changed.push((sheet_id, Entity::Symbol(now.clone())));
        // 編集で触ったシンボルは、その編集の逆コマンドが機器idごと戻す
        if !pending.contains(&loc.1) {
            other_links.push(DeviceLink { sheet_id, entity_id: loc.1, device, function });
        }
    }
    if !restore.is_empty() || !remove.is_empty() || !other_links.is_empty() {
        inverse.insert(0, Command::RestoreDevices { devices: restore, remove, links: other_links });
    }
    for loc in rewritten {
        if !changed.iter().any(|(_, e)| e.id() == loc.1) {
            changed.push((project.sheets[loc.0].id, Entity::Symbol(symbol(project, loc).clone())));
        }
    }
    patch_entities(ops, changed);
}

/// 機器を指すシンボルの参照記号を、機器の表示にそろえる (「機能と位置を付ける」の形式で参照記号だけを、
/// 「参照記号だけ」の形式で`+MP1-K1`を送る利用側のため)。書き直した場所を返す。
fn canonicalize(table: &mut Table) -> Vec<Loc> {
    let style = table.project.tag_style;
    if style == TagStyle::Plain && !table.project.devices.values().any(|d| d.tag.has_aspects()) {
        return Vec::new();
    }
    let stale: Vec<(Loc, String)> = symbols(table.project)
        .filter_map(|(loc, s)| {
            let text = table.project.devices.get(&s.device?)?.tag.text(style);
            let same = if style == TagStyle::Plain { s.reference.trim() == text } else { s.reference == text };
            (!same).then_some((loc, text))
        })
        .collect();
    stale
        .into_iter()
        .map(|(loc, text)| {
            symbol_mut(table.project, loc).reference = text;
            loc
        })
        .collect()
}

/// まとめて受け入れる機器が無いとき、1個ずつ受け入れる機器へ入れる (無ければ作る)。コイルを先に決め、
/// 同じ組の接点は同じ機器へ寄せる。
fn join_each(table: &mut Table, tag: &str, members: &[Loc], near: Option<&Place>) {
    let mut order = members.to_vec();
    order.sort_by_key(|loc| table.defs.class(symbol(table.project, *loc)) != ShareClass::Relay { coil: true });
    let mut chosen = Vec::new();
    for loc in order {
        let id = table.find(tag, &[loc], &chosen, near).unwrap_or_else(|| table.create(tag, loc, near));
        table.link(loc, Some(id));
        if !chosen.contains(&id) {
            chosen.push(id);
        }
    }
}

/// [`join_each`]のうえで、新しく作った機器に、元の機器で入力した電気特性`inputs`を引き継ぐ。
fn join_each_with(
    table: &mut Table,
    tag: &str,
    members: &[Loc],
    inputs: &crate::electrical::Ratings,
    near: Option<&Place>,
) {
    let known: BTreeSet<DeviceId> = table.project.devices.keys().copied().collect();
    join_each(table, tag, members, near);
    let made: Vec<Loc> = members
        .iter()
        .copied()
        .filter(|l| symbol(table.project, *l).device.is_some_and(|d| !known.contains(&d)))
        .collect();
    carry_inputs(table, inputs, &made);
}

/// `members`の機器に、まだ値のない項目だけ`inputs`を足す。
fn carry_inputs(table: &mut Table, inputs: &crate::electrical::Ratings, members: &[Loc]) {
    for loc in members {
        let s = symbol(table.project, *loc);
        let (Some(id), values) = (s.device, crate::electrical::inputs_for(s, inputs)) else { continue };
        if values.is_empty() {
            continue;
        }
        table.touch(id);
        let Some(device) = table.project.devices.get_mut(&id) else { continue };
        for (field, value) in values {
            device.electrical.entry(field).or_insert(value);
        }
    }
}

/// `changed`の内容を、patchの同じ要素 (無ければ末尾) に反映する。
pub(crate) fn patch_entities(ops: &mut Vec<PatchOp>, changed: Vec<(SheetId, Entity)>) {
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
    let found: HashMap<String, Option<DeviceId>> = project
        .sheets
        .iter()
        .flat_map(|s| s.entities.values())
        .filter_map(|e| match e {
            Entity::Footprint(f) => Some(f.reference.clone()),
            _ => None,
        })
        .chain(project.plc_assignments.iter().map(|a| a.module_ref.clone()))
        .map(|text| {
            let device = only_text(project, &by_tag, &text);
            (text, device)
        })
        .collect();
    let mut changed = Vec::new();
    for sheet in &mut project.sheets {
        for entity in sheet.entities.values_mut() {
            let Entity::Footprint(f) = entity else { continue };
            let device = found[&f.reference];
            if f.device != device {
                f.device = device;
                changed.push((sheet.id, entity.clone()));
            }
        }
    }
    patch_entities(ops, changed);
    let mut assigned = false;
    for a in &mut project.plc_assignments {
        let device = found[&a.module_ref];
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

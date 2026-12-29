//! 機器の機能と端子番号 (設計 `2026-12-25-device-model-design.md` の段階3)。
//!
//! 端子番号はデータからだけ決める: 手で指定した機能 > 部品の端子の定義 (属性[`TEMPLATE_ATTR`]) >
//! 接点構成 (`contact_config`) > 無し。無ければ番号を作らず、シンボルのピン番号と接点表の読み順の番号の
//! ままにする。どれも [`crate::model::Project`] の中身だけから決まる。
//!
//! 端子の表記を出すところはすべて [`crate::conn`] の`PinLabels`を通り、`PinLabels`は[`pin_labels`]を引く。

use crate::lang::{Lang, Text};
use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

use crate::device::{Device, DeviceId, Function, FunctionKind, FunctionOrigin};
use crate::diagnostic::Diagnostic;
use crate::model::{Entity, EntityId, Project, Sheet, SymbolInstance};
use crate::relay_xref::{allocate_contacts, parse_contact_config, relay_role, ContactConfig, RelayRole};
use crate::timer::{delay_of, Delay};

/// 機器表。
pub type Devices = BTreeMap<DeviceId, Device>;

/// 部品の端子の定義を写すシンボル属性のキー。部品DBの`functions`列を配置時に写す。
pub const TEMPLATE_ATTR: &str = "function_template";

/// 3極の電磁接触器の主接点のシンボルid。
const MAIN_SYMBOL_ID: &str = "contactor_3p";

/// シンボルが使う機能の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Use {
    Coil,
    No,
    Nc,
    Co,
    Main,
}

impl Use {
    /// シンボルのピン番号 (機能の`terminals`の並び)。
    fn pins(self) -> &'static [&'static str] {
        match self {
            Use::Coil => &["A1", "A2"],
            Use::No | Use::Nc => &["1", "2"],
            Use::Co => &["11", "14", "12"],
            Use::Main => &["1", "2", "3", "4", "5", "6"],
        }
    }

    /// この機能に置ける (接点はc接点の極も使える)。`exact`は同じ種類だけ。
    pub(crate) fn fits(self, f: &Function, exact: bool) -> bool {
        let kind = match self {
            Use::Coil => FunctionKind::Coil,
            Use::No => FunctionKind::ContactNo,
            Use::Nc => FunctionKind::ContactNc,
            Use::Co => FunctionKind::ContactCo,
            Use::Main => FunctionKind::MainPole,
        };
        let borrowed = !exact && matches!(self, Use::No | Use::Nc) && f.kind == FunctionKind::ContactCo;
        let count = if f.kind == FunctionKind::ContactCo { 3 } else { self.pins().len() };
        (f.kind == kind || borrowed) && f.terminals.len() == count
    }
}

/// シンボル`symbol_id`のピン番号 (機能の`terminals`の並び)。タイマのc接点は15・18・16。
fn pins_of(symbol_id: &str, used: Use) -> &'static [&'static str] {
    match used {
        Use::Co if !delay_of(symbol_id).is_none() => &["15", "18", "16"],
        _ => used.pins(),
    }
}

pub(crate) fn use_of(symbol_id: &str) -> Option<Use> {
    match relay_role(symbol_id) {
        Some(RelayRole::Coil) => Some(Use::Coil),
        Some(RelayRole::ContactNo) => Some(Use::No),
        Some(RelayRole::ContactNc) => Some(Use::Nc),
        Some(RelayRole::ContactCo) => Some(Use::Co),
        None => (symbol_id == MAIN_SYMBOL_ID).then_some(Use::Main),
    }
}

/// 端子番号を持つシンボルか (リレーのコイルと接点、電磁接触器の主接点)。
pub fn has_terminals(symbol_id: &str) -> bool {
    use_of(symbol_id).is_some()
}

/// 書き出したファイルに、接点の機能の鍵を残す項目の名前 (KiCadのプロパティ。DXFの属性は大文字)。
pub const EXPORTED_FUNCTION: &str = "device_function";

/// 書き出したファイルの項目から、端子番号を決める属性と機能の鍵を読み戻す。番号は、開いたときに
/// 図面を編集したときと同じ規則で決まり、鍵のある接点は書き出したときの番号を保つ。
pub fn imported_terminals(
    symbol_id: &str,
    field: impl Fn(&str) -> Option<String>,
) -> (BTreeMap<String, String>, Option<String>) {
    if !has_terminals(symbol_id) {
        return Default::default();
    }
    let read = |name: &str| field(name).filter(|v| !v.trim().is_empty());
    let attrs = [crate::relay_xref::CONTACT_CONFIG_ATTR, TEMPLATE_ATTR]
        .into_iter()
        .filter_map(|name| Some((name.to_string(), read(name)?)))
        .collect();
    (attrs, read(EXPORTED_FUNCTION))
}

/// 読み込んだファイルのピン番号 (シンボルのピン番号との組) を、接点の端子番号として残す。
///
/// 機器の部品や接点構成から決まる番号と違うとき (コイルがファイルに無い、手で指定した番号など) だけ、
/// その機器の機能を手で指定した一覧にする。`project` は機器表を作った後のもの。同じなら何も変えない。
pub fn keep_terminals(project: &mut Project, file: &BTreeMap<EntityId, Vec<(String, String)>>) {
    let mut changes: BTreeMap<DeviceId, Vec<(EntityId, Function)>> = BTreeMap::new();
    let mut differs: BTreeSet<DeviceId> = BTreeSet::new();
    for (&id, pairs) in file {
        let Some(s) = symbol_in(project, id) else { continue };
        let (Some(used), Some(device)) = (use_of(&s.symbol_id), s.device) else { continue };
        let pins = pins_of(&s.symbol_id, used);
        let numbers: Vec<String> =
            pins.iter().filter_map(|pin| pairs.iter().find(|(raw, _)| raw == pin)).map(|(_, n)| n.clone()).collect();
        // ピン番号のままのシンボルは、端子番号を持っていなかった
        if numbers.len() != pins.len()
            || numbers.iter().any(|n| n.trim().is_empty())
            || numbers.iter().zip(pins.iter()).all(|(n, p)| n == p)
        {
            continue;
        }
        let kind = match used {
            Use::Coil => FunctionKind::Coil,
            Use::No => FunctionKind::ContactNo,
            Use::Nc => FunctionKind::ContactNc,
            Use::Co => FunctionKind::ContactCo,
            Use::Main => FunctionKind::MainPole,
        };
        let shown = pin_labels(&project.devices, s);
        if !shown.is_some_and(|l| l.iter().map(|p| &p.1).eq(&numbers)) {
            differs.insert(device);
        }
        let mut f = Function {
            key: String::new(),
            kind,
            terminals: numbers,
            origin: FunctionOrigin::Manual,
            delay: delay_of(&s.symbol_id),
        };
        f.key = s.function.clone().unwrap_or_else(|| function_text(&f));
        changes.entry(device).or_default().push((id, f));
    }
    for (device, members) in changes.into_iter().filter(|(d, _)| differs.contains(d)) {
        let mut functions: Vec<Function> = Vec::new();
        let mut keys: BTreeMap<EntityId, String> = BTreeMap::new();
        for (id, mut f) in members {
            if let Some(same) = functions.iter().find(|o| (o.kind, o.delay, &o.terminals) == (f.kind, f.delay, &f.terminals)) {
                keys.insert(id, same.key.clone());
                continue;
            }
            while functions.iter().any(|o| o.key == f.key) {
                f.key.push('\'');
            }
            keys.insert(id, f.key.clone());
            functions.push(f);
        }
        let Some(target) = project.devices.get_mut(&device) else { continue };
        // ファイルに無い接点の機能は、番号と鍵が重ならない分を残す
        for f in target.functions.drain(..) {
            if !functions.iter().any(|o| o.key == f.key || o.terminals.iter().any(|t| f.terminals.contains(t))) {
                functions.push(f);
            }
        }
        target.functions = functions;
        for sheet in &mut project.sheets {
            for (id, key) in &keys {
                if let Some(Entity::Symbol(s)) = sheet.entities.get_mut(id) {
                    s.function = Some(key.clone());
                }
            }
        }
    }
}

/// この段階が扱う機能か (かみ合わせの両側などは別)。
pub(crate) fn is_relay_kind(kind: FunctionKind) -> bool {
    matches!(
        kind,
        FunctionKind::Coil
            | FunctionKind::ContactNo
            | FunctionKind::ContactNc
            | FunctionKind::ContactCo
            | FunctionKind::MainPole
    )
}

/// 機能の端子を1つの表記にしたもの (接点表の行、機能の鍵)。c接点は「共通-b-a」の順。
pub(crate) fn function_text(f: &Function) -> String {
    match (f.kind, f.terminals.as_slice()) {
        (FunctionKind::ContactCo, [com, no, nc]) => format!("{com}-{nc}-{no}"),
        _ => f.terminals.join("-"),
    }
}

/// シンボル`s`が置かれている機能。
fn placed<'a>(devices: &'a Devices, s: &SymbolInstance) -> Option<(&'a Device, Option<&'a Function>)> {
    let device = devices.get(&s.device?)?;
    let function = s.function.as_deref().and_then(|key| device.functions.iter().find(|f| f.key == key));
    Some((device, function))
}

/// 機能`f`に、シンボル`symbol_id` (使い方`used`) を置けるか。接点は遅延の区分も合うもの。
fn fits_symbol(symbol_id: &str, used: Use, f: &Function, exact: bool) -> bool {
    used.fits(f, exact) && (matches!(used, Use::Coil | Use::Main) || f.delay == delay_of(symbol_id))
}

/// 機能の端子番号を、シンボル`s`のピン番号ごとにしたもの。機能が無ければNone (ピン番号のまま書く)。
pub fn pin_labels(devices: &Devices, s: &SymbolInstance) -> Option<Vec<(&'static str, String)>> {
    let used = use_of(&s.symbol_id)?;
    let f = placed(devices, s)?.1.filter(|f| fits_symbol(&s.symbol_id, used, f, false))?;
    let terminals: Vec<&String> = match (used, f.kind, f.terminals.as_slice()) {
        (Use::No, FunctionKind::ContactCo, [com, no, _]) => vec![com, no],
        (Use::Nc, FunctionKind::ContactCo, [com, _, nc]) => vec![com, nc],
        _ => f.terminals.iter().collect(),
    };
    Some(pins_of(&s.symbol_id, used).iter().copied().zip(terminals.into_iter().cloned()).collect())
}

/// 接点表に書くシンボル`s`の端子。機能を持つ機器の、機能の無い接点は[`crate::relay_xref::CONTACT_UNUSED`]。
/// 機器が接点の機能を持たなければNone (読み順の番号を書く)。
pub(crate) fn contact_text(devices: &Devices, s: &SymbolInstance) -> Option<String> {
    let (device, function) = placed(devices, s)?;
    if !has_relay_functions(device) {
        return None;
    }
    let used = use_of(&s.symbol_id)?;
    Some(match function.filter(|f| fits_symbol(&s.symbol_id, used, f, false)) {
        Some(f) if f.kind == FunctionKind::ContactCo && used != Use::Co => {
            pin_labels(devices, s)?.into_iter().map(|p| p.1).collect::<Vec<_>>().join("-")
        }
        Some(f) => function_text(f),
        None => crate::relay_xref::CONTACT_UNUSED.to_string(),
    })
}

pub(crate) fn has_relay_functions(device: &Device) -> bool {
    device.functions.iter().any(|f| is_relay_kind(f.kind))
}

/// 端子の数が種類に合う (主接点は偶数)。
pub(crate) fn valid_terminals(f: &Function) -> bool {
    let count = f.terminals.len();
    let fits = match f.kind {
        FunctionKind::Coil | FunctionKind::ContactNo | FunctionKind::ContactNc => count == 2,
        FunctionKind::ContactCo => count == 3,
        FunctionKind::MainPole => count >= 2 && count % 2 == 0,
        _ => true,
    };
    fits && f.terminals.iter().all(|t| !t.trim().is_empty())
}

/// 同じ種類・同じ端子の機能が2つある (2つのシンボルが同じ番号になる)。
pub(crate) fn repeats_terminals(functions: &[Function]) -> bool {
    functions.iter().enumerate().any(|(i, f)| functions[..i].iter().any(|g| g.kind == f.kind && g.terminals == f.terminals && g.delay == f.delay))
}

/// 部品の端子の定義 (JSON) を読む。`[{"kind":"contact_no","terminals":["13","14"]}]`の形で、c接点の
/// `terminals`は「共通・a・b」の順、主接点は「1次・2次」を極の順に並べる。読めないときと、
/// 同じ端子を2回書いたときはNone。
pub fn parse_template(raw: &str) -> Option<Vec<Function>> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Entry {
        kind: FunctionKind,
        terminals: Vec<String>,
        #[serde(default)]
        delay: Delay,
    }
    let entries: Vec<Entry> = serde_json::from_str(raw).ok()?;
    let functions: Vec<Function> = entries
        .into_iter()
        .map(|e| {
            let terminals = e.terminals.iter().map(|t| t.trim().to_string()).collect();
            let mut f = Function { key: String::new(), kind: e.kind, terminals, origin: FunctionOrigin::Part, delay: e.delay };
            f.key = function_text(&f);
            f
        })
        .collect();
    let keys: BTreeSet<&str> = functions.iter().map(|f| f.key.as_str()).collect();
    let valid = !functions.is_empty()
        && functions.iter().all(|f| is_relay_kind(f.kind) && valid_terminals(f))
        && !repeats_terminals(&functions)
        && keys.len() == functions.len();
    valid.then_some(functions)
}

/// 機能を割り当てるシンボル1個。
#[derive(Clone, Copy)]
pub(crate) struct Member<'a> {
    pub symbol: &'a SymbolInstance,
    pub used: Use,
    /// タイマのコイルと限時接点の遅延の区分。
    pub delay: Delay,
    /// 整え案のシートはシートごとに別々に割り当てる (元のシートはNone)。
    pub layer: Option<usize>,
    /// この編集で入ったか、置き場が変わった。同じ機能を求めたら、前からあるシンボルが優先。
    pub newcomer: bool,
}

impl Member<'_> {
    /// 機能`f`に置けるか (接点は遅延の区分も合うもの)。`exact`は同じ種類だけ。
    fn fits(&self, f: &Function, exact: bool) -> bool {
        fits_symbol(&self.symbol.symbol_id, self.used, f, exact)
    }
}

/// 属性`attr`の値。コイルのもの、次に読み順で先のものを使う。
fn attr<'a>(members: &[Member<'a>], attr: &str) -> impl Iterator<Item = &'a str> {
    let mut list: Vec<(bool, bool, &'a str)> = members
        .iter()
        .filter_map(|m| {
            let value = m.symbol.attrs.get(attr).map(|v| v.trim()).filter(|v| !v.is_empty())?;
            Some((m.layer.is_some(), m.used != Use::Coil, value))
        })
        .collect();
    list.sort_by_key(|(variant, contact, _)| (*variant, *contact));
    list.into_iter().map(|v| v.2)
}

/// 鍵から接点の極の順番を読む (「13-14」は1番目のa接点の形、「21-22」は2番目のb接点の形)。
/// 末尾の5〜8はタイマの限時接点 (「17-18」「15-16」) で、3番目の値がtrue。
fn pole_of(key: &str) -> Option<(usize, Use, bool)> {
    let parts: Vec<&str> = key.split('-').collect();
    let (position, _) = parts.first()?.split_at_checked(parts[0].len().checked_sub(1)?)?;
    let position: usize = position.parse().ok()?;
    let (kind, timed) = match parts.as_slice() {
        [a, b] if a.ends_with('3') && b.ends_with('4') => (Use::No, false),
        [a, b] if a.ends_with('1') && b.ends_with('2') => (Use::Nc, false),
        [a, _, _] if a.ends_with('1') => (Use::Co, false),
        [a, b] if a.ends_with('7') && b.ends_with('8') => (Use::No, true),
        [a, b] if a.ends_with('5') && b.ends_with('6') => (Use::Nc, true),
        [a, _, _] if a.ends_with('5') => (Use::Co, true),
        _ => return None,
    };
    Some((position, kind, timed))
}

fn generated(position: usize, used: Use, delay: Delay) -> Function {
    let n = |d: u8| format!("{position}{d}");
    let timed = !delay.is_none();
    let (kind, terminals) = match used {
        Use::Coil => (FunctionKind::Coil, vec!["A1".to_string(), "A2".to_string()]),
        Use::No => (FunctionKind::ContactNo, if timed { vec![n(7), n(8)] } else { vec![n(3), n(4)] }),
        Use::Nc => (FunctionKind::ContactNc, if timed { vec![n(5), n(6)] } else { vec![n(1), n(2)] }),
        Use::Co => (FunctionKind::ContactCo, if timed { vec![n(5), n(8), n(6)] } else { vec![n(1), n(4), n(2)] }),
        Use::Main => unreachable!("接点構成に主接点は無い"),
    };
    let mut f = Function { key: String::new(), kind, terminals, origin: FunctionOrigin::Generated, delay };
    f.key = function_text(&f);
    f
}

/// 接点構成の極をちょうど表している一覧か (前に作った並びを変えないため)。
fn covers(config: ContactConfig, functions: &[Function]) -> bool {
    let count = |kind| functions.iter().filter(|f| f.kind == kind).count();
    let used = ContactConfig {
        no: count(FunctionKind::ContactNo),
        nc: count(FunctionKind::ContactNc),
        co: count(FunctionKind::ContactCo),
    };
    let allocation = allocate_contacts(config, used);
    count(FunctionKind::Coil) == 1
        && count(FunctionKind::MainPole) == 0
        && allocation.shortage == ContactConfig::default()
        && allocation.spare == ContactConfig::default()
}

/// 接点構成の極を1つ取る。a接点・b接点の番号は、専用の極が無ければc接点の極から取る。
fn take(left: &mut ContactConfig, kind: Use) -> bool {
    let own = match kind {
        Use::No => &mut left.no,
        Use::Nc => &mut left.nc,
        _ => &mut left.co,
    };
    let from = if *own == 0 && kind != Use::Co { &mut left.co } else { own };
    let some = *from > 0;
    *from = from.saturating_sub(1);
    some
}

/// 元のシートの接点の数。
fn count_contacts<'a>(members: impl Iterator<Item = &'a Member<'a>>) -> ContactConfig {
    let mut used = ContactConfig::default();
    for m in members.filter(|m| m.layer.is_none()) {
        match m.used {
            Use::No => used.no += 1,
            Use::Nc => used.nc += 1,
            Use::Co => used.co += 1,
            Use::Coil | Use::Main => {}
        }
    }
    used
}

/// 接点構成から機能の一覧を作る。いま接点が持つ番号はその極に残し、番号の無い接点は読み順に
/// 空いた極へ置き (それまで接点表に出ていた番号になる)、残りはa接点・b接点・c接点の順。
/// 接点構成を超えた接点の番号は、ほかの接点に回さず空けておく。
fn from_config(config: ContactConfig, current: &[Function], members: &[Member]) -> Vec<Function> {
    let total = config.no + config.nc + config.co;
    let mut left = config;
    let contacts: Vec<&Member> =
        members.iter().filter(|m| m.layer.is_none() && m.used != Use::Coil && m.used != Use::Main).collect();
    // タイマの未使用の接点は、コイルと同じ区分の限時接点
    let coil = members.iter().find(|m| m.layer.is_none() && m.used == Use::Coil).map_or(Delay::None, |m| m.delay);
    // 鍵は (限時接点か, 番号)。遅延のない接点と限時接点は、番号を別々に数える
    let mut poles: BTreeMap<(bool, usize), (Use, Delay)> = BTreeMap::new();
    let mut placed = vec![false; contacts.len()];
    for newcomer in [false, true] {
        for (i, m) in contacts.iter().enumerate().filter(|(_, m)| m.newcomer == newcomer) {
            let Some(key) = m.symbol.function.as_deref() else { continue };
            // 部品の番号 (「53-54」など) は、接点構成の極の順番としては読まない
            let own = current.iter().any(|f| f.key == key && f.origin == FunctionOrigin::Generated);
            let Some((position, kind, timed)) = pole_of(key).filter(|(p, ..)| *p >= 1 && (own || *p <= total)) else { continue };
            let fits = (kind == m.used || (kind == Use::Co && matches!(m.used, Use::No | Use::Nc))) && timed == !m.delay.is_none();
            if fits && !poles.contains_key(&(timed, position)) && take(&mut left, kind) {
                poles.insert((timed, position), (kind, m.delay));
                placed[i] = true;
            }
        }
    }
    // 残りの接点のうち、極を持てる数。c接点の極を借りる分も含む
    let rest = count_contacts(contacts.iter().zip(&placed).filter(|(_, placed)| !**placed).map(|(m, _)| *m));
    let allocation = allocate_contacts(left, rest);
    let mut quota = ContactConfig {
        no: rest.no - allocation.shortage.no,
        nc: rest.nc - allocation.shortage.nc,
        co: rest.co - allocation.shortage.co,
    };
    let mut skipped = BTreeSet::new();
    let mut next = [1usize; 2];
    for (m, _) in contacts.iter().zip(&placed).filter(|(_, placed)| !**placed) {
        let timed = !m.delay.is_none();
        let position = &mut next[usize::from(timed)];
        while poles.contains_key(&(timed, *position)) {
            *position += 1;
        }
        let own = match m.used {
            Use::No => &mut quota.no,
            Use::Nc => &mut quota.nc,
            _ => &mut quota.co,
        };
        if *own > 0 {
            *own -= 1;
            poles.insert((timed, *position), (m.used, m.delay));
        } else {
            skipped.insert((timed, *position));
        }
        *position += 1;
    }
    let spare = allocation.spare;
    for (used, count) in [(Use::No, spare.no), (Use::Nc, spare.nc), (Use::Co, spare.co)] {
        for _ in 0..count {
            let timed = !coil.is_none();
            let free = (1..)
                .find(|p| !poles.contains_key(&(timed, *p)) && !skipped.contains(&(timed, *p)))
                .expect("空いた番号");
            poles.insert((timed, free), (used, coil));
        }
    }
    std::iter::once(generated(0, Use::Coil, coil))
        .chain(poles.into_iter().map(|((_, p), (u, delay))| generated(p, u, delay)))
        .collect()
}

/// `functions`の中で、`key`の機能が、同じ種類で遅延の区分も同じ機能の何番目か。
fn ordinal(functions: &[Function], key: &str) -> Option<((FunctionKind, Delay), usize)> {
    let at = functions.iter().position(|f| f.key == key)?;
    let group = (functions[at].kind, functions[at].delay);
    Some((group, functions[..at].iter().filter(|f| (f.kind, f.delay) == group).count()))
}

/// シンボル (`members`の順 = 読み順) ごとに、一覧`derived`の機能の鍵を決める。`current`は前の一覧。
///
/// 1. いまの鍵がまだあれば持ち続ける (前からあるシンボルが先)
/// 2. 部品が変わって鍵が無くなったら、同じ種類の同じ順番の機能へ移る
/// 3. 残りは読み順に空いた機能へ。同じ種類の機能を全員に配ってから、c接点の極を借りる
fn place(derived: &[Function], current: &[Function], members: &[Member]) -> Vec<Option<String>> {
    let mut keys: Vec<Option<String>> = vec![None; members.len()];
    let layers: BTreeSet<Option<usize>> = members.iter().map(|m| m.layer).collect();
    for layer in layers {
        let mut taken: BTreeSet<&str> = BTreeSet::new();
        let here = || members.iter().enumerate().filter(move |(_, m)| m.layer == layer);
        for newcomer in [false, true] {
            for (i, m) in here().filter(|(_, m)| m.newcomer == newcomer) {
                let Some(key) = m.symbol.function.as_deref() else { continue };
                if let Some(f) = derived.iter().find(|f| f.key == key && m.fits(f, false)) {
                    if taken.insert(&f.key) {
                        keys[i] = Some(f.key.clone());
                    }
                }
            }
        }
        for (i, m) in here() {
            let Some(key) = m.symbol.function.as_deref().filter(|_| keys[i].is_none()) else { continue };
            // 前の一覧にも今の一覧にもある鍵は、同じ鍵のほかのシンボルが使っている (貼り付けなど)
            if derived.iter().any(|f| f.key == key) {
                continue;
            }
            let Some((group, n)) = ordinal(current, key) else { continue };
            if let Some(f) = derived.iter().filter(|f| (f.kind, f.delay) == group).nth(n).filter(|f| m.fits(f, false)) {
                if taken.insert(&f.key) {
                    keys[i] = Some(f.key.clone());
                }
            }
        }
        for exact in [true, false] {
            for (i, m) in here() {
                if keys[i].is_some() {
                    continue;
                }
                if let Some(f) = derived.iter().find(|f| m.fits(f, exact) && !taken.contains(f.key.as_str())) {
                    taken.insert(&f.key);
                    keys[i] = Some(f.key.clone());
                }
            }
        }
    }
    keys
}

/// 機器の新しい機能の一覧と、シンボル (`members`の順 = 読み順) ごとの機能の鍵。
pub(crate) fn assign(current: &[Function], members: &[Member]) -> (Vec<Function>, Vec<Option<String>>) {
    let (relay, mut functions): (Vec<Function>, Vec<Function>) =
        current.iter().cloned().partition(|f| is_relay_kind(f.kind));
    let config = || attr(members, crate::relay_xref::CONTACT_CONFIG_ATTR).next().and_then(parse_contact_config);
    let (derived, keys) = if relay.iter().any(|f| f.origin == FunctionOrigin::Manual) {
        let keys = place(&relay, &relay, members);
        (relay, keys)
    } else if let Some(template) = attr(members, TEMPLATE_ATTR).find_map(parse_template) {
        let keys = place(&template, &relay, members);
        (template, keys)
    } else if let Some(config) = config() {
        let keys = place(&relay, &relay, members);
        let without = count_contacts(members.iter().zip(&keys).filter(|(_, k)| k.is_none()).map(|(m, _)| m));
        let short = allocate_contacts(config, count_contacts(members.iter())).shortage;
        // a接点が借りていた極がc接点に要るときなど、接点構成で足りるのに置けなければ作り直す
        let fits = without.no + without.nc + without.co <= short.no + short.nc + short.co;
        // コイルを限時動作と限時復帰で置き換えたら、未使用の接点の区分も作り直す
        let same_delay = members
            .iter()
            .filter(|m| m.layer.is_none() && m.used == Use::Coil)
            .all(|m| relay.iter().any(|f| f.kind == FunctionKind::Coil && f.delay == m.delay));
        if fits && same_delay && relay.iter().all(|f| f.origin == FunctionOrigin::Generated) && covers(config, &relay) {
            (relay, keys)
        } else {
            let made = from_config(config, &relay, members);
            let keys = place(&made, &relay, members);
            (made, keys)
        }
    } else if !members.iter().any(|m| m.layer.is_none() && m.used == Use::Coil) {
        // コイルを切り取っている間は、残った接点の番号を変えない
        let keys = place(&relay, &relay, members);
        (relay, keys)
    } else {
        (Vec::new(), vec![None; members.len()])
    };
    functions.extend(derived);
    (functions, keys)
}

/// ネットの一覧の端子に、ピン番号と違う端子番号を添える (JSONを受け取る利用側のため。ネットは変えない)。
pub fn annotate_nets(project: &Project, nets: &mut [crate::netlist::Net]) {
    for pin in nets.iter_mut().flat_map(|n| n.pins.iter_mut()) {
        pin.terminal = symbol_in(project, pin.entity_id)
            .and_then(|s| pin_labels(&project.devices, s))
            .and_then(|labels| labels.into_iter().find(|(raw, label)| *raw == pin.pin && label != raw))
            .map(|(_, label)| label);
    }
}

/// シートのネットの一覧に、端子番号を添えたもの。
pub fn named_netlist(project: &Project, sheet: &Sheet) -> Vec<crate::netlist::Net> {
    let sheet = &*crate::number_table::printed_sheet(project, sheet);
    let mut nets = crate::netlist::extract_netlist(sheet, &crate::symbol::sheet_symbol_defs(sheet));
    annotate_nets(project, &mut nets);
    nets
}

/// シート1枚の検証。指摘の端子は帳票の番号で書く。
pub fn verify_sheet_named(project: &Project, sheet: &Sheet) -> Vec<Diagnostic> {
    let resolved = crate::electrical::resolved_sheet(project, sheet);
    let mut diags = crate::verify::sheet_report_in(project, &resolved).diagnostics;
    cables_across_sheets(project, &resolved, &mut diags);
    if !resolved.is_panel() && !resolved.is_variant() {
        crate::protection::add_findings(project, &mut diags, sheet.id);
    }
    name_terminals(project, &mut diags);
    diags
}

/// [`verify_sheet_named`] の、回路計算の状態を添える版。
pub fn verify_sheet_report_named(project: &Project, sheet: &Sheet) -> crate::verify::VerifyReport {
    let view = crate::device_view::distinct_view(project);
    let sheet = view.sheet(sheet.id).unwrap_or(sheet);
    let project = &*view;
    let sheet = &*crate::electrical::resolved_sheet(project, sheet);
    let mut report = crate::verify::sheet_report_in(project, sheet);
    cables_across_sheets(project, sheet, &mut report.diagnostics);
    if !sheet.is_panel() && !sheet.is_variant() {
        crate::ac_calc::apply_to_report(project, &mut report, Some(sheet.id));
        crate::protection::apply_to_report(project, &mut report, Some(sheet.id));
    } else if sheet.is_variant() {
        crate::protection::apply_to_sheet(sheet, &mut report);
    }
    name_terminals(project, &mut report.diagnostics);
    report
}

/// ケーブルの指摘を、ほかのシートも見て作り直す ([`crate::cable::check_cables_in`])。
fn cables_across_sheets(project: &Project, sheet: &Sheet, diags: &mut Vec<Diagnostic>) {
    if sheet.entities.values().any(|e| matches!(e, Entity::Cable(_))) {
        crate::cable::recheck_cables(&crate::cable_check::CableIndex::new(project), sheet, diags);
    }
}

fn symbol_in(project: &Project, id: EntityId) -> Option<&SymbolInstance> {
    project.sheets.iter().find_map(|sheet| match sheet.entities.get(&id)? {
        Entity::Symbol(s) => Some(s),
        _ => None,
    })
}

/// 故障に指定したピンの端子番号 (シンボルのピン番号と違うものだけ)。
pub fn fault_pin_names(project: &Project, faults: &[crate::model::SimFault]) -> BTreeMap<(EntityId, String), String> {
    use crate::model::{FaultTarget, SimFault};
    let name = |fault: &SimFault| {
        let SimFault::Short { target: FaultTarget::Pin { entity_id, pin } } = fault else { return None };
        let labels = pin_labels(&project.devices, symbol_in(project, *entity_id)?)?;
        let (raw, label) = labels.into_iter().find(|(raw, label)| *raw == pin.trim() && raw != label)?;
        Some(((*entity_id, raw.to_string()), label))
    };
    faults.iter().filter_map(name).collect()
}

/// 端子台のシンボルの (ピン番号, 端子番号)。端子台でないか、番号が同じなら空。
fn strip_labels(s: &SymbolInstance) -> Vec<(String, String)> {
    if !crate::terminal_chart::is_terminal_block(&s.symbol_id) {
        return Vec::new();
    }
    let Some(def) = crate::symbol::resolve_symbol(&s.symbol_id) else { return Vec::new() };
    let labels = crate::terminal_chart::TerminalLabels::of(&def, &s.attrs);
    labels.display_map().into_iter().flatten().map(|(pin, l)| (pin.clone(), l.clone())).collect()
}

/// 配線の検証の指摘に挙げたピン番号を、帳票に出る端子番号にする。
pub fn name_terminals(project: &Project, diags: &mut [Diagnostic]) {
    const UNCONNECTED: [(&str, &str); 2] = [("未接続のピン: ", "unconnected pins: "), (" は ", " is connected to ")];
    for d in diags {
        if !["erc.unconnected_pin", crate::verify::PIN_ON_WIRE, crate::port::PORT_TO_PLAIN_PIN].contains(&d.code.as_str()) {
            continue;
        }
        let Some(s) = d.entity_ids.first().and_then(|id| symbol_in(project, *id)) else { continue };
        let labels = match pin_labels(&project.devices, s) {
            Some(labels) => labels.into_iter().map(|(pin, l)| (pin.to_string(), l)).collect(),
            None => strip_labels(s),
        };
        let named = |raw: &str| labels.iter().find(|(pin, _)| pin == raw).map_or(raw.to_string(), |(_, l)| l.clone());
        let renamed = |lang: Lang| -> String {
            let message = d.message.get(lang);
            let (unconnected, plain) = (UNCONNECTED[0], UNCONNECTED[1]);
            if d.code == "erc.unconnected_pin" {
                let head_word = lang.pick(unconnected.0, unconnected.1);
                if let Some((head, pins)) = message.split_once(head_word) {
                    let pins: Vec<String> = pins.split(", ").map(named).collect();
                    return format!("{head}{head_word}{}", pins.join(", "));
                }
            } else if d.code == crate::port::PORT_TO_PLAIN_PIN {
                // 先頭が「参照記号:ピン は 」
                let word = lang.pick(plain.0, plain.1);
                if let Some((head, rest)) = message.split_once(word) {
                    if let Some((reference, pin)) = head.rsplit_once(':') {
                        return format!("{reference}:{}{word}{rest}", named(pin));
                    }
                }
            } else {
                let mark = |pin: &str| match lang {
                    Lang::Ja => format!("のピン {pin}:"),
                    Lang::En => format!(" pin {pin}:"),
                };
                if let Some((raw, label)) = labels.iter().find(|(raw, _)| message.contains(&mark(raw))) {
                    return message.replacen(&mark(raw), &mark(label), 1);
                }
            }
            message.to_string()
        };
        d.message = Text::new(renamed(Lang::Ja), renamed(Lang::En));
    }
}

//! 機器の機能と端子番号 (設計 `2026-12-25-device-model-design.md` の段階3)。
//!
//! 端子番号はデータからだけ決める: 手で指定した機能 > 部品の端子の定義 (属性[`TEMPLATE_ATTR`]) >
//! 接点構成 (`contact_config`) > 無し。無ければ番号を作らず、シンボルのピン番号と接点表の読み順の番号の
//! ままにする。どれも [`crate::model::Project`] の中身だけから決まる。
//!
//! 端子の表記を出すところはすべて [`crate::conn`] の`PinLabels`を通り、`PinLabels`は[`pin_labels`]を引く。

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

use crate::device::{Device, DeviceId, Function, FunctionKind, FunctionOrigin};
use crate::diagnostic::Diagnostic;
use crate::model::{Entity, EntityId, Project, Sheet, SymbolInstance};
use crate::relay_xref::{allocate_contacts, parse_contact_config, relay_role, ContactConfig, RelayRole};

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

pub(crate) fn use_of(symbol_id: &str) -> Option<Use> {
    match relay_role(symbol_id) {
        Some(RelayRole::Coil) => Some(Use::Coil),
        Some(RelayRole::ContactNo) => Some(Use::No),
        Some(RelayRole::ContactNc) => Some(Use::Nc),
        Some(RelayRole::ContactCo) => Some(Use::Co),
        None => (symbol_id == MAIN_SYMBOL_ID).then_some(Use::Main),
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

/// 機能の端子番号を、シンボル`s`のピン番号ごとにしたもの。機能が無ければNone (ピン番号のまま書く)。
pub fn pin_labels(devices: &Devices, s: &SymbolInstance) -> Option<Vec<(&'static str, String)>> {
    let used = use_of(&s.symbol_id)?;
    let f = placed(devices, s)?.1.filter(|f| used.fits(f, false))?;
    let terminals: Vec<&String> = match (used, f.kind, f.terminals.as_slice()) {
        (Use::No, FunctionKind::ContactCo, [com, no, _]) => vec![com, no],
        (Use::Nc, FunctionKind::ContactCo, [com, _, nc]) => vec![com, nc],
        _ => f.terminals.iter().collect(),
    };
    Some(used.pins().iter().copied().zip(terminals.into_iter().cloned()).collect())
}

/// 接点表に書くシンボル`s`の端子。機能を持つ機器の、機能の無い接点は[`crate::relay_xref::CONTACT_UNUSED`]。
/// 機器が接点の機能を持たなければNone (読み順の番号を書く)。
pub(crate) fn contact_text(devices: &Devices, s: &SymbolInstance) -> Option<String> {
    let (device, function) = placed(devices, s)?;
    if !has_relay_functions(device) {
        return None;
    }
    let used = use_of(&s.symbol_id)?;
    Some(match function.filter(|f| used.fits(f, false)) {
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

/// 一覧の機能の鍵を重ならないようにする。
fn unique_keys(functions: &mut [Function]) {
    let mut seen = BTreeSet::new();
    for f in functions {
        let base = f.key.clone();
        let mut n = 1;
        while !seen.insert(f.key.clone()) {
            n += 1;
            f.key = format!("{base}#{n}");
        }
    }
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

/// 部品の端子の定義 (JSON) を読む。`[{"kind":"contact_no","terminals":["13","14"]}]`の形で、c接点の
/// `terminals`は「共通・a・b」の順、主接点は「1次・2次」を極の順に並べる。読めなければNone。
pub fn parse_template(raw: &str) -> Option<Vec<Function>> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Entry {
        kind: FunctionKind,
        terminals: Vec<String>,
    }
    let entries: Vec<Entry> = serde_json::from_str(raw).ok()?;
    let mut functions: Vec<Function> = entries
        .into_iter()
        .map(|e| {
            let terminals = e.terminals.iter().map(|t| t.trim().to_string()).collect();
            let mut f = Function { key: String::new(), kind: e.kind, terminals, origin: FunctionOrigin::Part };
            f.key = function_text(&f);
            f
        })
        .collect();
    let valid = !functions.is_empty() && functions.iter().all(|f| is_relay_kind(f.kind) && valid_terminals(f));
    unique_keys(&mut functions);
    valid.then_some(functions)
}

/// 機能を割り当てるシンボル1個。
pub(crate) struct Member<'a> {
    pub symbol: &'a SymbolInstance,
    pub used: Use,
    /// 整え案のシートはシートごとに別々に割り当てる (元のシートはNone)。
    pub layer: Option<usize>,
    /// この編集で入ったか、置き場が変わった。同じ機能を求めたら、前からあるシンボルが優先。
    pub newcomer: bool,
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
fn pole_of(key: &str) -> Option<(usize, Use)> {
    let parts: Vec<&str> = key.split('-').collect();
    let (position, _) = parts.first()?.split_at_checked(parts[0].len().checked_sub(1)?)?;
    let position: usize = position.parse().ok()?;
    let kind = match parts.as_slice() {
        [a, b] if a.ends_with('3') && b.ends_with('4') => Use::No,
        [a, b] if a.ends_with('1') && b.ends_with('2') => Use::Nc,
        [a, _, _] if a.ends_with('1') => Use::Co,
        _ => return None,
    };
    Some((position, kind))
}

fn generated(position: usize, used: Use) -> Function {
    let n = |d: u8| format!("{position}{d}");
    let (kind, terminals) = match used {
        Use::Coil => (FunctionKind::Coil, vec!["A1".to_string(), "A2".to_string()]),
        Use::No => (FunctionKind::ContactNo, vec![n(3), n(4)]),
        Use::Nc => (FunctionKind::ContactNc, vec![n(1), n(2)]),
        Use::Co => (FunctionKind::ContactCo, vec![n(1), n(4), n(2)]),
        Use::Main => unreachable!("接点構成に主接点は無い"),
    };
    let mut f = Function { key: String::new(), kind, terminals, origin: FunctionOrigin::Generated };
    f.key = function_text(&f);
    f
}

/// 接点構成の極を1つ取る。a接点・b接点は専用の極が無ければc接点の極を使う。
fn take(left: &mut ContactConfig, used: Use) -> bool {
    let own = match used {
        Use::No => &mut left.no,
        Use::Nc => &mut left.nc,
        _ => &mut left.co,
    };
    if *own > 0 {
        *own -= 1;
        return true;
    }
    if matches!(used, Use::No | Use::Nc) && left.co > 0 {
        left.co -= 1;
        return true;
    }
    false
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

/// 接点構成から機能の一覧を作る。いまシンボルが持つ番号はその極に残し、番号の無い接点は読み順に
/// 空いた極へ置き (それまで接点表に出ていた番号になる)、残りはa接点・b接点・c接点の順。
fn from_config(config: ContactConfig, members: &[Member]) -> Vec<Function> {
    let total = config.no + config.nc + config.co;
    let mut left = config;
    let mut poles: BTreeMap<usize, Use> = BTreeMap::new();
    let contacts = || members.iter().filter(|m| m.used != Use::Coil && m.used != Use::Main);
    let keyed: Vec<Option<(usize, Use)>> =
        contacts().map(|m| m.symbol.function.as_deref().and_then(pole_of)).collect();
    for (position, used) in keyed.iter().flatten() {
        if (1..=total).contains(position) && !poles.contains_key(position) && take(&mut left, *used) {
            poles.insert(*position, *used);
        }
    }
    let mut position = 1;
    for (m, _) in contacts().zip(&keyed).filter(|(m, key)| key.is_none() && m.layer.is_none()) {
        while poles.contains_key(&position) {
            position += 1;
        }
        if position <= total && take(&mut left, m.used) {
            poles.insert(position, m.used);
        }
    }
    for (used, count) in [(Use::No, left.no), (Use::Nc, left.nc), (Use::Co, left.co)] {
        for _ in 0..count {
            let free = (1..).find(|p| !poles.contains_key(p)).expect("空いた番号");
            poles.insert(free, used);
        }
    }
    std::iter::once(generated(0, Use::Coil)).chain(poles.into_iter().map(|(p, u)| generated(p, u))).collect()
}

/// 機器の新しい機能の一覧と、シンボル (`members`の順 = 読み順) ごとの機能の鍵。
pub(crate) fn assign(current: &[Function], members: &[Member]) -> (Vec<Function>, Vec<Option<String>>) {
    let (relay, mut functions): (Vec<Function>, Vec<Function>) =
        current.iter().cloned().partition(|f| is_relay_kind(f.kind));
    let derived = if relay.iter().any(|f| f.origin == FunctionOrigin::Manual) {
        relay
    } else if let Some(template) = attr(members, TEMPLATE_ATTR).find_map(parse_template) {
        template
    } else if let Some(config) = attr(members, crate::relay_xref::CONTACT_CONFIG_ATTR).next().and_then(parse_contact_config) {
        let kept = relay.iter().all(|f| f.origin == FunctionOrigin::Generated) && covers(config, &relay);
        if kept {
            relay
        } else {
            from_config(config, members)
        }
    } else {
        Vec::new()
    };
    let mut keys: Vec<Option<String>> = vec![None; members.len()];
    let layers: BTreeSet<Option<usize>> = members.iter().map(|m| m.layer).collect();
    for layer in layers {
        let mut taken: BTreeSet<&str> = BTreeSet::new();
        let here = || members.iter().enumerate().filter(move |(_, m)| m.layer == layer);
        // いまの鍵を持てるものは持つ (前からあるシンボルが先)
        for newcomer in [false, true] {
            for (i, m) in here().filter(|(_, m)| m.newcomer == newcomer) {
                let Some(key) = m.symbol.function.as_deref() else { continue };
                let found = derived.iter().find(|f| f.key == key && m.used.fits(f, false));
                if let Some(f) = found {
                    if taken.insert(&f.key) {
                        keys[i] = Some(f.key.clone());
                    }
                }
            }
        }
        for (i, m) in here() {
            if keys[i].is_some() {
                continue;
            }
            let free = [true, false]
                .into_iter()
                .find_map(|exact| derived.iter().find(|f| m.used.fits(f, exact) && !taken.contains(f.key.as_str())));
            if let Some(f) = free {
                taken.insert(&f.key);
                keys[i] = Some(f.key.clone());
            }
        }
    }
    functions.extend(derived);
    (functions, keys)
}

/// ネットの一覧の端子に、ピン番号と違う端子番号を添える (JSONを受け取る利用側のため。ネットは変えない)。
pub fn annotate_nets(project: &Project, nets: &mut [crate::netlist::Net]) {
    for pin in nets.iter_mut().flat_map(|n| n.pins.iter_mut()) {
        pin.terminal = symbol_in(project, pin.entity_id)
            .and_then(|s| pin_labels(&project.devices, s))
            .and_then(|labels| labels.into_iter().find(|(raw, _)| *raw == pin.pin))
            .map(|(_, label)| label);
    }
}

/// シートのネットの一覧に、端子番号を添えたもの。
pub fn named_netlist(project: &Project, sheet: &Sheet) -> Vec<crate::netlist::Net> {
    let mut nets = crate::netlist::extract_netlist(sheet, &crate::symbol::sheet_symbol_defs(sheet));
    annotate_nets(project, &mut nets);
    nets
}

/// シート1枚の検証。指摘の端子は帳票の番号で書く。
pub fn verify_sheet_named(project: &Project, sheet: &Sheet) -> Vec<Diagnostic> {
    let mut diags = crate::verify::verify_sheet(sheet, &crate::symbol::sheet_symbol_defs(sheet));
    name_terminals(project, &mut diags);
    diags
}

/// [`verify_sheet_named`] の、回路計算の状態を添える版。
pub fn verify_sheet_report_named(project: &Project, sheet: &Sheet) -> crate::verify::VerifyReport {
    let mut report = crate::verify::verify_sheet_report(sheet, &crate::symbol::sheet_symbol_defs(sheet));
    name_terminals(project, &mut report.diagnostics);
    report
}

fn symbol_in(project: &Project, id: EntityId) -> Option<&SymbolInstance> {
    project.sheets.iter().find_map(|sheet| match sheet.entities.get(&id)? {
        Entity::Symbol(s) => Some(s),
        _ => None,
    })
}

/// 配線の検証の指摘に挙げたピン番号を、帳票に出る端子番号にする。
pub fn name_terminals(project: &Project, diags: &mut [Diagnostic]) {
    const UNCONNECTED: &str = "未接続のピン: ";
    for d in diags {
        if d.code != "erc.unconnected_pin" && d.code != crate::verify::PIN_ON_WIRE {
            continue;
        }
        let labels = d.entity_ids.first().and_then(|id| symbol_in(project, *id)).and_then(|s| pin_labels(&project.devices, s));
        let Some(labels) = labels else { continue };
        let named = |raw: &str| labels.iter().find(|(pin, _)| *pin == raw).map_or(raw.to_string(), |(_, l)| l.clone());
        if d.code == "erc.unconnected_pin" {
            if let Some((head, pins)) = d.message.split_once(UNCONNECTED) {
                let pins: Vec<String> = pins.split(", ").map(named).collect();
                d.message = format!("{head}{UNCONNECTED}{}", pins.join(", "));
            }
        } else if let Some((raw, label)) = labels.iter().find(|(raw, _)| d.message.contains(&format!("のピン {raw}:"))) {
            d.message = d.message.replacen(&format!("のピン {raw}:"), &format!("のピン {label}:"), 1);
        }
    }
}

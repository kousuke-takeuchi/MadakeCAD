//! 参照記号の変更・振り直し・シンボルの移し替え (設計 `2026-12-25-device-model-design.md` の段階2)。
//!
//! 参照記号を使えるのは、図面 (整え案でないシート) にシンボルを持つ機器だけ。編集の前後で、同じ参照記号を
//! 使う機器が増えたら編集を断る ([`check_tags`])。旧形式の図面の重複はそのまま開き、そのまま編集できる。

use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::command::{Command, PatchOp};
use crate::device::{Device, DeviceId, DeviceKind, DevicePart, DeviceTag};
use crate::device_function::{use_of, TEMPLATE_ATTR};
use crate::electrical::PART_RATINGS_ATTR;
use crate::model::{Entity, EntityId, Project, SheetId, SimCase, SymbolInstance};
use crate::relay_xref::{relay_role, RelayRole, CONTACT_CONFIG_ATTR};
use crate::{CoreError, Result};

/// 振り直しの対象。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RenumberScope {
    #[default]
    Project,
    /// このシートにシンボルのあるデバイス。
    Sheet { sheet_id: SheetId },
    /// 選んだシンボルのデバイス。
    Selection { sheet_id: SheetId, entity_ids: Vec<EntityId> },
}

/// 振り直しの一覧の問い合わせ (画面とLink API)。
#[derive(Debug, Clone, Default, Serialize, Deserialize, schemars::JsonSchema)]
pub struct RenumberRequest {
    #[serde(default)]
    pub scope: RenumberScope,
    #[serde(default = "first_number")]
    pub start: u32,
    #[serde(default)]
    pub overrides: BTreeMap<DeviceId, String>,
}

fn first_number() -> u32 {
    1
}

/// 振り直しの一覧の1行の状態。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RenumberState {
    /// 確定した参照記号 (変えない)。
    Fixed,
    Change,
    Same,
    /// 変更後の参照記号がほかのデバイスと重なる。
    Duplicate,
    /// 変更後の参照記号が、確定した参照記号と重なる。
    FixedConflict,
    /// 変更後の欄が空。
    Empty,
}

impl RenumberState {
    pub fn blocks(self) -> bool {
        matches!(self, Self::Duplicate | Self::FixedConflict | Self::Empty)
    }
}

/// 振り直しの一覧の1行。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct RenumberRow {
    pub device: DeviceId,
    pub current: String,
    pub next: String,
    pub kind: DeviceKind,
    pub part_no: String,
    /// 対象の中で最初のシンボル (シートの順、上から下、左から右)。
    pub symbol_id: String,
    pub sheet_id: SheetId,
    pub sheet_no: usize,
    pub zone: String,
    pub state: RenumberState,
}

/// 名前の変更で書き換えた文字の、元の値 (元に戻すときに使う)。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TagText {
    Symbol {
        sheet_id: SheetId,
        entity_id: EntityId,
        reference: String,
        value: String,
        /// 変えた属性だけ (nullは属性が無かった)。
        attrs: Vec<(String, Option<String>)>,
    },
    Footprint { sheet_id: SheetId, entity_id: EntityId, reference: String },
    Plc { id: Uuid, module_ref: String },
    Case { case: SimCase },
}

/// [`Command::UpdateDevice`]で変える項目。Noneは変えない。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DeviceChange<'a> {
    pub tag: Option<&'a DeviceTag>,
    pub parts: Option<&'a [DevicePart]>,
    pub description: Option<&'a str>,
    pub attrs: Option<&'a BTreeMap<String, String>>,
    pub tag_fixed: Option<bool>,
}

type Applied = (Vec<PatchOp>, Vec<Command>);

fn invalid<T>(message: impl Into<String>) -> Result<T> {
    Err(CoreError::InvalidCommand(message.into()))
}

fn key(tag: &DeviceTag) -> (String, String, String) {
    (tag.function.trim().into(), tag.location.trim().into(), tag.product.trim().into())
}

/// 整え案でないシートのシンボル。
fn placed(project: &Project) -> impl Iterator<Item = (usize, &crate::model::Sheet, &SymbolInstance)> {
    project.sheets.iter().enumerate().filter(|(_, s)| !s.is_variant()).flat_map(|(i, sheet)| {
        sheet.entities.values().filter_map(move |e| match e {
            Entity::Symbol(s) => Some((i, sheet, s)),
            _ => None,
        })
    })
}

fn placed_devices(project: &Project) -> BTreeSet<DeviceId> {
    placed(project).filter_map(|(_, _, s)| s.device).collect()
}

/// 参照記号ごとの、その参照記号を使う機器の数 (2台以上のものだけ)。
pub(crate) type SharedTags = BTreeMap<(String, String, String), usize>;

/// 図面にある参照記号の重複。
pub(crate) fn shared_tags(project: &Project) -> SharedTags {
    let mut counts = BTreeMap::new();
    for id in placed_devices(project) {
        if let Some(d) = project.devices.get(&id) {
            *counts.entry(key(&d.tag)).or_insert(0) += 1;
        }
    }
    counts.retain(|_, n| *n > 1);
    counts
}

/// 編集の前の[`shared_tags`]より重複が増えていれば断る。
pub(crate) fn check_tags(before: &SharedTags, project: &Project) -> Result<()> {
    for (tag, n) in shared_tags(project) {
        if n > before.get(&tag).copied().unwrap_or(1) {
            return invalid(format!("参照記号 {} は別のデバイスで使用しています", tag.2));
        }
    }
    Ok(())
}

/// 接頭文字の次の番号 (最大の番号 + 1)。整え案のシートは、置く先の`sheet_id`だけを数える。
/// `extra`はまだ図面に無い使用中の参照記号。
fn next_reference<'a>(
    project: &'a Project,
    sheet_id: SheetId,
    prefix: &str,
    extra: impl Iterator<Item = &'a str>,
) -> String {
    let sheets = project.sheets.iter().filter(|s| !s.is_variant() || s.id == sheet_id);
    let used = sheets
        .flat_map(|s| s.entities.values())
        .filter_map(|e| match e {
            Entity::Symbol(s) => Some(s.reference.as_str()),
            _ => None,
        })
        .chain(extra);
    let max = used
        .filter_map(|r| {
            let rest = r.trim().strip_prefix(prefix)?;
            let digits = rest.chars().take_while(char::is_ascii_digit).count();
            // 数字の後ろは数字以外だけ ("K12A"は12)
            (digits > 0 && !rest[digits..].chars().any(|c| c.is_ascii_digit()))
                .then(|| rest[..digits].parse::<u32>().ok())?
        })
        .max()
        .unwrap_or(0);
    format!("{prefix}{}", max.saturating_add(1))
}

/// 参照記号も機器も無いまま足すシンボルに、参照記号を付ける (ネットの印と接頭文字の無いシンボルは除く)。
pub(crate) fn number_new_symbols(project: &Project, cmds: &mut [Command]) {
    let blank = |c: &Command| matches!(c, Command::AddEntity { entity: Entity::Symbol(s), .. } if s.reference.trim().is_empty());
    if !cmds.iter().any(blank) {
        return;
    }
    // 同じ編集が指定する参照記号は、後ろのコマンドのものも避ける
    let mut given: Vec<String> = cmds
        .iter()
        .filter_map(|c| match c {
            Command::AddEntity { entity: Entity::Symbol(s), .. }
            | Command::UpdateEntity { entity: Entity::Symbol(s), .. } => Some(s.reference.clone()),
            Command::MoveToDevice { reference, .. } => Some(reference.clone()),
            Command::UpdateDevice { tag: Some(tag), .. } => Some(tag.product.clone()),
            _ => None,
        })
        .collect();
    for cmd in cmds {
        let Command::AddEntity { sheet_id, entity: Entity::Symbol(s) } = cmd else { continue };
        if !s.reference.trim().is_empty() {
            continue;
        }
        if let Some(device) = s.device.and_then(|d| project.devices.get(&d)) {
            s.reference = device.tag.product.clone();
            continue;
        }
        let Some(def) = crate::symbol::resolve_symbol(&s.symbol_id) else { continue };
        if def.is_net_mark() || def.ref_prefix.trim().is_empty() {
            continue;
        }
        s.reference = next_reference(project, *sheet_id, def.ref_prefix.trim(), given.iter().map(String::as_str));
        given.push(s.reference.clone());
    }
}

/// 機器を`devices`の内容にし、参照記号・型番を写している図面の文字も合わせる (一度に行うので入れ替えもできる)。
fn retag(project: &mut Project, devices: Vec<Device>) -> Applied {
    let mut old = Vec::new();
    // 機器id → (元の参照記号, 新しい参照記号)、型番の変わった機器 → (元の型番, 新しい型番)
    let mut renamed: HashMap<DeviceId, (String, String)> = HashMap::new();
    let mut reparted: HashMap<DeviceId, (String, String)> = HashMap::new();
    // 1台だけが使っていた参照記号の付け替え (相手の指定と計算ケースは文字で機器を指す)
    let in_use = placed_devices(project);
    let mut holders: BTreeMap<&str, usize> = BTreeMap::new();
    for d in in_use.iter().filter_map(|id| project.devices.get(id)) {
        *holders.entry(d.tag.product.as_str()).or_insert(0) += 1;
    }
    let by_text: BTreeMap<String, String> = devices
        .iter()
        .filter_map(|new| {
            let was = project.devices.get(&new.id)?;
            let others = holders.get(was.tag.product.as_str()).copied().unwrap_or(0) - usize::from(in_use.contains(&new.id));
            (was.tag.product != new.tag.product && others == 0)
                .then(|| (was.tag.product.clone(), new.tag.product.clone()))
        })
        .collect();
    let mut ops = Vec::new();
    for new in devices {
        let Some(device) = project.devices.get_mut(&new.id) else { continue };
        if *device == new {
            continue;
        }
        if device.tag.product != new.tag.product {
            renamed.insert(new.id, (device.tag.product.clone(), new.tag.product.clone()));
        }
        let main = |d: &Device| d.parts.first().map(|p| p.part_no.clone()).unwrap_or_default();
        if main(device) != main(&new) {
            reparted.insert(new.id, (main(device), main(&new)));
        }
        old.push(std::mem::replace(device, new.clone()));
        ops.push(PatchOp::DeviceUpserted { device: new });
    }

    let mut texts = Vec::new();
    // 値の欄を持たない機器は、最初のシンボル (コイルがあればコイル) に型番を書く
    let mut unwritten: BTreeSet<DeviceId> = reparted.keys().copied().collect();
    for (_, _, s) in placed(project) {
        if let Some(id) = s.device.filter(|_| !s.value.trim().is_empty()) {
            unwritten.remove(&id);
        }
    }
    let holder: BTreeMap<EntityId, DeviceId> = unwritten
        .into_iter()
        .filter_map(|id| {
            placed(project)
                .filter(|(_, _, s)| s.device == Some(id))
                .min_by_key(|(i, _, s)| (relay_role(&s.symbol_id) != Some(RelayRole::Coil), *i, s.id))
                .map(|(_, _, s)| (s.id, id))
        })
        .collect();
    let through: BTreeSet<String> = crate::symbol::builtin_symbols().into_iter().filter(|d| d.through).map(|d| d.id).collect();
    for sheet in &mut project.sheets {
        let sheet_id = sheet.id;
        for entity in sheet.entities.values_mut() {
            let changed = match entity {
                Entity::Symbol(s) => {
                    let before = s.clone();
                    if let Some((_, new)) = s.device.and_then(|d| renamed.get(&d)) {
                        s.reference.clone_from(new);
                    }
                    let part = s.device.and_then(|d| reparted.get(&d));
                    if let Some((was, part)) = part.filter(|_| !through.contains(&s.symbol_id)) {
                        // 元の型番と違う値 (嵌合相手の型番など) は残す
                        let had = !s.value.trim().is_empty() && s.value.trim() == was.trim();
                        if had || holder.contains_key(&s.id) {
                            s.value.clone_from(part);
                        }
                        // 端子の定義と部品DBの定格は型番ごとのもの
                        s.attrs.remove(TEMPLATE_ATTR);
                        s.attrs.remove(PART_RATINGS_ATTR);
                    }
                    if let Some(new) = s.attrs.get(crate::mate::MATES_WITH_ATTR).and_then(|m| by_text.get(m.trim())) {
                        s.attrs.insert(crate::mate::MATES_WITH_ATTR.into(), new.clone());
                    }
                    let attrs: Vec<(String, Option<String>)> = [TEMPLATE_ATTR, PART_RATINGS_ATTR, crate::mate::MATES_WITH_ATTR]
                        .into_iter()
                        .filter(|k| before.attrs.get(*k) != s.attrs.get(*k))
                        .map(|k| (k.to_string(), before.attrs.get(k).cloned()))
                        .collect();
                    let changed = before.reference != s.reference || before.value != s.value || !attrs.is_empty();
                    if changed {
                        texts.push(TagText::Symbol {
                            sheet_id,
                            entity_id: s.id,
                            reference: before.reference,
                            value: before.value,
                            attrs,
                        });
                    }
                    changed
                }
                Entity::Footprint(f) => match f.device.and_then(|d| renamed.get(&d)) {
                    Some((was, new)) if f.reference.trim() == was => {
                        texts.push(TagText::Footprint { sheet_id, entity_id: f.id, reference: f.reference.clone() });
                        f.reference.clone_from(new);
                        true
                    }
                    _ => false,
                },
                _ => false,
            };
            if changed {
                ops.push(PatchOp::EntityUpserted { sheet_id, entity: entity.clone() });
            }
        }
    }

    let mut assigned = false;
    for a in &mut project.plc_assignments {
        let Some((was, new)) = a.device.and_then(|d| renamed.get(&d)) else { continue };
        if a.module_ref.trim() == was {
            texts.push(TagText::Plc { id: a.id, module_ref: a.module_ref.clone() });
            a.module_ref.clone_from(new);
            assigned = true;
        }
    }
    if assigned {
        ops.push(PatchOp::PlcAssignmentsReplaced { assignments: project.plc_assignments.clone() });
    }

    let mut cases = false;
    for case in &mut project.sim_cases {
        let before = case.clone();
        let rename = |r: &String| by_text.get(r.trim()).cloned().unwrap_or_else(|| r.clone());
        case.open_switches = case.open_switches.iter().map(rename).collect();
        case.operated = case.operated.iter().map(rename).collect();
        case.overrides = std::mem::take(&mut case.overrides).into_iter().map(|(k, v)| (rename(&k), v)).collect();
        if *case != before {
            texts.push(TagText::Case { case: before });
            cases = true;
        }
    }
    if cases {
        ops.push(PatchOp::SimCasesReplaced { cases: project.sim_cases.clone() });
    }

    let inverse = if old.is_empty() { Vec::new() } else { vec![Command::RestoreTags { devices: old, texts }] };
    (ops, inverse)
}

/// [`Command::RestoreTags`]: 覚えた値をそのまま書き戻す。
pub(crate) fn restore(project: &mut Project, devices: &[Device], texts: &[TagText]) -> Applied {
    let mut ops = Vec::new();
    let mut old_devices = Vec::new();
    for was in devices {
        let Some(device) = project.devices.get_mut(&was.id) else { continue };
        let mut new = was.clone();
        // 機能の一覧は置き場の付け替えが持つ
        new.functions.clone_from(&device.functions);
        old_devices.push(std::mem::replace(device, new.clone()));
        ops.push(PatchOp::DeviceUpserted { device: new });
    }
    let mut old = Vec::new();
    let (mut assigned, mut cases) = (false, false);
    for text in texts {
        match text {
            TagText::Symbol { sheet_id, entity_id, reference, value, attrs } => {
                let Some(entity) = project.sheet_mut(*sheet_id).and_then(|s| s.entities.get_mut(entity_id)) else {
                    continue;
                };
                let Entity::Symbol(s) = entity else { continue };
                let undo = TagText::Symbol {
                    sheet_id: *sheet_id,
                    entity_id: *entity_id,
                    reference: std::mem::replace(&mut s.reference, reference.clone()),
                    value: std::mem::replace(&mut s.value, value.clone()),
                    attrs: attrs.iter().map(|(k, _)| (k.clone(), s.attrs.get(k).cloned())).collect(),
                };
                for (k, v) in attrs {
                    match v {
                        Some(v) => s.attrs.insert(k.clone(), v.clone()),
                        None => s.attrs.remove(k),
                    };
                }
                old.push(undo);
                ops.push(PatchOp::EntityUpserted { sheet_id: *sheet_id, entity: entity.clone() });
            }
            TagText::Footprint { sheet_id, entity_id, reference } => {
                let Some(entity) = project.sheet_mut(*sheet_id).and_then(|s| s.entities.get_mut(entity_id)) else {
                    continue;
                };
                let Entity::Footprint(f) = entity else { continue };
                let was = std::mem::replace(&mut f.reference, reference.clone());
                old.push(TagText::Footprint { sheet_id: *sheet_id, entity_id: *entity_id, reference: was });
                ops.push(PatchOp::EntityUpserted { sheet_id: *sheet_id, entity: entity.clone() });
            }
            TagText::Plc { id, module_ref } => {
                if let Some(a) = project.plc_assignments.iter_mut().find(|a| a.id == *id) {
                    let was = std::mem::replace(&mut a.module_ref, module_ref.clone());
                    old.push(TagText::Plc { id: *id, module_ref: was });
                    assigned = true;
                }
            }
            TagText::Case { case } => {
                if let Some(c) = project.sim_cases.iter_mut().find(|c| c.id == case.id) {
                    old.push(TagText::Case { case: std::mem::replace(c, case.clone()) });
                    cases = true;
                }
            }
        }
    }
    if assigned {
        ops.push(PatchOp::PlcAssignmentsReplaced { assignments: project.plc_assignments.clone() });
    }
    if cases {
        ops.push(PatchOp::SimCasesReplaced { cases: project.sim_cases.clone() });
    }
    (ops, vec![Command::RestoreTags { devices: old_devices, texts: old }])
}

/// [`Command::UpdateDevice`]。
pub(crate) fn update(project: &mut Project, id: DeviceId, change: DeviceChange, restoring: bool) -> Result<Applied> {
    let Some(device) = project.devices.get(&id) else { return invalid(format!("デバイスがありません: {id}")) };
    let mut new = device.clone();
    if let Some(tag) = change.tag {
        new.tag = DeviceTag {
            function: tag.function.trim().into(),
            location: tag.location.trim().into(),
            product: tag.product.trim().into(),
        };
        if new.tag.product.is_empty() {
            return invalid("参照記号を入力してください");
        }
        let taken = placed_devices(project)
            .iter()
            .any(|d| *d != id && project.devices.get(d).is_some_and(|d| key(&d.tag) == key(&new.tag)));
        if !restoring && new.tag != device.tag && taken {
            return invalid(format!("参照記号 {} は別のデバイスで使用しています", new.tag.product));
        }
    }
    if let Some(parts) = change.parts {
        if parts.iter().any(|p| p.part_no.trim().is_empty() || p.quantity == 0) {
            return invalid("型番と数量 (1以上) を指定してください");
        }
        new.parts = parts.to_vec();
    }
    if let Some(description) = change.description {
        new.description = description.to_string();
    }
    if let Some(attrs) = change.attrs {
        new.attrs.clone_from(attrs);
    }
    if let Some(fixed) = change.tag_fixed {
        new.tag_fixed = fixed;
    }
    Ok(retag(project, vec![new]))
}

/// 末尾の番号を分ける (番号の無い参照記号はNone)。
fn split(reference: &str) -> Option<(&str, u32, usize)> {
    let r = reference.trim();
    let prefix = r.trim_end_matches(|c: char| c.is_ascii_digit());
    let digits = &r[prefix.len()..];
    (!prefix.is_empty() && !digits.is_empty()).then(|| digits.parse().ok().map(|n| (prefix, n, digits.len())))?
}

/// 振り直しの一覧。接頭文字ごとに`start`から、シートの順・上から下・左から右の順に番号を付ける。
/// 確定した参照記号と、対象でない機器の番号は使わない。番号の無い参照記号は変えない。
/// `overrides`は「変更後」の欄で指定した参照記号。
pub fn renumber_plan(
    project: &Project,
    scope: &RenumberScope,
    start: u32,
    overrides: &BTreeMap<DeviceId, String>,
) -> Vec<RenumberRow> {
    let selected: BTreeSet<DeviceId> = match scope {
        RenumberScope::Selection { entity_ids, .. } => {
            let entity_ids: BTreeSet<&EntityId> = entity_ids.iter().collect();
            placed(project).filter(|(_, _, s)| entity_ids.contains(&s.id)).filter_map(|(_, _, s)| s.device).collect()
        }
        _ => BTreeSet::new(),
    };
    // 機器 → 読み順で最初のシンボル
    let mut first: BTreeMap<DeviceId, (usize, i64, i64, EntityId)> = BTreeMap::new();
    let mut in_scope: BTreeSet<DeviceId> = BTreeSet::new();
    let order = |v: f64| (v * 1000.0).round() as i64;
    for (i, sheet, s) in placed(project) {
        let Some(id) = s.device else { continue };
        let at = (i, order(s.at.y), order(s.at.x), s.id);
        let slot = first.entry(id).or_insert(at);
        *slot = (*slot).min(at);
        let inside = match scope {
            RenumberScope::Project => true,
            RenumberScope::Sheet { sheet_id } => sheet.id == *sheet_id,
            RenumberScope::Selection { .. } => selected.contains(&id),
        };
        if inside {
            in_scope.insert(id);
        }
    }
    let mut targets: Vec<&Device> = in_scope.iter().filter_map(|id| project.devices.get(id)).collect();
    targets.sort_by_key(|d| first[&d.id]);

    let movable: BTreeSet<DeviceId> =
        targets.iter().filter(|d| !d.tag_fixed && split(&d.tag.product).is_some()).map(|d| d.id).collect();
    let mut used: BTreeSet<(&str, u64)> = first
        .keys()
        .filter(|id| !movable.contains(id))
        .filter_map(|id| split(&project.devices.get(id)?.tag.product).map(|(p, n, _)| (p, u64::from(n))))
        .collect();

    // 接頭文字ごとの、次に調べる番号
    let mut cursor: HashMap<&str, u64> = HashMap::new();
    let mut rows: Vec<RenumberRow> = Vec::new();
    for d in targets {
        let current = d.tag.product.clone();
        let mut next = current.clone();
        if movable.contains(&d.id) {
            let (prefix, _, width) = split(&d.tag.product).expect("番号のある参照記号だけ");
            let n = cursor.entry(prefix).or_insert(u64::from(start));
            while used.contains(&(prefix, *n)) {
                *n += 1;
            }
            used.insert((prefix, *n));
            // ゼロ埋めの桁は保つ
            next = format!("{prefix}{n:0width$}");
        }
        if let Some(chosen) = overrides.get(&d.id).filter(|_| !d.tag_fixed) {
            next = chosen.trim().to_string();
        }
        let (sheet, _, _, entity) = first[&d.id];
        let sheet_ref = &project.sheets[sheet];
        let symbol = match sheet_ref.entities.get(&entity) {
            Some(Entity::Symbol(s)) => Some(s),
            _ => None,
        };
        rows.push(RenumberRow {
            device: d.id,
            current,
            next,
            kind: d.kind,
            part_no: d.parts.first().map(|p| p.part_no.clone()).unwrap_or_default(),
            symbol_id: symbol.map(|s| s.symbol_id.clone()).unwrap_or_default(),
            sheet_id: sheet_ref.id,
            sheet_no: sheet + 1,
            zone: symbol.map(|s| crate::xref::zone_at(sheet_ref, s.at)).unwrap_or_default(),
            state: if d.tag_fixed { RenumberState::Fixed } else { RenumberState::Same },
        });
    }

    // 変えた行の参照記号が、変えた後のほかの機器と重ならないか
    let after: BTreeMap<DeviceId, &str> = first
        .keys()
        .filter_map(|id| project.devices.get(id))
        .map(|d| (d.id, d.tag.product.as_str()))
        .chain(rows.iter().map(|r| (r.device, r.next.as_str())))
        .collect();
    // 参照記号 → (使う機器の数, 番号を確定した機器の数)
    let mut users: HashMap<&str, (usize, usize)> = HashMap::new();
    for (id, tag) in &after {
        let n = users.entry(tag).or_default();
        n.0 += 1;
        n.1 += usize::from(project.devices[id].tag_fixed);
    }
    let states: Vec<RenumberState> = rows
        .iter()
        .map(|row| {
            if row.state == RenumberState::Fixed {
                return row.state;
            }
            if row.next == row.current {
                return RenumberState::Same;
            }
            if row.next.is_empty() {
                return RenumberState::Empty;
            }
            // 確定した行はここに来ないので、確定した機器はどれもほかの機器
            match users[row.next.as_str()] {
                (1, _) => RenumberState::Change,
                (_, 0) => RenumberState::Duplicate,
                _ => RenumberState::FixedConflict,
            }
        })
        .collect();
    for (row, state) in rows.iter_mut().zip(states) {
        row.state = state;
    }
    rows
}

/// [`Command::RenumberDevices`]。
pub(crate) fn renumber(
    project: &mut Project,
    scope: &RenumberScope,
    start: u32,
    overrides: &BTreeMap<DeviceId, String>,
) -> Result<Applied> {
    let rows = renumber_plan(project, scope, start, overrides);
    if let Some(row) = rows.iter().find(|r| r.state.blocks()) {
        return invalid(format!("{} の変更後の参照記号を指定し直してください: {}", row.current, row.next));
    }
    let devices = rows
        .iter()
        .filter(|r| r.state == RenumberState::Change)
        .filter_map(|r| {
            let mut d = project.devices.get(&r.device)?.clone();
            d.tag.product.clone_from(&r.next);
            Some(d)
        })
        .collect();
    Ok(retag(project, devices))
}

/// [`Command::MoveToDevice`]: 移したあとのシンボル。変わらなければNone。
pub(crate) fn moved_symbol(
    project: &Project,
    sheet_id: SheetId,
    entity_id: EntityId,
    reference: &str,
) -> Result<Option<SymbolInstance>> {
    let sheet = project.sheet(sheet_id).ok_or(CoreError::SheetNotFound(sheet_id))?;
    let Some(Entity::Symbol(s)) = sheet.entities.get(&entity_id) else {
        return invalid(format!("シンボルがありません: {entity_id}"));
    };
    let tag = reference.trim();
    if tag.is_empty() {
        return invalid("参照記号を入力してください");
    }
    if s.reference.trim() == tag {
        return Ok(None);
    }
    let mut new = s.clone();
    new.reference = tag.to_string();
    (new.device, new.function) = (None, None);
    let target = placed_devices(project)
        .into_iter()
        .filter_map(|id| project.devices.get(&id))
        .find(|d| d.tag.product == tag && Some(d.id) != s.device);
    let Some(target) = target else { return Ok(Some(new)) };
    if let Some(used) = use_of(&s.symbol_id).filter(|_| crate::device_function::has_relay_functions(target)) {
        let taken: BTreeSet<&str> = placed(project)
            .filter(|(_, _, o)| o.device == Some(target.id))
            .filter_map(|(_, _, o)| o.function.as_deref())
            .collect();
        if !target.functions.iter().any(|f| used.fits(f, false) && !taken.contains(f.key.as_str())) {
            let name = match relay_role(&s.symbol_id) {
                Some(RelayRole::Coil) => "コイル",
                Some(RelayRole::ContactNo) => " a 接点",
                Some(RelayRole::ContactNc) => " b 接点",
                Some(RelayRole::ContactCo) => " c 接点",
                None => "主接点",
            };
            return invalid(format!("{tag} には空いている{name}がありません"));
        }
    }
    // 型番と部品の定義は移った先の機器のもの (移った先に型番が無ければ、元の機器の型番を持ち込まない)
    let main = |d: &Device| d.parts.first().map(|p| p.part_no.clone());
    let own = s.device.and_then(|d| project.devices.get(&d)).and_then(main);
    if main(target).is_some() || own.as_deref() == Some(s.value.trim()) {
        if !new.value.trim().is_empty() {
            new.value = main(target).unwrap_or_default();
        }
        new.attrs.remove(CONTACT_CONFIG_ATTR);
        new.attrs.remove(TEMPLATE_ATTR);
        new.attrs.remove(PART_RATINGS_ATTR);
    }
    Ok(Some(new))
}

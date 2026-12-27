//! 「参照記号だけ」の形式で、位置や機能の違う同じ参照記号のデバイスを区別して読む図面。
//!
//! 接点表、相互参照、部品表、デバイスの一覧、検証、回路の計算は参照記号の文字でまとめる。そのまま読むと
//! +MP1の`K1`と+MP2の`K1`が1台になるので、そのデバイスのシンボルだけ参照記号を`+MP1-K1`にした図面を読む。
//! 保存する図面は変えない。

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use crate::command::{Command, PatchOp};
use crate::device::{Device, DeviceId, DeviceKind, DeviceTag, TagStyle};
use crate::device_edit::TagText;
use crate::mate::MATES_WITH_ATTR;
use crate::model::{Entity, Project};
use crate::sim::SimOptions;

/// 参照記号だけでは区別できないデバイスと、その`=機能+位置-参照記号`の表示。
fn split_devices(project: &Project) -> BTreeMap<DeviceId, (String, String)> {
    if project.tag_style != TagStyle::Plain {
        return BTreeMap::new();
    }
    let split: BTreeSet<String> = crate::device_edit::plain_collisions(project).into_iter().flatten().collect();
    if split.is_empty() {
        return BTreeMap::new();
    }
    project
        .devices
        .values()
        .filter(|d| d.kind != DeviceKind::Cable && split.contains(&d.tag.designation()))
        .map(|d| (d.id, (d.tag.product.clone(), d.tag.designation())))
        .collect()
}

/// 参照記号だけの名前を、区別した読み替えの名前すべてにする。
fn expand(split: &BTreeMap<DeviceId, (String, String)>, name: &str) -> Vec<String> {
    let full: Vec<String> =
        split.values().filter(|(product, _)| product == name.trim()).map(|(_, full)| full.clone()).collect();
    if full.is_empty() { vec![name.to_string()] } else { full }
}

fn expand_keys(
    split: &BTreeMap<DeviceId, (String, String)>,
    map: BTreeMap<String, BTreeMap<String, String>>,
) -> BTreeMap<String, BTreeMap<String, String>> {
    map.into_iter().flat_map(|(name, v)| expand(split, &name).into_iter().map(move |n| (n, v.clone()))).collect()
}

/// 回路の計算に指定した参照記号を、[`distinct_view`]の名前にする。
pub(crate) fn expand_options(project: &Project, opts: &mut SimOptions) {
    let split = split_devices(project);
    if split.is_empty() {
        return;
    }
    opts.open_switches = opts.open_switches.iter().flat_map(|n| expand(&split, n)).collect();
    opts.operated = opts.operated.iter().flat_map(|n| expand(&split, n)).collect();
    opts.overrides = expand_keys(&split, std::mem::take(&mut opts.overrides));
}

/// 帳票に書くデバイスの名前。「参照記号だけ」の形式でも、区別できないデバイスは機能と位置を付ける。
pub(crate) fn shown(project: &Project, device: &Device) -> String {
    match split_devices(project).remove(&device.id) {
        Some((_, full)) => full,
        None => device.tag.text(project.tag_style),
    }
}

/// 参照記号の文字でまとめる処理が読む図面。区別の要らない図面はそのまま返す。
pub fn distinct_view(project: &Project) -> Cow<'_, Project> {
    // 機能も位置も使っていない図面は調べない
    if !project.devices.values().any(|d| d.tag.has_aspects()) {
        return Cow::Borrowed(project);
    }
    let split = split_devices(project);
    if split.is_empty() {
        return Cow::Borrowed(project);
    }
    let plain = |e: &Entity| match e {
        Entity::Symbol(s) => s.device.and_then(|d| split.get(&d)).is_some_and(|(_, full)| s.reference != *full),
        _ => false,
    };
    // すでに読み替えた図面 (写しを作り直すと、同じ図面として覚えた途中の表が使えない)
    if !project.sheets.iter().flat_map(|s| s.entities.values()).any(plain) {
        return Cow::Borrowed(project);
    }
    let mut view = project.clone();
    for sheet in &mut view.sheets {
        for entity in sheet.entities.values_mut() {
            let Entity::Symbol(s) = entity else { continue };
            if let Some((_, full)) = s.device.and_then(|d| split.get(&d)) {
                s.reference.clone_from(full);
            }
        }
    }
    // 計算ケースの「K1」は、その参照記号のすべてのデバイス
    for case in &mut view.sim_cases {
        case.open_switches = case.open_switches.iter().flat_map(|n| expand(&split, n)).collect();
        case.operated = case.operated.iter().flat_map(|n| expand(&split, n)).collect();
        case.overrides = expand_keys(&split, std::mem::take(&mut case.overrides));
    }
    Cow::Owned(view)
}

/// 編集のあとで、文字でデバイスを指す盤の部品・PLC割付・相手のコネクタ・計算ケースの名前を整える
/// (「参照記号だけ」の形式)。指していたデバイスが参照記号だけでは区別できなくなったら`+MP1-K1`に、
/// 区別できるようになったら`K1`に戻す。戻すコマンドは`inverse`の先頭へ足す。
pub(crate) fn settle_names(project: &mut Project, ops: &mut Vec<PatchOp>, inverse: &mut Vec<Command>) {
    if project.tag_style != TagStyle::Plain {
        return;
    }
    // この編集の前の参照記号 (最後に実行する戻しが、いちばん古い値を持つ)。`None`は編集で増えたデバイス
    let mut before: BTreeMap<DeviceId, Option<DeviceTag>> = BTreeMap::new();
    for command in inverse.iter() {
        match command {
            Command::RestoreTags { devices, .. } => {
                before.extend(devices.iter().map(|d| (d.id, Some(d.tag.clone()))));
            }
            Command::RestoreDevices { devices, remove, .. } => {
                before.extend(devices.iter().map(|d| (d.id, Some(d.tag.clone()))));
                before.extend(remove.iter().map(|id| (*id, None)));
            }
            _ => {}
        }
    }
    let has_aspects = project.devices.values().any(|d| d.tag.has_aspects());
    if !has_aspects && !before.values().flatten().any(DeviceTag::has_aspects) {
        return;
    }
    let split = split_devices(project);
    let mut names: BTreeMap<DeviceId, String> = BTreeMap::new();
    let mut by_full: BTreeMap<String, DeviceId> = BTreeMap::new();
    let mut by_product: BTreeMap<String, Vec<DeviceId>> = BTreeMap::new();
    for d in project.devices.values().filter(|d| d.kind != DeviceKind::Cable) {
        let name = split.get(&d.id).map_or_else(|| d.tag.product.clone(), |(_, full)| full.clone());
        names.insert(d.id, name);
        by_full.insert(d.tag.designation(), d.id);
        by_product.entry(d.tag.product.clone()).or_default().push(d.id);
    }
    let rename = |text: &str, pointed: Option<DeviceId>| -> Option<String> {
        let text = text.trim();
        let id = match by_product.get(text) {
            Some(holders) => {
                // 編集の前からこの参照記号だったデバイスが1台なら、それを指していた
                let had = |id: &&DeviceId| match before.get(*id) {
                    Some(was) => was.as_ref().is_some_and(|t| t.product == text),
                    None => true,
                };
                let old: Vec<&DeviceId> = holders.iter().filter(had).collect();
                match (pointed.filter(|p| holders.contains(p)), holders.as_slice(), old.as_slice()) {
                    (Some(id), _, _) => id,
                    (None, [id], _) => *id,
                    (None, _, [id]) => **id,
                    _ => return None,
                }
            }
            None => *by_full.get(text)?,
        };
        names.get(&id).filter(|name| *name != text).cloned()
    };
    let texts = rename_pointers(project, ops, rename);
    if !texts.is_empty() {
        inverse.insert(0, Command::RestoreTags { devices: Vec::new(), texts });
    }
}

/// 文字でデバイスを指す場所を書き換え、元の値を返す。`rename`には文字と、分かっていればデバイスのidを渡す。
fn rename_pointers(
    project: &mut Project,
    ops: &mut Vec<PatchOp>,
    rename: impl Fn(&str, Option<DeviceId>) -> Option<String>,
) -> Vec<TagText> {
    let mut texts = Vec::new();
    for sheet in &mut project.sheets {
        let sheet_id = sheet.id;
        for entity in sheet.entities.values_mut() {
            match entity {
                Entity::Footprint(f) => {
                    let Some(new) = rename(&f.reference, f.device) else { continue };
                    let reference = std::mem::replace(&mut f.reference, new);
                    texts.push(TagText::Footprint { sheet_id, entity_id: f.id, reference });
                }
                Entity::Symbol(s) => {
                    let Some(new) = s.attrs.get(MATES_WITH_ATTR).and_then(|m| rename(m, None)) else { continue };
                    let was = s.attrs.insert(MATES_WITH_ATTR.into(), new);
                    texts.push(TagText::Symbol {
                        sheet_id,
                        entity_id: s.id,
                        reference: s.reference.clone(),
                        value: s.value.clone(),
                        attrs: vec![(MATES_WITH_ATTR.into(), was)],
                    });
                }
                _ => continue,
            }
            ops.push(PatchOp::EntityUpserted { sheet_id, entity: entity.clone() });
        }
    }
    let mut assigned = false;
    for a in &mut project.plc_assignments {
        let Some(new) = rename(&a.module_ref, a.device) else { continue };
        let module_ref = std::mem::replace(&mut a.module_ref, new);
        texts.push(TagText::Plc { id: a.id, module_ref });
        assigned = true;
    }
    if assigned {
        ops.push(PatchOp::PlcAssignmentsReplaced { assignments: project.plc_assignments.clone() });
    }
    let mut cases = false;
    for case in &mut project.sim_cases {
        let before = case.clone();
        let to = |r: &String| rename(r, None).unwrap_or_else(|| r.clone());
        case.open_switches = case.open_switches.iter().map(to).collect();
        case.operated = case.operated.iter().map(to).collect();
        case.overrides = std::mem::take(&mut case.overrides).into_iter().map(|(k, v)| (to(&k), v)).collect();
        if *case != before {
            texts.push(TagText::Case { case: before });
            cases = true;
        }
    }
    if cases {
        ops.push(PatchOp::SimCasesReplaced { cases: project.sim_cases.clone() });
    }
    texts
}

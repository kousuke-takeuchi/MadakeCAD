//! 「参照記号だけ」の形式で、位置や機能の違う同じ参照記号のデバイスを区別して読む図面。
//!
//! 接点表、相互参照、部品表、デバイスの一覧、検証、回路の計算は参照記号の文字でまとめる。そのまま読むと
//! +MP1の`K1`と+MP2の`K1`が1台になるので、そのデバイスのシンボルだけ参照記号を`+MP1-K1`にした図面を読む。
//! 保存する図面は変えない。

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use crate::device::{DeviceId, DeviceKind, TagStyle};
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

//! ケーブルのデバイス (設計 `2026-12-25-connection-model-design.md` §4、段階6)。
//!
//! 1本のケーブルは1台のデバイス ([`DeviceKind::Cable`]) で、図面の[`Cable`]はその図です。図は自分の形と
//! 芯の割当て (`wire` / `end_a` / `end_b`) を持ちます。参照記号・型番・芯数・線径・長さ・シールドと、
//! 定めた芯の表の色と線径は、デバイスの内容の**写し**です (ファイルにも書きます)。
//!
//! 整え案のシートの図は、同じ参照記号のデバイスを指すだけで、内容を書き換えず、写しもしません。

use std::collections::{BTreeMap, BTreeSet};

use crate::command::{Command, PatchOp};
use crate::conversion::Note;
use crate::device::{Device, DeviceId, DeviceKind, DevicePart, DeviceTag};
use crate::diagnostic::{Diagnostic, Severity};
use crate::model::{Cable, CableCore, Entity, EntityId, Project, Sheet, SheetId};
use crate::natural::natural_cmp;
use crate::strip_content::DeviceContent;

pub use crate::cable_content::*;

/// ERC (警告): 同じ参照記号のケーブルで、1本の芯を2か所で使っている。
pub const CABLE_CORE_DUPLICATE: &str = "erc.cable_core_duplicate";
/// ERC (警告): 芯の表に無い芯を使っている。
pub const CABLE_CORE_UNKNOWN: &str = "erc.cable_core_unknown";
/// ERC (情報): 芯の表に、使っていない芯がある。
pub const CABLE_CORE_FREE: &str = "erc.cable_core_free";

/// ケーブルのデバイスのidを、最初の図のidから作るときの値 (同じ図面の変換が毎回同じidになる)。
const DEVICE_ID_MASK: u128 = 0x6361_626c_655f_6465_7669_6365_5f69_6421;

/// ケーブルの図の置き場所。並びは、整え案でないシート、シートの順、idの順。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Loc {
    variant: bool,
    sheet: usize,
    id: EntityId,
}

fn locs(project: &Project) -> Vec<Loc> {
    let mut out: Vec<Loc> = project
        .sheets
        .iter()
        .enumerate()
        .flat_map(|(sheet, s)| {
            let variant = s.is_variant();
            s.entities
                .values()
                .filter(|e| matches!(e, Entity::Cable(_)))
                .map(move |e| Loc { variant, sheet, id: e.id() })
        })
        .collect();
    out.sort();
    out
}

fn cable(project: &Project, loc: Loc) -> &Cable {
    match project.sheets[loc.sheet].entities.get(&loc.id) {
        Some(Entity::Cable(c)) => c,
        _ => unreachable!("ケーブルの場所"),
    }
}

fn cable_mut(project: &mut Project, loc: Loc) -> &mut Cable {
    match project.sheets[loc.sheet].entities.get_mut(&loc.id) {
        Some(Entity::Cable(c)) => c,
        _ => unreachable!("ケーブルの場所"),
    }
}

/// デバイスの図。
fn drawings(project: &Project, id: DeviceId) -> Vec<Loc> {
    locs(project).into_iter().filter(|l| cable(project, *l).device == Some(id)).collect()
}

/// ドレイン線を除いた芯の呼び名。
fn names(c: &Cable) -> BTreeSet<&str> {
    c.cores.iter().map(|k| k.core.trim()).collect()
}

fn drain(c: &Option<crate::model::CableShield>) -> Option<&str> {
    c.as_ref().and_then(|s| s.drain_core.as_deref()).map(str::trim)
}

fn part_no(device: &Device) -> &str {
    device.parts.first().map_or("", |p| p.part_no.as_str())
}

fn set_part_no(device: &mut Device, value: &str) {
    if value.is_empty() {
        if !device.parts.is_empty() {
            device.parts.remove(0);
        }
    } else if let Some(first) = device.parts.first_mut() {
        first.part_no = value.to_string();
    } else {
        device.parts = vec![DevicePart { part_no: value.to_string(), quantity: 1 }];
    }
}

fn content(device: &Device) -> CableContent {
    device.content.cable().cloned().unwrap_or_default()
}

/// 図の型番・芯数・線径・長さ・シールドがデバイスと同じか。`blank`なら、図で未設定の項目は同じとみなす。
fn same_data(device: &Device, c: &Cable, blank: bool) -> bool {
    let d = content(device);
    let part = c.part_no.trim();
    (part == part_no(device).trim() || blank && part.is_empty())
        && (c.core_count == d.core_count || blank && (part.is_empty() || c.core_count == 0))
        && (c.sq == d.sq || blank && c.sq <= 0.0)
        && (c.length_m == d.length_m || blank && c.length_m.is_none())
        && (c.shield == d.shield || blank && c.shield.is_none())
}

/// 図`loc`が、デバイス`id`の図に加われるか。同じ芯を2回使うものは加わらない。`count`なら、
/// 使う芯が芯数を超えるものも加わらない。
fn joinable(project: &Project, id: DeviceId, loc: Loc, blank: bool, count: bool) -> bool {
    let c = cable(project, loc);
    let Some(device) = project.devices.get(&id) else { return false };
    if device.kind != DeviceKind::Cable || device.tag.product != c.reference.trim() || !same_data(device, c, blank) {
        return false;
    }
    if loc.variant {
        return true;
    }
    let mine = names(c);
    let mut all: BTreeSet<&str> = mine.clone();
    for other in drawings(project, id).into_iter().filter(|l| *l != loc && !l.variant) {
        let used = names(cable(project, other));
        if !mine.is_disjoint(&used) {
            return false;
        }
        all.extend(used);
    }
    let d = content(device);
    let cores = all.iter().filter(|n| Some(**n) != drain(&d.shield)).count();
    !count || all.len() == mine.len() || cores <= d.core_count
}

/// 参照記号が同じで、図`loc`が加われるケーブルのデバイス。
fn find(project: &Project, loc: Loc, blank: bool, exclude: Option<DeviceId>) -> Option<DeviceId> {
    let reference = cable(project, loc).reference.trim();
    let candidates: BTreeSet<DeviceId> = project
        .devices
        .values()
        .filter(|d| d.kind == DeviceKind::Cable && d.tag.product == reference && Some(d.id) != exclude)
        .map(|d| d.id)
        .collect();
    let mut ordered: Vec<(Option<Loc>, DeviceId)> =
        candidates.into_iter().map(|d| (drawings(project, d).into_iter().next(), d)).collect();
    ordered.sort();
    ordered.into_iter().map(|c| c.1).find(|d| joinable(project, *d, loc, blank, true))
}

/// 図`loc`の内容で新しいデバイスを作り、図を付ける。`source`の定めた芯の表は引き継ぐ。
fn create(project: &mut Project, loc: Loc, source: Option<CableContent>) -> DeviceId {
    let c = cable(project, loc);
    let mut n = loc.id.as_u128() ^ DEVICE_ID_MASK;
    while project.devices.contains_key(&DeviceId::from_u128(n)) {
        n = n.wrapping_add(1);
    }
    let id = DeviceId::from_u128(n);
    let mut content = data_of(c);
    if let Some(s) = source.filter(|s| s.defined) {
        content.cores = s.cores;
        content.defined = true;
    }
    let mut device = Device {
        id,
        tag: DeviceTag { product: c.reference.trim().to_string(), ..Default::default() },
        tag_fixed: false,
        kind: DeviceKind::Cable,
        parts: Vec::new(),
        description: String::new(),
        attrs: BTreeMap::new(),
        functions: Vec::new(),
        electrical: Default::default(),
        content: DeviceContent::Cable(content),
    };
    set_part_no(&mut device, &c.part_no);
    project.devices.insert(id, device);
    cable_mut(project, loc).device = Some(id);
    id
}

fn data_of(c: &Cable) -> CableContent {
    CableContent {
        core_count: c.core_count,
        sq: c.sq,
        length_m: c.length_m,
        shield: c.shield.clone(),
        cores: Vec::new(),
        defined: false,
    }
}

/// 定めていない芯の表を、図の芯を集めたものにする (これまでの並びを保つ)。
fn sync_table(project: &mut Project, id: DeviceId) {
    let all = drawings(project, id);
    let real: Vec<Loc> = all.iter().copied().filter(|l| !l.variant).collect();
    let mut drawn: Vec<CoreDef> = Vec::new();
    for loc in if real.is_empty() { all } else { real } {
        for k in &cable(project, loc).cores {
            if !drawn.iter().any(|d| d.key == k.core.trim()) {
                drawn.push(CoreDef { key: k.core.trim().to_string(), color: k.color.clone(), sq: k.sq });
            }
        }
    }
    let Some(DeviceContent::Cable(content)) = project.devices.get_mut(&id).map(|d| &mut d.content) else { return };
    if content.defined {
        return;
    }
    let position = |key: &str| content.cores.iter().position(|d| d.key == key).unwrap_or(usize::MAX);
    drawn.sort_by_key(|d| position(&d.key));
    content.cores = drawn;
}

/// デバイスの内容を整え案でないシートの図へ写す。変わった図の、写す前の状態を返す。
fn write_views(project: &mut Project, id: DeviceId) -> Vec<(SheetId, Cable)> {
    let Some(device) = project.devices.get(&id) else { return Vec::new() };
    let (reference, part, d) = (device.tag.product.clone(), part_no(device).to_string(), content(device));
    let mut changed = Vec::new();
    for loc in drawings(project, id).into_iter().filter(|l| !l.variant) {
        let before = cable(project, loc).clone();
        let mut c = before.clone();
        if c.reference.trim() != reference {
            c.reference.clone_from(&reference);
        }
        if c.part_no.trim() != part.trim() {
            c.part_no.clone_from(&part);
        }
        (c.core_count, c.sq, c.length_m) = (d.core_count, d.sq, d.length_m);
        c.shield.clone_from(&d.shield);
        if d.defined {
            for k in &mut c.cores {
                if let Some(def) = d.cores.iter().find(|def| def.key == k.core.trim()) {
                    if !def.color.is_empty() {
                        k.color.clone_from(&def.color);
                    }
                    k.sq = def.sq;
                }
            }
        }
        let entity = Entity::Cable(c.clone());
        if serde_json::to_value(&entity).ok() != serde_json::to_value(Entity::Cable(before.clone())).ok() {
            changed.push((project.sheets[loc.sheet].id, before));
            *cable_mut(project, loc) = c;
        }
    }
    changed
}

/// 読み込んだ図面の図とデバイスを合わせる (何度行っても同じ結果)。エンジンの書いたファイルは変わらない。
pub(crate) fn normalize(project: &mut Project) {
    let all = locs(project);
    let mut sources: BTreeMap<EntityId, CableContent> = BTreeMap::new();
    // 指し先が無い・参照記号が違う図は、付け直す
    for &loc in &all {
        let c = cable(project, loc);
        let Some(id) = c.device else { continue };
        let ok = project
            .devices
            .get(&id)
            .is_some_and(|d| d.kind == DeviceKind::Cable && d.tag.product == c.reference.trim());
        if !ok {
            if let Some(s) = project.devices.get(&id).and_then(|d| d.content.cable()) {
                sources.insert(loc.id, s.clone());
            }
            cable_mut(project, loc).device = None;
        }
    }
    // アプリの外で内容を変えた図: 最初の図が正。ほかの違う図は別のケーブルにする
    let mut seen: BTreeSet<DeviceId> = BTreeSet::new();
    for &loc in all.iter().filter(|l| !l.variant) {
        let c = cable(project, loc).clone();
        let Some(id) = c.device else { continue };
        let first = seen.insert(id);
        let device = project.devices.get_mut(&id).expect("上で確かめた");
        if same_data(device, &c, false) {
            continue;
        }
        if first {
            let old = content(device);
            device.content = DeviceContent::Cable(CableContent { cores: old.cores, defined: old.defined, ..data_of(&c) });
            set_part_no(device, &c.part_no);
        } else {
            sources.insert(loc.id, content(device));
            cable_mut(project, loc).device = None;
        }
    }
    for &loc in &all {
        let c = cable(project, loc);
        if c.device.is_some() || c.reference.trim().is_empty() {
            continue;
        }
        // 整え案の写しは、同じ参照記号のデバイスに入る
        match find(project, loc, false, None) {
            Some(id) => cable_mut(project, loc).device = Some(id),
            None => {
                create(project, loc, sources.remove(&loc.id));
            }
        }
    }
    let used: BTreeSet<DeviceId> = all.iter().filter_map(|l| cable(project, *l).device).collect();
    project.devices.retain(|id, d| d.kind != DeviceKind::Cable || used.contains(id));
    for id in used {
        sync_table(project, id);
    }
}

/// 版を上げるときの変換 ([`crate::io::MIGRATION_STEPS`])。
pub(crate) fn migrate(project: &mut Project, notes: &mut Vec<Note>) -> crate::Result<()> {
    normalize(project);
    let mut by_reference: BTreeMap<String, Vec<(DeviceId, usize)>> = BTreeMap::new();
    for device in project.devices.values().filter(|d| d.kind == DeviceKind::Cable) {
        let real = drawings(project, device.id).iter().filter(|l| !l.variant).count();
        if real > 0 {
            by_reference.entry(device.tag.product.clone()).or_default().push((device.id, real));
        }
    }
    if by_reference.is_empty() {
        return Ok(());
    }
    notes.push(Note::changed("ケーブルを、芯を持つデバイスとして保存しました。図面の形と芯の割当ては変わりません"));
    let mut references: Vec<&String> = by_reference.keys().collect();
    references.sort_by(|a, b| natural_cmp(a, b));
    for reference in references {
        let devices = &by_reference[reference];
        for (_, n) in devices.iter().filter(|d| d.1 > 1) {
            notes.push(Note::changed(format!(
                "参照記号 {reference} のケーブルの図 {n} 個を、1本のケーブルにまとめました。ケーブル一覧は1行になり、長さは1回だけ数えます"
            )));
        }
        if devices.len() > 1 {
            notes.push(Note::check(format!(
                "参照記号 {reference} のケーブルが {} 本あります。同じ芯を使っているか、型番・芯数・線径・長さ・シールドが違うため、\
                 別のケーブルのままにしました。参照記号と芯の割当てを確認してください",
                devices.len()
            )));
        }
    }
    Ok(())
}

/// 逆コマンドから、ケーブルの図の編集の前の状態を集める (新しく入った図はNone)。
fn previous(project: &Project, inverse: &[Command]) -> BTreeMap<EntityId, Option<Cable>> {
    let mut old = BTreeMap::new();
    let put = |old: &mut BTreeMap<EntityId, Option<Cable>>, e: &Entity| {
        if let Entity::Cable(c) = e {
            old.insert(c.id, Some(c.clone()));
        }
    };
    for command in inverse {
        match command {
            Command::AddEntity { entity, .. } | Command::UpdateEntity { entity, .. } => put(&mut old, entity),
            Command::RestoreMoved { old: entities, .. } => entities.iter().for_each(|e| put(&mut old, e)),
            Command::RestoreSheet { sheet, .. } => sheet.entities.values().for_each(|e| put(&mut old, e)),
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

/// 参照記号以外の、利用者が変えた項目をデバイスへ取り込む。
fn absorb(device: &mut Device, old: &Cable, now: &Cable) {
    let mut d = content(device);
    if now.part_no != old.part_no {
        set_part_no(device, &now.part_no);
    }
    if now.core_count != old.core_count {
        d.core_count = now.core_count;
    }
    if now.sq != old.sq {
        d.sq = now.sq;
    }
    if now.length_m != old.length_m {
        d.length_m = now.length_m;
    }
    if now.shield != old.shield {
        d.shield.clone_from(&now.shield);
    }
    // 定めた表の芯の色は、同じ割当てのまま色を変えたときだけ取り込む (芯の選び直しでは変えない)
    if d.defined {
        let same_row = |a: &CableCore, b: &CableCore| (&a.core, a.wire, &a.end_a, &a.end_b) == (&b.core, b.wire, &b.end_a, &b.end_b);
        for k in &now.cores {
            let changed = old.cores.iter().any(|o| same_row(o, k) && (&o.color, o.sq) != (&k.color, k.sq));
            if let Some(def) = d.cores.iter_mut().find(|def| changed && def.key == k.core.trim()) {
                def.color.clone_from(&k.color);
                def.sq = k.sq;
            }
        }
    }
    device.content = DeviceContent::Cable(d);
}

fn is_cable(project: &Project, id: DeviceId) -> bool {
    project.devices.get(&id).is_some_and(|d| d.kind == DeviceKind::Cable)
}

fn tag_matches(project: &Project, id: DeviceId, reference: &str) -> bool {
    project.devices.get(&id).is_some_and(|d| d.tag.product == reference)
}

/// デバイス`id`を指す、`loc`以外の整え案でない図。
fn others(project: &Project, all: &[Loc], loc: Loc, id: DeviceId) -> Vec<Loc> {
    all.iter().copied().filter(|l| *l != loc && !l.variant && cable(project, *l).device == Some(id)).collect()
}

/// 編集のあとで ([`crate::device_table::reconcile`]の後)、ケーブルの図とデバイスを合わせる。
/// 変更は`ops`へ足し、戻すコマンドを`inverse`の先頭へ入れる。元に戻す・やり直すでは呼ばない。
pub(crate) fn settle(project: &mut Project, ops: &mut Vec<PatchOp>, inverse: &mut Vec<Command>) {
    let mut touched: BTreeSet<EntityId> = BTreeSet::new();
    let mut edited: BTreeSet<DeviceId> = BTreeSet::new();
    let mut sheet_removed = false;
    for op in ops.iter() {
        match op {
            PatchOp::EntityUpserted { entity: Entity::Cable(c), .. } => {
                touched.insert(c.id);
            }
            PatchOp::EntityRemoved { id, .. } => {
                touched.insert(*id);
            }
            PatchOp::SheetAdded { sheet, .. } => {
                touched.extend(sheet.entities.values().filter(|e| matches!(e, Entity::Cable(_))).map(Entity::id));
            }
            PatchOp::SheetRemoved { .. } => sheet_removed = true,
            PatchOp::DeviceUpserted { device } if device.kind == DeviceKind::Cable => {
                edited.insert(device.id);
            }
            _ => {}
        }
    }
    if touched.is_empty() && edited.is_empty() && !sheet_removed {
        return;
    }
    let old = previous(project, inverse);
    if sheet_removed {
        touched.extend(old.keys().copied());
    }
    // この編集の逆コマンドが取り除くデバイス (この編集で作ったもの)
    let made: BTreeSet<DeviceId> = inverse
        .iter()
        .filter_map(|c| match c {
            Command::RestoreDevices { remove, .. } => Some(remove.iter().copied()),
            _ => None,
        })
        .flatten()
        .collect();
    let all = locs(project);
    let mut present: Vec<Loc> = all.iter().copied().filter(|l| touched.contains(&l.id)).collect();
    present.sort();
    let gone: Vec<&Cable> = touched
        .iter()
        .filter(|id| !present.iter().any(|l| l.id == **id))
        .filter_map(|id| old.get(id)?.as_ref())
        .collect();
    let mut affected = edited;
    affected.extend(gone.iter().filter_map(|c| c.device));
    affected.extend(present.iter().filter_map(|l| old.get(&l.id)?.as_ref()?.device));

    let devices_before = project.devices.clone();
    let entities_before: BTreeMap<Loc, Cable> = all.iter().map(|l| (*l, cable(project, *l).clone())).collect();

    for loc in present {
        let now = cable(project, loc).clone();
        let before = old.get(&loc.id).map_or(Some(now.clone()), Clone::clone);
        let reference = now.reference.trim().to_string();
        if reference.is_empty() {
            affected.extend(now.device);
            cable_mut(project, loc).device = None;
            continue;
        }
        let now_cable = now.device.filter(|d| is_cable(project, *d));
        let linked = now_cable.or(before.as_ref().and_then(|b| b.device).filter(|d| is_cable(project, *d)));
        affected.extend(linked);
        if loc.variant {
            let same = linked.filter(|d| tag_matches(project, *d, &reference));
            match same.or_else(|| find(project, loc, true, None)) {
                Some(id) => cable_mut(project, loc).device = Some(id),
                None => {
                    let source = linked.map(|d| content(&project.devices[&d]));
                    create(project, loc, source);
                }
            }
        } else if let Some(before) = before {
            let Some(id) = linked else {
                match find(project, loc, true, None) {
                    Some(id) => cable_mut(project, loc).device = Some(id),
                    None => {
                        create(project, loc, None);
                    }
                }
                affected.extend(cable(project, loc).device);
                continue;
            };
            cable_mut(project, loc).device = Some(id);
            if !tag_matches(project, id, &reference) && before.reference.trim() != reference {
                let target = find(project, loc, true, Some(id));
                if let Some(target) = target {
                    cable_mut(project, loc).device = Some(target);
                } else if others(project, &all, loc, id).iter().all(|l| cable(project, *l).reference.trim() == reference) {
                    let device = project.devices.get_mut(&id).expect("直前に確認した");
                    device.tag.product = reference.clone();
                    absorb(device, &before, &now);
                } else {
                    let mut source = content(&project.devices[&id]);
                    source.defined &= !source.cores.is_empty();
                    cable_mut(project, loc).device = None;
                    create(project, loc, Some(source));
                }
            } else {
                let changed = !same_data(&project.devices[&id], &now, false) || names(&before) != names(&now);
                absorb(project.devices.get_mut(&id).expect("直前に確認した"), &before, &now);
                // 1個だけの図を変えて、ほかのケーブルの続きになったら、まとめる
                if changed && others(project, &all, loc, id).is_empty() {
                    if let Some(target) = find(project, loc, false, Some(id)) {
                        cable_mut(project, loc).device = Some(target);
                    }
                }
            }
        } else {
            // 新しく入った図 (追加・貼り付け・複製・マクロ)
            let explicit = now_cable.filter(|d| tag_matches(project, *d, &reference));
            let target = explicit.filter(|d| {
                let alone = others(project, &all, loc, *d).is_empty();
                alone || joinable(project, *d, loc, true, false)
            });
            match target {
                Some(id) => {
                    if others(project, &all, loc, id).is_empty() && !made.contains(&id) && !same_data(&project.devices[&id], &now, false) {
                        let device = project.devices.get_mut(&id).expect("直前に確認した");
                        let kept = content(device);
                        device.content =
                            DeviceContent::Cable(CableContent { cores: kept.cores, defined: kept.defined, ..data_of(&now) });
                        set_part_no(device, &now.part_no);
                    }
                    cable_mut(project, loc).device = Some(id);
                }
                None => {
                    let source = now_cable.map(|d| content(&project.devices[&d]));
                    cable_mut(project, loc).device = None;
                    match find(project, loc, true, None) {
                        Some(id) => cable_mut(project, loc).device = Some(id),
                        None => {
                            create(project, loc, source);
                        }
                    }
                }
            }
        }
        affected.extend(cable(project, loc).device);
    }

    let used: BTreeSet<DeviceId> = locs(project).into_iter().filter_map(|l| cable(project, l).device).collect();
    for id in affected {
        if project.devices.get(&id).is_none_or(|d| d.kind != DeviceKind::Cable) {
            continue;
        }
        if used.contains(&id) {
            sync_table(project, id);
            write_views(project, id);
        } else {
            project.devices.remove(&id);
        }
    }

    // 変わった内容をpatchと逆コマンドにする
    let ids: BTreeSet<DeviceId> = devices_before.keys().chain(project.devices.keys()).copied().collect();
    let mut restore = Vec::new();
    let mut remove = Vec::new();
    for id in ids {
        let (was, now) = (devices_before.get(&id), project.devices.get(&id));
        if was == now {
            continue;
        }
        match now {
            Some(device) => ops.push(PatchOp::DeviceUpserted { device: device.clone() }),
            None => ops.push(PatchOp::DeviceRemoved { id }),
        }
        match was {
            Some(device) => restore.push(device.clone()),
            None => remove.push(id),
        }
    }
    let json = |c: &Cable| serde_json::to_value(Entity::Cable(c.clone())).ok();
    let mut changed = Vec::new();
    let mut undo = Vec::new();
    for (loc, was) in entities_before {
        let now = cable(project, loc);
        if json(now) == json(&was) {
            continue;
        }
        let sheet_id = project.sheets[loc.sheet].id;
        changed.push((sheet_id, Entity::Cable(now.clone())));
        // 編集で触った図は、その編集の逆コマンドが丸ごと戻す
        if !old.contains_key(&loc.id) {
            undo.push(Command::UpdateEntity { sheet_id, entity: Entity::Cable(was) });
        }
    }
    if !restore.is_empty() || !remove.is_empty() {
        inverse.insert(0, Command::RestoreDevices { devices: restore, remove, links: Vec::new() });
    }
    inverse.splice(0..0, undo);
    crate::device_table::patch_entities(ops, changed);
}

/// [`Command::SetCableCores`]の実装。`target`はケーブルのデバイスか、ケーブルの図。
pub(crate) fn set_cores(
    project: &mut Project,
    target: uuid::Uuid,
    cores: &[CoreDef],
    restoring: bool,
) -> crate::Result<(Vec<PatchOp>, Vec<Command>)> {
    let invalid = |m: String| crate::CoreError::InvalidCommand(m);
    let mut ops = Vec::new();
    let mut inverse = Vec::new();
    let id = if project.devices.contains_key(&target) {
        target
    } else {
        let Some(loc) = locs(project).into_iter().find(|l| l.id == target) else {
            return if restoring { Ok((ops, inverse)) } else { Err(invalid(format!("ケーブルがありません: {target}"))) };
        };
        match cable(project, loc).device.filter(|d| project.devices.contains_key(d)) {
            Some(id) => id,
            None => {
                if cable(project, loc).reference.trim().is_empty() {
                    return Err(invalid("参照記号の無いケーブルには芯の表を持てません".into()));
                }
                let before = Entity::Cable(cable(project, loc).clone());
                // 同じ参照記号のケーブルの続きなら、そのデバイスに入る
                let joined = find(project, loc, true, None);
                let id = joined.unwrap_or_else(|| create(project, loc, None));
                cable_mut(project, loc).device = Some(id);
                let sheet_id = project.sheets[loc.sheet].id;
                ops.push(PatchOp::EntityUpserted { sheet_id, entity: Entity::Cable(cable(project, loc).clone()) });
                inverse.push(Command::UpdateEntity { sheet_id, entity: before });
                if joined.is_none() {
                    inverse.push(Command::RestoreDevices { devices: Vec::new(), remove: vec![id], links: Vec::new() });
                }
                id
            }
        }
    };
    let made = inverse.iter().any(|c| matches!(c, Command::RestoreDevices { .. }));
    let device = project.devices.get_mut(&id).ok_or_else(|| invalid(format!("デバイスがありません: {id}")))?;
    if device.kind != DeviceKind::Cable {
        return Err(invalid(format!("ケーブルではありません: {}", device.tag.product)));
    }
    let mut keys = BTreeSet::new();
    for c in cores {
        if c.key.trim().is_empty() || c.key.trim() != c.key || !keys.insert(c.key.as_str()) {
            return Err(invalid(format!("芯の呼び名が空欄か重複しています: {}", c.key)));
        }
        if c.sq.is_some_and(|sq| !(sq.is_finite() && sq > 0.0)) {
            return Err(invalid(format!("芯 {} の線径は0より大きい値を指定してください", c.key)));
        }
    }
    let before = device.clone();
    let mut new = content(device);
    new.defined = !cores.is_empty();
    if new.defined {
        new.cores = cores.to_vec();
        new.core_count = cores.iter().filter(|c| Some(c.key.as_str()) != drain(&new.shield)).count();
    }
    device.content = DeviceContent::Cable(new);
    if *device != before {
        ops.push(PatchOp::DeviceUpserted { device: device.clone() });
        if !made {
            inverse.push(Command::RestoreDevices { devices: vec![before], remove: Vec::new(), links: Vec::new() });
        }
    }
    Ok((ops, inverse))
}

/// ケーブル`reference`のデバイスで、型番が`part`と合うもの (`AddCable`が続きの図を作るときに使う)。
pub(crate) fn existing<'a>(project: &'a Project, reference: &str, part: &str) -> Option<&'a Device> {
    let (reference, part) = (reference.trim(), part.trim());
    if reference.is_empty() {
        return None;
    }
    project.devices.values().find(|d| {
        d.kind == DeviceKind::Cable
            && d.tag.product == reference
            && (part.is_empty() || part_no(d).trim() == part)
            && drawings(project, d.id).iter().any(|l| !l.variant)
    })
}

/// [`existing`]のケーブルの続きとして`new`の図を作る。型番・線径・長さ・シールドを引き継ぎ、
/// 芯は使っていないものを順に割り当てる。
pub(crate) fn continue_cable(project: &Project, device: &Device, new: &mut Cable) {
    let d = content(device);
    new.device = Some(device.id);
    new.part_no = part_no(device).to_string();
    (new.sq, new.length_m, new.shield) = (d.sq, d.length_m, d.shield.clone());
    if new.core_count == 0 {
        new.core_count = d.core_count;
    }
    let used: BTreeSet<String> = drawings(project, device.id)
        .into_iter()
        .filter(|l| !l.variant)
        .flat_map(|l| cable(project, l).cores.iter().map(|k| k.core.trim().to_string()).collect::<Vec<_>>())
        .collect();
    let table = d.cores.iter().filter(|c| d.defined && Some(c.key.as_str()) != drain(&d.shield));
    let mut free = table
        .map(|c| (c.key.clone(), Some(c)))
        .chain((1..).map(|n: u32| (n.to_string(), None)))
        .filter(|(key, _)| !used.contains(key));
    let mut taken = BTreeSet::new();
    for k in &mut new.cores {
        let Some((key, def)) = free.by_ref().find(|(key, _)| !taken.contains(key)) else { break };
        taken.insert(key.clone());
        k.core = key;
        if let Some(def) = def {
            if !def.color.is_empty() {
                k.color.clone_from(&def.color);
            }
            k.sq = def.sq;
        }
    }
}

/// [`Command::AssignCore`]が書き換える図: 芯`core`を持つ1本線の図、無ければ最初の1本線の図。
pub(crate) fn run_drawing(project: &Project, device: DeviceId, core: &str) -> Option<(SheetId, Cable)> {
    let runs: Vec<Loc> =
        drawings(project, device).into_iter().filter(|l| !l.variant && cable(project, *l).is_run()).collect();
    let holds = |l: &&Loc| cable(project, **l).cores.iter().any(|k| k.core.trim() == core);
    let loc = runs.iter().find(holds).or(runs.first())?;
    Some((project.sheets[loc.sheet].id, cable(project, *loc).clone()))
}

/// 1本のケーブル (デバイス) の図ごとのまとまり。並びは図の現れた順 (帳票の行)。
pub fn cables(project: &Project) -> Vec<Vec<(&Sheet, &Cable)>> {
    let mut out: Vec<Vec<(&Sheet, &Cable)>> = Vec::new();
    let mut index: BTreeMap<DeviceId, usize> = BTreeMap::new();
    for sheet in project.real_sheets() {
        for e in sheet.entities.values() {
            let Entity::Cable(c) = e else { continue };
            match c.device {
                Some(id) => {
                    let i = *index.entry(id).or_insert_with(|| {
                        out.push(Vec::new());
                        out.len() - 1
                    });
                    out[i].push((sheet, c));
                }
                None => out.push(vec![(sheet, c)]),
            }
        }
    }
    out
}

/// シートの図のうち、ほかの図・ほかのシートと突き合わせて分かる指摘。
pub fn check_devices(project: &Project, sheet: &Sheet) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    if sheet.is_variant() {
        return out;
    }
    let drawn: Vec<&Cable> = project
        .real_sheets()
        .flat_map(|s| s.entities.values())
        .filter_map(|e| match e {
            Entity::Cable(c) => Some(c),
            _ => None,
        })
        .collect();
    let groups = cables(project);
    let list = |names: BTreeSet<&str>| {
        let mut names: Vec<&str> = names.into_iter().collect();
        names.sort_by(|a, b| natural_cmp(a, b));
        names.join(", ")
    };
    for e in sheet.entities.values() {
        let Entity::Cable(c) = e else { continue };
        let diag = |severity: Severity, code: &str, message: String| Diagnostic {
            severity,
            code: code.into(),
            message,
            sheet_id: sheet.id,
            entity_ids: vec![c.id],
        };
        let reference = c.reference.trim();
        let mine = names(c);
        let shared: BTreeSet<&str> = drawn
            .iter()
            .filter(|o| o.id != c.id && !reference.is_empty() && o.reference.trim() == reference)
            .flat_map(|o| names(o))
            .filter(|n| mine.contains(n))
            .collect();
        if !shared.is_empty() {
            out.push(diag(
                Severity::Warning,
                CABLE_CORE_DUPLICATE,
                format!("ケーブル {reference} の芯 {} を、2か所以上で使っています", list(shared)),
            ));
        }
        let Some(device) = c.device.and_then(|d| project.devices.get(&d)) else { continue };
        let d = content(device);
        let group: Vec<&Cable> = groups
            .iter()
            .find(|g| g.iter().any(|(_, o)| o.id == c.id))
            .map(|g| g.iter().map(|x| x.1).collect())
            .unwrap_or_default();
        let used: BTreeSet<&str> = group.iter().flat_map(|o| names(o)).collect();
        let first = group.first().is_some_and(|o| o.id == c.id);
        if d.defined {
            let unknown: BTreeSet<&str> = mine.iter().copied().filter(|n| !d.cores.iter().any(|x| x.key == *n)).collect();
            if !unknown.is_empty() {
                out.push(diag(
                    Severity::Warning,
                    CABLE_CORE_UNKNOWN,
                    format!("ケーブル {reference} の芯 {} は、芯の表にありません", list(unknown)),
                ));
            }
            let free: BTreeSet<&str> =
                d.cores.iter().map(|x| x.key.as_str()).filter(|n| !used.contains(n)).collect();
            if first && !free.is_empty() {
                out.push(diag(
                    Severity::Info,
                    CABLE_CORE_FREE,
                    format!("ケーブル {reference} の芯 {} は使っていません", list(free)),
                ));
            }
        }
        let cores = used.iter().filter(|n| Some(**n) != drain(&d.shield)).count();
        if first && group.len() > 1 && cores > d.core_count && group.iter().all(|o| o.cores.len() <= d.core_count) {
            out.push(diag(
                Severity::Error,
                crate::cable::CABLE_CORE_OVERFLOW,
                format!("ケーブル {reference} に {cores} 本の芯が割り当てられていますが、芯数は {} です", d.core_count),
            ));
        }
    }
    out
}

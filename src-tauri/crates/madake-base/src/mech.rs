//! FreeCADとの対応付け ([`Project::mech_links`]) の鍵。部品はデバイスのid、配線は配線のid
//! (デバイスの無いシンボルはシンボルのid)。

use crate::command::{Command, PatchOp};
use crate::conversion::Note;
use crate::device::DeviceId;
use crate::model::{Entity, EntityId, Project};
use crate::Result;

/// `id`の対応付けを保存する鍵。シンボル (と盤の部品) のidはそのデバイスのid、ほかはそのまま。
pub fn mech_key(project: &Project, id: EntityId) -> EntityId {
    project
        .sheets
        .iter()
        .find_map(|s| s.entities.get(&id))
        .and_then(|e| match e {
            Entity::Symbol(s) => s.device,
            Entity::Footprint(f) => f.device,
            _ => None,
        })
        .unwrap_or(id)
}

/// 編集の前に、対応付けごとの鍵と、その鍵が指していたシンボルと盤の部品 (シンボルが先) を控える。
pub(crate) fn linked(project: &Project) -> Vec<(EntityId, Vec<EntityId>)> {
    if project.mech_links.is_empty() {
        return Vec::new();
    }
    let placed = |key: DeviceId| -> Vec<EntityId> {
        let entities = || project.sheets.iter().filter(|s| !s.is_variant()).flat_map(|s| s.entities.values());
        let symbols = entities().filter_map(|e| match e {
            Entity::Symbol(s) if s.device == Some(key) || (s.device.is_none() && s.id == key) => Some(s.id),
            _ => None,
        });
        let footprints = entities().filter_map(|e| match e {
            Entity::Footprint(f) if f.device == Some(key) => Some(f.id),
            _ => None,
        });
        symbols.chain(footprints).collect()
    };
    project.mech_links.iter().map(|l| (l.entity_id, placed(l.entity_id))).filter(|(_, s)| !s.is_empty()).collect()
}

/// 編集のあとで、鍵のデバイスが無くなった対応付けと、デバイスが付いた部品の対応付けを移す (移る先が無いか、
/// 移る先にも対応付けがあれば外す)。戻すコマンドは`inverse`の末尾へ足す。
pub(crate) fn settle(
    project: &mut Project,
    before: &[(EntityId, Vec<EntityId>)],
    ops: &mut Vec<PatchOp>,
    inverse: &mut Vec<Command>,
) {
    // 戻すコマンド。移した順と逆に、ほかの戻しより先に実行する
    let mut undo: Vec<[Option<Command>; 2]> = Vec::new();
    let mut index = 0;
    while index < project.mech_links.len() {
        let key = project.mech_links[index].entity_id;
        // デバイスが残っていれば (部品だけのデバイスも) そのまま。`None`は移る先が無い
        let target = if project.devices.contains_key(&key) {
            Some(key)
        } else {
            match before.iter().find(|(k, _)| *k == key) {
                Some((_, placed)) => placed
                    .iter()
                    .find(|id| project.sheets.iter().any(|s| s.entities.contains_key(*id)))
                    .map(|id| mech_key(project, *id)),
                None => Some(mech_key(project, key)),
            }
        };
        if target == Some(key) {
            index += 1;
            continue;
        }
        let at = index;
        let old = project.mech_links.remove(index);
        let mut taken = None;
        if let Some(target) = target.filter(|t| !project.mech_links.iter().any(|l| l.entity_id == *t)) {
            project.mech_links.insert(index, crate::model::MechLink { entity_id: target, ..old.clone() });
            taken = Some(Command::RemoveMechLink { entity_id: target });
            index += 1;
        }
        undo.push([taken, Some(Command::RestoreMechLink { link: old, index: at })]);
    }
    if !undo.is_empty() {
        ops.push(PatchOp::MechLinksReplaced { mech_links: project.mech_links.clone() });
        inverse.splice(0..0, undo.into_iter().rev().flatten().flatten());
    }
}

/// シンボルのidを鍵にした対応付けを、デバイスのidに直す。同じデバイスの2つ目からは外し、外したものを返す。
pub(crate) fn rekey(project: &mut Project) -> Vec<String> {
    let mut kept: Vec<crate::model::MechLink> = Vec::new();
    let mut dropped = Vec::new();
    for mut link in std::mem::take(&mut project.mech_links) {
        link.entity_id = mech_key(project, link.entity_id);
        if kept.iter().any(|l| l.entity_id == link.entity_id) {
            dropped.push(link.object_name);
        } else {
            kept.push(link);
        }
    }
    project.mech_links = kept;
    dropped
}

/// 版を上げるときの変換 ([`crate::io::MIGRATION_STEPS`])。
pub(crate) fn migrate(project: &mut Project, notes: &mut Vec<Note>) -> Result<()> {
    let dropped = rekey(project);
    if !dropped.is_empty() {
        notes.push(Note::changed(crate::t!(
            "FreeCADとの対応付けを、部品ごとに1つにまとめました。外した対応付けのオブジェクト: {}",
            "FreeCAD links were combined into one per part. Objects whose link was removed: {}";
            dropped.join(", ")
        )));
    }
    Ok(())
}

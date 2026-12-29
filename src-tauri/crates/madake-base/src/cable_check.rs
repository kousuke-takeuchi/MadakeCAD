//! ケーブルの検証のうち、ほかの図・ほかのシートと突き合わせて分かるもの。

use crate::lang::Text;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::cable::CABLE_CORE_OVERFLOW;
use crate::cable_cross::{landing, CrossCores, Landing};
use crate::cable_device::{CABLE_CORE_DUPLICATE, CABLE_CORE_FREE, CABLE_CORE_UNKNOWN};
use crate::diagnostic::{Diagnostic, Severity};
use crate::model::{Cable, CoreEnd, Entity, EntityId, Project, Sheet};
use crate::natural::natural_cmp;

/// ほかのシートの部品へ行く芯の端の結果。
pub(crate) enum Far {
    Connected,
    /// 部品かピンがない。
    Missing,
    /// 接点が決まらない理由。
    NoContact(Text),
}

/// 芯の端: (部品, ピン, 接点, 芯の呼び)。
type End = (EntityId, String, Option<String>, String);

/// 図面全体のケーブルの索引。1回作って、全部のシートの検証に使う。
pub(crate) struct CableIndex<'a> {
    project: &'a Project,
    /// 1本のケーブルの図のまとまり。
    groups: Vec<Vec<(&'a Sheet, &'a Cable)>>,
    group_of: HashMap<EntityId, usize>,
    /// 参照記号と芯の呼びごとの、使っている数。
    uses: HashMap<(&'a str, &'a str), usize>,
    /// ほかのシートの部品へ行く端のうち、部品とピンがあるもの。値は接点が決まらない理由。
    far: BTreeMap<End, Option<Text>>,
}

impl<'a> CableIndex<'a> {
    pub fn new(project: &'a Project) -> Self {
        let groups = crate::cable_device::cables(project);
        let mut group_of = HashMap::new();
        let mut uses: HashMap<(&str, &str), usize> = HashMap::new();
        for (i, group) in groups.iter().enumerate() {
            for (_, c) in group {
                group_of.insert(c.id, i);
                for core in &c.cores {
                    *uses.entry((c.reference.trim(), core.core.trim())).or_default() += 1;
                }
            }
        }
        // 整え案の複製シートの芯も、ほかのシートの部品へ行ける
        let cross = CrossCores::collect(&project.sheets);
        let mut far = BTreeMap::new();
        for sheet in project.real_sheets() {
            let mut defs = None;
            for (s, arrivals) in cross.arriving(sheet) {
                let symbols: &Vec<_> = defs.get_or_insert_with(|| crate::symbol::sheet_symbol_defs(sheet));
                let Some(def) = crate::symbol::instance_symbol_def(s, symbols) else { continue };
                for a in arrivals {
                    let why = match landing(s, &def, &a.pin, a.contact.as_deref(), &a.core) {
                        Landing::At(_) => None,
                        Landing::NoPin => continue,
                        Landing::NoContact(why) => Some(why),
                    };
                    far.insert((s.id, a.pin.clone(), a.contact.clone(), a.core.clone()), why);
                }
            }
        }
        Self { project, groups, group_of, uses, far }
    }

    /// 芯 `core` の端 `end` の行き先が、ほかのシートにあるか。
    pub fn far(&self, end: &CoreEnd, core: &str) -> Far {
        let CoreEnd::Pin { part, pin, contact, .. } = end else { return Far::Missing };
        match self.far.get(&(*part, pin.clone(), contact.clone(), core.trim().to_string())) {
            Some(None) => Far::Connected,
            Some(Some(why)) => Far::NoContact(why.clone()),
            None => Far::Missing,
        }
    }

    /// シートの図のうち、ほかの図と突き合わせて分かる指摘。
    pub fn check_devices(&self, sheet: &Sheet) -> Vec<Diagnostic> {
        let mut out = Vec::new();
        if sheet.is_variant() {
            return out;
        }
        for e in sheet.entities.values() {
            let Entity::Cable(c) = e else { continue };
            let diag = |severity: Severity, code: &str, message: Text| Diagnostic {
                severity,
                code: code.into(),
                message,
                sheet_id: sheet.id,
                entity_ids: vec![c.id],
            };
            let reference = c.reference.trim();
            let mut own: BTreeMap<&str, usize> = BTreeMap::new();
            c.cores.iter().for_each(|k| *own.entry(k.core.trim()).or_default() += 1);
            let shared: BTreeSet<&str> = own
                .iter()
                .filter(|(name, n)| !name.is_empty() && (**n > 1 || !reference.is_empty() && self.uses.get(&(reference, **name)).is_some_and(|u| *u > 1)))
                .map(|(name, _)| *name)
                .collect();
            if !shared.is_empty() {
                let count = shared.len();
                let list = listed(shared);
                let are = crate::lang::cores_of(&list, count, reference);
                out.push(diag(
                    Severity::Warning,
                    CABLE_CORE_DUPLICATE,
                    crate::t!("ケーブル {reference} の芯 {list} を、2か所以上で使っています", "{are} used in two or more places"),
                ));
            }
            let Some(d) = c.device.and_then(|d| self.project.devices.get(&d)).and_then(|d| d.content.cable()) else { continue };
            let group: Vec<&Cable> =
                self.group_of.get(&c.id).map(|i| self.groups[*i].iter().map(|x| x.1).collect()).unwrap_or_default();
            let drain = d.shield.as_ref().and_then(|s| s.drain_core.as_deref()).map(str::trim);
            if d.defined {
                let table: BTreeSet<&str> = d.cores.iter().map(|x| x.key.as_str()).collect();
                let unknown: BTreeSet<&str> = own.keys().copied().filter(|n| !table.contains(n)).collect();
                if !unknown.is_empty() {
                    let count = unknown.len();
                    let list = listed(unknown);
                    let are = crate::lang::cores_of(&list, count, reference);
                    out.push(diag(
                        Severity::Warning,
                        CABLE_CORE_UNKNOWN,
                        crate::t!("ケーブル {reference} の芯 {list} は、芯の表にありません", "{are} not in the core table"),
                    ));
                }
            }
            // ケーブル1本につき1回だけ、最初の図で知らせる
            if group.first().is_none_or(|o| o.id != c.id) {
                continue;
            }
            let used: BTreeSet<&str> = group.iter().flat_map(|o| o.cores.iter().map(|k| k.core.trim())).collect();
            if d.defined {
                let free: BTreeSet<&str> = d.cores.iter().map(|x| x.key.as_str()).filter(|n| !used.contains(n)).collect();
                if !free.is_empty() {
                    let count = free.len();
                    let list = listed(free);
                    let are = crate::lang::cores_of(&list, count, reference);
                    out.push(diag(
                        Severity::Info,
                        CABLE_CORE_FREE,
                        crate::t!("ケーブル {reference} の芯 {list} は使っていません", "{are} not used"),
                    ));
                }
            }
            let cores = used.iter().filter(|n| Some(**n) != drain).count();
            // 1つの図だけで芯数を超えるものは、その図の指摘が知らせる ([`crate::cable::check_cables`])
            let within = |o: &&Cable| o.cores.iter().filter(|k| !o.is_drain(k)).count() <= d.core_count;
            if group.len() > 1 && cores > d.core_count && group.iter().all(within) {
                out.push(diag(
                    Severity::Error,
                    CABLE_CORE_OVERFLOW,
                    crate::t!("ケーブル {reference} に {cores} 本の芯が割り当てられていますが、芯数は {} です", "Cable {reference} has {cores} cores assigned, but its core count is {}"; d.core_count),
                ));
            }
        }
        out
    }
}

fn listed(names: BTreeSet<&str>) -> String {
    let mut names: Vec<&str> = names.into_iter().collect();
    names.sort_by(|a, b| natural_cmp(a, b));
    names.join(", ")
}

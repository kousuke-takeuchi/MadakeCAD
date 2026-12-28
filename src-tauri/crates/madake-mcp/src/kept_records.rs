//! 配線を作り直す編集 (引き直し、並べ直し) で失ってはならない、シートの外の記録。
//!
//! 接続に記録した内容 (長さ、端末処理など) は両端の端子の組で覚えるので、3つ以上の端子をつなぐネットの
//! 分岐の形が変わると、記録がどの接続にも当たらなくなることがある。

use std::collections::BTreeMap;

use madake_core::connection_content::ConnectionKey;
use madake_core::connection_data::{recorded, RecordedConnection};
use madake_core::model::{FaultTarget, Project, Sheet, SimFault};
use madake_core::netlist::{extract_netlist, on_wire, Net};
use madake_core::route::pin_points;
use madake_core::{sheet_symbol_defs, Command, Entity, Point};
use uuid::Uuid;

/// シートの外からidで指されている配線など (FreeCADとの対応付け、シミュレーションのケースの故障)。
/// 引き直しでは、これを含むかたまりを残す。
pub(crate) fn pointed_from_outside(project: &Project) -> Vec<Uuid> {
    let faults = project.sim_cases.iter().flat_map(|c| &c.faults).filter_map(|f| match f {
        SimFault::Open { wire_id } | SimFault::Short { target: FaultTarget::Wire { wire_id } } => Some(*wire_id),
        SimFault::Short { target: FaultTarget::Pin { .. } } => None,
    });
    project.mech_links.iter().map(|l| l.entity_id).chain(faults).collect()
}

/// 作り直す前の、接続に当たっている記録。
pub(crate) struct Records(BTreeMap<ConnectionKey, RecordedConnection>);

impl Records {
    pub(crate) fn of(project: &Project) -> Self {
        Self(recorded(project))
    }

    /// `project`のシートを`after`に替えたとき、どの接続にも当たらなくなる記録。
    pub(crate) fn lost(&self, project: &Project, after: &Sheet) -> Vec<&RecordedConnection> {
        if self.0.is_empty() {
            return Vec::new();
        }
        let mut changed = project.clone();
        if let Some(sheet) = changed.sheet_mut(after.id) {
            *sheet = after.clone();
        }
        let now = recorded(&changed);
        self.0.iter().filter(|(key, _)| !now.contains_key(key)).map(|(_, r)| r).collect()
    }
}

/// 部品の並べ直しで作り直した配線を指す、シミュレーションのケースの故障を新しい配線へ付け替えるコマンド。
/// 地絡は同じネットのどの配線でも同じ意味になる。断線は、端子に直接着く唯一の配線だったときだけ、
/// 同じ端子に着く配線へ付け替える。付け替えられない故障があれば、ケースの名前を挙げて断る。
pub(crate) fn carry_faults(project: &Project, before: &Sheet, after: &Sheet) -> Result<Vec<Command>, String> {
    let gone = |id: &Uuid| before.entities.contains_key(id) && !after.entities.contains_key(id);
    let mut commands = Vec::new();
    let mut stuck: Vec<&str> = Vec::new();
    for case in &project.sim_cases {
        let mut moved = case.clone();
        for fault in &mut moved.faults {
            let new = match fault {
                SimFault::Short { target: FaultTarget::Wire { wire_id } } if gone(wire_id) => {
                    same_net_wire(before, after, *wire_id).map(|id| *wire_id = id)
                }
                SimFault::Open { wire_id } if gone(wire_id) => same_pin_wire(before, after, *wire_id).map(|id| *wire_id = id),
                _ => Some(()),
            };
            if new.is_none() && !stuck.contains(&case.name.as_str()) {
                stuck.push(&case.name);
            }
        }
        if moved != *case {
            commands.push(Command::SetSimCase { case: moved, at: None });
        }
    }
    match stuck.is_empty() {
        true => Ok(commands),
        false => Err(format!(
            "シミュレーションのケースの故障を設定した配線があるため、並べ直せません。ケース: {}",
            stuck.join(", ")
        )),
    }
}

/// 元の配線と同じネットの、新しい配線。
fn same_net_wire(before: &Sheet, after: &Sheet, wire: Uuid) -> Option<Uuid> {
    let old = extract_netlist(before, &sheet_symbol_defs(before)).into_iter().find(|n| n.wire_ids.contains(&wire))?;
    let joined = |n: &Net| n.pins.iter().any(|p| old.pins.iter().any(|q| (p.entity_id, &p.pin) == (q.entity_id, &q.pin)));
    extract_netlist(after, &sheet_symbol_defs(after)).into_iter().filter(joined).flat_map(|n| n.wire_ids).min()
}

/// 元の配線だけが着いていた端子に、新しく1本だけ着く配線。
fn same_pin_wire(before: &Sheet, after: &Sheet, wire: Uuid) -> Option<Uuid> {
    let only_wire = |sheet: &Sheet, at: Point| -> Option<Uuid> {
        let mut on = sheet.entities.values().filter_map(|e| match e {
            Entity::Wire(w) if on_wire(w, &at) => Some(w.id),
            _ => None,
        });
        on.next().filter(|_| on.next().is_none())
    };
    let new_pins = pin_points(after, &sheet_symbol_defs(after));
    pin_points(before, &sheet_symbol_defs(before))
        .iter()
        .filter(|p| only_wire(before, p.pos) == Some(wire))
        .find_map(|p| only_wire(after, new_pins.iter().find(|q| (q.entity, &q.number) == (p.entity, &p.number))?.pos))
}

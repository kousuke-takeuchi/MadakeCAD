//! 端子台の1つのシンボルを2つに分ける ([`crate::command::Command::SplitStripSymbol`])。
//!
//! 端子台の内容 (番号・ジャンパ・付属品・内外) は機器が極の番号で持つので、描くシンボルを分けても
//! 変わらない。ここでは図面の側を書き換えるコマンドと、ピンを指すデータの付け替えを作る。
//!
//! 配線は位置でつながるので、分けた端子と一緒には動かない。移す端子の配線は図面に残る (どこにも
//! つながらない端は図面の検証に出る)。残る端子が詰まって配線のつなぎ先が変わる分け方と、移す端子が
//! ほかの端子のネットに着く置き方は断る。詰まる分け方は、端の側から順に分けると配線を残したまま行える
//! ので、断るときに先に分ける端子を知らせる (画面側の同じ計算は `src/canvas/stripSplitWiring.ts`)。

use std::collections::{BTreeMap, BTreeSet};

use uuid::Uuid;

use crate::command::Command;
use crate::geometry::Point;
use crate::model::{
    CoreEnd, Entity, EntityId, FaultTarget, Project, Sheet, SheetId, SimFault, SymbolInstance,
};
use crate::netlist::{
    extract_netlist_project, on_wire, pin_positions, same_point, transform_local,
};
use crate::pin_groups::PIN_GROUPS_ATTR;
use crate::strip::{self, parse_poles, poles_to_string, symbol_poles};
use crate::symbol::{parse_terminal_no, resolve_symbol, PinDef, SymbolDef, TERMINAL_POLE_PITCH};
use crate::terminal_chart::{
    is_terminal_block, multilevel_id, TerminalLabels, TERMINAL_NUMBERS_ATTR,
};
use crate::{CoreError, Result};

pub(crate) struct Split {
    pub commands: Vec<Command>,
    /// 分ける前のシンボルのピン番号 → 分けた後のシンボルとピン番号 (変わらないものは入れない)。
    pub pins: BTreeMap<String, (EntityId, String)>,
}

fn invalid<T>(message: impl Into<String>) -> Result<T> {
    Err(CoreError::InvalidCommand(message.into()))
}

fn raw_pin(pole: usize, level: Option<char>) -> String {
    format!("{pole}{}", level.map(String::from).unwrap_or_default())
}

/// 位置`at`の接続に関わる要素 (配線・接続点・ネットラベル・ほかのシンボルのピン)。
fn touching(
    sheet: &Sheet,
    defs: &[(EntityId, Vec<Point>)],
    own: EntityId,
    at: &Point,
) -> BTreeSet<EntityId> {
    let mut out: BTreeSet<EntityId> = sheet
        .entities
        .iter()
        .filter(|(_, e)| match e {
            Entity::Wire(w) => on_wire(w, at),
            Entity::Junction(j) => same_point(&j.at, at),
            Entity::NetLabel(l) => same_point(&l.at, at),
            _ => false,
        })
        .map(|(id, _)| *id)
        .collect();
    out.extend(
        defs.iter()
            .filter(|(id, pins)| *id != own && pins.iter().any(|p| same_point(p, at)))
            .map(|(id, _)| *id),
    );
    out
}

fn pin_points(sheet: &Sheet) -> Vec<(EntityId, Vec<Point>)> {
    let symbols = crate::symbol::sheet_symbol_defs(sheet);
    let index = crate::symbol::DefIndex::new(&symbols);
    sheet
        .entities
        .iter()
        .filter_map(|(id, e)| {
            let Entity::Symbol(s) = e else { return None };
            let def = index.get(s)?;
            Some((
                *id,
                def.pins.iter().map(|p| transform_local(p.at, s)).collect(),
            ))
        })
        .collect()
}

/// 詰まる端子があるときに、先に分ける行 (1始まり)。最後 (最初) に残る端子のまとまりから端まで。
/// 分けて元の位置に配置すれば、どの端子も動かない。
fn detach_first(n: usize, kept: &[usize], shift: usize) -> std::ops::RangeInclusive<usize> {
    let breaks = |j: &usize| kept[*j] != kept[*j - 1] + 1;
    let last = (1..kept.len()).rev().find(breaks).unwrap_or(0);
    if kept[last] - 1 - last != shift {
        return kept[last]..=n;
    }
    let first = (1..kept.len()).find(breaks).unwrap_or(kept.len());
    1..=kept[first - 1]
}

/// 新しいシンボル`new`のどれかの端子が、同じ端子台のほかの端子のネットに着くか。
/// `origin`は新しいシンボルのピン番号 → 分ける前のピン番号。
fn joins_another_terminal(
    project: &Project,
    target: &Sheet,
    split: EntityId,
    new: &SymbolInstance,
    new_def: &SymbolDef,
    origin: &BTreeMap<String, String>,
) -> bool {
    let symbols = crate::symbol::sheet_symbol_defs(target);
    let index = crate::symbol::DefIndex::new(&symbols);
    // (新しいシンボルのピン番号, 着く配線かラベルか他のシンボルのピン)
    let mut landed: Vec<(String, EntityId, Option<String>)> = Vec::new();
    let positions = pin_positions(new, new_def);
    for (id, e) in &target.entities {
        for (number, at) in &positions {
            match e {
                Entity::Wire(w) if on_wire(w, at) => landed.push((number.clone(), *id, None)),
                Entity::NetLabel(l) if same_point(&l.at, at) => {
                    landed.push((number.clone(), *id, None))
                }
                Entity::Symbol(s) if *id != split => {
                    let Some(def) = index.get(s) else { continue };
                    for (pin, _) in pin_positions(s, &def)
                        .iter()
                        .filter(|(_, p)| same_point(p, at))
                    {
                        if s.device == new.device {
                            return true;
                        }
                        landed.push((number.clone(), *id, Some(pin.clone())));
                    }
                }
                _ => {}
            }
        }
    }
    if landed.is_empty() {
        return false;
    }
    let strip: BTreeSet<EntityId> = project
        .sheets
        .iter()
        .flat_map(|s| s.entities.values())
        .filter_map(|e| match e {
            Entity::Symbol(s) if s.device == new.device => Some(s.id),
            _ => None,
        })
        .collect();
    extract_netlist_project(project).nets.iter().any(|net| {
        let pins = || net.members.iter().flat_map(|m| &m.net.pins);
        let reached = landed.iter().filter(|(_, id, pin)| match pin {
            Some(pin) => pins().any(|p| p.entity_id == *id && p.pin == *pin),
            None => net
                .members
                .iter()
                .any(|m| m.net.wire_ids.contains(id) || m.label_ids.contains(id)),
        });
        reached.into_iter().any(|(number, ..)| {
            let own = origin.get(number);
            pins().any(|p| strip.contains(&p.entity_id))
                && !pins().any(|p| p.entity_id == split && Some(&p.pin) == own)
        })
    })
}

/// ピングループの指定を、残るシンボルと新しいシンボルの分に分ける。範囲がまたがるグループは両方に書く。
fn split_pin_groups(
    spec: &str,
    def: &SymbolDef,
    attrs: &BTreeMap<String, String>,
    moved: impl Fn(&str) -> bool,
) -> [String; 2] {
    let labels = TerminalLabels::of(def, attrs);
    let raws = crate::pin_groups::chart_order_pin_numbers(def);
    let order: Vec<String> = raws.iter().map(|n| labels.display_of(n)).collect();
    let parsed = crate::pin_groups::parse_pin_groups(spec, &order);
    let mut out: [Vec<String>; 2] = Default::default();
    for g in &parsed.groups {
        let at = |label: &str| order.iter().position(|p| p == label);
        let (Some(first), Some(last)) = (at(&g.first), at(&g.last)) else {
            continue;
        };
        for (side, items) in out.iter_mut().enumerate() {
            let held: Vec<&String> = (first..=last)
                .filter(|&i| moved(&raws[i]) == (side == 1))
                .map(|i| &order[i])
                .collect();
            match held.as_slice() {
                [] => {}
                [one] => items.push(format!("{one}:{}", g.caption)),
                [a, .., b] => items.push(format!("{a}-{b}:{}", g.caption)),
            }
        }
    }
    // 読めない指定は、残るシンボルにそのまま残す
    out[0].extend(parsed.issues.iter().map(|i| i.text.clone()));
    out.map(|items| items.join(","))
}

pub(crate) fn plan(
    project: &Project,
    sheet_id: SheetId,
    entity_id: EntityId,
    poles: &str,
    to_sheet_id: SheetId,
    at: Point,
) -> Result<Split> {
    let sheet = project
        .sheet(sheet_id)
        .ok_or(CoreError::SheetNotFound(sheet_id))?;
    let target = project
        .sheet(to_sheet_id)
        .ok_or(CoreError::SheetNotFound(to_sheet_id))?;
    let Some(Entity::Symbol(inst)) = sheet.entities.get(&entity_id) else {
        return Err(CoreError::EntityNotFound(entity_id));
    };
    if !is_terminal_block(&inst.symbol_id) || inst.device.is_none() {
        return invalid("端子台のシンボルではありません。");
    }
    if target.is_panel() || target.is_variant() != sheet.is_variant() {
        return invalid("このシートには、端子台のシンボルを配置できません。");
    }
    let def = resolve_symbol(&inst.symbol_id)
        .ok_or_else(|| CoreError::SymbolNotFound(inst.symbol_id.clone()))?;
    let drawn = symbol_poles(inst, &def);
    if drawn.len() < 2 {
        return invalid("端子が 1 つのシンボルは分けられません。");
    }
    if poles.trim().is_empty() {
        return invalid("端子を入力してください。");
    }
    let Some(wanted) = parse_poles(poles) else {
        return invalid("端子は「5-8」か「1-4,9」の形式で入力してください。");
    };
    let unknown: Vec<u32> = wanted
        .iter()
        .copied()
        .filter(|p| !drawn.contains(p))
        .collect();
    if !unknown.is_empty() {
        return invalid(format!(
            "端子 {} は、このシンボルにありません。",
            poles_to_string(&unknown)
        ));
    }
    if wanted.len() == drawn.len() {
        return invalid("すべての端子は指定できません。1 つ以上の端子を残してください。");
    }

    let n = drawn.len();
    let levels = def
        .pins
        .iter()
        .filter_map(|p| parse_terminal_no(&p.number).1)
        .collect::<BTreeSet<_>>()
        .len()
        .max(1);
    // シンボルの中の行 (ピン番号の極、1始まり)
    let (gone, kept): (Vec<usize>, Vec<usize>) =
        (1..=n).partition(|&r| wanted.contains(&drawn[r - 1]));
    let symbol_id = |count: usize| {
        multilevel_id(&format!("terminal_block_{count}p"), levels)
            .map_err(CoreError::InvalidCommand)
    };

    let defs = pin_points(sheet);
    let row_pins = |row: usize| {
        def.pins
            .iter()
            .filter(move |p| parse_terminal_no(&p.number).0 as usize == row)
    };
    let at_old = |p: &PinDef| transform_local(p.at, inst);
    let wired = |row: usize| {
        row_pins(row).any(|p| !touching(sheet, &defs, entity_id, &at_old(p)).is_empty())
    };

    // 残る端子は詰めて描く。配線のある端子ができるだけ元の位置に残るように、全体の位置を決める
    let shift_of = |j: usize| kept[j] - 1 - j;
    let shift = (0..kept.len())
        .map(shift_of)
        .max_by_key(|&d| {
            let stays = |j: &usize| shift_of(*j) == d;
            let held = (0..kept.len())
                .filter(stays)
                .filter(|&j| wired(kept[j]))
                .count();
            (
                held,
                (0..kept.len()).filter(stays).count(),
                std::cmp::Reverse(d),
            )
        })
        .unwrap_or(0);
    let blocked: Vec<u32> = (0..kept.len())
        .filter(|&j| shift_of(j) != shift)
        .filter(|&j| wired(kept[j]) || wired(j + shift + 1))
        .map(|j| drawn[kept[j] - 1])
        .collect();
    if !blocked.is_empty() {
        return invalid(format!(
            "端子 {} は位置が詰まるため、配線が付いたままでは分けられません。先に端子 {} を分けて、元の位置に配置してください。",
            poles_to_string(&blocked),
            poles_to_string(&detach_first(n, &kept, shift).map(|r| drawn[r - 1]).collect::<Vec<_>>())
        ));
    }

    let dy = (shift as f64 - (n - kept.len()) as f64 / 2.0) * TERMINAL_POLE_PITCH;
    let mut rest = inst.clone();
    rest.symbol_id = symbol_id(kept.len())?;
    rest.at = transform_local(Point::new(0.0, dy), inst);
    let mut new = SymbolInstance {
        id: Uuid::new_v4(),
        symbol_id: symbol_id(gone.len())?,
        at,
        ..inst.clone()
    };
    for key in strip::VIEW_ATTRS {
        new.attrs.remove(key);
    }
    let poles_of =
        |rows: &[usize]| poles_to_string(&rows.iter().map(|&r| drawn[r - 1]).collect::<Vec<_>>());
    rest.attrs.insert(strip::POLES_ATTR.into(), poles_of(&kept));
    new.attrs.insert(strip::POLES_ATTR.into(), poles_of(&gone));
    // 端子番号の写しは端子の数が合わないと読めないので、残る分に詰める。残る端子に指定した番号が無ければ
    // 外す (内容から写し直される。詰めた写しを書くと、指定していない番号まで内容に取り込まれる)
    if let Some(spec) = inst.attrs.get(TERMINAL_NUMBERS_ATTR) {
        let keys = strip::symbol_keys(inst, &def);
        let raws = crate::terminal_chart::terminal_numbers_of(&def);
        let numbers: Vec<&str> = spec.split(',').map(str::trim).collect();
        if numbers.len() == raws.len() {
            let stays: Vec<usize> = (0..raws.len())
                .filter(|&i| kept.contains(&(parse_terminal_no(&raws[i]).0 as usize)))
                .collect();
            let explicit = inst
                .device
                .and_then(|d| project.devices.get(&d)?.content.strip())
                .is_some_and(|c| {
                    c.terminals
                        .iter()
                        .any(|t| stays.iter().any(|&i| keys[i] == t.key))
                });
            if explicit {
                let held: Vec<&str> = stays.iter().map(|&i| numbers[i]).collect();
                rest.attrs
                    .insert(TERMINAL_NUMBERS_ATTR.into(), held.join(","));
            } else {
                rest.attrs.remove(TERMINAL_NUMBERS_ATTR);
            }
        }
    }
    let moved = |raw: &str| gone.contains(&(parse_terminal_no(raw).0 as usize));
    if let Some(spec) = inst.attrs.get(PIN_GROUPS_ATTR) {
        let [here, there] = split_pin_groups(spec, &def, &inst.attrs, moved);
        for (s, value) in [(&mut rest, here), (&mut new, there)] {
            match value.is_empty() {
                true => s.attrs.remove(PIN_GROUPS_ATTR),
                false => s.attrs.insert(PIN_GROUPS_ATTR.into(), value),
            };
        }
    }

    let mut pins: BTreeMap<String, (EntityId, String)> = BTreeMap::new();
    for raw in crate::terminal_chart::terminal_numbers_of(&def) {
        let (pole, level) = parse_terminal_no(&raw);
        let row = pole as usize;
        let (owner, rows) = if moved(&raw) {
            (new.id, &gone)
        } else {
            (entity_id, &kept)
        };
        let Some(j) = rows.iter().position(|&r| r == row) else {
            continue;
        };
        let next = raw_pin(j + 1, level);
        if owner != entity_id || next != raw {
            pins.insert(raw, (owner, next));
        }
    }

    // 移す端子が、ほかの端子の配線や残るシンボルのピンに着く置き方は断る
    const WRONG_PLACE: &str =
        "この位置では、ほかの端子につながります。別の位置をクリックしてください。";
    let new_def = resolve_symbol(&new.symbol_id)
        .ok_or_else(|| CoreError::SymbolNotFound(new.symbol_id.clone()))?;
    let origin: BTreeMap<String, String> = pins
        .iter()
        .filter(|(_, (owner, _))| *owner == new.id)
        .map(|(old, (_, pin))| (pin.clone(), old.clone()))
        .collect();
    if joins_another_terminal(project, target, entity_id, &new, &new_def, &origin) {
        return invalid(WRONG_PLACE);
    }
    if sheet_id == to_sheet_id {
        let rest_def = resolve_symbol(&rest.symbol_id)
            .ok_or_else(|| CoreError::SymbolNotFound(rest.symbol_id.clone()))?;
        let rest_pins: Vec<Point> = rest_def
            .pins
            .iter()
            .map(|p| transform_local(p.at, &rest))
            .collect();
        for p in &def.pins {
            let (pole, level) = parse_terminal_no(&p.number);
            let Some(j) = gone.iter().position(|&r| r == pole as usize) else {
                continue;
            };
            let number = raw_pin(j + 1, level);
            // 同じ番号の2つの接続点は、定義の順で対応する
            let side = def
                .pins
                .iter()
                .filter(|q| q.number == p.number)
                .position(|q| q.at.x == p.at.x)
                .unwrap_or(0);
            let Some(q) = new_def.pins.iter().filter(|q| q.number == number).nth(side) else {
                continue;
            };
            let to = transform_local(q.at, &new);
            let here = touching(sheet, &defs, entity_id, &at_old(p));
            let there = touching(sheet, &defs, entity_id, &to);
            let other = def
                .pins
                .iter()
                .filter(|o| (&o.number, o.at.x) != (&p.number, p.at.x))
                .any(|o| {
                    touching(sheet, &defs, entity_id, &at_old(o))
                        .iter()
                        .any(|id| there.contains(id) && !here.contains(id))
                });
            if other || rest_pins.iter().any(|r| same_point(r, &to)) {
                return invalid(WRONG_PLACE);
            }
        }
    }

    let mut commands = vec![
        Command::UpdateEntity {
            sheet_id,
            entity: Entity::Symbol(rest),
        },
        Command::AddEntity {
            sheet_id: to_sheet_id,
            entity: Entity::Symbol(new),
        },
    ];
    // 移る端子に着くケーブルの芯は、新しいシンボルの同じ端子に付け替える
    let repoint = |end: &mut Option<CoreEnd>| {
        if let Some(CoreEnd::Pin { part, pin, .. }) = end {
            if *part == entity_id {
                if let Some((owner, next)) = pins.get(pin) {
                    (*part, *pin) = (*owner, next.clone());
                    return true;
                }
            }
        }
        false
    };
    for s in &project.sheets {
        for e in s.entities.values() {
            let Entity::Cable(cable) = e else { continue };
            let mut cable = cable.clone();
            let mut changed = false;
            for core in &mut cable.cores {
                changed |= repoint(&mut core.end_a);
                changed |= repoint(&mut core.end_b);
            }
            if changed {
                commands.push(Command::UpdateEntity {
                    sheet_id: s.id,
                    entity: Entity::Cable(cable),
                });
            }
        }
    }
    // 計算ケースの短絡の場所も、同じ端子を指したままにする
    for case in &project.sim_cases {
        let mut case = case.clone();
        let mut changed = false;
        for fault in &mut case.faults {
            let SimFault::Short {
                target:
                    FaultTarget::Pin {
                        entity_id: part,
                        pin,
                    },
            } = fault
            else {
                continue;
            };
            if let Some((owner, next)) = pins.get(pin.trim()).filter(|_| *part == entity_id) {
                (*part, *pin, changed) = (*owner, next.clone(), true);
            }
        }
        if changed {
            commands.push(Command::SetSimCase { case, at: None });
        }
    }
    Ok(Split { commands, pins })
}

#[cfg(test)]
#[path = "strip_split_tests.rs"]
mod tests;

//! 接続ごとの線番 (線番の書式の単位が [`NumberingScope::Connection`] のとき)。
//!
//! 番号は接続のデータ ([`crate::connection_content::ConnectionData::number`]) が持つ。持たない接続は、その配線に
//! 書いてある番号を使う (書式を保存しただけでは、図面は変わらない)。ネットの配線は、ネットの接続すべてが
//! 同じ1つの番号を持つときだけその番号を指し、それ以外は指さない (番号は接続の表から描く)。
//! 接続を持たないネット (端子に届かない配線だけ) は、ネットごとに番号を付ける。

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use crate::command::{Command, PatchOp};
use crate::connection::{Conductor, Connection, ConnectionTable};
use crate::connection_content::{ConnectionData, ConnectionKey};
use crate::geometry::Point;
use crate::model::{Entity, EntityId, Project, SheetId, Wire};
use crate::number_table::{Index, Journal, WireKey};
use crate::numbering_rule::{NumberingRule, NumberingScope, Scope, ThroughTerminal};
use crate::wire_no::{Numberer, Plan, RenumberMode, Unit};
use crate::wire_number::{WireNumberEntry, WireNumberId, WireNumberState};
use crate::{CoreError, Result};

/// 番号を付ける対象を、接続ごとにする書式か。整えバリアントのシートは、そのシートの中だけをネットごとに扱う。
pub(crate) fn per_connection(project: &Project, sheet_id: Option<SheetId>) -> bool {
    project.wire_numbering.scope == NumberingScope::Connection
        && !sheet_id.and_then(|id| project.sheet(id)).is_some_and(|s| s.is_variant())
}

fn numbered(c: &Connection) -> bool {
    matches!(c.conductor, Conductor::Wire | Conductor::Core)
}

fn wire<'a>(project: &'a Project, key: WireKey) -> Option<&'a Wire> {
    match project.sheet(key.0)?.entities.get(&key.1)? {
        Entity::Wire(w) => Some(w),
        _ => None,
    }
}

/// 配線の集まりが指す番号のうち、勝つもの (状態、発行順)。
fn winner<'a>(project: &'a Project, wires: &[WireKey]) -> Option<&'a WireNumberEntry> {
    wires
        .iter()
        .filter_map(|k| project.wire_numbers.get(&wire(project, *k)?.number?.id))
        .min_by_key(|e| e.rank())
}

/// 代表位置: (シートの順, y, x, 配線かシンボルのid)。
type Anchor = (usize, f64, f64, EntityId);

fn before(a: &Anchor, b: &Anchor) -> std::cmp::Ordering {
    a.0.cmp(&b.0)
        .then_with(|| (a.1, a.2).partial_cmp(&(b.1, b.2)).unwrap_or(std::cmp::Ordering::Equal))
        .then(a.3.cmp(&b.3))
}

/// 番号を付ける接続1件。
struct Item {
    key: ConnectionKey,
    /// 電気的なまとまり。
    net: usize,
    sheets: Vec<SheetId>,
    /// 道の配線。
    wires: Vec<WireKey>,
    own_wires: Vec<WireKey>,
    anchor: Anchor,
    /// 今の番号 (接続のデータの番号、無ければ配線の番号)。
    entry: Option<WireNumberEntry>,
    /// 接続のデータが番号を持つ。
    owned: bool,
    /// 電源・接地の名前 (採番は番号を付けない)。
    supply_name: Option<String>,
}

struct View {
    /// 接続 (読み順)。
    items: Vec<Item>,
    /// まとまりごとの、ネットの配線すべて。
    net_wires: BTreeMap<usize, Vec<WireKey>>,
    /// 接続の無いネット。
    open: Vec<Unit>,
}

/// 端子で番号を変えない書式 (接続ごとでは、接続がすでに端子で分かれる)。
fn whole_nets(rule: &NumberingRule) -> NumberingRule {
    NumberingRule { through_terminal: ThroughTerminal::Keep, ..rule.clone() }
}

fn view(project: &Project, table: &ConnectionTable, units: Vec<Unit>) -> View {
    let order: HashMap<SheetId, usize> = project.real_sheets().enumerate().map(|(i, s)| (s.id, i)).collect();
    let mut unit_of: HashMap<WireKey, usize> = HashMap::new();
    for (n, unit) in units.iter().enumerate() {
        unit_of.extend(unit.wires.iter().map(|w| (*w, n)));
    }
    let held = crate::connection_data::assign(project, table);
    let mut items = Vec::new();
    let mut net_units: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
    for (i, c) in table.connections.iter().enumerate() {
        if !numbered(c) {
            continue;
        }
        let net = table.net_of(c.ends[0]);
        let units_here: BTreeSet<usize> = c.data.wires.iter().filter_map(|w| unit_of.get(w)).copied().collect();
        net_units.entry(net).or_default().extend(units_here.iter().copied());
        let key = held[i].map(|(e, _)| e.key.clone()).unwrap_or_else(|| {
            let [a, b] = c.ends.map(|e| table.ends[e].refs[0].clone());
            if a <= b {
                ConnectionKey { a, b }
            } else {
                ConnectionKey { a: b, b: a }
            }
        });
        let own = held[i].and_then(|(e, _)| e.data.number).and_then(|id| project.wire_numbers.get(&id));
        let inherited = || winner(project, &c.data.own_wires).or_else(|| winner(project, &c.data.wires));
        let points = c.data.pieces.iter().filter_map(|(s, w, a, b)| {
            let at = order.get(s)?;
            Some([(*at, a.y, a.x, *w), (*at, b.y, b.x, *w)])
        });
        let anchor = points.flatten().min_by(before).unwrap_or_else(|| {
            let end = &table.ends[c.ends[0]];
            let sheet = table.sheets.get(end.sheet).and_then(|s| order.get(s)).copied().unwrap_or(usize::MAX);
            (sheet, end.pos.y, end.pos.x, end.entity)
        });
        let mut sheets: Vec<SheetId> = c.data.wires.iter().map(|w| w.0).collect();
        sheets.extend(c.ends.iter().filter_map(|&e| table.sheets.get(table.ends[e].sheet)));
        sheets.sort();
        sheets.dedup();
        items.push(Item {
            key,
            net,
            sheets,
            wires: c.data.wires.clone(),
            own_wires: c.data.own_wires.clone(),
            anchor,
            entry: own.cloned(),
            owned: own.is_some(),
            supply_name: units_here
                .iter()
                .find_map(|&n| units[n].supply_name.clone())
                .or_else(|| Some(c.data.net_name.clone()).filter(|n| crate::supply_net::is_supply_name(n))),
        });
        if own.is_none() {
            items.last_mut().expect("直前に足した").entry = inherited().cloned();
        }
    }
    // 描いた配線の無い接続 (ラベルや印だけ) は、同じまとまりの配線の番号を使う
    let net_wires: BTreeMap<usize, Vec<WireKey>> = net_units
        .iter()
        .map(|(net, list)| (*net, list.iter().flat_map(|&n| units[n].wires.iter().copied()).collect()))
        .collect();
    for item in &mut items {
        if item.entry.is_none() && item.wires.is_empty() {
            item.entry = winner(project, &net_wires[&item.net]).cloned();
        }
    }
    items.sort_by(|a, b| before(&a.anchor, &b.anchor));
    let used: HashSet<usize> = net_units.values().flatten().copied().collect();
    let open = units.into_iter().enumerate().filter(|(n, _)| !used.contains(n)).map(|(_, u)| u).collect();
    View { items, net_wires, open }
}

fn units_of<'a>(project: &'a Project, rule: &'a NumberingRule, fixed: &BTreeSet<String>) -> (Plan<'a>, Vec<Unit>) {
    let mut plan = Plan::new(project, None, RenumberMode::Append, fixed);
    plan.use_rule(rule);
    let units = plan.units();
    (plan, units)
}

/// 決まった番号: 接続の番号 → 接続、ネットの番号 → 配線。
#[derive(Default)]
struct Decided {
    /// `View::items` の番号 → 番号 (None は消す)。
    connections: BTreeMap<usize, Option<WireNumberEntry>>,
    /// 接続の無いネットの配線と番号。
    open: Vec<(Vec<WireKey>, WireNumberEntry)>,
}

struct Target<'a> {
    sheet: Option<SheetId>,
    picked: HashSet<EntityId>,
    mode: RenumberMode,
    fixed: &'a BTreeSet<String>,
}

impl Target<'_> {
    fn wants(&self, sheets: &[SheetId], wires: &[WireKey]) -> bool {
        self.sheet.is_none_or(|s| sheets.contains(&s))
            && (self.picked.is_empty() || wires.iter().any(|w| self.picked.contains(&w.1)))
    }

    /// 今の番号を持ち続けるか。自動の番号は「未採番のみ」で、最初に持つ1件だけが残す。
    fn keeps(&self, entry: &WireNumberEntry, first: bool) -> bool {
        self.fixed.contains(&entry.text)
            || match entry.state {
                WireNumberState::Issued => true,
                WireNumberState::Manual => self.mode != RenumberMode::Renumber,
                WireNumberState::Auto => self.mode == RenumberMode::Append && first,
            }
    }
}

/// 採番の結果を決める。図面は変えない。
fn decide(project: &Project, plan: &Plan, view: &View, target: &Target, start: u32) -> Decided {
    let rule = &project.wire_numbering;
    let owned: HashSet<WireNumberId> = view.items.iter().filter(|i| i.owned).filter_map(|i| Some(i.entry.as_ref()?.id)).collect();
    let mut claimed = HashSet::new();
    let mut numberer = Numberer::new(rule, start, target.fixed.clone());
    let mut waiting: Vec<usize> = Vec::new();
    let mut out = Decided::default();
    for (n, item) in view.items.iter().enumerate() {
        let wanted = item.supply_name.is_none() && target.wants(&item.sheets, &item.wires);
        let keep = item.entry.as_ref().filter(|e| {
            let mut first = || claimed.insert(e.id) && (item.owned || !owned.contains(&e.id));
            !wanted || target.keeps(e, e.state != WireNumberState::Auto || first())
        });
        if let Some(e) = keep {
            for sheet in &item.sheets {
                numberer.reserve(*sheet, &e.text);
            }
        }
        if item.supply_name.is_none() && target.wants(&item.sheets, &item.wires) {
            match keep {
                Some(e) => {
                    out.connections.insert(n, Some(e.clone()));
                }
                None => waiting.push(n),
            }
        }
    }
    // 接続の無いネット
    let mut open_waiting = Vec::new();
    for (n, unit) in view.open.iter().enumerate() {
        let sheets: Vec<SheetId> = unit.wires.iter().map(|w| w.0).collect::<BTreeSet<_>>().into_iter().collect();
        let wanted = !unit.supply && target.wants(&sheets, &unit.wires);
        match winner(project, &unit.wires).filter(|e| !wanted || target.keeps(e, true)) {
            Some(e) => {
                for sheet in &sheets {
                    numberer.reserve(*sheet, &e.text);
                }
            }
            None if wanted => open_waiting.push(n),
            None => {}
        }
    }
    for sheet in project.real_sheets() {
        for entity in sheet.entities.values() {
            if let Entity::NetLabel(l) = entity {
                numberer.reserve(sheet.id, l.name.trim());
            }
        }
    }
    let mut seq = crate::number_table::next_seq(project);
    let mut new_entry = |first: Option<EntityId>, text: String| {
        let id = crate::number_table::new_id(first, &text, seq);
        let entry = WireNumberEntry { id, text, state: WireNumberState::Auto, seq };
        seq = seq.saturating_add(1);
        entry
    };
    // 接続と接続の無いネットを、合わせて読み順に発行する
    let mut queue: Vec<(Anchor, bool, usize)> = waiting.iter().map(|&n| (view.items[n].anchor, false, n)).collect();
    queue.extend(open_waiting.iter().map(|&n| (plan.anchor(&view.open[n].wires, target.sheet), true, n)));
    queue.sort_by(|a, b| before(&a.0, &b.0));
    for (anchor, open, n) in queue {
        let (sheet, number, zone) = plan.address(anchor);
        let wires = if open { &view.open[n].wires } else { &view.items[n].wires };
        let sheets = if open {
            wires.iter().map(|w| w.0).collect::<BTreeSet<_>>().into_iter().collect()
        } else {
            view.items[n].sheets.clone()
        };
        let text = numberer.issue(sheet.id, &sheets, (number, &zone), plan.potential(wires));
        let first = wires.first().map(|w| w.1).or(Some(anchor.3));
        let entry = new_entry(first, text);
        if open {
            out.open.push((wires.clone(), entry));
        } else {
            out.connections.insert(n, Some(entry));
        }
    }
    out
}

/// 決まった番号を書く。対象の接続があるまとまりは、すべての接続に今の番号を持たせてから、ネットの配線を揃える。
fn write(project: &mut Project, view: View, decided: Decided) -> (Vec<PatchOp>, Vec<Command>) {
    let mut journal = Journal::default();
    let mut index = Index::all(project);
    let nets: BTreeSet<usize> = decided.connections.keys().map(|&n| view.items[n].net).collect();
    let mut previous = Vec::new();
    let mut uniform: BTreeMap<usize, Vec<Option<WireNumberId>>> = BTreeMap::new();
    let mut entries: BTreeMap<WireNumberId, WireNumberEntry> = BTreeMap::new();
    for (n, item) in view.items.iter().enumerate().filter(|(_, i)| nets.contains(&i.net)) {
        let entry = decided.connections.get(&n).cloned().unwrap_or_else(|| item.entry.clone());
        uniform.entry(item.net).or_default().push(entry.as_ref().map(|e| e.id));
        if let Some(e) = &entry {
            entries.insert(e.id, e.clone());
        }
        let data = project.connection_data.iter().find(|d| d.key == item.key).map(|d| d.data.clone()).unwrap_or_default();
        let data = ConnectionData { number: entry.map(|e| e.id), ..data };
        previous.extend(crate::connection_data::put(project, &item.key, Some(data)));
    }
    for (id, entry) in &entries {
        if project.wire_numbers.get(id) != Some(entry) {
            journal.set_entry(project, *id, Some(entry.clone()));
        }
    }
    for (net, ids) in uniform {
        let one = ids.first().copied().flatten().filter(|id| ids.iter().all(|i| *i == Some(*id)));
        let entry = one.and_then(|id| entries.get(&id));
        for key in &view.net_wires[&net] {
            index.point(project, &mut journal, *key, entry);
        }
    }
    for (wires, entry) in &decided.open {
        journal.set_entry(project, entry.id, Some(entry.clone()));
        for key in wires {
            index.point(project, &mut journal, *key, Some(entry));
        }
    }
    let (mut ops, mut inverse) = journal.finish(project);
    ops.extend(crate::connection_data::ops(project, !previous.is_empty()));
    inverse.extend(crate::connection_data::restore_command(previous));
    (ops, inverse)
}

/// 使われなくなった、自動の番号だけの記録 (接続が無くなったもの) を消す。
fn drop_stale(project: &mut Project, table: &ConnectionTable) -> (Vec<PatchOp>, Vec<Command>) {
    let stale: Vec<ConnectionKey> = crate::connection_data::all_orphans(project, table)
        .into_iter()
        .filter(|e| ConnectionData { number: None, ..e.data.clone() }.is_empty())
        .filter(|e| e.data.number.and_then(|id| project.wire_numbers.get(&id)).is_none_or(|n| n.state == WireNumberState::Auto))
        .map(|e| e.key.clone())
        .collect();
    let previous: Vec<_> = stale.iter().filter_map(|key| crate::connection_data::put(project, key, None)).collect();
    (crate::connection_data::ops(project, !previous.is_empty()), crate::connection_data::restore_command(previous))
}

/// どの配線も接続も指さなくなった番号を消す。
fn drop_unused(project: &mut Project) -> (Vec<PatchOp>, Vec<Command>) {
    let used: HashSet<WireNumberId> = project
        .sheets
        .iter()
        .flat_map(|s| s.entities.values())
        .filter_map(|e| match e {
            Entity::Wire(w) => Some(w.number?.id),
            _ => None,
        })
        .chain(crate::number_table::connection_numbers(project))
        .collect();
    let unused: Vec<WireNumberId> = project.wire_numbers.keys().copied().filter(|id| !used.contains(id)).collect();
    let mut journal = Journal::default();
    for id in unused {
        journal.set_entry(project, id, None);
    }
    journal.finish(project)
}

/// 接続ごとの [`Command::RenumberWires`]。変わった番号 (前, 後) も返す。
pub(crate) fn renumber(
    project: &mut Project,
    sheet_id: Option<SheetId>,
    wires: &[EntityId],
    mode: RenumberMode,
    start: u32,
    fixed: &BTreeSet<String>,
) -> (Vec<PatchOp>, Vec<Command>, Vec<(String, String)>) {
    let table = crate::connection::connection_table(project);
    let fixed: BTreeSet<String> = fixed.iter().map(|f| f.trim().to_string()).collect();
    let rule = whole_nets(&project.wire_numbering);
    let (view, decided) = {
        let (plan, units) = units_of(project, &rule, &fixed);
        let view = view(project, &table, units);
        let target = Target { sheet: sheet_id, picked: wires.iter().copied().collect(), mode, fixed: &fixed };
        let decided = decide(project, &plan, &view, &target, start);
        (view, decided)
    };
    let changed: Vec<(String, String)> = decided
        .connections
        .iter()
        .filter_map(|(&n, e)| Some((view.items[n].entry.as_ref()?.text.clone(), e.as_ref()?.text.clone())))
        .filter(|(old, new)| old != new)
        .collect();
    let (mut ops, mut inverse) = write(project, view, decided);
    for (more, back) in [drop_stale(project, &table), drop_unused(project)] {
        ops.extend(more);
        inverse.splice(0..0, back);
    }
    (ops, inverse, changed)
}

/// 接続ごとの [`Command::SetWireNumber`]: `anchors` の配線を通る接続に、1つの番号を付ける。
/// 接続の無い配線なら None (ネットごとに付ける)。
pub(crate) fn set_number(
    project: &mut Project,
    anchors: &[EntityId],
    text: &str,
    state: Option<WireNumberState>,
    allow_duplicate: bool,
    change_issued: bool,
) -> Result<Option<(Vec<PatchOp>, Vec<Command>)>> {
    let invalid = |m: String| Err(CoreError::InvalidCommand(m));
    let table = crate::connection::connection_table(project);
    let rule = whole_nets(&project.wire_numbering);
    let none = BTreeSet::new();
    let view = {
        let (_, units) = units_of(project, &rule, &none);
        view(project, &table, units)
    };
    let on = |item: &Item, id: &EntityId| {
        let own = item.own_wires.iter().any(|w| w.1 == *id);
        own || (!view.items.iter().any(|i| i.own_wires.iter().any(|w| w.1 == *id)) && item.wires.iter().any(|w| w.1 == *id))
    };
    let chosen: Vec<usize> =
        (0..view.items.len()).filter(|&n| anchors.iter().any(|id| on(&view.items[n], id))).collect();
    let Some(&first) = chosen.first() else { return Ok(None) };
    if chosen.iter().any(|&n| view.items[n].net != view.items[first].net) {
        return invalid("指定した配線が別々のネットにあります".into());
    }
    let text = text.trim();
    if text.is_empty() && state == Some(WireNumberState::Issued) {
        return invalid("線番の無い配線は確定できません".into());
    }
    let issued: Vec<&WireNumberEntry> = chosen
        .iter()
        .filter_map(|&n| view.items[n].entry.as_ref())
        .filter(|e| e.state == WireNumberState::Issued)
        .collect();
    if let Some(lost) = issued.iter().find(|e| e.text != text).filter(|_| !change_issued) {
        return invalid(format!(
            "線番 {} は確定しています。変更するには change_issued を true にするか、先に確定を解除してください",
            lost.text
        ));
    }
    let state = state.unwrap_or(match issued.is_empty() || issued.iter().any(|e| e.text != text) {
        true => WireNumberState::Manual,
        false => WireNumberState::Issued,
    });
    // この指定で使う番号: 選んだ接続だけが使っていて同じ文字のものがあれば、それを使う
    let others: HashSet<WireNumberId> = (0..view.items.len())
        .filter(|n| !chosen.contains(n))
        .filter_map(|n| Some(view.items[n].entry.as_ref()?.id))
        .collect();
    let entry = (!text.is_empty()).then(|| {
        let held = chosen
            .iter()
            .filter_map(|&n| view.items[n].entry.as_ref())
            .filter(|e| !others.contains(&e.id))
            .min_by_key(|e| (e.text != text, e.rank()));
        match held {
            Some(e) => WireNumberEntry { text: text.to_string(), state, ..e.clone() },
            None => {
                let seq = crate::number_table::next_seq(project);
                let id = crate::number_table::new_id(Some(anchors[0]), text, seq);
                WireNumberEntry { id, text: text.to_string(), state, seq }
            }
        }
    });
    if !text.is_empty() && !allow_duplicate {
        let everywhere = project.wire_numbering.unique_in == Scope::Project;
        let sheets: BTreeSet<SheetId> = chosen.iter().flat_map(|&n| view.items[n].sheets.iter().copied()).collect();
        let near = |list: &[SheetId]| everywhere || list.iter().any(|s| sheets.contains(s));
        let used = view
            .items
            .iter()
            .enumerate()
            .any(|(n, i)| !chosen.contains(&n) && near(&i.sheets) && i.entry.as_ref().is_some_and(|e| e.text == text && Some(e.id) != entry.as_ref().map(|e| e.id)))
            || view.open.iter().any(|u| {
                let list: Vec<SheetId> = u.wires.iter().map(|w| w.0).collect();
                near(&list) && winner(project, &u.wires).is_some_and(|e| e.text == text)
            });
        if used {
            return invalid(format!("線番 {text} は別の接続で使われています"));
        }
    }
    let mut decided = Decided::default();
    for n in chosen {
        decided.connections.insert(n, entry.clone());
    }
    if decided.connections.iter().all(|(&n, e)| view.items[n].entry == *e) {
        return Ok(Some(Default::default()));
    }
    let (mut ops, mut inverse) = write(project, view, decided);
    let (more, back) = drop_unused(project);
    ops.extend(more);
    inverse.splice(0..0, back);
    Ok(Some((ops, inverse)))
}

/// 接続の表の線番を、接続が持つ番号にする (持たない接続は配線の番号のまま)。
pub(crate) fn apply_numbers(project: &Project, table: &mut ConnectionTable) {
    if project.wire_numbering.scope != NumberingScope::Connection {
        return;
    }
    let held = crate::connection_data::assign(project, table);
    let numbers: Vec<Option<String>> = held
        .into_iter()
        .map(|h| Some(project.wire_numbers.get(&h?.0.data.number?)?.text.clone()))
        .collect();
    for (c, number) in table.connections.iter_mut().zip(numbers) {
        if let Some(number) = number.filter(|_| numbered(c)) {
            c.data.numbers = vec![number];
        }
    }
}

pub use crate::model::NumberPlacement as Placement;

/// 接続の番号を描く位置。シートごとに、その接続だけの区間の一番長い線分 (`every_wire` なら配線ごと)。
pub fn placements(project: &Project) -> Vec<Placement> {
    if project.wire_numbering.scope != NumberingScope::Connection || project.connection_data.is_empty() {
        return Vec::new();
    }
    let every_wire = project.wire_numbering.show == crate::numbering_rule::Show::EveryWire;
    let table = crate::connection::connection_table(project);
    let held = crate::connection_data::assign(project, &table);
    let mut out = Vec::new();
    for (c, held) in table.connections.iter().zip(held) {
        let Some(entry) = held.and_then(|h| project.wire_numbers.get(&h.0.data.number?)) else { continue };
        if !numbered(c) || c.data.wires.iter().any(|w| wire(project, *w).is_some_and(|w| w.number.is_some())) {
            continue;
        }
        let mut longest: BTreeMap<(SheetId, Option<EntityId>), (f64, EntityId, Point, Point)> = BTreeMap::new();
        for (sheet, wire_id, a, b) in &c.data.pieces {
            let key = (*sheet, every_wire.then_some(*wire_id));
            let len = a.distance_to(b);
            if longest.get(&key).is_none_or(|l| len > l.0 + 1e-9) {
                longest.insert(key, (len, *wire_id, *a, *b));
            }
        }
        out.extend(longest.into_iter().map(|((sheet_id, _), (_, wire_id, a, b))| Placement {
            sheet_id,
            text: entry.text.clone(),
            wire_id,
            a,
            b,
        }));
    }
    out
}

/// 状況と検査に使う、番号を持つもの1件 (接続か、接続の無いネット)。
pub(crate) struct Holder {
    pub(crate) net: usize,
    pub(crate) sheets: Vec<SheetId>,
    pub(crate) wires: Vec<WireKey>,
    pub(crate) own_wires: Vec<WireKey>,
    pub(crate) entry: Option<WireNumberEntry>,
    pub(crate) supply_name: Option<String>,
}

/// 接続 (読み順) と、接続の無いネット。
pub(crate) fn holders(project: &Project) -> Vec<Holder> {
    let table = crate::connection::connection_table(project);
    let rule = whole_nets(&project.wire_numbering);
    let none = BTreeSet::new();
    let (_, units) = units_of(project, &rule, &none);
    let view = view(project, &table, units);
    let connections = view.items.into_iter().map(|i| Holder {
        net: i.net,
        sheets: i.sheets,
        wires: i.wires,
        own_wires: i.own_wires,
        entry: i.entry,
        supply_name: i.supply_name,
    });
    // 接続の無いネットは、接続のまとまりと重ならない番号にする
    let open = view.open.into_iter().enumerate().map(|(n, u)| Holder {
        net: usize::MAX - n,
        sheets: u.wires.iter().map(|w| w.0).collect::<BTreeSet<_>>().into_iter().collect(),
        entry: winner(project, &u.wires).cloned(),
        own_wires: u.wires.clone(),
        supply_name: u.supply_name,
        wires: u.wires,
    });
    connections.chain(open).collect()
}

/// 配線ごとの、そのネットの接続が持つ番号 (接続ごとの書式のときだけ。クロスリファレンス表が使う)。
pub(crate) fn numbers_by_wire(project: &Project) -> HashMap<WireKey, Vec<String>> {
    let mut out: HashMap<WireKey, Vec<String>> = HashMap::new();
    if project.wire_numbering.scope != NumberingScope::Connection {
        return out;
    }
    for holder in holders(project) {
        let Some(entry) = holder.entry else { continue };
        for wire in holder.wires {
            out.entry(wire).or_default().push(entry.text.clone());
        }
    }
    out
}

/// 変わる番号の一覧 (自動採番のダイアログの「変わるものがあるか」)。
pub(crate) fn changes(project: &Project, sheet_id: Option<SheetId>, wires: &[EntityId], mode: RenumberMode) -> bool {
    let mut copy = project.clone();
    let none = BTreeSet::new();
    let (ops, _, changed) = renumber(&mut copy, sheet_id, wires, mode, 0, &none);
    !changed.is_empty() || ops.iter().any(|op| matches!(op, PatchOp::WireNumberUpserted { .. }))
}

/// 書式の例: 読み順の接続に、番号を付けるとしたときの先頭の `limit` 件 (シート番号, ゾーン, 番号)。
pub(crate) fn preview(project: &Project, rule: &NumberingRule, limit: usize) -> Vec<(usize, String, String)> {
    let table = crate::connection::connection_table(project);
    let rule = whole_nets(rule);
    let none = BTreeSet::new();
    let (plan, units) = units_of(project, &rule, &none);
    let view = view(project, &table, units);
    let mut queue: Vec<(Anchor, &[WireKey], Vec<SheetId>)> = view
        .items
        .iter()
        .filter(|i| i.supply_name.is_none())
        .map(|i| (i.anchor, i.wires.as_slice(), i.sheets.clone()))
        .collect();
    queue.extend(view.open.iter().filter(|u| !u.supply).map(|u| {
        let sheets = u.wires.iter().map(|w| w.0).collect::<BTreeSet<_>>().into_iter().collect();
        (plan.anchor(&u.wires, None), u.wires.as_slice(), sheets)
    }));
    queue.sort_by(|a, b| before(&a.0, &b.0));
    let mut numberer = Numberer::new(&rule, 0, BTreeSet::new());
    queue
        .into_iter()
        .take(limit)
        .map(|(anchor, wires, sheets)| {
            let (sheet, number, zone) = plan.address(anchor);
            let text = numberer.issue(sheet.id, &sheets, (number, &zone), plan.potential(wires));
            (number, zone, text)
        })
        .collect()
}

use std::collections::BTreeSet;

use serde_json::{json, Value};
use uuid::Uuid;

use crate::command::{Command, Engine};
use crate::connection_content::{ConnectionData, ConnectionKey, EndRef};
use crate::geometry::Point;
use crate::model::{Entity, EntityId, Project, SheetId, SymbolInstance};
use crate::netlist::{extract_netlist_project, transform_local};
use crate::strip::{symbol_keys, StripContent};
use crate::symbol::resolve_symbol;

fn entity(value: Value) -> Entity {
    serde_json::from_value(value).unwrap()
}

fn strip_of(symbol_id: &str, rotation: u16, attrs: Value) -> (Engine, SheetId, EntityId) {
    let mut engine = Engine::new(Project::new("test"));
    let sheet = engine.project().sheets[0].id;
    let id = Uuid::new_v4();
    let symbol = entity(
        json!({"kind": "symbol", "id": id, "symbol_id": symbol_id, "at": {"x": 100.0, "y": 100.0},
        "rotation": rotation, "reference": "X1", "value": "SAMPLE-TB", "attrs": attrs}),
    );
    engine
        .execute(Command::AddEntity {
            sheet_id: sheet,
            entity: symbol,
        })
        .unwrap();
    (engine, sheet, id)
}

/// 8極の端子台。極`r`の接続点は(97.5, y)と(102.5, y)、yは `82.5 + 5(r-1)`。
fn strip8() -> (Engine, SheetId, EntityId) {
    strip_of("terminal_block_8p", 0, json!({}))
}

fn row(pole: usize) -> f64 {
    82.5 + 5.0 * (pole as f64 - 1.0)
}

/// 極`pole`の内側の接続点から左へ配線を引き、先にネットラベル`name`を置く。
fn wire_to_label(engine: &mut Engine, sheet: SheetId, pole: usize, name: &str) -> EntityId {
    let id = Uuid::new_v4();
    let y = row(pole);
    let wire = entity(
        json!({"kind": "wire", "id": id, "color": "black", "sq": 1.25,
        "points": [{"x": 97.5, "y": y}, {"x": 60.0, "y": y}]}),
    );
    engine
        .execute(Command::AddEntity {
            sheet_id: sheet,
            entity: wire,
        })
        .unwrap();
    let label = entity(
        json!({"kind": "net_label", "id": Uuid::new_v4(), "at": {"x": 60.0, "y": y}, "name": name}),
    );
    engine
        .execute(Command::AddEntity {
            sheet_id: sheet,
            entity: label,
        })
        .unwrap();
    id
}

fn split(sheet: SheetId, id: EntityId, poles: &str, x: f64) -> Command {
    Command::SplitStripSymbol {
        sheet_id: sheet,
        entity_id: id,
        poles: poles.into(),
        to_sheet_id: sheet,
        at: Point::new(x, 100.0),
    }
}

fn symbols(engine: &Engine) -> Vec<SymbolInstance> {
    let mut out: Vec<SymbolInstance> = engine
        .project()
        .sheets
        .iter()
        .flat_map(|s| s.entities.values())
        .filter_map(|e| match e {
            Entity::Symbol(s) => Some(s.clone()),
            _ => None,
        })
        .collect();
    out.sort_by_key(|s| {
        symbol_keys(s, &resolve_symbol(&s.symbol_id).unwrap())
            .first()
            .map(|k| crate::symbol::parse_terminal_no(k))
    });
    out
}

fn added(engine: &Engine, original: EntityId) -> SymbolInstance {
    symbols(engine)
        .into_iter()
        .find(|s| s.id != original)
        .unwrap()
}

fn content(engine: &Engine) -> StripContent {
    engine
        .project()
        .devices
        .values()
        .find_map(|d| d.content.strip().cloned())
        .unwrap()
}

fn attr<'a>(s: &'a SymbolInstance, key: &str) -> Option<&'a str> {
    s.attrs.get(key).map(String::as_str)
}

/// 接続の中身を、シンボルによらない端子の鍵とネット名で表す。
fn connections(engine: &Engine) -> BTreeSet<(BTreeSet<String>, Option<String>)> {
    let project = engine.project();
    let keys: std::collections::HashMap<EntityId, (SymbolInstance, Vec<String>)> = symbols(engine)
        .into_iter()
        .map(|s| {
            let k = symbol_keys(&s, &resolve_symbol(&s.symbol_id).unwrap());
            (s.id, (s, k))
        })
        .collect();
    extract_netlist_project(project)
        .nets
        .iter()
        .map(|n| {
            let pins = n
                .members
                .iter()
                .flat_map(|m| &m.net.pins)
                .map(|p| {
                    let (s, k) = &keys[&p.entity_id];
                    let def = resolve_symbol(&s.symbol_id).unwrap();
                    let raw = crate::terminal_chart::terminal_numbers_of(&def);
                    k[raw.iter().position(|r| *r == p.pin).unwrap()].clone()
                })
                .collect::<BTreeSet<_>>();
            (pins, n.label_names.first().cloned())
        })
        .filter(|(pins, label)| pins.len() > 1 || label.is_some())
        .collect()
}

fn refused(engine: &mut Engine, command: Command, message: &str) {
    let before = serde_json::to_value(engine.project()).unwrap();
    let error = engine.execute(command).expect_err("断る").to_string();
    assert!(error.contains(message), "{error}");
    assert_eq!(serde_json::to_value(engine.project()).unwrap(), before);
}

/// Splitting off the last four terminals leaves the others exactly in place and adds one symbol of the same strip.
/// 後ろの4端子を分けると、残る端子は同じ位置のままで、同じ端子台のシンボルが1つ増える。
#[test]
fn splits_the_last_terminals_off() {
    let (mut engine, sheet, id) = strip8();
    engine.execute(split(sheet, id, "5-8", 200.0)).unwrap();
    let all = symbols(&engine);
    let (rest, new) = (&all[0], &all[1]);
    assert_eq!(
        (rest.id, rest.symbol_id.as_str(), attr(rest, "strip_poles")),
        (id, "terminal_block_4p", Some("1-4"))
    );
    assert_eq!(
        (new.symbol_id.as_str(), attr(new, "strip_poles")),
        ("terminal_block_4p", Some("5-8"))
    );
    assert_eq!(rest.device, new.device);
    assert_eq!(
        (new.reference.as_str(), new.value.as_str()),
        ("X1", "SAMPLE-TB")
    );
    assert_eq!(new.at, Point::new(200.0, 100.0));
    let def = resolve_symbol(&rest.symbol_id).unwrap();
    assert_eq!(
        transform_local(def.pins[0].at, rest),
        Point::new(97.5, row(1))
    );
}

/// One undo joins the symbols again, and redo splits them again.
/// 元に戻す1回で1つのシンボルに戻り、やり直すと再び分かれる。
#[test]
fn one_undo_step() {
    let (mut engine, sheet, id) = strip8();
    wire_to_label(&mut engine, sheet, 6, "A");
    let before = serde_json::to_value(engine.project()).unwrap();
    let depth = engine.undo_depth();
    engine.execute(split(sheet, id, "5-8", 200.0)).unwrap();
    let after = serde_json::to_value(engine.project()).unwrap();
    assert_eq!(engine.undo_depth(), depth + 1);
    engine.undo().unwrap();
    assert_eq!(serde_json::to_value(engine.project()).unwrap(), before);
    engine.redo().unwrap();
    assert_eq!(serde_json::to_value(engine.project()).unwrap(), after);
}

/// Numbers, jumpers with their kind, accessories and swapped terminals are the same after the split, including jumpers that now cross the two symbols.
/// 番号、種類を持つジャンパ、付属品、内外を入れ替えた端子は、2つのシンボルにまたがるジャンパを含めて分けた後も同じ。
#[test]
fn keeps_the_strip_content() {
    let (mut engine, sheet, id) = strip8();
    let device = symbols(&engine)[0].device.unwrap();
    let command = |v: Value| -> Command { serde_json::from_value(v).unwrap() };
    engine
        .execute(command(json!({"type": "set_strip_terminals", "id": device, "terminals": [{"key": "6", "number": "PE"}]})))
        .unwrap();
    engine
        .execute(command(
            json!({"type": "set_strip_jumpers", "id": device, "jumpers": [
            {"from": "1", "to": "2", "kind": "plug"}, {"from": "2", "to": "7", "kind": "wire"},
            {"from": "5", "to": "6", "kind": "bar"}]}),
        ))
        .unwrap();
    engine
        .execute(command(json!({"type": "set_strip_accessories", "id": device, "accessories": [
            {"before": "6", "kind": "partition", "part_no": "SAMPLE-SP"}, {"kind": "end_plate", "part_no": "SAMPLE-EP"}]})))
        .unwrap();
    engine
        .execute(command(json!({"type": "set_strip_sides", "id": device, "sides": {"internal": "left", "swapped": ["7"]}})))
        .unwrap();
    let before = (content(&engine), connections(&engine));
    engine.execute(split(sheet, id, "5-8", 200.0)).unwrap();
    assert_eq!(content(&engine), before.0);
    assert_eq!(connections(&engine), before.1);
    let new = added(&engine, id);
    assert_eq!(attr(&new, "terminal_numbers"), Some("5,PE,7,8"));
    assert_eq!(attr(&new, "swapped"), Some("7"));
    assert_eq!(attr(&new, "jumpers"), Some("5-PE"));
}

/// Wires of the terminals that stay keep their connections; wires of the moved terminals stay on the drawing and connect to no terminal.
/// 残る端子の配線はつながったまま。移した端子の配線は図面に残り、どの端子にもつながらない。
#[test]
fn leaves_the_wires_of_moved_terminals_unconnected() {
    let (mut engine, sheet, id) = strip8();
    wire_to_label(&mut engine, sheet, 2, "KEPT");
    let moved = wire_to_label(&mut engine, sheet, 6, "MOVED");
    engine.execute(split(sheet, id, "5-8", 200.0)).unwrap();
    let nets = connections(&engine);
    assert!(nets.contains(&(BTreeSet::from(["2".to_string()]), Some("KEPT".to_string()))));
    assert!(nets.contains(&(BTreeSet::new(), Some("MOVED".to_string()))));
    assert!(engine.project().sheets[0].entities.contains_key(&moved));
}

/// Data recorded for a connection of a moved terminal follows it to the new symbol.
/// 移した端子の接続に記録したデータは、新しいシンボルの同じ端子に付く。
#[test]
fn connection_data_follows_the_terminal() {
    let (mut engine, sheet, id) = strip8();
    let other = Uuid::new_v4();
    let resistor = entity(
        json!({"kind": "symbol", "id": other, "symbol_id": "resistor", "at": {"x": 40.0, "y": row(6)},
        "reference": "R1"}),
    );
    engine
        .execute(Command::AddEntity {
            sheet_id: sheet,
            entity: resistor,
        })
        .unwrap();
    let pin = transform_local(
        resolve_symbol("resistor").unwrap().pins[1].at,
        &symbols_of(&engine, other),
    );
    let wire = entity(
        json!({"kind": "wire", "id": Uuid::new_v4(), "color": "black", "sq": 1.25,
        "points": [{"x": pin.x, "y": pin.y}, {"x": 97.5, "y": row(6)}]}),
    );
    engine
        .execute(Command::AddEntity {
            sheet_id: sheet,
            entity: wire,
        })
        .unwrap();
    let infos = crate::connection_data::listing(engine.project());
    let key = infos.connections[0].key.clone();
    let data = ConnectionData {
        length_m: Some(2.0),
        ..Default::default()
    };
    let change = serde_json::from_value(
        json!({"type": "set_connection_data", "entries": [{"key": key, "data": data}]}),
    )
    .unwrap();
    engine.execute(change).unwrap();
    engine.execute(split(sheet, id, "5-8", 200.0)).unwrap();
    let new = added(&engine, id);
    let entry = &engine.project().connection_data[0];
    let ends: Vec<&EndRef> = [&entry.key.a, &entry.key.b]
        .into_iter()
        .filter(|e| e.entity == new.id)
        .collect();
    assert_eq!(ends.len(), 1);
    assert_eq!(ends[0].pin, "2");
    assert_eq!(entry.data.length_m, Some(2.0));
    let _: &ConnectionKey = &entry.key;
}

fn symbols_of(engine: &Engine, id: EntityId) -> SymbolInstance {
    symbols_all(engine)
        .into_iter()
        .find(|s| s.id == id)
        .unwrap()
}

fn symbols_all(engine: &Engine) -> Vec<SymbolInstance> {
    engine.project().sheets[0]
        .entities
        .values()
        .filter_map(|e| match e {
            Entity::Symbol(s) => Some(s.clone()),
            _ => None,
        })
        .collect()
}

/// Terminals from the middle can be split off when no wiring would have to move.
/// 配線の位置が変わらなければ、中ほどの端子も分けられる。
#[test]
fn splits_terminals_from_the_middle() {
    let (mut engine, sheet, id) = strip8();
    wire_to_label(&mut engine, sheet, 1, "A");
    engine.execute(split(sheet, id, "7,3-4", 200.0)).unwrap();
    let all = symbols(&engine);
    assert_eq!(attr(&all[0], "strip_poles"), Some("1-2,5-6,8"));
    assert_eq!(attr(&all[1], "strip_poles"), Some("3-4,7"));
    assert!(
        connections(&engine).contains(&(BTreeSet::from(["1".to_string()]), Some("A".to_string())))
    );
}

/// Splitting is refused when a terminal that stays would move while wired, or move onto a wire.
/// 残る端子が配線の付いたまま詰まる、または配線の上へ詰まる分け方は断る。
#[test]
fn refuses_to_move_wired_terminals() {
    let (mut engine, sheet, id) = strip8();
    wire_to_label(&mut engine, sheet, 1, "A");
    wire_to_label(&mut engine, sheet, 3, "B");
    wire_to_label(&mut engine, sheet, 6, "C");
    refused(
        &mut engine,
        split(sheet, id, "3-4", 200.0),
        "端子 1 は位置が詰まるため",
    );
}

/// Removing the first terminals keeps the others where they are.
/// 先頭の端子を分けても、残る端子の位置は変わらない。
#[test]
fn splits_the_first_terminals_off() {
    let (mut engine, sheet, id) = strip8();
    wire_to_label(&mut engine, sheet, 6, "A");
    let before = connections(&engine);
    engine.execute(split(sheet, id, "1-4", 200.0)).unwrap();
    assert_eq!(connections(&engine), before);
}

/// A rotated symbol keeps the wired terminals where they are.
/// 回転したシンボルでも、残る端子の位置は変わらない。
#[test]
fn keeps_positions_of_a_rotated_symbol() {
    let (mut engine, sheet, id) = strip_of("terminal_block_4p", 90, json!({}));
    let old = symbols(&engine)[0].clone();
    let def = resolve_symbol(&old.symbol_id).unwrap();
    let first = transform_local(def.pins[0].at, &old);
    engine.execute(split(sheet, id, "3-4", 200.0)).unwrap();
    let rest = symbols(&engine)[0].clone();
    assert_eq!(
        transform_local(resolve_symbol(&rest.symbol_id).unwrap().pins[0].at, &rest),
        first
    );
}

/// A multi-level strip is split by pole numbers, keeping every level.
/// 多段の端子台は極の番号で分け、すべての段を保つ。
#[test]
fn splits_a_multi_level_strip_by_pole() {
    let (mut engine, sheet, id) = strip_of("terminal_block_4p_2l", 0, json!({}));
    engine.execute(split(sheet, id, "3-4", 200.0)).unwrap();
    let all = symbols(&engine);
    assert_eq!(all[0].symbol_id, "terminal_block_2p_2l");
    assert_eq!(all[1].symbol_id, "terminal_block_2p_2l");
    let def = resolve_symbol(&all[1].symbol_id).unwrap();
    assert_eq!(symbol_keys(&all[1], &def), ["3a", "3b", "4a", "4b"]);
}

/// A symbol that was split before can be split again.
/// 分けたシンボルを、さらに分けられる。
#[test]
fn splits_again() {
    let (mut engine, sheet, id) = strip8();
    engine.execute(split(sheet, id, "5-8", 200.0)).unwrap();
    let second = added(&engine, id);
    engine
        .execute(split(sheet, second.id, "7-8", 300.0))
        .unwrap();
    let drawn: Vec<_> = symbols(&engine)
        .iter()
        .map(|s| attr(s, "strip_poles").unwrap().to_string())
        .collect();
    assert_eq!(drawn, ["1-4", "5-6", "7-8"]);
}

/// The new symbol can be placed on another sheet.
/// 新しいシンボルは別のシートに配置できる。
#[test]
fn places_the_new_symbol_on_another_sheet() {
    let (mut engine, sheet, id) = strip8();
    let added = crate::model::Sheet::new(
        "IO",
        crate::model::PaperSize::A3,
        crate::model::Orientation::Landscape,
    );
    let other = added.id;
    engine
        .execute(Command::RestoreSheet {
            index: 1,
            sheet: Box::new(added),
        })
        .unwrap();
    engine
        .execute(Command::SplitStripSymbol {
            sheet_id: sheet,
            entity_id: id,
            poles: "5-8".into(),
            to_sheet_id: other,
            at: Point::new(100.0, 100.0),
        })
        .unwrap();
    assert_eq!(engine.project().sheet(other).unwrap().entities.len(), 1);
    assert_eq!(engine.project().sheet(sheet).unwrap().entities.len(), 1);
}

/// Pin groups are divided with their terminals; a group that spans the split is written on both symbols.
/// ピングループは端子と一緒に分かれる。分け目をまたぐグループは両方のシンボルに残る。
#[test]
fn divides_pin_groups() {
    let (mut engine, sheet, id) = strip_of(
        "terminal_block_8p",
        0,
        json!({"pin_groups": "1-2:A,3-6:B,7-8:C"}),
    );
    engine.execute(split(sheet, id, "5-8", 200.0)).unwrap();
    let all = symbols(&engine);
    assert_eq!(attr(&all[0], "pin_groups"), Some("1-2:A,3-4:B"));
    assert_eq!(attr(&all[1], "pin_groups"), Some("5-6:B,7-8:C"));
}

/// Placing the new symbol where a moved terminal would touch another terminal's wire is refused.
/// 移す端子がほかの端子の配線に着く位置には、配置できない。
#[test]
fn refuses_a_position_on_another_terminals_wire() {
    let (mut engine, sheet, id) = strip8();
    wire_to_label(&mut engine, sheet, 5, "A");
    // 移した先の先頭 (端子5) が、端子5の配線の位置より1行下: 端子6が端子5の配線に着く
    let shifted = Point::new(100.0, row(5) + 7.5 - 5.0);
    let command = Command::SplitStripSymbol {
        sheet_id: sheet,
        entity_id: id,
        poles: "5-8".into(),
        to_sheet_id: sheet,
        at: shifted,
    };
    refused(&mut engine, command, "ほかの端子につながります");
}

/// Placing the new symbol back where a terminal was keeps that terminal's own wire.
/// 端子が元あった位置に配置すると、その端子の配線につながる。
#[test]
fn a_terminal_may_return_to_its_own_wire() {
    let (mut engine, sheet, id) = strip8();
    wire_to_label(&mut engine, sheet, 5, "A");
    let same = Point::new(100.0, row(5) + 7.5);
    let command = Command::SplitStripSymbol {
        sheet_id: sheet,
        entity_id: id,
        poles: "5-8".into(),
        to_sheet_id: sheet,
        at: same,
    };
    engine.execute(command).unwrap();
    assert!(
        connections(&engine).contains(&(BTreeSet::from(["5".to_string()]), Some("A".to_string())))
    );
}

/// Input that names no terminal, all terminals, unknown terminals or cannot be read is refused without any change.
/// 端子なし、すべての端子、無い端子、読めない指定は、何も変えずに断る。
#[test]
fn refuses_wrong_input() {
    let (mut engine, sheet, id) = strip8();
    refused(
        &mut engine,
        split(sheet, id, "", 200.0),
        "端子を入力してください。",
    );
    refused(
        &mut engine,
        split(sheet, id, "1-8", 200.0),
        "すべての端子は指定できません。",
    );
    refused(
        &mut engine,
        split(sheet, id, "7-10", 200.0),
        "端子 9-10 は、このシンボルにありません。",
    );
    refused(
        &mut engine,
        split(sheet, id, "5-", 200.0),
        "の形式で入力してください。",
    );
    refused(
        &mut engine,
        split(sheet, id, "5,5", 200.0),
        "の形式で入力してください。",
    );
}

/// A symbol with one terminal cannot be split.
/// 端子が1つのシンボルは分けられない。
#[test]
fn refuses_one_terminal() {
    let (mut engine, sheet, id) = strip_of("terminal_block_1p", 0, json!({}));
    refused(
        &mut engine,
        split(sheet, id, "1", 200.0),
        "端子が 1 つのシンボルは分けられません。",
    );
}

/// A cable core that ends on a moved terminal ends on the same terminal of the new symbol.
/// 移した端子に着くケーブルの芯は、新しいシンボルの同じ端子に着く。
#[test]
fn cable_cores_follow_the_terminal() {
    let (mut engine, sheet, id) = strip8();
    let cable = entity(
        json!({"kind": "cable", "id": Uuid::new_v4(), "reference": "W1", "core_count": 2, "points": [],
        "run": [{"x": 40.0, "y": 150.0}, {"x": 80.0, "y": 150.0}],
        "cores": [{"core": "1", "end_a": {"kind": "pin", "part": id, "pin": "1"}, "end_b": {"kind": "pin", "part": id, "pin": "6"}},
                  {"core": "2", "end_a": {"kind": "pin", "part": id, "pin": "2"}, "end_b": {"kind": "pin", "part": id, "pin": "7"}}]}),
    );
    engine
        .execute(Command::AddEntity {
            sheet_id: sheet,
            entity: cable,
        })
        .unwrap();
    engine.execute(split(sheet, id, "5-8", 200.0)).unwrap();
    let new = added(&engine, id);
    let cores = engine.project().sheets[0]
        .entities
        .values()
        .find_map(|e| match e {
            Entity::Cable(c) => Some(c.cores.clone()),
            _ => None,
        })
        .unwrap();
    let ends: Vec<(EntityId, String)> = cores
        .iter()
        .filter_map(|c| match &c.end_b {
            Some(crate::model::CoreEnd::Pin { part, pin, .. }) => Some((*part, pin.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(ends, [(new.id, "2".to_string()), (new.id, "3".to_string())]);
}

/// 端子台のシンボルの、行`rows` (1始まり) だけを同じ位置に描くシンボルの配置点。
fn centre_of(inst: &SymbolInstance, poles: usize, rows: (usize, usize)) -> Point {
    let y = ((rows.0 + rows.1) as f64 / 2.0 - (poles as f64 + 1.0) / 2.0) * 5.0;
    transform_local(Point::new(0.0, y), inst)
}

/// 8極の端子台を置き、すべての端子の両側に配線とネットラベル (`L1`・`R1`など) を付ける。
fn fully_wired(rotation: u16, mirror: bool) -> (Engine, SheetId, EntityId) {
    let mut engine = Engine::new(Project::new("test"));
    let sheet = engine.project().sheets[0].id;
    let id = Uuid::new_v4();
    let symbol = entity(
        json!({"kind": "symbol", "id": id, "symbol_id": "terminal_block_8p", "at": {"x": 100.0, "y": 100.0},
        "rotation": rotation, "mirror": mirror, "reference": "X1"}),
    );
    engine
        .execute(Command::AddEntity {
            sheet_id: sheet,
            entity: symbol,
        })
        .unwrap();
    let inst = symbols(&engine)[0].clone();
    for pin in resolve_symbol(&inst.symbol_id).unwrap().pins {
        let (side, out) = if pin.at.x < 0.0 {
            ("L", -15.0)
        } else {
            ("R", 15.0)
        };
        let (a, b) = (
            transform_local(pin.at, &inst),
            transform_local(Point::new(pin.at.x + out, pin.at.y), &inst),
        );
        let wire = entity(
            json!({"kind": "wire", "id": Uuid::new_v4(), "color": "black", "sq": 1.25, "points": [a, b]}),
        );
        let label = entity(
            json!({"kind": "net_label", "id": Uuid::new_v4(), "at": b, "name": format!("{side}{}", pin.number)}),
        );
        for entity in [wire, label] {
            engine
                .execute(Command::AddEntity {
                    sheet_id: sheet,
                    entity,
                })
                .unwrap();
        }
    }
    (engine, sheet, id)
}

/// ネットラベル → つながる端子の鍵。
fn terminals_by_label(engine: &Engine) -> std::collections::BTreeMap<String, BTreeSet<String>> {
    let keys: std::collections::HashMap<EntityId, Vec<String>> = symbols(engine)
        .iter()
        .map(|s| (s.id, symbol_keys(s, &resolve_symbol(&s.symbol_id).unwrap())))
        .collect();
    let mut out = std::collections::BTreeMap::new();
    for net in extract_netlist_project(engine.project()).nets {
        let pins: BTreeSet<String> = net
            .members
            .iter()
            .flat_map(|m| &m.net.pins)
            .map(|p| keys[&p.entity_id][p.pin.parse::<usize>().unwrap() - 1].clone())
            .collect();
        for name in net.label_names {
            out.insert(name, pins.clone());
        }
    }
    out
}

const PLACEMENTS: [(u16, bool); 8] = [
    (0, false),
    (90, false),
    (180, false),
    (270, false),
    (0, true),
    (90, true),
    (180, true),
    (270, true),
];

/// In every rotation and mirroring, splitting a fully wired strip in two keeps each remaining terminal on its own wires, and the loose wires touch no terminal.
/// どの回転と反転でも、すべての端子に配線した端子台を2つに分けると、残る端子は自分の配線につながったままで、外れた配線はどの端子にも着かない。
#[test]
fn a_fully_wired_strip_splits_in_every_orientation() {
    for (rotation, mirror) in PLACEMENTS {
        for (poles, moved) in [("5-8", 5..=8), ("1-4", 1..=4), ("8", 8..=8)] {
            let (mut engine, sheet, id) = fully_wired(rotation, mirror);
            let command = Command::SplitStripSymbol {
                sheet_id: sheet,
                entity_id: id,
                poles: poles.into(),
                to_sheet_id: sheet,
                at: Point::new(250.0, 200.0),
            };
            engine.execute(command).unwrap();
            let found = terminals_by_label(&engine);
            for pole in 1..=8usize {
                let expected: BTreeSet<String> = if moved.contains(&pole) {
                    BTreeSet::new()
                } else {
                    [pole.to_string()].into()
                };
                for side in ["L", "R"] {
                    assert_eq!(
                        found[&format!("{side}{pole}")],
                        expected,
                        "{rotation} {mirror} {poles} {side}{pole}"
                    );
                }
            }
        }
    }
}

/// When wired terminals would have to close a gap, the refusal names the terminals to split off first; doing so keeps every other wire connected.
/// 配線した端子が詰まる分け方は、先に分ける端子を知らせて断る。そのとおりに分けると、ほかの配線はつながったまま残る。
#[test]
fn a_wired_gap_can_be_split_in_two_steps() {
    for (rotation, mirror) in PLACEMENTS {
        let (mut engine, sheet, id) = fully_wired(rotation, mirror);
        let far = Point::new(250.0, 200.0);
        let split_to = |poles: &str, at: Point| Command::SplitStripSymbol {
            sheet_id: sheet,
            entity_id: id,
            poles: poles.into(),
            to_sheet_id: sheet,
            at,
        };
        refused(
            &mut engine,
            split_to("5-6", far),
            "先に端子 7-8 を分けて、元の位置に配置してください。",
        );
        let back = centre_of(&symbols(&engine)[0], 8, (7, 8));
        let before = terminals_by_label(&engine);
        engine.execute(split_to("7-8", back)).unwrap();
        assert_eq!(terminals_by_label(&engine), before, "{rotation} {mirror}");
        engine.execute(split_to("5-6", far)).unwrap();
        let mut expected = before;
        for name in ["L5", "R5", "L6", "R6"] {
            expected.insert(name.into(), BTreeSet::new());
        }
        assert_eq!(terminals_by_label(&engine), expected, "{rotation} {mirror}");
    }
}

/// The terminals named in the refusal reach the end of the symbol, on whichever side has to move.
/// 断るときに知らせる端子は、詰まる側の端までのまとまりになる。
#[test]
fn the_refusal_names_the_terminals_up_to_the_end() {
    let (mut engine, sheet, id) = fully_wired(0, false);
    refused(
        &mut engine,
        split(sheet, id, "3,6,8", 250.0),
        "先に端子 7-8 を分けて",
    );
    refused(
        &mut engine,
        split(sheet, id, "3", 250.0),
        "先に端子 1-2 を分けて",
    );
}

/// Placing a moved terminal on a wire that belongs to the circuit of another terminal is refused, on the same sheet and on another sheet.
/// 移す端子が、ほかの端子の回路の配線に着く位置には、同じシートでも別のシートでも配置できない。
#[test]
fn refuses_a_position_on_another_terminals_circuit() {
    let (mut engine, sheet, id) = strip8();
    wire_to_label(&mut engine, sheet, 6, "C");
    let extra = crate::model::Sheet::new(
        "IO",
        crate::model::PaperSize::A3,
        crate::model::Orientation::Landscape,
    );
    let other = extra.id;
    engine
        .execute(Command::RestoreSheet {
            index: 1,
            sheet: Box::new(extra),
        })
        .unwrap();
    // 新しいシンボル (4極、(250,200)) の端子5の左の接続点は (247.5, 192.5)、端子6は (247.5, 197.5)
    let place = |to: SheetId, y: f64| Command::SplitStripSymbol {
        sheet_id: sheet,
        entity_id: id,
        poles: "5-8".into(),
        to_sheet_id: to,
        at: Point::new(250.0, y),
    };
    for to in [sheet, other] {
        let wire = entity(
            json!({"kind": "wire", "id": Uuid::new_v4(), "color": "black", "sq": 1.25,
            "points": [{"x": 247.5, "y": 192.5}, {"x": 220.0, "y": 192.5}]}),
        );
        let label = entity(
            json!({"kind": "net_label", "id": Uuid::new_v4(), "at": {"x": 220.0, "y": 192.5}, "name": "C"}),
        );
        for entity in [wire, label] {
            engine
                .execute(Command::AddEntity {
                    sheet_id: to,
                    entity,
                })
                .unwrap();
        }
        refused(&mut engine, place(to, 200.0), "ほかの端子につながります");
    }
    // 端子6なら、自分の回路に着くので配置できる
    engine.execute(place(other, 195.0)).unwrap();
    assert!(
        connections(&engine).contains(&(BTreeSet::from(["6".to_string()]), Some("C".to_string())))
    );
}

/// The specified connection order of a net keeps naming the same terminal when the symbol's pins are counted anew.
/// 残る端子のピンの数え方が変わっても、指定した接続順は同じ端子を指す。
#[test]
fn net_order_follows_the_terminals() {
    let (mut engine, sheet, id) = strip8();
    let pin = resolve_symbol("resistor").unwrap().pins[0].clone();
    let mut ends = vec![json!({"entity": id, "pin": "5", "side": 0})];
    for (name, x) in [("R1", 80.0), ("R2", 60.0)] {
        let other = Uuid::new_v4();
        let mut inst = json!({"kind": "symbol", "id": other, "symbol_id": "resistor", "at": {"x": 0.0, "y": 0.0}, "rotation": 90, "reference": name});
        let Entity::Symbol(probe) = entity(inst.clone()) else {
            unreachable!()
        };
        let offset = transform_local(pin.at, &probe);
        inst["at"] = json!({"x": x - offset.x, "y": row(5) - offset.y});
        engine
            .execute(Command::AddEntity {
                sheet_id: sheet,
                entity: entity(inst),
            })
            .unwrap();
        ends.push(json!({"entity": other, "pin": pin.number}));
    }
    let wire = entity(
        json!({"kind": "wire", "id": Uuid::new_v4(), "color": "black", "sq": 1.25,
        "points": [{"x": 97.5, "y": row(5)}, {"x": 80.0, "y": row(5)}, {"x": 60.0, "y": row(5)}]}),
    );
    engine
        .execute(Command::AddEntity {
            sheet_id: sheet,
            entity: wire,
        })
        .unwrap();
    engine
        .execute(serde_json::from_value(json!({"type": "set_net_sequence", "ends": ends})).unwrap())
        .unwrap();
    let before = serde_json::to_value(engine.project()).unwrap();
    engine.execute(split(sheet, id, "1-4", 250.0)).unwrap();
    let kept = &engine.project().net_sequences[0].ends[0];
    assert_eq!((kept.entity, kept.pin.as_str()), (id, "1"));
    assert!(crate::connection::connection_table(engine.project())
        .unapplied
        .is_empty());
    engine.undo().unwrap();
    assert_eq!(serde_json::to_value(engine.project()).unwrap(), before);
}

/// A short circuit in a study case stays on the same terminal, whether that terminal stays or moves.
/// 計算ケースの短絡の場所は、残る端子でも移す端子でも、同じ端子のままになる。
#[test]
fn study_case_faults_follow_the_terminals() {
    let (mut engine, sheet, id) = strip8();
    let fault = |pin: &str| json!({"kind": "short", "target": {"entity_id": id, "pin": pin}});
    let case = json!({"type": "set_sim_case", "case": {"id": Uuid::new_v4(), "name": "A", "faults": [fault("5"), fault("2")]}});
    engine
        .execute(serde_json::from_value(case).unwrap())
        .unwrap();
    let before = serde_json::to_value(engine.project()).unwrap();
    engine.execute(split(sheet, id, "1-4", 250.0)).unwrap();
    let new = added(&engine, id);
    let found = serde_json::to_value(&engine.project().sim_cases[0].faults).unwrap();
    let target = |part: EntityId, pin: &str| json!({"kind": "short", "target": {"entity_id": part, "pin": pin}});
    assert_eq!(found, json!([target(id, "1"), target(new.id, "2")]));
    engine.undo().unwrap();
    assert_eq!(serde_json::to_value(engine.project()).unwrap(), before);
}

/// Numbers, jumpers, accessories, swapped terminals, pin groups, cable cores and connection data all move in one step that undo and redo repeat exactly, for one and several levels, on the same sheet and another one.
/// 1段でも多段でも、同じシートでも別のシートでも、番号、ジャンパ、付属品、内外スワップ、ピングループ、ケーブルの芯、接続のデータは一緒に移り、元に戻すとやり直しは1回で同じ状態になる。
#[test]
fn everything_moves_in_one_undo_step() {
    for (symbol_id, last, numbers, cross) in [
        (
            "terminal_block_4p",
            "4",
            ["11", "12", "PE", "14"].join(","),
            ("2", "3"),
        ),
        (
            "terminal_block_4p_2l",
            "4a",
            ["11a", "11b", "12a", "12b", "Pa", "Pb", "14a", "14b"].join(","),
            ("2b", "3b"),
        ),
    ] {
        for same in [true, false] {
            let attrs = json!({"terminal_numbers": numbers, "pin_groups": format!("{}:G", numbers.split(',').next().unwrap())});
            let (mut engine, sheet, id) = strip_of(symbol_id, 0, attrs);
            let extra = crate::model::Sheet::new(
                "IO",
                crate::model::PaperSize::A3,
                crate::model::Orientation::Landscape,
            );
            let to = if same { sheet } else { extra.id };
            engine
                .execute(Command::RestoreSheet {
                    index: 1,
                    sheet: Box::new(extra),
                })
                .unwrap();
            let device = symbols(&engine)[0].device.unwrap();
            let run = |engine: &mut Engine, v: Value| {
                engine.execute(serde_json::from_value(v).unwrap()).unwrap()
            };
            run(
                &mut engine,
                json!({"type": "set_strip_jumpers", "id": device,
                "jumpers": [{"from": cross.0, "to": cross.1, "kind": "wire"}]}),
            );
            run(
                &mut engine,
                json!({"type": "set_strip_accessories", "id": device,
                "accessories": [{"before": last, "kind": "partition", "part_no": "SAMPLE-SP"}]}),
            );
            run(
                &mut engine,
                json!({"type": "set_strip_sides", "id": device, "sides": {"internal": "left", "swapped": [last]}}),
            );
            let cable = json!({"kind": "cable", "id": Uuid::new_v4(), "reference": "W1", "core_count": 1, "points": [],
                "run": [{"x": 40.0, "y": 150.0}, {"x": 80.0, "y": 150.0}],
                "cores": [{"core": "1", "end_a": {"kind": "pin", "part": id, "pin": cross.0}, "end_b": {"kind": "pin", "part": id, "pin": last}}]});
            engine
                .execute(Command::AddEntity {
                    sheet_id: sheet,
                    entity: entity(cable),
                })
                .unwrap();
            let listed = crate::connection_data::listing(engine.project());
            let key = listed.connections[0].key.clone();
            run(
                &mut engine,
                json!({"type": "set_connection_data", "entries": [{"key": key, "data": {"length_m": 2.0}}]}),
            );

            let before = serde_json::to_value(engine.project()).unwrap();
            let kept = content(&engine);
            let depth = engine.undo_depth();
            engine
                .execute(Command::SplitStripSymbol {
                    sheet_id: sheet,
                    entity_id: id,
                    poles: "3-4".into(),
                    to_sheet_id: to,
                    at: Point::new(250.0, 200.0),
                })
                .unwrap();
            assert_eq!(content(&engine), kept);
            let new = added(&engine, id);
            let recorded = &engine.project().connection_data[0];
            assert_eq!(recorded.data.length_m, Some(2.0));
            assert!([&recorded.key.a, &recorded.key.b]
                .iter()
                .any(|e| e.entity == new.id));
            let after = serde_json::to_value(engine.project()).unwrap();
            assert_eq!(engine.undo_depth(), depth + 1);
            engine.undo().unwrap();
            assert_eq!(
                serde_json::to_value(engine.project()).unwrap(),
                before,
                "{symbol_id} {same}"
            );
            engine.redo().unwrap();
            assert_eq!(
                serde_json::to_value(engine.project()).unwrap(),
                after,
                "{symbol_id} {same}"
            );
        }
    }
}

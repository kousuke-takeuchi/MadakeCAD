//! ほかのシートの部品へ行くケーブルの芯 (設計 `2026-12-25-connection-model-design.md` の段階6)。

use std::collections::BTreeSet;

use madake_base::cable::{cable_list_rows, CABLE_CORE_UNASSIGNED};
use madake_base::cable_device::CABLE_CORE_DUPLICATE;
use madake_base::model::{Cable, CableCore, CoreEnd, Entity, Project};
use madake_base::sim::SimOptions;
use madake_base::symbol::PinDir;
use madake_base::verify::{verify_project_report, VerifyReport};
use madake_base::wire_no::RenumberMode;
use madake_base::{Command, EditOrigin, Engine, EntityId, Point, SheetId};
use serde_json::{json, Value};
use uuid::Uuid;

fn id(n: u32) -> Uuid {
    format!("00000000-0000-0000-0000-{n:012}").parse().unwrap()
}

fn run(engine: &mut Engine, command: Command) {
    engine.execute(command).unwrap();
}

fn add(engine: &mut Engine, sheet_id: SheetId, entity: Value) {
    run(engine, Command::AddEntity { sheet_id, entity: serde_json::from_value(entity).unwrap() });
}

fn sheets(count: u32) -> (Engine, Vec<SheetId>) {
    let mut engine = Engine::new(Project::new("sample"));
    for n in 1..count {
        let sheet = serde_json::from_value(json!({"id": id(900 + n), "name": (n + 1).to_string(), "size": "A3",
            "orientation": "Landscape", "zone_cols": 4, "zone_rows": 6, "title_block": {}, "revisions": [], "entities": {}}))
        .unwrap();
        run(&mut engine, Command::RestoreSheet { index: n as usize, sheet: Box::new(sheet) });
    }
    let ids = engine.project().sheets.iter().map(|s| s.id).collect();
    (engine, ids)
}

fn part(engine: &mut Engine, sheet: SheetId, n: u32, symbol: &str, reference: &str, value: &str, x: f64) {
    let attrs = if symbol == "lamp" { json!({"current_a": "1"}) } else { json!({}) };
    add(engine, sheet, json!({"kind": "symbol", "id": id(n), "symbol_id": symbol, "at": {"x": x, "y": 100.0},
        "reference": reference, "value": value, "attrs": attrs}));
}

/// 部品 `n` のピン `pin` から5mmの配線 `wire` を引き、名前があればネットラベルを付ける。
fn lead(engine: &mut Engine, sheet: SheetId, n: u32, pin: &str, wire: u32, name: &str) {
    let Some(Entity::Symbol(s)) = engine.project().sheet(sheet).unwrap().entities.get(&id(n)).cloned() else { panic!() };
    let def = madake_base::symbol::resolve_symbol(&s.symbol_id).unwrap();
    let at = madake_base::netlist::pin_positions(&s, &def).into_iter().find(|(no, _)| no == pin).unwrap().1;
    let (dx, dy) = match def.pins.iter().find(|p| p.number == pin).unwrap().dir {
        PinDir::Left => (-5.0, 0.0),
        PinDir::Right => (5.0, 0.0),
        PinDir::Up => (0.0, -5.0),
        PinDir::Down => (0.0, 5.0),
    };
    let end = json!({"x": at.x + dx, "y": at.y + dy});
    add(engine, sheet, json!({"kind": "wire", "id": id(wire), "points": [at, end], "color": "black", "sq": 1.25}));
    if !name.is_empty() {
        add(engine, sheet, json!({"kind": "net_label", "id": id(wire + 5000), "at": end, "name": name}));
    }
}

fn pin(n: u32, pin: &str) -> Option<CoreEnd> {
    Some(CoreEnd::Pin { part: id(n), pin: pin.into(), index: None, contact: None })
}

fn cable(n: u32, reference: &str, cores: Vec<CableCore>) -> Entity {
    let run: Vec<Point> = if cores.iter().any(|c| c.end_a.is_some()) { vec![Point::new(60.0, 160.0), Point::new(140.0, 160.0)] } else { Vec::new() };
    Entity::Cable(Cable {
        id: id(n),
        reference: reference.into(),
        part_no: "SAMPLE-CBL".into(),
        core_count: 4,
        sq: 0.75,
        points: if run.is_empty() { vec![Point::new(f64::from(n), 200.0), Point::new(f64::from(n), 220.0)] } else { Vec::new() },
        cores,
        shield: None,
        length_m: Some(5.0),
        run,
        device: None,
    })
}

fn core(name: &str, end_a: Option<CoreEnd>, end_b: Option<CoreEnd>) -> CableCore {
    CableCore { core: name.into(), color: "black".into(), end_a, end_b, ..Default::default() }
}

/// シート1: 電源 BT1 と TB1 (端子1の配線 101、端子2の配線 102)。シート2: TB2 (端子1の配線 201、端子2の配線 202) とランプ L1。
/// ケーブル W1 はシート1にあり、芯1が TB1:1 と TB2:1、芯2が TB1:2 と TB2:2 をつなぐ。
fn circuit() -> (Engine, Vec<SheetId>) {
    let (mut e, s) = sheets(2);
    part(&mut e, s[0], 10, "battery", "BT1", "DC24V", 50.0);
    lead(&mut e, s[0], 10, "1", 103, "P");
    lead(&mut e, s[0], 10, "2", 104, "N");
    part(&mut e, s[0], 11, "terminal_block_4p", "TB1", "", 100.0);
    lead(&mut e, s[0], 11, "1", 101, "P");
    lead(&mut e, s[0], 11, "2", 102, "N");
    part(&mut e, s[1], 12, "terminal_block_4p", "TB2", "", 100.0);
    lead(&mut e, s[1], 12, "1", 201, "A");
    lead(&mut e, s[1], 12, "2", 202, "B");
    part(&mut e, s[1], 13, "lamp", "L1", "", 200.0);
    lead(&mut e, s[1], 13, "1", 203, "A");
    lead(&mut e, s[1], 13, "2", 204, "B");
    let cores = vec![core("1", pin(11, "1"), pin(12, "1")), core("2", pin(11, "2"), pin(12, "2"))];
    run(&mut e, Command::AddEntity { sheet_id: s[0], entity: cable(1, "W1", cores) });
    (e, s)
}

/// 端子台 TB1 (シート1、配線 101) と TB2 (シート2、配線 201) を、W1 の芯1だけでつなぐ。
fn plain() -> (Engine, Vec<SheetId>) {
    let (mut e, s) = sheets(2);
    part(&mut e, s[0], 11, "terminal_block_4p", "TB1", "", 100.0);
    lead(&mut e, s[0], 11, "1", 101, "");
    part(&mut e, s[1], 12, "terminal_block_4p", "TB2", "", 100.0);
    lead(&mut e, s[1], 12, "1", 201, "");
    run(&mut e, Command::AddEntity { sheet_id: s[0], entity: cable(1, "W1", vec![core("1", pin(11, "1"), pin(12, "1"))]) });
    (e, s)
}

fn number(e: &Engine, n: u32) -> Option<String> {
    e.project().sheets.iter().find_map(|s| match s.entities.get(&id(n)) {
        Some(Entity::Wire(w)) => Some(w.net.clone()),
        _ => None,
    })?
}

fn cable_of(e: &Engine, sheet: SheetId, n: u32) -> Cable {
    match e.project().sheet(sheet).unwrap().entities.get(&id(n)) {
        Some(Entity::Cable(c)) => c.clone(),
        _ => panic!("ケーブル {n}"),
    }
}

fn codes(r: &VerifyReport, prefix: &str) -> Vec<String> {
    r.diagnostics.iter().filter(|d| d.code.starts_with(prefix)).map(|d| format!("{}: {}", d.code, d.message)).collect()
}

fn state(e: &Engine) -> Value {
    serde_json::to_value(e.project()).unwrap()
}

/// Automatic numbering gives the wires on both ends of a core across sheets one wire number, and verification accepts it.
/// ほかのシートへ行く芯の両側の配線には、自動採番で同じ線番を付け、検証はそれを重複として指摘しません。
#[test]
fn numbering_follows_a_core_to_another_sheet() {
    let (mut e, _) = plain();
    run(&mut e, Command::RenumberWires { sheet_id: None, mode: RenumberMode::Renumber, start: 0, fixed: vec![], wires: vec![] });
    assert!(number(&e, 101).is_some());
    assert_eq!(number(&e, 101), number(&e, 201));
    assert_eq!(codes(&verify_project_report(e.project()), "wireno."), Vec::<String>::new());
}

/// Append numbering takes the number that is already written on the other sheet.
/// 追い番は、芯でつながるほかのシートの配線にある線番を使います。
#[test]
fn append_numbering_takes_the_number_of_the_other_sheet() {
    let (mut e, _) = plain();
    let one = Command::SetWireNumber { anchors: vec![id(101)], text: "P24".into(), state: None, allow_duplicate: false, change_issued: false };
    // つながる前に、片側だけに線番を付ける
    let cable = cable_of(&e, e.project().sheets[0].id, 1);
    let first = e.project().sheets[0].id;
    run(&mut e, Command::DeleteEntities { sheet_id: first, ids: vec![id(1)] });
    run(&mut e, one);
    assert_eq!(number(&e, 201), None);
    run(&mut e, Command::AddEntity { sheet_id: first, entity: Entity::Cable(cable) });
    run(&mut e, Command::RenumberWires { sheet_id: None, mode: RenumberMode::Append, start: 0, fixed: vec![], wires: vec![] });
    assert_eq!(number(&e, 201).as_deref(), Some("P24"));
}

/// Writing a wire number by hand writes it on every wire of the net, on the other sheet too, and undo restores both.
/// 線番を手で付けると、芯でつながるほかのシートの配線にも付き、元に戻すと両方が戻ります。
#[test]
fn a_manual_number_reaches_the_other_sheet() {
    let (mut e, _) = plain();
    let before = state(&e);
    for anchor in [101, 201] {
        let command = Command::SetWireNumber { anchors: vec![id(anchor)], text: "P24".into(), state: None, allow_duplicate: false, change_issued: false };
        run(&mut e, command);
        assert_eq!((number(&e, 101).as_deref(), number(&e, 201).as_deref()), (Some("P24"), Some("P24")), "{anchor}");
        e.undo().unwrap();
        assert_eq!(state(&e), before);
    }
}

/// A wire without a number prints the number of the wire at the other end of the core.
/// 線番の無い配線には、芯でつながるほかのシートの配線の線番を表示します。
#[test]
fn a_blank_wire_prints_the_number_of_the_other_sheet() {
    let (mut e, s) = plain();
    let cable = cable_of(&e, s[0], 1);
    run(&mut e, Command::DeleteEntities { sheet_id: s[0], ids: vec![id(1)] });
    let number = Command::SetWireNumber { anchors: vec![id(101)], text: "P24".into(), state: None, allow_duplicate: false, change_issued: false };
    run(&mut e, number);
    run(&mut e, Command::AddEntity { sheet_id: s[0], entity: Entity::Cable(cable) });
    let project = e.project();
    let printed = madake_base::number_table::printed_sheet(project, project.sheet(s[1]).unwrap());
    let Some(Entity::Wire(w)) = printed.entities.get(&id(201)) else { panic!() };
    assert_eq!(w.net.as_deref(), Some("P24"));
}

/// The simulation and the verification follow cores to a part on another sheet, whichever sheet is shown.
/// シミュレーションと検証は、どのシートを表示していても、芯をほかのシートの部品までたどります。
#[test]
fn the_calculation_follows_cores_to_another_sheet() {
    let (e, s) = circuit();
    let project = e.project();
    for view in [None, Some(s[0]), Some(s[1])] {
        let r = match madake_base::project_sim::simulate_project(project, view, &SimOptions::default()) {
            Err(madake_base::sim::SimError::Ngspice(_)) => return,
            r => r.unwrap(),
        };
        if view != Some(s[0]) {
            let lamp = r.components.iter().find(|c| c.reference == "L1").unwrap_or_else(|| panic!("{:?}", r.components));
            assert!((lamp.amps.unwrap() - 1.0).abs() < 0.01, "{lamp:?}");
        }
        if view != Some(s[1]) {
            let load = r.loads.iter().find(|l| l.entity_id == id(1)).expect("ケーブルの負荷");
            assert!((load.amps.unwrap() - 1.0).abs() < 0.01, "{load:?}");
        }
    }
    let r = madake_base::project_sim::simulate_project(project, None, &SimOptions::default()).unwrap();
    let mut names: Vec<&str> = r.nets.iter().map(|n| n.name.as_str()).collect();
    names.sort();
    assert_eq!(names.len(), 2, "1つのネットは1行: {names:?}");
    let report = verify_project_report(project);
    assert_eq!(codes(&report, "elec.unreachable_load"), Vec::<String>::new());
    assert_eq!(codes(&report, "elec.load_not_energized"), Vec::<String>::new());
}

/// Verification of one sheet does not report a part that a core from another sheet reaches as unconnected.
/// 1枚のシートの検証でも、ほかのシートの芯がつながる端子を未接続として指摘しません。
#[test]
fn a_pin_reached_from_another_sheet_is_connected() {
    let (mut e, s) = sheets(2);
    part(&mut e, s[0], 11, "terminal_block_4p", "TB1", "", 100.0);
    part(&mut e, s[1], 13, "lamp", "L1", "", 200.0);
    let cores = vec![core("1", pin(11, "1"), pin(13, "1")), core("2", pin(11, "2"), pin(13, "2"))];
    run(&mut e, Command::AddEntity { sheet_id: s[0], entity: cable(1, "W1", cores) });
    let of_lamp = |r: Vec<madake_base::diagnostic::Diagnostic>| -> Vec<String> {
        r.into_iter().filter(|d| d.code == "erc.unconnected_pin" && d.message.contains("L1")).map(|d| d.message.to_string()).collect()
    };
    let project = e.project();
    assert_eq!(of_lamp(verify_project_report(project).diagnostics), Vec::<String>::new());
    let sheet = project.sheet(s[1]).unwrap();
    assert_eq!(of_lamp(madake_base::device_function::verify_sheet_named(project, sheet)), Vec::<String>::new());
    assert_eq!(of_lamp(madake_base::device_function::verify_sheet_report_named(project, sheet).diagnostics), Vec::<String>::new());
}

/// A cable drawn on a third sheet joins parts on two other sheets.
/// 3枚目のシートに描いたケーブルは、ほかの2枚のシートの部品どうしをつなぎます。
#[test]
fn both_ends_may_be_on_other_sheets() {
    let (mut e, s) = sheets(3);
    part(&mut e, s[0], 11, "terminal_block_4p", "TB1", "", 100.0);
    lead(&mut e, s[0], 11, "1", 101, "");
    part(&mut e, s[1], 12, "terminal_block_4p", "TB2", "", 100.0);
    lead(&mut e, s[1], 12, "1", 201, "");
    run(&mut e, Command::AddEntity { sheet_id: s[2], entity: cable(1, "W1", vec![core("1", pin(11, "1"), pin(12, "1"))]) });
    let list = madake_base::connection_data::listing(e.project());
    let ends: Vec<_> = list.connections.iter().filter(|c| c.from.starts_with("TB1") && c.to.starts_with("TB2")).collect();
    assert_eq!(ends.len(), 1, "{:?}", list.connections);
    let netlist = madake_base::netlist::extract_netlist_project(e.project());
    let net = netlist.nets.iter().find(|n| n.members.iter().any(|m| m.net.wire_ids.contains(&id(101)))).unwrap();
    assert!(net.members.iter().any(|m| m.net.wire_ids.contains(&id(201))), "{net:?}");
    assert_eq!(codes(&verify_project_report(e.project()), CABLE_CORE_UNASSIGNED), Vec::<String>::new());
    run(&mut e, Command::RenumberWires { sheet_id: None, mode: RenumberMode::Renumber, start: 0, fixed: vec![], wires: vec![] });
    assert_eq!(number(&e, 101), number(&e, 201));
}

/// Deleting the part on the other sheet leaves the core reported as unassigned, and undo restores the drawing exactly.
/// ほかのシートの部品を削除すると、芯の行き先がないことを指摘し、元に戻すと図面は完全に戻ります。
#[test]
fn deleting_the_far_part_is_reported() {
    let (mut e, s) = plain();
    for command in [Command::DeleteEntities { sheet_id: s[1], ids: vec![id(12)] }, Command::RemoveSheet { sheet_id: s[1] }] {
        let before = state(&e);
        run(&mut e, command);
        let found = codes(&verify_project_report(e.project()), CABLE_CORE_UNASSIGNED);
        assert_eq!(found.len(), 1, "{found:?}");
        e.undo().unwrap();
        assert_eq!(state(&e), before);
    }
}

/// A core that names a pin or a contact the far part does not have is reported, and joins nothing.
/// ほかのシートの部品にないピンや接点を指す芯は、指摘して、何ともつなぎません。
#[test]
fn a_far_contact_that_does_not_exist_is_reported() {
    for (no, contact) in [("9", None), ("1", Some("VBUS"))] {
        let (mut e, s) = plain();
        let mut c = cable_of(&e, s[0], 1);
        c.cores[0].end_b = Some(CoreEnd::Pin { part: id(12), pin: no.into(), index: None, contact: contact.map(str::to_string) });
        run(&mut e, Command::UpdateEntity { sheet_id: s[0], entity: Entity::Cable(c) });
        let found = codes(&verify_project_report(e.project()), CABLE_CORE_UNASSIGNED);
        assert_eq!(found.len(), 1, "{no} {contact:?}: {found:?}");
        let netlist = madake_base::netlist::extract_netlist_project(e.project());
        let joined = netlist.nets.iter().any(|n| n.members.len() > 1);
        assert!(!joined, "{no} {contact:?}: {:?}", netlist.nets);
    }
}

/// Comparing layouts keeps the cores that go to other sheets: the copy is not reported, and adopting it changes nothing else.
/// 配置を比較しても、ほかのシートへ行く芯は残ります。複製のシートで指摘せず、採用しても行き先は変わりません。
#[test]
fn a_layout_proposal_keeps_cores_to_other_sheets() {
    let (mut e, s) = plain();
    let before = cable_of(&e, s[0], 1);
    let original = e.project().sheets[0].clone();
    let (commands, info) = madake_base::variants::start_commands(&original, 1, 2).unwrap();
    e.execute_batch(commands, EditOrigin::User).unwrap();
    let found = codes(&verify_project_report(e.project()), CABLE_CORE_UNASSIGNED);
    assert_eq!(found, Vec::<String>::new());
    let copy = e.project().sheet(info.variants[0].sheet_id).unwrap().clone();
    let commands = madake_base::variants::adopt_commands(&original, &copy, &info.variants[0].id_map, &[copy.id]);
    e.execute_batch(commands, EditOrigin::User).unwrap();
    assert_eq!(cable_of(&e, s[0], 1).cores, before.cores);
}

/// Every report shows a core across sheets once: one wire-list row for the core and no doubled part or terminal.
/// どの帳票でも、ほかのシートへ行く芯は1回だけ数えます。電線リストは芯1本につき1行で、端子の行き先も重なりません。
#[test]
fn reports_count_a_core_across_sheets_once() {
    let (e, _) = circuit();
    let project = e.project();
    let rows = madake_base::reports::wire_list_rows(project);
    let through = |a: &str, b: &str| rows.iter().filter(|r| r.iter().any(|c| c.contains(a)) && r.iter().any(|c| c.contains(b))).count();
    assert_eq!((through("TB1:1", "TB2:1"), through("TB1:2", "TB2:2")), (1, 1), "{rows:#?}");
    let list = cable_list_rows(project);
    assert_eq!(list.len(), 1);
    assert_eq!((list[0][5].as_str(), list[0][6].as_str(), list[0][7].as_str(), list[0][8].as_str()), ("TB1", "TB2", "2", "2"));
    assert_eq!(madake_base::cable::cable_bom_rows(project).iter().map(|r| r[4].as_str()).collect::<Vec<_>>(), ["5.00 m"]);
    for (n, far) in [(11, "TB2:1"), (12, "TB1:1")] {
        let chart = madake_base::terminal_chart::terminal_chart_in_project(project, id(n)).unwrap();
        let row = chart.rows.iter().find(|r| r.terminal == "1").unwrap();
        let text = format!("{} {}", row.internal, row.external);
        assert_eq!(text.matches(far).count(), 1, "{n}: {row:?}");
        assert!(!row.spare);
    }
}

/// A core used on two wires of one drawing is reported.
/// 1つの図の中で同じ芯を2本の配線に使うと、指摘します。
#[test]
fn a_core_used_twice_in_one_drawing_is_reported() {
    let (mut e, s) = sheets(1);
    for (n, y) in [(101, 10.0), (102, 20.0)] {
        add(&mut e, s[0], json!({"kind": "wire", "id": id(n), "points": [{"x": 10, "y": y}, {"x": 30, "y": y}], "color": "black", "sq": 0.75}));
    }
    let wired = |name: &str, n: u32| CableCore { wire: Some(id(n)), ..core(name, None, None) };
    run(&mut e, Command::AddEntity { sheet_id: s[0], entity: cable(1, "W1", vec![wired("1", 101), wired("1", 102)]) });
    let found = codes(&verify_project_report(e.project()), CABLE_CORE_DUPLICATE);
    assert_eq!(found.len(), 1, "{found:?}");
}

/// The cable list counts only cores that still have a wire, also when the cable is drawn in several places.
/// ケーブルを複数の図で描いていても、ケーブル一覧の使用芯数は、配線が残っている芯だけを数えます。
#[test]
fn the_cable_list_counts_only_connected_cores() {
    let (mut e, s) = sheets(1);
    for (n, y) in [(101, 10.0), (102, 20.0)] {
        add(&mut e, s[0], json!({"kind": "wire", "id": id(n), "points": [{"x": 10, "y": y}, {"x": 30, "y": y}], "color": "black", "sq": 0.75}));
    }
    let wired = |name: &str, n: u32| CableCore { wire: Some(id(n)), ..core(name, None, None) };
    run(&mut e, Command::AddEntity { sheet_id: s[0], entity: cable(1, "W1", vec![wired("1", 101)]) });
    run(&mut e, Command::AddEntity { sheet_id: s[0], entity: cable(2, "W1", vec![wired("2", 102)]) });
    let used = |e: &Engine| cable_list_rows(e.project()).iter().map(|r| (r[7].clone(), r[8].clone())).collect::<Vec<_>>();
    assert_eq!(used(&e), [("2".to_string(), "2".to_string())]);
    run(&mut e, Command::DeleteEntities { sheet_id: s[0], ids: vec![id(102)] });
    assert_eq!(used(&e), [("1".to_string(), "3".to_string())]);
}

/// The same entity ids never appear twice in the project netlist when a core crosses sheets.
/// 芯がシートをまたいでも、プロジェクトのネットリストで同じ端子が2つのネットに入ることはありません。
#[test]
fn a_pin_is_in_one_net_only() {
    let (e, _) = circuit();
    let netlist = madake_base::netlist::extract_netlist_project(e.project());
    let mut seen: BTreeSet<(EntityId, String)> = BTreeSet::new();
    for net in &netlist.nets {
        for p in net.members.iter().flat_map(|m| &m.net.pins) {
            assert!(seen.insert((p.entity_id, p.pin.clone())), "{p:?}");
        }
    }
    assert_eq!(netlist.nets.len(), 2, "{:#?}", netlist.nets);
}

/// A cable alone on a sheet connects two parts that have no wires, and verification takes both pins as connected.
/// 配線のない部品どうしを別のシートのケーブルだけでつないでも、検証は両方の端子を接続済みとします。
#[test]
fn unwired_parts_joined_from_a_third_sheet_are_connected() {
    let (mut e, s) = sheets(3);
    part(&mut e, s[0], 13, "lamp", "L1", "", 100.0);
    part(&mut e, s[1], 14, "lamp", "L2", "", 100.0);
    let cores = vec![core("1", pin(13, "1"), pin(14, "1")), core("2", pin(13, "2"), pin(14, "2"))];
    run(&mut e, Command::AddEntity { sheet_id: s[2], entity: cable(1, "W1", cores) });
    assert_eq!(codes(&verify_project_report(e.project()), "erc.unconnected_pin"), Vec::<String>::new());
    let netlist = madake_base::netlist::extract_netlist_project(e.project());
    let mut pins: Vec<Vec<String>> = netlist
        .nets
        .iter()
        .map(|n| n.members.iter().flat_map(|m| m.net.pins.iter().map(|p| p.to_string())).collect())
        .collect();
    pins.sort();
    assert_eq!(pins, [["L1:1", "L2:1"], ["L1:2", "L2:2"]]);
}

/// The alternating-current calculation follows cores to a load on another sheet and uses the size of each core.
/// 交流の計算は、芯をほかのシートの負荷までたどり、芯ごとの太さで許容電流を判定します。
#[test]
fn the_ac_calculation_follows_cores_to_another_sheet() {
    let (mut e, s) = sheets(2);
    part(&mut e, s[0], 10, "ac_source", "G1", "AC200V", 50.0);
    lead(&mut e, s[0], 10, "1", 101, "U");
    lead(&mut e, s[0], 10, "2", 102, "V");
    part(&mut e, s[0], 11, "terminal_block_4p", "TB1", "", 100.0);
    lead(&mut e, s[0], 11, "1", 103, "U");
    lead(&mut e, s[0], 11, "2", 104, "V");
    add(&mut e, s[1], json!({"kind": "symbol", "id": id(13), "symbol_id": "lamp", "at": {"x": 200, "y": 100},
        "reference": "H1", "value": "", "attrs": {"current_a": "4"}}));
    let mut cores = vec![core("1", pin(11, "1"), pin(13, "1")), core("2", pin(11, "2"), pin(13, "2"))];
    cores[1].sq = Some(0.3);
    run(&mut e, Command::AddEntity { sheet_id: s[0], entity: cable(1, "W1", cores) });
    let report = verify_project_report(e.project());
    let found = codes(&report, "elec.wire_ampacity");
    assert_eq!(found.len(), 1, "{:#?}", report.diagnostics);
    assert!(found[0].contains("ケーブル W1 の芯 2 (0.3sq)"), "{found:?}");
}

/// Adding a cable and its core table in one step is undone and redone as one step.
/// ケーブルの追加と芯の表の指定を1回の操作で行うと、元に戻す・やり直すも1回で済み、図面は完全に戻ります。
#[test]
fn adding_a_cable_with_its_core_table_is_one_step() {
    let (mut e, s) = plain();
    let mut first = cable_of(&e, s[0], 1);
    first.core_count = 2;
    run(&mut e, Command::UpdateEntity { sheet_id: s[0], entity: Entity::Cable(first) });
    let before = state(&e);
    let mut second = cable_of(&e, s[0], 1);
    (second.id, second.device, second.core_count) = (id(2), None, 2);
    second.cores = vec![core("2", pin(11, "2"), pin(12, "2"))];
    let cores = serde_json::from_value(json!([{"key": "1", "color": "red"}, {"key": "2", "color": "blue", "sq": 0.5}])).unwrap();
    let commands = vec![
        Command::AddEntity { sheet_id: s[0], entity: Entity::Cable(second) },
        Command::SetCableCores { cable: id(2), cores },
    ];
    e.execute_batch(commands, EditOrigin::User).unwrap();
    assert_eq!(cable_of(&e, s[0], 1).device, cable_of(&e, s[0], 2).device);
    assert_eq!(cable_of(&e, s[0], 2).cores[0].sq, Some(0.5));
    let after = state(&e);
    e.undo().unwrap();
    assert_eq!(state(&e), before);
    e.redo().unwrap();
    assert_eq!(state(&e), after);
}

/// A duplicated sheet does not connect its copy of a cable to the part on another sheet; the open end is reported.
/// シートを複製しても、写しのケーブルはほかのシートの部品へつながりません。つながっていない端は検証で指摘します。
#[test]
fn a_duplicated_sheet_does_not_reach_the_same_far_part() {
    let (mut e, s) = plain();
    let before = state(&e);
    let nets = |e: &Engine| {
        let list = madake_base::netlist::extract_netlist_project(e.project());
        let net = list.nets.iter().find(|n| n.members.iter().any(|m| m.net.pins.iter().any(|p| p.entity_id == id(12)))).unwrap().clone();
        net.members.iter().map(|m| m.net.pins.len()).sum::<usize>()
    };
    assert_eq!(nets(&e), 2);
    run(&mut e, Command::DuplicateSheet { sheet_id: s[0], name: None });
    assert_eq!(nets(&e), 2);
    assert_eq!(codes(&verify_project_report(e.project()), CABLE_CORE_UNASSIGNED).len(), 1);
    e.undo().unwrap();
    assert_eq!(state(&e), before);
}

/// The cable of a duplicated sheet can still be edited while its far end is open.
/// 複製したシートのケーブルは、ほかのシートへの端が未接続のままでも編集できます。
#[test]
fn the_cable_of_a_duplicated_sheet_stays_editable() {
    let (mut e, s) = plain();
    run(&mut e, Command::DuplicateSheet { sheet_id: s[0], name: None });
    let sheet = &e.project().sheets[1];
    let sheet_id = sheet.id;
    let mut copy = sheet.entities.values().find_map(|x| if let Entity::Cable(c) = x { Some(c.clone()) } else { None }).unwrap();
    copy.length_m = Some(8.0);
    run(&mut e, Command::UpdateEntity { sheet_id, entity: Entity::Cable(copy.clone()) });
    assert_eq!(cable_of(&e, s[0], 1).length_m, Some(5.0));
}

/// Pasting a cable without the part on the other sheet leaves that end open, so the copy never joins the original circuit.
/// ほかのシートの部品を含めずにケーブルを貼り付けると、その端は未接続になり、元の回路とはつながりません。
#[test]
fn a_pasted_cable_does_not_reach_the_same_far_part() {
    let (mut e, s) = plain();
    let meta = serde_json::from_value(json!({"name": "m"})).unwrap();
    let saved = madake_base::macros::save_macro(e.project(), s[0], &[id(11), id(1)], &meta).unwrap();
    let at = madake_base::geometry::Point::new(100.0, 200.0);
    madake_base::macros::insert_macro(&mut e, &saved, None, None, s[0], at, 0, EditOrigin::User).unwrap();
    let list = madake_base::netlist::extract_netlist_project(e.project());
    let net = list.nets.iter().find(|n| n.members.iter().any(|m| m.net.pins.iter().any(|p| p.entity_id == id(12)))).unwrap();
    assert_eq!(net.members.iter().map(|m| m.net.pins.len()).sum::<usize>(), 2);
    assert_eq!(codes(&verify_project_report(e.project()), CABLE_CORE_UNASSIGNED).len(), 1);
}

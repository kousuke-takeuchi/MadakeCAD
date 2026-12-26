use std::collections::BTreeSet;

use uuid::Uuid;

use super::*;
use crate::cable::test_support::{aux_sheet, connector, core, insert, lte_sheet, pin_end, project_with, run_cable, wire};
use crate::geometry::Point;
use crate::model::*;

fn symbol(symbol_id: &str, reference: &str, x: f64, y: f64) -> SymbolInstance {
    SymbolInstance {
        device: None,
        function: None,
        id: Uuid::new_v4(),
        symbol_id: symbol_id.into(),
        at: Point::new(x, y),
        rotation: 0,
        mirror: false,
        reference: reference.into(),
        value: String::new(),
        attrs: Default::default(),
    }
}

/// ピン1が(x-7.5, y)、ピン2が(x+7.5, y)の抵抗。
fn r(reference: &str, x: f64, y: f64) -> Entity {
    Entity::Symbol(symbol("resistor", reference, x, y))
}

fn w(points: &[(f64, f64)]) -> Entity {
    Entity::Wire(wire(points))
}

fn colored(points: &[(f64, f64)], color: &str, sq: f64, length: Option<f64>) -> Entity {
    let mut x = wire(points);
    x.color = color.into();
    x.sq = sq;
    x.length_m = length;
    Entity::Wire(x)
}

fn junction(x: f64, y: f64) -> Entity {
    Entity::Junction(Junction { id: Uuid::new_v4(), at: Point::new(x, y) })
}

fn label(name: &str, x: f64, y: f64) -> Entity {
    Entity::NetLabel(NetLabel { id: Uuid::new_v4(), at: Point::new(x, y), name: name.into(), rotation: 0, attrs: Default::default() })
}

fn project(sheets: Vec<Vec<Entity>>) -> Project {
    let mut p = Project::new("t");
    while p.sheets.len() < sheets.len() {
        p.sheets.push(Sheet::new("2", PaperSize::A3, Orientation::Landscape));
    }
    for (i, entities) in sheets.into_iter().enumerate() {
        for e in entities {
            insert(&mut p.sheets[i], e);
        }
    }
    p
}

/// 接続を「From-To」の文字列にしたもの (種類を問わず、並びは表のまま)。
fn pairs(t: &ConnectionTable, keep: impl Fn(&Connection) -> bool) -> Vec<String> {
    let mut out: Vec<String> = t
        .connections
        .iter()
        .filter(|c| keep(c))
        .map(|c| format!("{}-{}", t.ends[c.ends[0]].text, t.ends[c.ends[1]].text))
        .collect();
    out.sort();
    out
}

fn wires(t: &ConnectionTable) -> Vec<String> {
    pairs(t, |c| matches!(c.conductor, Conductor::Wire | Conductor::Core))
}

/// Two terminals joined by one wire are one connection, with the wire's colour, size and length.
/// 1本の配線でつながる2つの端子は接続1件になり、その配線の線色・線径・長さを持つ。
#[test]
fn two_terminals_give_one_connection_with_the_wire_data() {
    let t = connection_table(&project(vec![vec![r("R1", 20.0, 20.0), r("R2", 60.0, 20.0), colored(&[(27.5, 20.0), (52.5, 20.0)], "red", 0.75, Some(1.5))]]));
    assert_eq!(wires(&t), ["R1:2-R2:1"]);
    let data = &t.connections[0].data;
    assert_eq!((data.colors.clone(), data.sqs.clone(), data.length_m), (vec!["red".to_string()], vec![0.75], Some(1.5)));
    assert_eq!(data.wires.len(), 1);
    assert!(t.open.is_empty());
}

/// Three terminals on a T give two connections: along the straight wire first, then the branch.
/// T字でつながる3端子は接続2件になる。まっすぐの配線の先を先につなぎ、分岐はその後ろにつなぐ。
#[test]
fn a_t_junction_chains_the_trunk_and_then_the_branch() {
    // R1:2 (27.5,20) → R2:1 (92.5,20) の幹に、(60,20) から下の R3:1 (60,50) へ分岐
    let t = connection_table(&project(vec![vec![
        r("R1", 20.0, 20.0),
        r("R2", 100.0, 20.0),
        r("R3", 67.5, 50.0),
        w(&[(27.5, 20.0), (92.5, 20.0)]),
        w(&[(60.0, 20.0), (60.0, 50.0)]),
        junction(60.0, 20.0),
    ]]));
    assert_eq!(wires(&t), ["R1:2-R2:1", "R2:1-R3:1"]);
}

/// n terminals of one net give n-1 connections, and every terminal is on at least one of them.
/// 1つのネットのn端子は接続n-1件になり、どの端子もどれかの接続に載る。
#[test]
fn n_terminals_give_n_minus_one_connections() {
    let mut entities = vec![w(&[(10.0, 10.0), (10.0, 90.0)])];
    for i in 0..6 {
        let y = 20.0 + 10.0 * i as f64;
        entities.extend([r(&format!("R{i}"), 27.5, y), w(&[(10.0, y), (20.0, y)]), junction(10.0, y)]);
    }
    let t = connection_table(&project(vec![entities]));
    assert_eq!(t.connections.len(), 5, "{:?}", wires(&t));
    let used: BTreeSet<usize> = t.connections.iter().flat_map(|c| c.ends).collect();
    assert_eq!(used.len(), 6);
    assert!(t.open.is_empty(), "{:?}", t.open);
}

/// Labels join terminals on different sheets into one connection whose wires are the ones on both sheets.
/// 別のシートの端子は同じラベルで1つの接続になり、両方のシートの配線がその接続の配線になる。
#[test]
fn a_label_joins_terminals_across_sheets() {
    let t = connection_table(&project(vec![
        vec![r("R1", 20.0, 20.0), w(&[(27.5, 20.0), (40.0, 20.0)]), label("P24", 40.0, 20.0)],
        vec![r("R2", 60.0, 20.0), w(&[(40.0, 20.0), (52.5, 20.0)]), label("P24", 40.0, 20.0)],
    ]));
    assert_eq!(wires(&t), ["R1:2-R2:1"]);
    assert_eq!(t.connections[0].data.wires.len(), 2);
    assert_eq!(t.connections[0].data.length_m, None);
    assert!(t.open.is_empty());
}

/// Terminals joined only by labels placed on their pins are connected, with no drawn wire.
/// ピンに置いたラベルだけでつながる端子も接続になる。描いた配線は無い。
#[test]
fn labels_on_pins_alone_make_a_connection_without_a_wire() {
    let t = connection_table(&project(vec![
        vec![r("R1", 20.0, 20.0), label("X", 27.5, 20.0)],
        vec![r("R2", 60.0, 20.0), label("X", 52.5, 20.0)],
    ]));
    assert_eq!(wires(&t), ["R1:2-R2:1"]);
    assert!(t.connections[0].data.wires.is_empty());
}

/// The inside and the outside of a strip terminal are two ends: the table never chains through them.
/// 端子台の端子の左右は別の端点で、接続の表はそこを通り抜けてつながない。
#[test]
fn a_strip_terminal_splits_the_net_into_its_two_sides() {
    let tb = symbol("terminal_block_1p", "TB1", 50.0, 20.0);
    let def = crate::symbol::resolve_symbol("terminal_block_1p").unwrap();
    let mut points: Vec<Point> = crate::netlist::pin_positions(&tb, &def).into_iter().map(|p| p.1).collect();
    points.sort_by(|a, b| a.x.total_cmp(&b.x));
    let t = connection_table(&project(vec![vec![
        Entity::Symbol(tb),
        r("R1", 20.0, 20.0),
        r("R2", 80.0, 20.0),
        w(&[(27.5, 20.0), (points[0].x, points[0].y)]),
        w(&[(points[1].x, points[1].y), (72.5, 20.0)]),
    ]]));
    assert_eq!(wires(&t), ["R1:2-TB1:1", "R2:1-TB1:1"]);
}

/// One wire drawn through a strip terminal is two connections, one on each side, and the part inside the terminal is not a wire.
/// 端子台の端子を通り抜ける1本の配線は、左右それぞれの接続2件になり、端子の中の部分は配線に数えない。
#[test]
fn a_wire_through_a_strip_terminal_is_one_connection_per_side() {
    let t = connection_table(&project(vec![vec![
        Entity::Symbol(symbol("terminal_block_1p", "TB1", 50.0, 20.0)),
        r("R1", 20.0, 20.0),
        r("R2", 80.0, 20.0),
        colored(&[(27.5, 20.0), (72.5, 20.0)], "red", 0.5, Some(2.0)),
    ]]));
    assert_eq!(wires(&t), ["R1:2-TB1:1", "R2:1-TB1:1"]);
    assert!(t.connections.iter().all(|c| c.data.length_m.is_none()), "長さは配線全体のものなので、片側には使わない");
    assert!(t.open.is_empty());
}

/// A jumper between two strip terminals is a connection of its own kind, not a wire, and does not chain the wires of the two terminals.
/// 端子台の渡りは配線ではない別の種類の接続で、2つの端子の配線を1つにつなげない。
#[test]
fn a_jumper_is_a_connection_but_not_a_wire() {
    let mut tb = symbol("terminal_block_2p", "TB1", 50.0, 20.0);
    tb.attrs.insert("jumpers".into(), "1-2".into());
    let def = crate::symbol::resolve_symbol("terminal_block_2p").unwrap();
    let left = |no: &str| {
        crate::netlist::pin_positions(&tb, &def).into_iter().filter(|p| p.0 == no).map(|p| p.1).min_by(|a, b| a.x.total_cmp(&b.x)).unwrap()
    };
    let (a, b) = (left("1"), left("2"));
    let t = connection_table(&project(vec![vec![
        r("R1", a.x - 27.5, a.y),
        r("R2", b.x - 27.5, b.y),
        w(&[(a.x - 20.0, a.y), (a.x, a.y)]),
        w(&[(b.x - 20.0, b.y), (b.x, b.y)]),
        Entity::Symbol(tb),
    ]]));
    assert_eq!(wires(&t), ["R1:2-TB1:1", "R2:2-TB1:2"]);
    assert_eq!(pairs(&t, |c| c.conductor == Conductor::Jumper), ["TB1:1-TB1:2"]);
}

/// Terminals placed on each other are connected directly, with no wire.
/// 重ねて置いた端子どうしは、配線の無い直接の接続になる。
#[test]
fn stacked_pins_are_a_direct_connection() {
    let t = connection_table(&project(vec![vec![r("R1", 20.0, 20.0), r("R2", 35.0, 20.0)]]));
    assert_eq!(pairs(&t, |c| c.conductor == Conductor::Direct), ["R1:2-R2:1"]);
    assert!(wires(&t).is_empty());
}

/// A second wire between two terminals that are already connected is listed as an open wire, never dropped.
/// すでにつながっている2端子の間の2本目の配線は、接続に載らない配線として残る (消えない)。
#[test]
fn a_second_wire_between_the_same_terminals_stays_listed() {
    let t = connection_table(&project(vec![vec![
        r("R1", 20.0, 20.0),
        r("R2", 60.0, 20.0),
        w(&[(27.5, 20.0), (52.5, 20.0)]),
        w(&[(27.5, 20.0), (27.5, 40.0), (52.5, 40.0), (52.5, 20.0)]),
    ]]));
    assert_eq!(wires(&t), ["R1:2-R2:1"]);
    assert_eq!(t.open.len(), 1);
    assert_eq!(t.open[0].ends.len(), 2);
    let listed: BTreeSet<_> = t.connections.iter().flat_map(|c| c.data.wires.clone()).chain(t.open.iter().flat_map(|o| o.data.wires.clone())).collect();
    assert_eq!(listed.len(), 2);
}

/// A wire that leads to only one terminal is an open wire with that terminal and the label it ends on.
/// 端子1つにしか届かない配線は、接続に載らない配線になり、その端子と端のラベル名を持つ。
#[test]
fn a_wire_to_a_lone_label_is_open() {
    let t = connection_table(&project(vec![vec![r("R1", 20.0, 20.0), w(&[(27.5, 20.0), (40.0, 20.0)]), label("P24", 40.0, 20.0)]]));
    assert!(t.connections.is_empty());
    assert_eq!(t.open.len(), 1);
    assert_eq!(t.ends[t.open[0].ends[0]].text, "R1:2");
    assert_eq!(t.open[0].names, ["P24"]);
}

/// Different colours and sizes along the wires of one connection are all kept, so the report prints them and the check reports them.
/// 1つの接続の配線で線色や線径が違うときは、すべて残る (帳票に並べて書き、検証が知らせる)。
#[test]
fn mixed_colours_and_sizes_on_the_way_are_all_kept() {
    let t = connection_table(&project(vec![vec![
        r("R1", 20.0, 20.0),
        r("R2", 60.0, 20.0),
        colored(&[(27.5, 20.0), (40.0, 20.0)], "red", 0.5, Some(1.0)),
        colored(&[(40.0, 20.0), (52.5, 20.0)], "black", 1.25, Some(1.0)),
    ]]));
    let data = &t.connections[0].data;
    assert_eq!(data.colors, ["red", "black"]);
    assert_eq!(data.sqs, [0.5, 1.25]);
    assert_eq!(data.length_m, None);
    assert!(data.conflict());
}

/// Two relay contacts that share a pin number are two terminals, so none of them disappears.
/// ピン番号が同じ2つのリレー接点は別の端子として数え、どれも消えない。
#[test]
fn relay_contacts_with_the_same_pin_number_are_not_merged() {
    let a = symbol("relay_contact_no", "K1", 20.0, 20.0);
    let b = symbol("relay_contact_no", "K1", 60.0, 20.0);
    let def = crate::symbol::resolve_symbol("relay_contact_no").unwrap();
    let (pa, pb) = (crate::netlist::pin_positions(&a, &def), crate::netlist::pin_positions(&b, &def));
    let t = connection_table(&project(vec![vec![
        w(&[(pa[0].1.x, 20.0), (pa[0].1.x, 40.0), (pb[0].1.x, 40.0), (pb[0].1.x, 20.0)]),
        Entity::Symbol(a),
        Entity::Symbol(b),
    ]]));
    let name = format!("K1:{}", pa[0].0);
    assert_eq!(wires(&t), [format!("{name}-{name}")]);
}

/// The same PLC terminal drawn on two sheets is one terminal.
/// 2枚のシートに描いた同じPLCの端子は、1つの端子として数える。
#[test]
fn the_same_terminal_drawn_twice_is_one_end() {
    let drawn = || symbol("plc_di_8p", "PLC1", 100.0, 100.0);
    let def = crate::symbol::resolve_symbol("plc_di_8p").unwrap();
    let pin = crate::netlist::pin_positions(&drawn(), &def)[0].1;
    let sheet = |reference: &str| {
        vec![Entity::Symbol(drawn()), r(reference, pin.x - 27.5, pin.y), w(&[(pin.x - 20.0, pin.y), (pin.x, pin.y)]), label("X0", pin.x, pin.y)]
    };
    let t = connection_table(&project(vec![sheet("R1"), sheet("R2")]));
    assert_eq!(wires(&t), ["PLC1:1-R1:2", "PLC1:1-R2:2"]);
}

/// A cable core that lands on two pins is one connection of that core, with the core colour and the cable as harness.
/// ピンからピンへ直接着くケーブルの芯は、その芯の接続1件になり、芯の色とケーブル名を持つ。
#[test]
fn a_cable_core_from_pin_to_pin_is_a_connection() {
    let (sheet, _) = aux_sheet();
    let t = connection_table(&project_with(sheet));
    let cores: Vec<&Connection> = t.connections.iter().filter(|c| c.conductor == Conductor::Core).collect();
    assert!(!cores.is_empty());
    assert!(cores.iter().all(|c| c.data.cores.len() == 1 && c.data.harnesses == ["W58"] && c.data.wires.is_empty()));
}

/// A core with breakout wires at its ends is one connection from terminal to terminal that holds those wires.
/// 端が配線に分かれた芯は、端子から端子への接続1件になり、分岐の配線もその接続に含まれる。
#[test]
fn a_core_with_breakout_wires_is_one_connection() {
    let lte = lte_sheet();
    let t = connection_table(&project_with(lte.sheet));
    assert_eq!(wires(&t).len(), 4, "{:?}", wires(&t));
    assert!(t.connections.iter().all(|c| c.conductor == Conductor::Core && c.data.wires.len() >= 1));
    assert!(t.open.is_empty(), "{:?}", t.open);
}

/// A core with one end unassigned is listed as an open wire with its terminal.
/// 片端が未設定の芯は、端子1つを持つ接続に載らない芯として残る。
#[test]
fn a_core_with_one_end_is_open() {
    let j1 = connector(1, "J1", 20.0, 20.0, false);
    let id = j1.id;
    let mut spare = core("1", "red", pin_end(id, "1"), pin_end(id, "1"));
    spare.end_b = None;
    let t = connection_table(&project(vec![vec![Entity::Symbol(j1), run_cable("W1", 0.2, vec![spare])]]));
    assert!(t.connections.is_empty());
    assert_eq!(t.open.len(), 1);
    assert_eq!(t.open[0].data.cores, ["W1/1"]);
    assert_eq!(t.ends[t.open[0].ends[0]].text, "J1:1");
}

/// A label written as port label dot contact connects to that contact of the port on another sheet.
/// 「ポートのラベル.接点」と書いたラベルは、別のシートのポートのその接点につながる。
#[test]
fn a_dotted_label_reaches_the_contact_of_a_port() {
    use crate::block::port_fixtures::{pin_at, port_block, USB};
    let mut p = project(vec![vec![Entity::Symbol(port_block("39", 100.0, 100.0, "right", "U3", &USB))], vec![
        r("R1", 20.0, 20.0),
        w(&[(27.5, 20.0), (40.0, 20.0)]),
        label("USB.VBUS", 40.0, 20.0),
    ]]);
    let hub = p.sheets[0].entities.values().next().unwrap().id();
    let at = pin_at(&p.sheets[0], hub, "U3");
    insert(&mut p.sheets[0], label("USB", at.x, at.y));
    let t = connection_table(&p);
    assert_eq!(wires(&t), ["39:U3/VBUS-R1:2"]);
}

/// Every terminal that shares a project net with another is on a connection of the table, and no connection joins two nets.
/// プロジェクトのネットで他の端子と一緒の端子は必ず接続に載り、接続が2つのネットをまたぐことはない。
#[test]
fn the_table_agrees_with_the_project_netlist() {
    for sheet in [lte_sheet().sheet, aux_sheet().0] {
        let p = project_with(sheet);
        let t = connection_table(&p);
        let nets = crate::netlist::extract_netlist_project(&p);
        let net_of = |end: &End| {
            nets.nets.iter().position(|n| {
                n.members.iter().any(|m| m.net.pins.iter().any(|x| x.entity_id == end.entity && x.pin == end.pin))
            })
        };
        for c in &t.connections {
            assert_eq!(net_of(&t.ends[c.ends[0]]), net_of(&t.ends[c.ends[1]]));
        }
        for n in &nets.nets {
            let pins: Vec<_> = n.members.iter().flat_map(|m| &m.net.pins).collect();
            if pins.len() < 2 {
                continue;
            }
            for pin in pins {
                assert!(
                    t.connections.iter().any(|c| c.ends.iter().any(|&e| t.ends[e].entity == pin.entity_id && t.ends[e].pin == pin.pin)),
                    "{pin} is on no connection"
                );
            }
        }
    }
}

/// How long the table takes for 4,800 parts and 38,000 wires (run by hand: `cargo test --release ... -- --ignored`).
/// 部品4,800・配線38,000の図面で接続の表を作る時間を測る (手で実行する: `--release` と `--ignored`)。
#[test]
#[ignore]
fn measure_the_table_of_a_large_drawing() {
    let mut sheets = Vec::new();
    for s in 0..48 {
        let mut e = Vec::new();
        for i in 0..100 {
            let (x, y) = (20.0 + (i % 20) as f64 * 20.0, 20.0 + (i / 20) as f64 * 40.0);
            e.push(r(&format!("R{s}_{i}"), x, y));
            // 部品ごとに8本: 隣の部品へ1本、ピンからラベルまでと枝7本
            if i % 20 != 19 {
                e.push(w(&[(x + 7.5, y), (x + 12.5, y)]));
            }
            let mut px = x + 7.5;
            for k in 0..7 {
                let ny = y + 3.0 + k as f64 * 2.5;
                e.push(w(&[(px, ny - if k == 0 { 3.0 } else { 2.5 }), (px, ny)]));
                px = x + 7.5;
            }
        }
        sheets.push(e);
    }
    let p = project(sheets);
    let count: usize = p.sheets.iter().map(|s| s.entities.values().filter(|e| matches!(e, Entity::Wire(_))).count()).sum();
    let start = std::time::Instant::now();
    let t = connection_table(&p);
    println!("{count} wires, {} connections, {} open: {:?}", t.connections.len(), t.open.len(), start.elapsed());
}

/// The check reports a connection whose wires differ in colour or size as info, naming both terminals.
/// 1つの接続の配線で線色や線径が違うと、検証が両端の端子の名前を挙げて情報として知らせる。
#[test]
fn the_check_reports_mixed_wires_on_one_connection() {
    let p = project(vec![vec![
        r("R1", 20.0, 20.0),
        r("R2", 60.0, 20.0),
        colored(&[(27.5, 20.0), (40.0, 20.0)], "red", 0.5, None),
        colored(&[(40.0, 20.0), (52.5, 20.0)], "black", 0.5, None),
    ]]);
    let found: Vec<_> = crate::verify::verify_project(&p).into_iter().filter(|d| d.code == CONN_ATTRIBUTE_CONFLICT).collect();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].severity, crate::diagnostic::Severity::Info);
    assert!(found[0].message.contains("R1:2") && found[0].message.contains("R2:1"), "{}", found[0].message);
    assert_eq!(found[0].entity_ids.len(), 2);
}

/// A thin wire tapped off a thick wire gives the branch connection the colour and size of the thin wire only.
/// 太い配線から細い配線を分岐した場合、分岐の接続の線色と線径は、細い配線のものだけになる。
#[test]
fn a_thin_tap_off_a_thick_wire_keeps_its_own_colour_and_size() {
    let t = connection_table(&project(vec![vec![
        r("R1", 20.0, 20.0),
        r("R2", 100.0, 20.0),
        r("R3", 67.5, 50.0),
        colored(&[(27.5, 20.0), (92.5, 20.0)], "black", 2.0, None),
        colored(&[(60.0, 20.0), (60.0, 50.0)], "yellow", 0.75, None),
        junction(60.0, 20.0),
    ]]));
    let data: Vec<(Vec<String>, Vec<f64>)> = t.connections.iter().map(|c| (c.data.colors.clone(), c.data.sqs.clone())).collect();
    assert_eq!(data, [(vec!["black".to_string()], vec![2.0]), (vec!["yellow".to_string()], vec![0.75])]);
    assert!(conflict_diagnostics(&t).is_empty());
}

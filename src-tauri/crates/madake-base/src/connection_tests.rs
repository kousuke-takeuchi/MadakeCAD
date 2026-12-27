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

/// A length recorded for a cable core is not added to its breakout wires, because the cable already has the length.
/// ケーブルの芯に記録した長さは、長さをケーブルが持つので、分岐の配線には加えない。
#[test]
fn a_length_recorded_for_a_core_is_not_given_to_its_breakout_wires() {
    use crate::connection_data::{listing, with_connection_lengths, ConnectionData, ConnectionDataEntry};
    let mut p = project_with(lte_sheet().sheet);
    let key = listing(&p).connections[0].key.clone();
    let data = ConnectionData { length_m: Some(0.5), ..Default::default() };
    p.connection_data.push(ConnectionDataEntry { key, data });
    assert_eq!(listing(&p).connections[0].length_m, Some(0.5));
    assert!(matches!(with_connection_lengths(&p), std::borrow::Cow::Borrowed(_)));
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

/// The check warns about a connection whose wires differ in colour or size, naming both terminals.
/// 1つの接続の配線で線色や線径が違うと、検証が両端の端子の名前を挙げて警告する。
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
    assert_eq!(found[0].severity, crate::diagnostic::Severity::Warning);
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

/// (接続, 線色, 線径) の一覧。並びは表のまま。
fn specs(t: &ConnectionTable) -> Vec<(String, Vec<String>, Vec<f64>)> {
    t.connections
        .iter()
        .map(|c| (format!("{}-{}", t.ends[c.ends[0]].text, t.ends[c.ends[1]].text), c.data.colors.clone(), c.data.sqs.clone()))
        .collect()
}

/// When the trunk itself changes colour at a branch point, both colours stay on the trunk's connection, so no drawn colour disappears.
/// 幹の配線が分かれ道で別の色に変わる場合は、幹の接続に両方の色が残り、描いた色が帳票から消えることはない。
#[test]
fn a_colour_change_at_a_branch_point_is_not_lost() {
    let t = connection_table(&project(vec![vec![
        r("R1", 20.0, 20.0),
        r("R2", 100.0, 20.0),
        r("R3", 67.5, 50.0),
        colored(&[(27.5, 20.0), (60.0, 20.0)], "red", 2.0, None),
        colored(&[(60.0, 20.0), (92.5, 20.0)], "black", 2.0, None),
        colored(&[(60.0, 20.0), (60.0, 50.0)], "yellow", 0.75, None),
    ]]));
    assert_eq!(
        specs(&t),
        [
            ("R1:2-R2:1".to_string(), vec!["red".to_string(), "black".into()], vec![2.0]),
            ("R2:1-R3:1".to_string(), vec!["yellow".to_string()], vec![0.75]),
        ]
    );
    assert_eq!(conflict_diagnostics(&t).len(), 1);
}

/// When the first terminal is the thin tap and the thick wire runs on between two other terminals, each connection has its own size and nothing is reported.
/// 読み順で最初の端子が細い分岐の側にあり、太い配線が他の2端子の間を通る場合は、それぞれの接続が自分の線径だけを持ち、知らせは出ない。
#[test]
fn a_tap_that_comes_first_does_not_take_the_thick_wire() {
    let t = connection_table(&project(vec![vec![
        r("R1", 52.5, 20.0),
        r("R2", 100.0, 50.0),
        r("R3", 20.0, 50.0),
        colored(&[(60.0, 20.0), (60.0, 50.0)], "yellow", 0.75, None),
        colored(&[(27.5, 50.0), (92.5, 50.0)], "black", 2.0, Some(3.0)),
        junction(60.0, 50.0),
    ]]));
    assert_eq!(
        specs(&t),
        [
            ("R1:2-R3:2".to_string(), vec!["yellow".to_string()], vec![0.75]),
            ("R2:1-R3:2".to_string(), vec!["black".to_string()], vec![2.0]),
        ]
    );
    assert_eq!(t.connections[1].data.length_m, Some(3.0));
    assert!(conflict_diagnostics(&t).is_empty());
}

/// The same colour written in Japanese and in English is one colour, not a difference.
/// 同じ線色を日本語と英語で書いた配線は、線色の食い違いに数えない。
#[test]
fn one_colour_written_in_two_languages_is_not_a_conflict() {
    let t = connection_table(&project(vec![vec![
        r("R1", 20.0, 20.0),
        r("R2", 60.0, 20.0),
        colored(&[(27.5, 20.0), (40.0, 20.0)], "red", 0.5, None),
        colored(&[(40.0, 20.0), (52.5, 20.0)], "赤", 0.5, None),
    ]]));
    assert_eq!(t.connections[0].data.colors, ["red"]);
    assert!(conflict_diagnostics(&t).is_empty());
}

/// A cable core has two ends, so when its breakout wire branches to two terminals, only one connection is the core and the other joins the two terminals.
/// ケーブルの芯の端は2つなので、分岐の配線の先が2つの端子に分かれていても、芯の接続は1件だけで、もう1件はその2つの端子をつなぐ。
#[test]
fn a_core_is_never_on_two_connections() {
    // R1:2 (27.5,20) → 分かれ道 (40,20) → 芯 → J1:1、分かれ道から R2:1 (40,60)
    for core_first in [false, true] {
        let j = connector(1, "J1", 150.0, 20.0, true);
        let id = j.id;
        let stub = wire(&[(40.0, 20.0), (50.0, 20.0)]);
        let stub_id = stub.id;
        let mut cable = run_cable("W1", 0.2, vec![core("1", "red", CoreEnd::Wire { wire: stub_id }, pin_end(id, "1"))]);
        if let Entity::Cable(c) = &mut cable {
            c.run = vec![Point::new(51.0, 20.0), Point::new(140.0, 20.0)];
        }
        // 分岐の向きを変えて、芯を先にたどる場合と後にたどる場合の両方を調べる
        let start = if core_first { r("R1", 20.0, 20.0) } else { r("R1", 32.5, 10.0) };
        let first = if core_first { w(&[(27.5, 20.0), (40.0, 20.0)]) } else { w(&[(40.0, 10.0), (40.0, 20.0)]) };
        let t = connection_table(&project(vec![vec![
            start,
            first,
            r("R2", 47.5, 60.0),
            w(&[(40.0, 20.0), (40.0, 60.0)]),
            Entity::Wire(stub),
            Entity::Symbol(j),
            cable,
        ]]));
        let with_core: Vec<_> = t.connections.iter().filter(|c| !c.data.cores.is_empty()).collect();
        assert_eq!((t.connections.len(), with_core.len()), (2, 1), "{:?}", specs(&t));
        assert_eq!(pairs(&t, |c| c.conductor == Conductor::Core).len(), 1);
        assert!(wires(&t).contains(&"R1:2-R2:1".to_string()), "{:?}", wires(&t));
    }
}

/// Drawn wires are followed before labels, so the terminals of a sheet are joined to each other and only one connection crosses to the next sheet.
/// ラベルより描いた配線を先にたどるので、シートの端子は同じシートの中でつながり、次のシートへ渡る接続は1件だけになる。
#[test]
fn a_label_to_another_sheet_comes_after_the_drawn_wires() {
    let t = connection_table(&project(vec![
        vec![
            r("R1", 20.0, 20.0),
            w(&[(27.5, 20.0), (92.5, 20.0)]),
            label("P24", 80.0, 20.0),
            r("R2", 100.0, 20.0),
            w(&[(60.0, 20.0), (60.0, 50.0)]),
            junction(60.0, 20.0),
            r("R3", 67.5, 50.0),
        ],
        vec![r("R4", 60.0, 20.0), label("P24", 52.5, 20.0)],
    ]));
    let across = t.connections.iter().filter(|c| t.ends[c.ends[0]].sheet != t.ends[c.ends[1]].sheet).count();
    assert_eq!((t.connections.len(), across), (3, 1), "{:?}", wires(&t));
}

/// A wire that is already on a connection is not listed again when another dangling wire is drawn from its loose end.
/// すでに接続に使われている配線は、その余った端から別の配線が宙に伸びていても、もう一度は出ない。
#[test]
fn a_wire_on_a_connection_is_not_listed_as_open_too() {
    let t = connection_table(&project(vec![vec![
        r("R1", 20.0, 20.0),
        r("R2", 67.5, 50.0),
        colored(&[(27.5, 20.0), (80.0, 20.0)], "red", 0.5, None),
        w(&[(60.0, 20.0), (60.0, 50.0)]),
        junction(60.0, 20.0),
        colored(&[(80.0, 20.0), (80.0, 40.0)], "blue", 0.5, None),
    ]]));
    assert_eq!(wires(&t), ["R1:2-R2:1"]);
    let open: Vec<_> = t.open.iter().map(|o| o.data.colors.clone()).collect();
    assert_eq!(open, [["blue"]]);
}

/// A dangling wire drawn from the middle of another wire names the nearest terminal of that wire, so the row can be found on the drawing.
/// 別の配線の途中から出て、どこにも着かない配線は、つながっている一番近い端子の名前が付き、図面で探せる。
#[test]
fn a_dangling_branch_names_the_nearest_terminal() {
    let t = connection_table(&project(vec![vec![
        r("R1", 20.0, 20.0),
        r("R2", 100.0, 20.0),
        w(&[(27.5, 20.0), (92.5, 20.0)]),
        w(&[(60.0, 20.0), (60.0, 50.0)]),
        junction(60.0, 20.0),
    ]]));
    assert_eq!(t.open.len(), 1);
    assert_eq!(t.open[0].ends.iter().map(|&e| t.ends[e].text.as_str()).collect::<Vec<_>>(), ["R1:2"]);
}

/// A plug and its socket stay two nets, and the table links them pole by pole with an internal connection that is not a wire.
/// かみ合うプラグとソケットは別のネットのままで、表は極ごとに、配線ではない内部の接続で2つを結ぶ。
#[test]
fn mated_connectors_are_linked_pole_by_pole() {
    let mut a = connector(2, "J1", 50.0, 50.0, false);
    a.attrs.insert("mates_with".into(), "J2".into());
    let mut b = connector(2, "J2", 100.0, 50.0, true);
    b.attrs.insert("mates_with".into(), "J1".into());
    let t = connection_table(&project(vec![vec![Entity::Symbol(a)], vec![Entity::Symbol(b)]]));
    assert_eq!(pairs(&t, |c| c.conductor == Conductor::Internal), ["J1:1-J2:1", "J1:2-J2:2"]);
    assert!(wires(&t).is_empty());
    let entity = t.ends[0].entity;
    assert!(t.at(entity, "1", None).is_empty(), "帳票の接続先には出ない");
}

/// The table names the same connections with the same wires when every part and wire has another internal id.
/// 部品や配線の内部のidがすべて変わっても、接続の組み合わせと配線の割り当ては変わらない。
#[test]
fn the_table_does_not_depend_on_internal_ids() {
    let rows: BTreeSet<Vec<Vec<String>>> = (0..24)
        .map(|_| {
            crate::reports::wire_list_rows(&project(vec![vec![
                r("R1", 20.0, 20.0),
                r("R2", 60.0, 20.0),
                // 同じ2端子の間に、長さの同じ配線が2本 (上回りと下回り)
                colored(&[(27.5, 20.0), (27.5, 10.0), (52.5, 10.0), (52.5, 20.0)], "red", 0.5, None),
                colored(&[(27.5, 20.0), (27.5, 30.0), (52.5, 30.0), (52.5, 20.0)], "blue", 0.75, None),
                // 1つの点に2つのラベル
                label("B", 40.0, 10.0),
                label("A", 40.0, 10.0),
                r("R3", 20.0, 60.0),
                label("A", 27.5, 60.0),
                r("R4", 60.0, 60.0),
                label("B", 67.5, 60.0),
            ]]))
        })
        .collect();
    assert_eq!(rows.len(), 1, "{rows:?}");
}

/// 端子1つから見た接続 ([`ConnectionTable::at`])。端子台チャート・PLC・盤内配線図が使う。
mod at {
    use super::super::*;
    use crate::cable::test_support::{aux_sheet, lte_sheet};
    use crate::model::*;
    use crate::symbol::sheet_symbol_defs;
    use uuid::Uuid;

    fn symbol(symbol_id: &str, reference: &str, attrs: &[(&str, &str)]) -> SymbolInstance {
        SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: symbol_id.into(),
            at: Point::new(100.0, 50.0),
            rotation: 0,
            mirror: false,
            reference: reference.into(),
            value: String::new(),
            attrs: attrs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
        }
    }

    /// `reference`の部品の端子`pin`に繋がるもの。
    fn connections_of(sheet: &Sheet, reference: &str, pin: &str) -> Vec<PinConnection> {
        let defs = sheet_symbol_defs(sheet);
        let inst = sheet
            .entities
            .values()
            .find_map(|e| match e {
                Entity::Symbol(s) if s.reference == reference => Some(s),
                _ => None,
            })
            .expect("部品");
        let def = crate::symbol::DefIndex::new(&defs).get(inst).expect("定義");
        let (_, at) = crate::netlist::pin_positions(inst, &def).into_iter().find(|(no, _)| no == pin).expect("端子");
        sheet_connection_table(sheet).at(inst.id, pin, Some(&at))
    }

    /// R1 (ピン2が107.5,50) と R2 (ピン1が122.5,50) を置き、`points`の配線 (線番7・赤0.5sq) を引いたシート。
    fn wired(points: &[(f64, f64)]) -> Sheet {
        let mut sheet = Sheet::new("t", PaperSize::A3, Orientation::Landscape);
        for (r, x) in [("R1", 100.0), ("R2", 130.0)] {
            let mut s = symbol("resistor", r, &[]);
            s.at = Point::new(x, 50.0);
            sheet.entities.insert(s.id, Entity::Symbol(s));
        }
        let mut w = crate::cable::test_support::wire(points);
        w.net = Some(" 7 ".into());
        w.color = "red".into();
        w.sq = 0.5;
        sheet.entities.insert(w.id, Entity::Wire(w));
        sheet
    }

    /// A wire ending on a terminal is one connection, with the wire number, the wire itself and what is at its other end.
    /// 端子に着く配線は1本の接続になり、線番・電線の仕様・反対側の接続先が分かる。
    #[test]
    fn a_wire_ending_on_the_pin_leads_to_its_other_end() {
        let sheet = wired(&[(107.5, 50.0), (122.5, 50.0)]);
        let c = connections_of(&sheet, "R1", "2");
        assert_eq!(c.len(), 1);
        assert_eq!((c[0].wire_no.as_str(), c[0].color.as_str(), c[0].sq), ("7", "red", 0.5));
        assert_eq!(c[0].dests, ["R2:1"]);
        assert_eq!(c[0].far_points, [Point::new(122.5, 50.0)]);
        assert!(c[0].wire_id.is_some() && c[0].cable_core.is_empty());
    }

    /// A terminal that sits in the middle of a wire has a connection to each end of that wire.
    /// 配線の途中にある端子は、その配線の両方の端につながる。
    #[test]
    fn a_pin_in_the_middle_of_a_wire_leads_to_both_ends() {
        let sheet = wired(&[(92.5, 50.0), (122.5, 50.0)]);
        let c = connections_of(&sheet, "R1", "2");
        assert_eq!(c.len(), 2);
        assert_eq!(c.iter().flat_map(|c| c.dests.clone()).collect::<Vec<_>>(), ["R1:1", "R2:1"]);
        assert_eq!(c[0].wire_id, c[1].wire_id);
    }

    /// A cable core that lands directly on a terminal is a connection to the other end of that core, even though no wire is drawn.
    /// 端子に直接着くケーブルの芯は、配線が描かれていなくても、芯の反対側への接続になる。
    #[test]
    fn a_cable_core_landing_on_the_pin_leads_to_its_other_end() {
        let (mut sheet, cable) = aux_sheet();
        if let Some(Entity::Cable(c)) = sheet.entities.get_mut(&cable) {
            c.cores[0].color = "white".into();
            c.sq = 0.2;
        }
        let c = connections_of(&sheet, "J1", "1");
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].dests, ["J2:1"]);
        assert_eq!((c[0].cable_core.as_str(), c[0].harness.as_str()), ("W58/L", "W58"));
        assert_eq!((c[0].color.as_str(), c[0].sq, c[0].wire_no.as_str()), ("white", 0.2, ""));
        assert!(c[0].wire_id.is_none() && c[0].far_points.is_empty());
    }

    /// When the other end of a core continues as a wire, the destination is what that wire reaches and the wire number is the one written on it.
    /// 芯の反対側が配線に分かれている場合は、その配線の先が接続先になり、その配線の線番が使われる。
    #[test]
    fn a_core_with_a_breakout_wire_takes_its_destination_and_number_from_the_wire() {
        let mut lte = lte_sheet();
        if let Some(Entity::Wire(w)) = lte.sheet.entities.get_mut(&lte.wires[0]) {
            w.net = Some("15".into());
        }
        let c = connections_of(&lte.sheet, "USB1", "1");
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].dests, ["J45:1"]);
        assert_eq!((c[0].wire_no.as_str(), c[0].cable_core.as_str()), ("15", "W45/VBUS"));
    }

    /// When a terminal has two connection points, a core is found only at the point its end names.
    /// 接続点が2つある端子では、芯は端が指定する方の接続点でだけ見つかる。
    #[test]
    fn a_core_is_found_only_at_its_own_connection_point() {
        use crate::cable::test_support::{core, insert, pin_end, run_cable};
        let mut sheet = beside_r1("R2", 200.0);
        let mut tb = symbol("terminal_block_1p", "TB1", &[]);
        tb.at = Point::new(150.0, 50.0);
        let (id, def) = (tb.id, crate::symbol::resolve_symbol("terminal_block_1p").unwrap());
        let points = crate::netlist::pin_positions(&tb, &def);
        insert(&mut sheet, Entity::Symbol(tb));
        let r1 = sheet.entities.values().find(|e| matches!(e, Entity::Symbol(s) if s.reference == "R1")).unwrap().id();
        let second = CoreEnd::Pin { part: id, pin: points[1].0.clone(), index: Some(2), contact: None };
        insert(&mut sheet, run_cable("W1", 0.2, vec![core("1", "red", pin_end(r1, "1"), second)]));
        let table = sheet_connection_table(&sheet);
        assert_eq!(table.at(id, &points[0].0, Some(&points[0].1)).len(), 0);
        assert_eq!(table.at(id, &points[1].0, Some(&points[1].1)).len(), 1);
    }

    /// A wire that crosses one side of a terminal and ends on its other side is on the side it comes from only, and never lists the terminal itself.
    /// 端子の片側を通ってもう片側で終わる配線は、来た側だけに載り、その端子自身は接続先に出ない。
    #[test]
    fn a_terminal_is_never_its_own_destination() {
        let mut sheet = wired(&[(107.5, 50.0), (152.5, 50.0)]);
        sheet.entities.retain(|_, e| !matches!(e, Entity::Symbol(s) if s.reference == "R2"));
        let mut tb = symbol("terminal_block_1p", "TB1", &[]);
        tb.at = Point::new(150.0, 50.0);
        let (id, def) = (tb.id, crate::symbol::resolve_symbol("terminal_block_1p").unwrap());
        let points = crate::netlist::pin_positions(&tb, &def);
        sheet.entities.insert(id, Entity::Symbol(tb));
        assert_eq!(points.len(), 2);
        let table = sheet_connection_table(&sheet);
        let dests: Vec<Vec<String>> = points
            .iter()
            .map(|(pin, at)| table.at(id, pin, Some(at)).into_iter().flat_map(|c| c.dests).collect())
            .collect();
        assert_eq!(dests, [vec!["R1:2".to_string()], Vec::new()]);
    }

    /// From the terminal where a cable core's breakout wire ends, the destination is the far end of the core, with the core and cable names.
    /// ケーブルの芯から分かれた配線が着く端子では、芯の反対側が接続先になり、芯とケーブルの名前も分かる。
    #[test]
    fn a_breakout_wire_leads_through_the_core_to_its_other_end() {
        let lte = lte_sheet();
        let c = connections_of(&lte.sheet, "J45", "2");
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].dests, ["USB1:2"]);
        assert_eq!((c[0].cable_core.as_str(), c[0].harness.as_str()), ("W45/D-", "W45"));
    }

    /// When a core continues as a wire at both ends, each terminal leads to the terminal at the end of the other wire.
    /// 芯の両側が配線に分かれている場合は、もう片方の配線の先の端子が接続先になる。
    #[test]
    fn a_core_with_wires_at_both_ends_leads_from_terminal_to_terminal() {
        use crate::cable::test_support::{core, insert, run_cable, wire};
        let mut sheet = wired(&[(107.5, 50.0), (110.0, 50.0)]);
        let left = sheet.entities.values().find_map(|e| if let Entity::Wire(w) = e { Some(w.id) } else { None }).unwrap();
        let right = insert(&mut sheet, Entity::Wire(wire(&[(122.5, 50.0), (120.0, 50.0)])));
        let mut cable = run_cable("W1", 0.2, vec![core("1", "red", CoreEnd::Wire { wire: left }, CoreEnd::Wire { wire: right })]);
        if let Entity::Cable(c) = &mut cable {
            c.run = vec![Point::new(111.0, 50.0), Point::new(119.0, 50.0)];
        }
        insert(&mut sheet, cable);
        assert_eq!(connections_of(&sheet, "R1", "2")[0].dests, ["R2:1"]);
        assert_eq!(connections_of(&sheet, "R2", "1")[0].dests, ["R1:2"]);
    }

    /// R1 (ピン2が107.5,50) と、`x`に中心を置いた`reference`の抵抗だけのシート (配線なし)。
    fn beside_r1(reference: &str, x: f64) -> Sheet {
        let mut sheet = Sheet::new("t", PaperSize::A3, Orientation::Landscape);
        for (r, x) in [("R1", 100.0), (reference, x)] {
            let mut s = symbol("resistor", r, &[]);
            s.at = Point::new(x, 50.0);
            sheet.entities.insert(s.id, Entity::Symbol(s));
        }
        sheet
    }

    /// Two terminals placed on exactly the same point are connected to each other without a wire, so there is no wire number, colour or gauge.
    /// 同じ位置に重ねた2つの端子は、配線が無くても互いの接続先になる。線番・線色・線径は無い。
    #[test]
    fn a_pin_stacked_on_another_pin_leads_to_that_pin() {
        let sheet = beside_r1("R2", 115.0);
        let c = connections_of(&sheet, "R1", "2");
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].dests, ["R2:1"]);
        assert_eq!((c[0].wire_id, c[0].wire_no.as_str(), c[0].color.as_str(), c[0].sq), (None, "", "", 0.0));
        assert_eq!(connections_of(&sheet, "R2", "1")[0].dests, ["R1:2"]);
        assert!(connections_of(&sheet, "R1", "1").is_empty());
    }

    /// Terminals that are close together but not on the same point are not connected.
    /// 近くにあっても同じ位置にない端子どうしは、接続先にならない。
    #[test]
    fn a_pin_next_to_another_pin_is_not_connected() {
        assert!(connections_of(&beside_r1("R2", 116.0), "R1", "2").is_empty());
    }

    /// A terminal that has both a wire and another part's terminal on it leads to the far end of the wire and to that terminal.
    /// 配線と他の部品の端子の両方が重なっている端子は、配線の反対側と、重なった端子の両方につながる。
    #[test]
    fn a_stacked_pin_with_a_wire_leads_to_both() {
        let mut sheet = beside_r1("R2", 115.0);
        let mut r3 = symbol("resistor", "R3", &[]);
        r3.at = Point::new(100.0, 90.0);
        sheet.entities.insert(r3.id, Entity::Symbol(r3));
        let w = crate::cable::test_support::wire(&[(107.5, 50.0), (107.5, 90.0)]);
        sheet.entities.insert(w.id, Entity::Wire(w));
        let dests: Vec<Vec<String>> = connections_of(&sheet, "R1", "2").into_iter().map(|c| c.dests).collect();
        assert_eq!(dests, [["R3:2"], ["R2:1"]]);
    }

    /// The same terminal drawn twice on one point is not listed as its own destination.
    /// 同じ端子を同じ位置に2回描いても、その端子自身は接続先に出ない。
    #[test]
    fn a_terminal_drawn_twice_on_one_point_is_not_its_own_destination() {
        assert!(connections_of(&beside_r1("R1", 100.0), "R1", "2").is_empty());
    }

    /// A terminal placed directly on a ground mark leads to the net name of the mark.
    /// 接地の印に直接重ねた端子は、印のネット名が接続先になる。
    #[test]
    fn a_pin_on_a_ground_mark_leads_to_its_net_name() {
        let mut sheet = beside_r1("R2", 200.0);
        let mut mark = symbol("test_gnd_mark", "", &[]);
        mark.at = Point::new(107.5, 50.0);
        sheet.entities.insert(mark.id, Entity::Symbol(mark));
        let mut defs = sheet_symbol_defs(&sheet);
        defs.push(crate::symbol::test_net_mark("test_gnd_mark", "GND"));
        let r1 = sheet.entities.values().find(|e| matches!(e, Entity::Symbol(s) if s.reference == "R1")).unwrap().id();
        let table = table_of(&Default::default(), &[&sheet], Default::default(), |_| defs.clone());
        let c = table.at(r1, "2", Some(&Point::new(107.5, 50.0)));
        assert_eq!(c.iter().map(|c| c.dests.clone()).collect::<Vec<_>>(), [["GND"]]);
    }
}

/// A strip terminal joined only by labels, with no wire, is not shown as spare in the terminal chart and shows the terminal on the other sheet.
/// 配線が無くラベルだけでつながる端子台の端子は、端子台チャートで予備にならず、別のシートの端子が相手として出る。
#[test]
fn a_strip_terminal_joined_only_by_a_label_is_not_spare() {
    let tb = symbol("terminal_block_1p", "TB1", 50.0, 20.0);
    let id = tb.id;
    let def = crate::symbol::resolve_symbol("terminal_block_1p").unwrap();
    let left = crate::netlist::pin_positions(&tb, &def).into_iter().map(|p| p.1).min_by(|a, b| a.x.total_cmp(&b.x)).unwrap();
    let p = project(vec![
        vec![Entity::Symbol(tb), label("IN1", left.x, left.y)],
        vec![r("R1", 20.0, 20.0), label("IN1", 27.5, 20.0)],
    ]);
    let chart = crate::terminal_chart::terminal_chart_in_project(&p, id).unwrap();
    assert!(!chart.rows[0].spare);
    assert_eq!(chart.rows[0].internal, "R1:2");
    assert!(crate::terminal_chart::terminal_check_messages(&p).is_empty());
}

/// On many random drawings, the connections of every net form exactly one tree over its terminals, and every drawn wire is listed.
/// 多くのランダムな図で、どのネットの接続もそのネットの端子をちょうど1本の木でつなぎ、描いた配線はすべてどこかに出る。
#[test]
fn every_net_of_random_drawings_is_spanned_exactly_once() {
    let mut seed = 1u64;
    let mut next = move |n: u64| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) % n
    };
    let mut total = 0;
    for case in 0..400 {
        let mut sheets = Vec::new();
        for s in 0..2 {
            let mut e = Vec::new();
            // 抵抗を格子に置き、ピンと格子点の間を直角の配線で結ぶ
            for i in 0..6 {
                e.push(r(&format!("R{s}_{i}"), 20.0 + 20.0 * (i % 3) as f64, 20.0 + 10.0 * (i / 3) as f64));
            }
            let point = |next: &mut dyn FnMut(u64) -> u64| (12.5 + 2.5 * next(24) as f64, 20.0 + 5.0 * next(4) as f64);
            for _ in 0..(3 + next(8)) {
                let (a, b) = (point(&mut next), point(&mut next));
                if a != b {
                    let mid = (b.0, a.1);
                    e.push(if mid == a || mid == b { w(&[a, b]) } else { w(&[a, mid, b]) });
                }
            }
            for _ in 0..next(4) {
                let p = point(&mut next);
                e.push(junction(p.0, p.1));
            }
            for _ in 0..next(4) {
                let p = point(&mut next);
                e.push(label(["A", "B"][next(2) as usize], p.0, p.1));
            }
            sheets.push(e);
        }
        let p = project(sheets);
        let t = connection_table(&p);
        let nets = crate::netlist::extract_netlist_project(&p);
        let end_of = |entity: EntityId, pin: &str| t.ends.iter().position(|x| x.entity == entity && x.pin == pin);
        let mut group: Vec<usize> = (0..t.ends.len()).collect();
        fn find(g: &[usize], mut i: usize) -> usize {
            while g[i] != i {
                i = g[i];
            }
            i
        }
        for c in &t.connections {
            let (a, b) = (find(&group, c.ends[0]), find(&group, c.ends[1]));
            assert_ne!(a, b, "case {case}: {} - {} closes a loop", t.ends[c.ends[0]].text, t.ends[c.ends[1]].text);
            group[a] = b;
        }
        let mut expected = 0;
        for n in &nets.nets {
            let ends: BTreeSet<usize> =
                n.members.iter().flat_map(|m| &m.net.pins).map(|x| end_of(x.entity_id, &x.pin).expect("end")).collect();
            expected += ends.len().saturating_sub(1);
            let roots: BTreeSet<usize> = ends.iter().map(|&e| find(&group, e)).collect();
            assert!(roots.len() <= 1, "case {case}: a net is split: {:?}", ends.iter().map(|&e| &t.ends[e].text).collect::<Vec<_>>());
        }
        assert_eq!(t.connections.len(), expected, "case {case}");
        total += expected;
        let listed: BTreeSet<EntityId> = t
            .connections
            .iter()
            .flat_map(|c| c.data.wires.iter())
            .chain(t.open.iter().flat_map(|o| o.data.wires.iter()))
            .map(|w| w.1)
            .collect();
        for sheet in &p.sheets {
            for e in sheet.entities.values() {
                if let Entity::Wire(w) = e {
                    assert!(listed.contains(&w.id), "case {case}: wire {:?} is nowhere", w.points);
                }
            }
        }
    }
    assert!(total > 400, "ほとんどの図に接続が無ければ、何も確かめていない: {total}");
}

/// ランダムな図1枚分。`seed`が同じなら、内部のidだけが違う同じ図になる。
/// 部品 (抵抗、渡り付きの端子台、接地の印)、色がすべて違う配線、ラベル、区間ケーブル、定義線ケーブルを置く。
fn random_drawing(seed: u64) -> Project {
    let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut next = move |n: u64| {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (state >> 33) % n
    };
    let mut sheets = Vec::new();
    let mut colors = 0;
    for s in 0..2 {
        let mut e = Vec::new();
        let mut parts: Vec<EntityId> = Vec::new();
        for i in 0..4 {
            let part = r(&format!("R{s}_{i}"), 20.0 + 40.0 * (i % 2) as f64, 20.0 + 15.0 * (i / 2) as f64);
            parts.push(part.id());
            e.push(part);
        }
        let mut tb = symbol("terminal_block_3p", &format!("TB{s}"), 40.0, 25.0);
        tb.attrs.insert("jumpers".into(), ["", "1-2", "1-2,2-3"][next(3) as usize].into());
        e.push(Entity::Symbol(tb));
        let point = |next: &mut dyn FnMut(u64) -> u64| (12.5 + 2.5 * next(24) as f64, 20.0 + 5.0 * next(4) as f64);
        if next(2) == 0 {
            let p = point(&mut next);
            // 接地の部品か、値「GND」がネット名になる電源の印
            let mut mark = if next(2) == 0 { symbol("ground", &format!("E{s}"), p.0, p.1) } else { symbol("power_rail", "", p.0, p.1) };
            mark.value = "GND".into();
            e.push(Entity::Symbol(mark));
        }
        let mut drawn: Vec<EntityId> = Vec::new();
        for _ in 0..(3 + next(7)) {
            let (a, b) = (point(&mut next), point(&mut next));
            if a != b {
                let mid = (b.0, a.1);
                colors += 1;
                let points = if mid == a || mid == b { vec![a, b] } else { vec![a, mid, b] };
                let x = colored(&points, &format!("c{colors}"), 0.5, None);
                drawn.push(x.id());
                e.push(x);
            }
        }
        for _ in 0..next(4) {
            let p = point(&mut next);
            e.push(junction(p.0, p.1));
        }
        for _ in 0..next(4) {
            let p = point(&mut next);
            e.push(label(["A", "B", "GND"][next(3) as usize], p.0, p.1));
        }
        // 区間ケーブル: 芯1は部品の端子から部品の端子へ、芯2は分岐の配線から部品の端子へ
        if next(2) == 0 {
            let mut cores = vec![core("1", "", pin_end(parts[0], "1"), pin_end(parts[3], "2"))];
            if let Some(&stub) = drawn.first() {
                cores.push(core("2", "", CoreEnd::Wire { wire: stub }, pin_end(parts[2], "1")));
            }
            e.push(run_cable(&format!("W{s}"), 0.0, cores));
        }
        // 定義線ケーブル: 描いた配線が芯
        if next(2) == 0 && drawn.len() > 2 {
            let cores = drawn[1..3]
                .iter()
                .enumerate()
                .map(|(i, &wire)| CableCore { core: (i + 1).to_string(), wire: Some(wire), ..Default::default() })
                .collect::<Vec<_>>();
            e.push(Entity::Cable(Cable {
                id: Uuid::new_v4(),
                reference: format!("D{s}"),
                part_no: String::new(),
                core_count: cores.len(),
                sq: 0.0,
                points: vec![Point::new(0.0, 0.0), Point::new(0.0, 5.0)],
                cores,
                shield: None,
                length_m: None,
                run: Vec::new(),
                device: None,
            }));
        }
        sheets.push(e);
    }
    project(sheets)
}

/// On many random drawings with strips, jumpers, ground marks, labels and both kinds of cables, the terminals joined by the table are exactly the nets of the drawing, without a loop, and every wire colour and every core is listed.
/// 端子台、渡り、接地の印、ラベル、2種類のケーブルがあるランダムな図でも、接続の表でつながる端子は図面のネットとちょうど一致し、輪はなく、どの線色も芯も必ず出る。
#[test]
fn random_drawings_with_strips_and_cables_match_the_nets() {
    let (mut jumpers, mut cores, mut wired) = (0, 0, 0);
    for case in 0..400 {
        let p = random_drawing(case);
        let t = connection_table(&p);
        fn find(g: &[usize], mut i: usize) -> usize {
            while g[i] != i {
                i = g[i];
            }
            i
        }
        // 配線・芯・重なりの接続だけの木と、渡りと端子の左右も含めた、電気的なまとまり
        let mut tree: Vec<usize> = (0..t.ends.len()).collect();
        let mut net: Vec<usize> = (0..t.ends.len()).collect();
        for c in &t.connections {
            if c.conductor == Conductor::Jumper {
                jumpers += 1;
            } else {
                let (a, b) = (find(&tree, c.ends[0]), find(&tree, c.ends[1]));
                assert_ne!(a, b, "case {case}: {} - {} closes a loop", t.ends[c.ends[0]].text, t.ends[c.ends[1]].text);
                tree[a] = b;
                wired += 1;
            }
            let (a, b) = (find(&net, c.ends[0]), find(&net, c.ends[1]));
            net[a] = b;
        }
        for i in 0..t.ends.len() {
            for j in 0..i {
                if t.ends[i].key.same_terminal(&t.ends[j].key) {
                    let (a, b) = (find(&net, i), find(&net, j));
                    net[a] = b;
                }
            }
        }
        // 渡りだけで配線の無い端子台の端子は、図面のネットには出ない
        let joined = |g: &BTreeSet<String>| g.len() > 1 && g.iter().any(|x| x.split(':').next() != g.first().and_then(|f| f.split(':').next()));
        // 図面のネット (接続の表とは別の実装) の端子の組と、過不足なく一致する
        let expected: BTreeSet<BTreeSet<String>> = crate::netlist::extract_netlist_project(&p)
            .nets
            .iter()
            .map(|n| {
                // 参照記号の無い電源の印は、名前であって端子ではない
                let pins = n.members.iter().flat_map(|m| &m.net.pins).filter(|x| !x.reference.is_empty());
                pins.map(|x| format!("{}:{}", x.reference, x.pin)).collect()
            })
            .filter(joined)
            .collect();
        let mut groups: std::collections::BTreeMap<usize, BTreeSet<String>> = Default::default();
        for (i, e) in t.ends.iter().enumerate() {
            groups.entry(find(&net, i)).or_default().insert(e.text.clone());
        }
        let found: BTreeSet<BTreeSet<String>> = groups.into_values().filter(joined).collect();
        assert_eq!(found, expected, "case {case}");

        // 区間ケーブルの芯はちょうど1回、線色 (配線ごとに違う) は1回以上出る。芯の接続の分岐の配線は、芯の値が優先
        let data = || t.connections.iter().map(|c| &c.data).chain(t.open.iter().map(|o| &o.data));
        for entity in p.sheets.iter().flat_map(|s| s.entities.values()) {
            match entity {
                Entity::Cable(c) => {
                    for k in &c.cores {
                        let name = format!("{}/{}", c.reference, k.core);
                        let count = data().filter(|d| d.cores.contains(&name)).count();
                        // 配線を芯にする定義線ケーブルは、配線が端子の上を通ると接続ごとに芯の名前が出る
                        let ok = if k.wire.is_some() { count >= 1 } else { count == 1 };
                        assert!(ok, "case {case}: core {name} on {count} rows");
                        cores += 1;
                    }
                }
                Entity::Wire(w) => {
                    assert!(data().any(|d| d.colors.contains(&w.color)), "case {case}: colour {} is nowhere", w.color);
                }
                _ => {}
            }
        }
    }
    assert!(jumpers > 100 && cores > 200 && wired > 1000, "調べた接続が少なすぎる: {jumpers} {cores} {wired}");
}

/// The wire list stays the same when all internal ids change, when the drawing is saved and opened again, and when an unrelated part is added or moved.
/// 内部のidがすべて変わっても、図面を保存して開き直しても、関係のない部品を足したり動かしたりしても、電線リストは変わらない。
#[test]
fn the_wire_list_of_random_drawings_is_stable() {
    for case in 0..150 {
        let p = random_drawing(case);
        let rows = crate::reports::wire_list_rows(&p);
        assert_eq!(crate::reports::wire_list_rows(&random_drawing(case)), rows, "case {case}: ids");
        let text = serde_json::to_string(&p).unwrap();
        assert_eq!(crate::reports::wire_list_rows(&serde_json::from_str(&text).unwrap()), rows, "case {case}: reopened");
        for x in [300.0, 5.0] {
            let mut moved = p.clone();
            insert(&mut moved.sheets[0], r("A0", x + 7.5, 5.0));
            assert_eq!(crate::reports::wire_list_rows(&moved), rows, "case {case}: unrelated part");
        }
    }
}

/// 渡りのある端子台を左右に`order`の順で並べた図。呼ぶたびに内部のidは変わる。
fn jumpered_strips() -> Project {
    let strips = (1..=12).map(|i| {
        let mut tb = symbol("terminal_block_2p", &format!("TB{i}"), 20.0 + 15.0 * i as f64, 50.0);
        tb.attrs.insert("jumpers".into(), "1-2".into());
        Entity::Symbol(tb)
    });
    project(vec![strips.collect()])
}

/// The rows of the connection list come in the same order whatever the internal ids are, also for jumpers.
/// 接続の一覧の行の順は、渡りを含めて、内部のidに左右されない。
#[test]
fn the_connection_list_order_does_not_depend_on_ids() {
    let rows = |p: &Project| {
        let list = crate::connection_data::listing(p).connections;
        list.into_iter().map(|c| format!("{}>{} {}", c.from, c.to, c.conductor)).collect::<Vec<_>>()
    };
    let expected = rows(&jumpered_strips());
    assert_eq!(expected.first().map(String::as_str), Some("TB1:1>TB1:2 jumper"));
    for _ in 0..3 {
        assert_eq!(rows(&jumpered_strips()), expected);
    }
    for case in 0..200 {
        assert_eq!(rows(&random_drawing(case)), rows(&random_drawing(case)), "case {case}");
    }
}

/// Jumper connections come in the order of their terminals in the table, whatever the internal ids are.
/// 渡りの接続は、内部のidに関係なく、表の端子の順に並ぶ。
#[test]
fn jumpers_follow_the_order_of_their_terminals() {
    for _ in 0..3 {
        let t = connection_table(&jumpered_strips());
        let ends: Vec<[usize; 2]> = t.connections.iter().map(|c| c.ends).collect();
        let mut sorted = ends.clone();
        sorted.sort();
        assert_eq!(ends, sorted);
    }
}

/// Saved data whose connection is gone is listed in the natural order of its terminals (R2 before R10).
/// 接続がなくなった保存データは、端子の番号の順に並べて一覧にする (R2はR10より前)。
#[test]
fn orphaned_data_is_listed_in_the_natural_order_of_its_terminals() {
    use crate::connection_data::{end_ref, listing, ConnectionData, ConnectionDataEntry, ConnectionKey};
    let entities: Vec<Entity> = (1..=12).map(|i| r(&format!("R{i}"), 20.0 * i as f64, 50.0)).collect();
    let ids: Vec<EntityId> = entities.iter().map(Entity::id).collect();
    let mut p = project(vec![entities]);
    p.connection_data = ids
        .iter()
        .map(|&id| ConnectionDataEntry {
            key: ConnectionKey { a: end_ref(id, "1", None, None), b: end_ref(id, "2", None, None) },
            data: ConnectionData { length_m: Some(1.0), ..Default::default() },
        })
        .collect();
    crate::connection_data::normalize(&mut p);
    let from: Vec<String> = listing(&p).orphans.into_iter().map(|o| o.from).collect();
    assert_eq!(from, (1..=12).map(|i| format!("R{i}:1")).collect::<Vec<_>>());
}

/// Saved data whose terminals print the same (blank or repeated reference designators) is listed by sheet and position, whatever the internal ids are.
/// 端子の表記が同じ (参照記号が空か重複の) 保存データは、内部のidに関係なく、シートと位置の順に並べる。
#[test]
fn orphaned_data_with_equal_names_is_listed_by_position() {
    use crate::connection_data::{end_ref, listing, ConnectionData, ConnectionDataEntry, ConnectionKey};
    for reference in ["", "R1"] {
        let entities: Vec<Entity> = (1..=12).map(|i| r(reference, 20.0 * i as f64, 50.0)).collect();
        let ids: Vec<EntityId> = entities.iter().map(Entity::id).collect();
        let mut p = project(vec![entities]);
        p.connection_data = ids
            .iter()
            .enumerate()
            .map(|(i, &id)| ConnectionDataEntry {
                key: ConnectionKey { a: end_ref(id, "1", None, None), b: end_ref(id, "2", None, None) },
                data: ConnectionData { length_m: Some(i as f64 + 1.0), ..Default::default() },
            })
            .collect();
        crate::connection_data::normalize(&mut p);
        let lengths: Vec<f64> = listing(&p).orphans.into_iter().filter_map(|o| o.data.length_m).collect();
        assert_eq!(lengths, (1..=12).map(f64::from).collect::<Vec<_>>(), "{reference:?}");
    }
}

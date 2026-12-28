//! [`crate::project_sim`] のテスト: プロジェクト全体の直流の計算と、接点の状態。

use std::collections::BTreeMap;

use uuid::Uuid;

use crate::cable::test_support::{insert, wire};
use crate::geometry::Point;
use crate::model::*;
use crate::project_sim::{options_for_project_case, simulate_project_with};
use crate::sim::{SimError, SimOpResult, SimOptions};
use crate::symbol::sheet_symbol_defs;
use crate::EntityId;

/// 空のシートを `count` 枚持つプロジェクト。
fn project(count: usize) -> Project {
    let mut p = Project::new("t");
    p.sheets = (1..=count).map(|i| Sheet::new(&i.to_string(), PaperSize::A3, Orientation::Landscape)).collect();
    p
}

fn label(sheet: &mut Sheet, name: &str, at: Point) {
    let l = NetLabel { id: Uuid::new_v4(), at, name: name.into(), rotation: 0, attrs: Default::default() };
    insert(sheet, Entity::NetLabel(l));
}

/// シート `index` に部品を置き、ピンにネットラベルを付ける。
fn part(p: &mut Project, index: usize, symbol_id: &str, reference: &str, value: &str, attrs: &[(&str, &str)], nets: &[(&str, &str)]) -> EntityId {
    let sheet = &mut p.sheets[index];
    let x = 50.0 + 40.0 * sheet.entities.len() as f64;
    let s = SymbolInstance {
        device: None,
        function: None,
        id: Uuid::new_v4(),
        symbol_id: symbol_id.into(),
        at: Point::new(x, 100.0),
        rotation: 0,
        mirror: false,
        reference: reference.into(),
        value: value.into(),
        attrs: attrs.iter().map(|(k, v)| ((*k).into(), (*v).into())).collect::<BTreeMap<_, _>>(),
    };
    let id = insert(sheet, Entity::Symbol(s.clone()));
    let defs = sheet_symbol_defs(sheet);
    let def = defs.iter().find(|d| d.id == symbol_id).expect("同梱シンボル");
    let pins = crate::netlist::pin_positions(&s, def);
    for (no, net) in nets {
        let at = pins.iter().find(|(n, _)| n == no).unwrap_or_else(|| panic!("{symbol_id} のピン{no}")).1;
        label(sheet, net, at);
    }
    id
}

fn battery(p: &mut Project, index: usize, reference: &str, value: &str, plus: &str, minus: &str) -> EntityId {
    part(p, index, "battery", reference, value, &[], &[("1", plus), ("2", minus)])
}

fn lamp(p: &mut Project, index: usize, reference: &str, from: &str, to: &str) -> EntityId {
    part(p, index, "lamp", reference, "", &[("current_a", "1")], &[("1", from), ("2", to)])
}

fn coil(p: &mut Project, index: usize, attrs: &[(&str, &str)], from: &str, to: &str) -> EntityId {
    part(p, index, "relay_coil", "K1", "DC24V", attrs, &[("A1", from), ("A2", to)])
}

/// 長さのある電線を、2つのネットラベルの間に引く。
fn long_wire(p: &mut Project, index: usize, from: &str, to: &str, length_m: f64) -> EntityId {
    let sheet = &mut p.sheets[index];
    let y = 200.0 + 10.0 * sheet.entities.len() as f64;
    let mut w = wire(&[(50.0, y), (90.0, y)]);
    (w.sq, w.length_m) = (0.75, Some(length_m));
    label(sheet, from, Point::new(50.0, y));
    label(sheet, to, Point::new(90.0, y));
    insert(sheet, Entity::Wire(w))
}

fn solve(p: &Project, view: Option<usize>, opts: &SimOptions) -> Option<Result<SimOpResult, SimError>> {
    let Some(exe) = crate::ngspice::find_ngspice() else {
        eprintln!("ngspice未検出のためスキップ");
        return None;
    };
    Some(simulate_project_with(&exe, p, view.map(|i| p.sheets[i].id), opts))
}

fn ok(p: &Project, view: Option<usize>) -> Option<SimOpResult> {
    solve(p, view, &SimOptions::default()).map(|r| r.unwrap())
}

fn amps(r: &SimOpResult, reference: &str) -> f64 {
    r.components.iter().find(|c| c.reference == reference).and_then(|c| c.amps).unwrap_or(f64::NAN)
}

fn references(r: &SimOpResult) -> Vec<&str> {
    r.devices.iter().map(|d| d.reference.as_str()).collect()
}

fn unstable(r: &SimOpResult) -> bool {
    r.findings.iter().any(|f| f.code == "sim.contacts_unstable")
}

/// A lamp on the second sheet is fed by the battery on the first one through the net labels.
/// 2枚目のシートのランプは、ネットラベルを通じて1枚目の電池から給電されます。
#[test]
fn a_label_carries_the_supply_to_another_sheet() {
    let mut p = project(2);
    battery(&mut p, 0, "BT1", "DC24V", "P", "N");
    lamp(&mut p, 1, "L1", "P", "N");
    let Some(r) = ok(&p, None) else { return };
    assert!((amps(&r, "L1") - 1.0).abs() < 0.01, "{:?}", r.components);
}

/// Jumpers and cable cores conduct on a sheet that has no source of its own.
/// 自分の電源が無いシートでも、端子台の渡りとケーブルの芯を通じて電流が流れます。
#[test]
fn a_jumper_and_a_cable_core_conduct_on_another_sheet() {
    use crate::cable::test_support::{core, pin_end, run_cable};
    let mut p = project(2);
    battery(&mut p, 0, "BT1", "DC24V", "P", "N");
    part(&mut p, 1, "terminal_block_3p", "TB1", "", &[("jumpers", "1-2")], &[("1", "P")]);
    let a = part(&mut p, 1, "terminal_block_3p", "TB2", "", &[], &[]);
    let tb1 = p.sheets[1].entities.values().find_map(|e| match e {
        Entity::Symbol(s) if s.reference == "TB1" => Some(s.id),
        _ => None,
    });
    let b = part(&mut p, 1, "terminal_block_3p", "TB3", "", &[], &[("1", "L")]);
    lamp(&mut p, 1, "L1", "L", "N");
    insert(&mut p.sheets[1], run_cable("W1", 0.75, vec![core("1", "red", pin_end(tb1.unwrap(), "2"), pin_end(a, "1"))]));
    insert(&mut p.sheets[1], run_cable("W2", 0.75, vec![core("1", "red", pin_end(a, "1"), pin_end(b, "1"))]));
    let Some(r) = ok(&p, None) else { return };
    assert!((amps(&r, "L1") - 1.0).abs() < 0.01, "{:?}", r.components);
}

/// Asking for one sheet returns only that sheet's parts and nets, taken from the calculation of the whole project.
/// シートを指定すると、プロジェクト全体の計算結果から、そのシートの部品とネットだけを返します。
#[test]
fn a_sheet_filters_the_project_result() {
    let mut p = project(2);
    battery(&mut p, 0, "BT1", "DC24V", "P", "N");
    lamp(&mut p, 0, "L1", "P", "N");
    lamp(&mut p, 1, "L2", "P", "N");
    long_wire(&mut p, 1, "P", "Q", 1.0);
    let (Some(all), Some(second)) = (ok(&p, None), ok(&p, Some(1))) else { return };
    assert_eq!(references(&all), ["BT1", "L1", "L2"]);
    assert_eq!(references(&second), ["L2"]);
    assert!((second.voltage - 24.0).abs() < 1e-9);
    assert!(second.loads.iter().all(|l| p.sheets[1].entities.contains_key(&l.entity_id)));
    assert_eq!(second.nets.iter().map(|n| n.name.as_str()).collect::<Vec<_>>(), ["P"]);
}

/// Two DC systems that share no conductor are each calculated from their own source.
/// 導体を共有しない2つの直流の回路は、それぞれの電源の電圧で計算します。
#[test]
fn two_isolated_systems_keep_their_own_voltages() {
    let mut p = project(2);
    battery(&mut p, 0, "BT1", "DC24V", "P", "N");
    let first = lamp(&mut p, 0, "L1", "P", "N");
    battery(&mut p, 1, "BT2", "DC5V", "Q", "M");
    let second = lamp(&mut p, 1, "L2", "Q", "M");
    let (Some(all), Some(view)) = (ok(&p, None), ok(&p, Some(1))) else { return };
    let volts = |id| all.loads.iter().find(|l| l.entity_id == id).unwrap().volts.iter().map(|v| v.unwrap()).collect::<Vec<_>>();
    for (id, expected) in [(first, 24.0), (second, 5.0)] {
        let v = volts(id);
        assert!((v[0] - expected).abs() < 0.01 && v[1].abs() < 0.01, "{v:?}");
    }
    assert!((view.voltage - 5.0).abs() < 1e-9, "{}", view.voltage);
}

/// A coil on one sheet operates its contact on another sheet.
/// あるシートのコイルは、別のシートにある接点を動かします。
#[test]
fn a_coil_operates_its_contact_on_another_sheet() {
    let mut p = project(2);
    battery(&mut p, 0, "BT1", "DC24V", "P", "N");
    coil(&mut p, 0, &[("current_a", "0.04")], "P", "N");
    part(&mut p, 1, "relay_contact_no", "K1", "", &[], &[("1", "P"), ("2", "L")]);
    lamp(&mut p, 1, "L1", "L", "N");
    let Some(r) = ok(&p, Some(1)) else { return };
    assert!((amps(&r, "L1") - 1.0).abs() < 0.01, "{:?}", r.components);
    assert_eq!(r.auto_operated, ["K1"]);
}

/// A coil cut by its own break contact on another sheet has no stable state, and every sheet view says so.
/// 別のシートにある自分のb接点で切れるコイルは状態が定まらず、どのシートの結果にもそのことを示します。
#[test]
fn a_self_interrupting_relay_is_reported_on_every_view() {
    let mut p = project(3);
    battery(&mut p, 0, "BT1", "DC24V", "P", "N");
    coil(&mut p, 1, &[("current_a", "0.04")], "A", "N");
    part(&mut p, 2, "relay_contact_nc", "K1", "", &[], &[("1", "P"), ("2", "A")]);
    lamp(&mut p, 0, "L1", "P", "N");
    for view in [None, Some(0)] {
        let Some(r) = ok(&p, view) else { return };
        assert!(unstable(&r), "{view:?} {:?}", r.findings);
    }
}

/// 自分のb接点と、抵抗の大きい電線が並列になったコイル。動作すると電圧が約半分になる。
fn economizer(attrs: &[(&str, &str)]) -> Project {
    let mut p = project(1);
    battery(&mut p, 0, "BT1", "DC24V", "P", "N");
    let mut all = vec![("current_a", "1")];
    all.extend(attrs);
    coil(&mut p, 0, &all, "A", "N");
    part(&mut p, 0, "relay_contact_nc", "K1", "", &[], &[("1", "P"), ("2", "A")]);
    long_wire(&mut p, 0, "P", "A", 514.0);
    p
}

/// An operated coil stays operated while its voltage is above the drop-out ratio (10 % by default), even below pick-up.
/// 動作したコイルは、電圧が動作電圧を下回っても、復帰電圧 (既定は10%) を超える間は動作したままです。
#[test]
fn an_operated_coil_holds_above_the_drop_out_voltage() {
    let Some(r) = ok(&economizer(&[]), None) else { return };
    assert!(!unstable(&r), "{:?}", r.findings);
    assert_eq!(r.auto_operated, ["K1"]);
}

/// A coil whose entered drop-out ratio is above the holding voltage releases again.
/// 入力した復帰電圧より低い電圧になったコイルは、復帰します。
#[test]
fn a_coil_releases_below_its_entered_drop_out_voltage() {
    let Some(r) = ok(&economizer(&[("dropout_ratio", "60%")]), None) else { return };
    assert!(unstable(&r), "{:?}", r.findings);
}

/// A sheet whose circuit reaches no source is an error for that sheet, not a result of 0 V.
/// どの電源にもつながらないシートは、0Vの結果ではなくエラーになります。
#[test]
fn a_sheet_with_no_path_to_a_source_is_an_error() {
    let mut p = project(2);
    battery(&mut p, 0, "BT1", "DC24V", "P", "N");
    lamp(&mut p, 0, "L1", "P", "N");
    lamp(&mut p, 1, "L2", "X", "Y");
    let Some(r) = solve(&p, Some(1), &SimOptions::default()) else { return };
    let message = r.unwrap_err().to_string();
    assert!(message.contains("どの電源にもつながっていません"), "{message}");
}

/// A sheet fed only through a contact that is open in the drawing is calculated, and its lamp is off.
/// 図面で開いている接点の先にあるシートは、エラーにせず、ランプに電流が流れない結果を返します。
#[test]
fn a_sheet_behind_an_open_contact_is_still_calculated() {
    let mut p = project(2);
    battery(&mut p, 0, "BT1", "DC24V", "P", "N");
    part(&mut p, 0, "switch_spst", "SW1", "", &[], &[("1", "P"), ("2", "S")]);
    lamp(&mut p, 1, "L1", "S", "T");
    part(&mut p, 0, "switch_spst", "SW2", "", &[], &[("1", "T"), ("2", "N")]);
    let Some(r) = ok(&p, Some(1)) else { return };
    assert!(amps(&r, "L1") < 1e-3, "{:?}", r.components);
}

/// A project without any source says so instead of naming one sheet.
/// プロジェクトに電源が無いときは、そのことを伝えます。
#[test]
fn a_project_without_a_source_is_an_error() {
    let mut p = project(1);
    lamp(&mut p, 0, "L1", "P", "N");
    let Some(r) = solve(&p, None, &SimOptions::default()) else { return };
    assert!(r.unwrap_err().to_string().contains("プロジェクトに電源がありません"));
}

/// An AC supply on another sheet does not stop the DC calculation, and its sheet shows the calculation by formula.
/// 別のシートに交流の電源があっても直流の計算は止まらず、そのシートには式の計算の結果を表示します。
#[test]
fn an_ac_supply_elsewhere_does_not_stop_the_dc_calculation() {
    let mut p = project(2);
    battery(&mut p, 0, "BT1", "DC24V", "P", "N");
    lamp(&mut p, 0, "L1", "P", "N");
    let ac = battery(&mut p, 1, "BT2", "AC100V", "U", "V");
    let (Some(all), Some(first)) = (ok(&p, None), ok(&p, Some(0))) else { return };
    assert!(all.ac.as_ref().is_some_and(|a| a.with_dc), "{:?}", all.ac);
    assert!((amps(&first, "L1") - 1.0).abs() < 0.01);
    assert!(first.warnings.iter().all(|w| !w.contains("BT2")), "{:?}", first.warnings);
    let Some(second) = ok(&p, Some(1)) else { return };
    assert!(second.components.iter().all(|c| c.entity_id == ac), "{:?}", second.components);
    assert!(second.assumptions.iter().any(|a| a.contains("交流")), "{:?}", second.assumptions);
}

/// A study case that operates a switch on one sheet applies when another sheet is shown.
/// 計算ケースで別のシートのスイッチを操作した状態は、表示するシートの結果にも反映します。
#[test]
fn case_conditions_apply_across_sheets() {
    let mut p = project(2);
    battery(&mut p, 0, "BT1", "DC24V", "P", "N");
    part(&mut p, 0, "switch_spst", "SW1", "", &[], &[("1", "P"), ("2", "S")]);
    lamp(&mut p, 1, "L1", "S", "N");
    let case = SimCase {
        id: Uuid::new_v4(),
        name: "c".into(),
        open_switches: vec![],
        overrides: Default::default(),
        faults: vec![],
        operated: vec!["SW1".into()],
    };
    p.sim_cases.push(case.clone());
    let opts = options_for_project_case(&p, Some(case.id), SimOptions::default()).unwrap();
    let Some(r) = solve(&p, Some(1), &opts) else { return };
    let r = r.unwrap();
    assert!((amps(&r, "L1") - 1.0).abs() < 0.01, "{:?}", r.components);
}

/// The voltage drop of wires on three sheets is added up from the source to the load: each wire is within the limit, together they are over it.
/// 3枚のシートの電線の電圧降下は、電源から負荷まで合計します。1本ずつは限度内でも、合計が超えれば指摘します。
#[test]
fn voltage_drop_adds_up_across_sheets() {
    let mut p = project(3);
    battery(&mut p, 0, "BT1", "DC24V", "P", "N");
    long_wire(&mut p, 0, "P", "Q", 21.4);
    long_wire(&mut p, 1, "Q", "R", 21.4);
    long_wire(&mut p, 2, "R", "S", 21.4);
    let l = lamp(&mut p, 2, "L1", "S", "N");
    if crate::ngspice::find_ngspice().is_none() {
        return;
    }
    let found: Vec<_> = crate::verify::verify_project(&p).into_iter().filter(|d| d.code == "elec.voltage_drop").collect();
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].entity_ids.first(), Some(&l));
}

/// Lamps on a sheet that no source reaches do not stop the calculation of the other sheets, and the project result says they are not calculated instead of showing 0 V as a result.
/// どの電源にもつながらないシートがあっても、ほかのシートは計算します。そのシートのランプは0Vの結果にせず、計算していないと知らせます。
#[test]
fn an_unfed_sheet_is_reported_in_the_project_result() {
    let mut p = project(2);
    battery(&mut p, 0, "BT1", "DC24V", "P", "N");
    lamp(&mut p, 0, "L1", "P", "N");
    let unfed = lamp(&mut p, 1, "L2", "X", "Y");
    part(&mut p, 1, "lamp", "L3", "", &[], &[("1", "X"), ("2", "Y")]);
    long_wire(&mut p, 1, "S", "T", 1.0);
    let Some(r) = ok(&p, None) else { return };
    assert!((amps(&r, "L1") - 1.0).abs() < 0.01);
    let device = r.devices.iter().find(|d| d.entity_id == unfed).unwrap();
    assert_eq!((device.volts, device.unjudged), (None, Some(crate::sim::Unjudged::NotInCircuit)));
    let found = r.findings.iter().find(|f| f.code == "sim.not_judged").expect("知らせる");
    assert!(found.message.contains("L2") && found.message.contains("L3"), "{}", found.message);
}

/// A lamp whose supply label is mistyped is reported even when its other end is on the common 0 V.
/// 電源側のラベルを間違えたランプは、もう片方が共通の0Vにつながっていても、計算していないと知らせます。
#[test]
fn a_lamp_connected_only_to_the_common_zero_volts_is_not_judged() {
    let mut p = project(2);
    battery(&mut p, 0, "BT1", "DC24V", "P", "N");
    lamp(&mut p, 0, "L1", "P", "N");
    part(&mut p, 0, "lamp", "L3", "", &[], &[("1", "P"), ("2", "N")]);
    let lost = lamp(&mut p, 1, "L2", "P2", "N");
    let Some(r) = ok(&p, None) else { return };
    assert!(r.findings.iter().any(|f| f.code == "sim.not_judged" && f.entity_ids == [lost]), "{:?}", r.findings);
    let Some(view) = solve(&p, Some(1), &SimOptions::default()) else { return };
    assert!(view.unwrap_err().to_string().contains("どの電源にもつながっていません"));
}

/// A sheet that holds only the return side of a lamp on another sheet is part of the circuit.
/// 別のシートのランプの0V側だけがあるシートも、回路の一部として計算します。
#[test]
fn a_sheet_on_the_return_side_of_a_load_is_fed() {
    let mut p = project(2);
    battery(&mut p, 0, "BT1", "DC24V", "P", "N");
    lamp(&mut p, 0, "L1", "P", "X");
    let second = lamp(&mut p, 1, "L2", "X", "N");
    let Some(r) = ok(&p, Some(1)) else { return };
    assert!(r.devices.iter().any(|d| d.entity_id == second && d.volts.is_some()), "{:?}", r.devices);
}

/// A replaced value applies when the program checks whether a sheet behind an open contact has a source.
/// 開いている接点の先のシートに電源があるかを調べるときも、置き換えた値を使います。
#[test]
fn a_replaced_supply_value_reaches_a_sheet_behind_an_open_contact() {
    let mut p = project(2);
    battery(&mut p, 0, "BT1", "unknown", "P", "N");
    part(&mut p, 0, "switch_spst", "SW1", "", &[], &[("1", "P"), ("2", "S")]);
    lamp(&mut p, 1, "L1", "S", "N");
    let voltage = BTreeMap::from([("voltage".to_string(), "24".to_string())]);
    let opts = SimOptions { overrides: BTreeMap::from([("BT1".to_string(), voltage)]), ..Default::default() };
    let Some(r) = solve(&p, Some(1), &opts) else { return };
    assert!((r.unwrap().voltage - 24.0).abs() < 1e-9);
}

/// A coil on an AC supply does not operate its relay, and the message says that the contacts stay as drawn.
/// 交流の電源につながるコイルは接点を動作させず、接点は図面の状態で計算したことを知らせます。
#[test]
fn parts_on_an_ac_supply_are_named_as_not_calculated() {
    for supply in ["battery", "ac_source"] {
        let mut p = project(2);
        battery(&mut p, 0, "BT1", "DC24V", "P", "N");
        part(&mut p, 0, "relay_contact_no", "K1", "", &[], &[("1", "P"), ("2", "L")]);
        lamp(&mut p, 0, "L1", "L", "N");
        let ac = part(&mut p, 1, supply, "G1", "AC100V", &[], &[("1", "U"), ("2", "V")]);
        let k1 = part(&mut p, 1, "relay_coil", "K1", "AC100V", &[("current_a", "0.04")], &[("A1", "U"), ("A2", "V")]);
        let Some(r) = ok(&p, None) else { return };
        let named = r.findings.iter().filter(|f| f.code == "sim.not_judged").collect::<Vec<_>>();
        let coil = named.iter().find(|f| f.entity_ids == [k1]).expect("コイル");
        assert!(coil.message.contains("交流") && coil.message.contains("図面の状態"), "{}", coil.message);
        // 電池は電源として部品の一覧に載る。交流電源のシンボルは定格を持たないので、もともと載らない
        assert_eq!(r.devices.iter().any(|d| d.entity_id == ac), supply == "battery");
        let Some(view) = ok(&p, Some(1)) else { return };
        assert!(view.findings.iter().any(|f| f.entity_ids == [k1]), "{supply}: {:?}", view.findings);
    }
}

/// シンボル `u_psu` (変換器) の定義を足して計算する。
fn solve_with_psu(p: &Project, view: Option<usize>) -> Option<Result<SimOpResult, SimError>> {
    let exe = crate::ngspice::find_ngspice()?;
    let defs = |sheet: &Sheet| {
        let mut defs = sheet_symbol_defs(sheet);
        defs.push(crate::sim::tests::role_def(
            "u_psu",
            crate::symbol::SimRole::Converter,
            &[("i+", 0.0, 0.0), ("i-", 0.0, 10.0), ("o+", 20.0, 0.0), ("o-", 20.0, 10.0)],
            &["i+", "i-", "o+", "o-"],
        ));
        defs
    };
    Some(crate::project_sim::simulate_with_defs(&exe, p, view.map(|i| p.sheets[i].id), &SimOptions::default(), &defs))
}

/// シート `index` に変換器を置く。入力の下限の電圧がある。
fn psu(p: &mut Project, index: usize, reference: &str, nets: [&str; 4]) {
    let sheet = &mut p.sheets[index];
    let at = Point::new(400.0, 100.0 + 50.0 * sheet.entities.len() as f64);
    let s = SymbolInstance {
        device: None,
        function: None,
        id: Uuid::new_v4(),
        symbol_id: "u_psu".into(),
        at,
        rotation: 0,
        mirror: false,
        reference: reference.into(),
        value: String::new(),
        attrs: [("v_out", "24"), ("v_in_min", "85")].map(|(k, v)| (k.into(), v.into())).into(),
    };
    insert(sheet, Entity::Symbol(s));
    for (net, (dx, dy)) in nets.into_iter().zip([(0.0, 0.0), (0.0, 10.0), (20.0, 0.0), (20.0, 10.0)]) {
        label(sheet, net, Point::new(at.x + dx, at.y + dy));
    }
}

/// A power supply with an input voltage limit keeps its DC output when a closed path connects it to an AC supply, because the AC side is not calculated.
/// 入力の下限の電圧がある電源装置は、閉じた回路で交流の電源につながっていれば、交流側を計算しなくても直流の出力を保ちます。
#[test]
fn a_power_supply_fed_by_ac_keeps_its_output() {
    let mut p = project(2);
    part(&mut p, 0, "ac_source", "G1", "AC100V", &[], &[("1", "U"), ("2", "V")]);
    psu(&mut p, 0, "PS1", ["U", "V", "P", "N"]);
    lamp(&mut p, 1, "L1", "P", "N");
    for view in [None, Some(0), Some(1)] {
        let Some(r) = solve_with_psu(&p, view) else { return };
        let r = r.unwrap();
        if view != Some(0) {
            assert!((amps(&r, "L1") - 1.0).abs() < 0.01, "{view:?} {:?}", r.components);
        }
    }
}

/// A power supply whose input reaches no source gives 0 V, and the result says why.
/// 入力がどの電源にもつながらない電源装置は出力を0Vとして計算し、その理由を知らせます。
#[test]
fn a_power_supply_without_an_input_supply_is_named() {
    let mut p = project(1);
    psu(&mut p, 0, "PS1", ["U", "V", "P", "N"]);
    lamp(&mut p, 0, "L1", "P", "N");
    let Some(r) = solve_with_psu(&p, None) else { return };
    let r = r.unwrap();
    assert!(r.findings.iter().any(|f| f.code == "sim.not_judged" && f.message.contains("PS1")), "{:?}", r.findings);
}

/// A coil without a rated voltage is compared with the supply of its own circuit, even when that circuit is in series with another part.
/// 定格電圧の無いコイルは、ほかの部品と直列でも、自分の回路の電源の電圧と比べます。
#[test]
fn an_unrated_coil_uses_the_supply_of_its_own_system() {
    for first in [0, 1] {
        let mut p = project(2);
        battery(&mut p, 1 - first, "BT1", "DC48V", "P", "N");
        battery(&mut p, first, "BT2", "DC12V", "Q", "M");
        long_wire(&mut p, first, "Q", "A", 1.0);
        part(&mut p, first, "relay_coil", "K1", "", &[("current_a", "0.04")], &[("A1", "A"), ("A2", "B")]);
        // 0V側に直列に入る、電流の大きい負荷
        part(&mut p, first, "lamp", "L1", "", &[("current_a", "1")], &[("1", "B"), ("2", "M")]);
        let Some(r) = ok(&p, None) else { return };
        assert_eq!(r.auto_operated, ["K1"], "{first} {:?}", r.warnings);
    }
}

/// Relays that lock each other out are reported as unsettled, whichever sheet comes first.
/// 互いにb接点で止め合うリレーは、シートの順番によらず、状態が定まらないと知らせます。
#[test]
fn an_interlock_does_not_depend_on_the_sheet_order() {
    let mut p = project(3);
    battery(&mut p, 0, "BT1", "DC24V", "P", "N");
    for (sheet, own, other) in [(1, "K1", "K2"), (2, "K2", "K1")] {
        let node = format!("A{own}");
        part(&mut p, sheet, "relay_contact_nc", other, "", &[], &[("1", "P"), ("2", &node)]);
        part(&mut p, sheet, "relay_coil", own, "DC24V", &[("current_a", "0.04")], &[("A1", &node), ("A2", "N")]);
    }
    let Some(forward) = ok(&p, None) else { return };
    p.sheets.reverse();
    let Some(backward) = ok(&p, None) else { return };
    assert!(unstable(&forward) && unstable(&backward));
    assert_eq!(forward.operated, backward.operated);
}

/// A chain of relays spread over the sheets settles however long it is, and a contact forced open stops the chain there.
/// シートにまたがるリレーの連鎖は、長くても最後まで動作します。開路に指定した接点があれば、そこで止まります。
#[test]
fn a_long_relay_chain_settles_and_stops_at_a_forced_open_contact() {
    const RELAYS: usize = 30;
    let mut p = project(3);
    battery(&mut p, 0, "BT1", "DC24V", "P", "N");
    for i in 0..RELAYS {
        let (own, node) = (format!("K{i}"), format!("A{i}"));
        let sheet = (i * 7) % 3;
        if i > 0 {
            part(&mut p, sheet, "relay_contact_no", &format!("K{}", i - 1), "", &[], &[("1", "P"), ("2", &node)]);
        }
        let from = if i == 0 { "P" } else { node.as_str() };
        part(&mut p, sheet, "relay_coil", &own, "DC24V", &[("current_a", "0.04")], &[("A1", from), ("A2", "N")]);
    }
    let Some(r) = ok(&p, None) else { return };
    assert!(!unstable(&r));
    assert_eq!(r.auto_operated.len(), RELAYS);
    let opts = SimOptions { open_switches: vec!["K9".into()], ..Default::default() };
    let r = solve(&p, None, &opts).unwrap().unwrap();
    assert_eq!(r.auto_operated.len(), 10, "{:?}", r.auto_operated);
}

/// Nets with the same automatic name on two sheets are not joined; shorting that name says which sheet was shorted, and the name shown in the result selects the other one.
/// 2枚のシートで自動の名前が同じネットは、つながりません。その名前を短絡に指定すると、どのシートを短絡したかを知らせます。結果に表示する名前で、もう一方を指定できます。
#[test]
fn a_repeated_net_name_is_not_joined_and_a_short_names_its_sheet() {
    let mut p = project(2);
    battery(&mut p, 0, "BT1", "DC24V", "P", "N");
    for i in 0..2 {
        let from = part(&mut p, i, "fuse", &format!("F{i}"), "5A", &[], &[("1", "P")]);
        let to = lamp_at_right_of(&mut p, i, from, &format!("L{i}"));
        assert!(p.sheets[i].entities.contains_key(&to));
    }
    let Some(all) = ok(&p, None) else { return };
    let repeated: Vec<&str> = all.nets.iter().map(|n| n.name.as_str()).filter(|n| n.contains(" (")).collect();
    assert_eq!(repeated.len(), 2, "{:?}", all.nets);
    let short = |name: &str| solve(&p, None, &SimOptions { shorts: vec![name.into()], ..Default::default() }).unwrap().unwrap();
    let plain = repeated[0].split(" (").next().unwrap();
    let r = short(plain);
    assert!(r.warnings.iter().any(|w| w.contains(plain) && w.contains("シート「1」")), "{:?}", r.warnings);
    let second = repeated.iter().find(|n| n.ends_with("(2)")).unwrap();
    let r = short(second);
    assert!(amps(&r, "F1") > 100.0 && amps(&r, "F0") < 2.0, "{:?}", r.components);
}

/// `from` のピン2から、ラベルの無い電線でランプへつなぐ。
fn lamp_at_right_of(p: &mut Project, index: usize, from: EntityId, reference: &str) -> EntityId {
    let pin = |p: &Project, id: EntityId, no: &str| {
        let sheet = &p.sheets[index];
        let Some(Entity::Symbol(s)) = sheet.entities.get(&id) else { panic!("部品") };
        let defs = sheet_symbol_defs(sheet);
        let def = defs.iter().find(|d| d.id == s.symbol_id).unwrap();
        crate::netlist::pin_positions(s, def).into_iter().find(|(n, _)| n == no).unwrap().1
    };
    let id = part(p, index, "lamp", reference, "", &[("current_a", "1")], &[("2", "N")]);
    let (a, b) = (pin(p, from, "2"), pin(p, id, "1"));
    let w = wire(&[(a.x, a.y), (a.x, 60.0), (b.x, 60.0), (b.x, b.y)]);
    insert(&mut p.sheets[index], Entity::Wire(w));
    id
}

/// An open contact without a reference is still named by its symbol when one sheet is shown.
/// 参照記号の無い開いた接点も、シートを指定した結果の注意に、シンボルの名前で示します。
#[test]
fn an_unnamed_open_contact_is_listed_on_its_sheet() {
    let mut p = project(1);
    battery(&mut p, 0, "BT1", "DC24V", "P", "N");
    part(&mut p, 0, "switch_spst", "", "", &[], &[("1", "P"), ("2", "S")]);
    lamp(&mut p, 0, "L1", "S", "N");
    let Some(r) = ok(&p, Some(0)) else { return };
    assert!(r.warnings.iter().any(|w| w.contains("switch_spst")), "{:?}", r.warnings);
}

/// Labels without a name do not join the points they are placed on.
/// 名前の無いネットラベルは、置いた点どうしをつなぎません。
#[test]
fn labels_without_a_name_do_not_connect_sheets() {
    let mut p = project(2);
    battery(&mut p, 0, "BT1", "DC24V", "P", "N");
    part(&mut p, 0, "switch_spst", "SW1", "", &[("sim_state", "operated")], &[("1", "P"), ("2", " ")]);
    lamp(&mut p, 1, "L1", " ", "N");
    let Some(r) = ok(&p, None) else { return };
    let l1 = r.components.iter().find(|c| c.reference == "L1").expect("L1");
    assert_eq!(l1.amps, None, "{l1:?}");
}

/// Parts that touch no source do not stop the calculation even when no load has a current.
/// 電流の分かる負荷が1つも無くても、どこにもつながらない部品のせいで計算が失敗することはありません。
#[test]
fn floating_parts_without_currents_do_not_stop_the_calculation() {
    let mut p = project(2);
    battery(&mut p, 0, "BT1", "DC24V", "P", "N");
    part(&mut p, 0, "lamp", "L1", "", &[], &[("1", "P"), ("2", "N")]);
    part(&mut p, 1, "lamp", "L2", "", &[], &[("1", "X"), ("2", "Y")]);
    long_wire(&mut p, 1, "S", "T", 1.0);
    let Some(r) = ok(&p, None) else { return };
    let l1 = r.devices.iter().find(|d| d.reference == "L1").unwrap();
    assert!((l1.volts.unwrap() - 24.0).abs() < 0.01);
}

fn net<'a>(r: &'a SimOpResult, name: &str) -> &'a crate::sim::NetVoltage {
    r.nets.iter().find(|n| n.name == name).unwrap_or_else(|| panic!("{name}: {:?}", r.nets))
}

fn load(r: &SimOpResult, id: EntityId) -> &crate::sim::EntityLoad {
    r.loads.iter().find(|l| l.entity_id == id).expect("負荷")
}

/// 給電される回路 P-N と、電源につながらない回路 U-V を持つシート。返すのは U と N の電線とランプ L2。
fn half_fed(p: &mut Project, index: usize) -> (EntityId, EntityId, EntityId) {
    battery(p, index, "BT1", "DC24V", "P", "N");
    lamp(p, index, "L1", "P", "N");
    let dead = long_wire(p, index, "U", "U2", 1.0);
    let zero = long_wire(p, index, "N", "N2", 1.0);
    let l2 = lamp(p, index, "L2", "U", "N");
    (dead, zero, l2)
}

/// A net that no supply feeds has no voltage, while the return side of a fed supply stays at 0 V, on a normal sheet and on a tidy variant.
/// 電源につながらないネットには電圧の値がなく、給電される電源の戻り側は 0V のままです。整えバリアントでも同じです。
#[test]
fn an_unfed_net_has_no_voltage_and_the_return_side_is_zero() {
    for variant in [false, true] {
        let mut p = project(2);
        let (dead, zero, l2) = half_fed(&mut p, 1);
        if variant {
            p.sheets[1].variant_of = Some(p.sheets[0].id);
        }
        let Some(r) = ok(&p, Some(1)) else { return };
        assert_eq!((net(&r, "U").volts_min, net(&r, "U").volts_max), (None, None), "{variant}");
        assert!(net(&r, "N").volts_max.is_some_and(|v| v.abs() < 0.01), "{variant} {:?}", r.nets);
        assert!(load(&r, zero).volts.iter().all(|v| v.is_some_and(|v| v.abs() < 0.01)), "{variant}");
        let wire = load(&r, dead);
        assert_eq!((wire.amps, wire.volts.as_slice(), wire.ratio), (None, [None, None].as_slice(), None), "{variant}");
        // 戻り側につながる端子だけが 0V
        let lamp = load(&r, l2);
        assert_eq!((lamp.amps, lamp.volts[0]), (None, None), "{variant} {lamp:?}");
        assert!(lamp.volts[1].is_some_and(|v| v.abs() < 0.01), "{variant} {lamp:?}");
        let part = r.components.iter().find(|c| c.reference == "L2").expect("L2");
        assert_eq!((part.amps, part.watts), (None, None), "{variant}");
    }
}

/// A net behind an open contact is calculated, because closing the contact feeds it.
/// 開いた接点の先のネットは、接点を閉じれば給電されるため、計算した値を示します。
#[test]
fn a_net_behind_an_open_contact_keeps_its_voltage() {
    let mut p = project(1);
    battery(&mut p, 0, "BT1", "DC24V", "P", "N");
    part(&mut p, 0, "relay_contact_no", "K1", "", &[], &[("1", "P"), ("2", "L")]);
    long_wire(&mut p, 0, "L", "L9", 1.0);
    lamp(&mut p, 0, "L1", "L9", "N");
    let Some(r) = ok(&p, None) else { return };
    assert!(net(&r, "L").volts_max.is_some_and(|v| v.abs() < 0.1), "{:?}", r.nets);
}

/// A fuse in a circuit without a supply is not shown as within its rating.
/// 電源につながらない回路のヒューズは、定格内とは示しません。
#[test]
fn a_fuse_in_an_unfed_circuit_is_not_judged() {
    let mut p = project(1);
    half_fed(&mut p, 0);
    part(&mut p, 0, "fuse", "F1", "5A", &[], &[("1", "U"), ("2", "W")]);
    lamp(&mut p, 0, "L3", "W", "N");
    let Some(r) = ok(&p, None) else { return };
    let f1 = r.devices.iter().find(|d| d.reference == "F1").expect("F1");
    assert_eq!((f1.volts, f1.amps, f1.unjudged), (None, None, Some(crate::sim::Unjudged::NotInCircuit)), "{f1:?}");
}

/// The input pins of a power supply on an AC line have no voltage, and its output pins keep theirs.
/// 交流につながる電源装置は、入力のピンの電圧を示さず、出力のピンの電圧を示します。
#[test]
fn the_input_pins_of_a_power_supply_on_ac_have_no_voltage() {
    let mut p = project(1);
    part(&mut p, 0, "ac_source", "G1", "AC100V", &[], &[("1", "U"), ("2", "V")]);
    psu(&mut p, 0, "PS1", ["U", "V", "P", "N"]);
    lamp(&mut p, 0, "L1", "P", "N");
    let Some(r) = solve_with_psu(&p, None) else { return };
    let r = r.unwrap();
    let id = r.devices.iter().find(|d| d.reference == "PS1").expect("PS1").entity_id;
    let volts = &load(&r, id).volts;
    assert!(volts[0].is_none() && volts[1].is_none(), "{volts:?}");
    assert!(volts[2].is_some_and(|v| (v - 24.0).abs() < 0.1), "{volts:?}");
}

/// A supply whose value cannot be read is named with its sheet, and the other circuits are still calculated.
/// 値を読み取れない電源はシートと部品の名前で知らせ、ほかの回路は計算します。
#[test]
fn an_unreadable_supply_is_named_with_its_sheet() {
    let mut p = project(2);
    battery(&mut p, 0, "BT1", "DC24V", "P", "N");
    lamp(&mut p, 0, "L1", "P", "N");
    p.sheets[1].name = "電源盤".into();
    battery(&mut p, 1, "BT2", "DC24V/12V", "Q", "M");
    lamp(&mut p, 1, "L2", "Q", "M");
    for view in [None, Some(0)] {
        let Some(r) = solve(&p, view, &SimOptions::default()) else { return };
        let r = r.unwrap();
        assert!(r.warnings.iter().any(|w| w.contains("シート「電源盤」のBT2: ")), "{:?}", r.warnings);
        assert!((amps(&r, "L1") - 1.0).abs() < 0.01, "{:?}", r.components);
        assert!(amps(&r, "L2").is_nan(), "{:?}", r.components);
    }
    let Some(r) = solve(&p, Some(1), &SimOptions::default()) else { return };
    let message = r.unwrap_err().to_string();
    assert!(message.contains("シート「電源盤」のBT2: "), "{message}");
}

/// A supply whose value cannot be read and that is the only supply stops the calculation.
/// 値を読み取れない電源しか無いときは、計算せずにエラーを返します。
#[test]
fn an_unreadable_only_supply_stops_the_calculation() {
    let mut p = project(1);
    battery(&mut p, 0, "BT1", "DC24V/12V", "P", "N");
    lamp(&mut p, 0, "L1", "P", "N");
    let Some(r) = solve(&p, None, &SimOptions::default()) else { return };
    let message = r.unwrap_err().to_string();
    assert!(message.contains("BT1: "), "{message}");
}

/// A circuit shared by an unreadable supply and a readable one gives no values.
/// 値を読み取れない電源と読み取れる電源が同じ回路にあるときは、その回路の値を示しません。
#[test]
fn a_circuit_shared_with_an_unreadable_supply_has_no_values() {
    let mut p = project(1);
    battery(&mut p, 0, "BT1", "DC24V", "P", "N");
    battery(&mut p, 0, "BT2", "DC24V/12V", "P", "N");
    lamp(&mut p, 0, "L1", "P", "N");
    battery(&mut p, 0, "BT3", "DC24V", "Q", "M");
    lamp(&mut p, 0, "L3", "Q", "M");
    let Some(r) = ok(&p, None) else { return };
    assert!(amps(&r, "L1").is_nan(), "{:?}", r.components);
    assert!((amps(&r, "L3") - 1.0).abs() < 0.01, "{:?}", r.components);
    assert!(r.findings.iter().any(|f| f.code == "sim.not_judged" && f.message.contains("L1")), "{:?}", r.findings);
}

/// An AC battery on the shown sheet does not stop the DC results of that sheet.
/// 表示中のシートに交流の電池があっても、そのシートの直流の結果を表示します。
#[test]
fn an_ac_battery_on_the_shown_sheet_is_left_out() {
    let mut p = project(1);
    battery(&mut p, 0, "BT1", "DC24V", "P", "N");
    lamp(&mut p, 0, "L1", "P", "N");
    battery(&mut p, 0, "BT2", "AC100V", "R", "S");
    lamp(&mut p, 0, "L2", "R", "S");
    let Some(r) = ok(&p, Some(0)) else { return };
    assert!((amps(&r, "L1") - 1.0).abs() < 0.01, "{:?}", r.components);
    assert!(amps(&r, "L2").is_nan(), "{:?}", r.components);
}

/// A converter whose input reaches no supply gives no value on its output, also through a second converter.
/// 入力が電源につながらない変換器は、出力の値を示しません。その先の変換器も同じです。
#[test]
fn a_dead_converter_output_has_no_value() {
    let mut p = project(1);
    battery(&mut p, 0, "BT1", "DC24V", "P", "N");
    lamp(&mut p, 0, "L1", "P", "N");
    psu(&mut p, 0, "PS1", ["X", "Y", "P5", "M5"]);
    psu(&mut p, 0, "PS2", ["P5", "M5", "P3", "M3"]);
    lamp(&mut p, 0, "L2", "P3", "M3");
    let Some(r) = solve_with_psu(&p, None) else { return };
    let r = r.unwrap();
    assert!((amps(&r, "L1") - 1.0).abs() < 0.01, "{:?}", r.components);
    assert!(amps(&r, "L2").is_nan(), "{:?}", r.components);
    for name in ["P5", "P3"] {
        let net = r.nets.iter().find(|n| n.name == name);
        assert!(net.is_none_or(|n| n.volts_max.is_none()), "{net:?}");
    }
    for reference in ["PS1", "PS2"] {
        assert!(r.findings.iter().any(|f| f.code == "sim.not_judged" && f.message.starts_with(reference)), "{:?}", r.findings);
    }
}

/// A power supply fed by AC through a transformer keeps its output.
/// 変圧器を通して交流の電源につながる電源装置は、出力を計算します。
#[test]
fn a_power_supply_behind_a_transformer_keeps_its_output() {
    let mut p = project(1);
    part(&mut p, 0, "ac_source", "G1", "AC200V", &[], &[("1", "R"), ("2", "S")]);
    part(&mut p, 0, "transformer", "T1", "", &[], &[("1", "R"), ("2", "S"), ("3", "U"), ("4", "V")]);
    psu(&mut p, 0, "PS1", ["U", "V", "P", "N"]);
    lamp(&mut p, 0, "L1", "P", "N");
    let Some(r) = solve_with_psu(&p, None) else { return };
    let r = r.unwrap();
    assert!((amps(&r, "L1") - 1.0).abs() < 0.01, "{:?} {:?}", r.components, r.findings);
}


/// A sheet fed only by a supply on another sheet whose value cannot be read is told so, not that it has no supply.
/// 別のシートの、値を読み取れない電源だけにつながるシートは、電源がないとは示さず、その電源を示します。
#[test]
fn a_sheet_fed_by_an_unreadable_supply_elsewhere_names_it() {
    let mut p = project(3);
    battery(&mut p, 0, "BT1", "DC24V/12V", "P", "N");
    lamp(&mut p, 1, "L1", "P", "N");
    battery(&mut p, 2, "BT3", "DC24V", "Q", "M");
    lamp(&mut p, 2, "L3", "Q", "M");
    let Some(r) = solve(&p, Some(1), &SimOptions::default()) else { return };
    let message = r.unwrap_err().to_string();
    assert!(message.contains("シート「1」のBT1: "), "{message}");
}

/// When the only supplies are an AC supply and one whose value cannot be read, the error names both.
/// 交流の電源と値を読み取れない電源しか無いときは、エラーに両方を示します。
#[test]
fn an_ac_supply_and_an_unreadable_supply_are_both_named() {
    let mut p = project(1);
    battery(&mut p, 0, "BT1", "DC24V/12V", "P", "N");
    battery(&mut p, 0, "BT2", "AC100V", "R", "S");
    lamp(&mut p, 0, "L1", "P", "N");
    for view in [None, Some(0)] {
        let Some(r) = solve(&p, view, &SimOptions::default()) else { return };
        let message = r.unwrap_err().to_string();
        assert!(message.contains("BT1: ") && message.contains("BT2: "), "{message}");
    }
}

/// When every supply is AC, the result is calculated by formula and names what it cannot judge.
/// 電源が交流だけのときは式で計算し、判定できないものを示します。
#[test]
fn only_ac_supplies_are_calculated_by_formula() {
    let mut p = project(2);
    part(&mut p, 0, "ac3_source", "G1", "AC200V", &[], &[("L1", "R"), ("L2", "S")]);
    battery(&mut p, 0, "BT2", "AC100V", "U", "V");
    lamp(&mut p, 1, "L1", "R", "S");
    for view in [None, Some(0), Some(1)] {
        let Some(r) = solve(&p, view, &SimOptions::default()) else { return };
        let r = r.unwrap();
        assert!(r.ac.as_ref().is_some_and(|a| !a.with_dc), "{view:?}");
        assert_eq!(r.status, crate::verify::SolveStatus::Solved);
        // 長さのない電線の電圧降下は判定できない。負荷の指摘は、負荷のあるシートだけに示す
        let told = r.findings.iter().any(|f| f.code == "sim.not_judged" && f.message.starts_with("L1: "));
        assert_eq!(told, view != Some(0), "{view:?}: {:?}", r.findings);
    }
}

/// Loads that are not calculated are listed one by one with the reason, without a limit on their number.
/// 計算していない負荷は、数の上限なしで1つずつ理由とともに一覧にします。
#[test]
fn every_part_that_is_not_calculated_is_listed_with_its_reason() {
    use crate::not_calculated::SkipReason;
    let mut p = project(1);
    battery(&mut p, 0, "BT1", "DC24V", "P", "N");
    part(&mut p, 0, "lamp", "NC1", "", &[], &[("1", "P"), ("2", "N")]);
    for i in 0..25 {
        lamp(&mut p, 0, &format!("L{i}"), &format!("A{i}"), &format!("B{i}"));
    }
    lamp(&mut p, 0, "OK1", "P", "N");
    let Some(r) = ok(&p, None) else { return };
    assert_eq!(r.not_calculated.len(), 26, "{:?}", r.not_calculated);
    let reason = |name: &str| r.not_calculated.iter().find(|n| n.reference == name).map(|n| n.reason);
    assert_eq!(reason("NC1"), Some(SkipReason::NoCurrent));
    assert_eq!(reason("L24"), Some(SkipReason::NotFed));
    assert_eq!(reason("OK1"), None);
}

/// A sheet view lists only that sheet's parts that are not calculated.
/// シートを指定すると、計算していない部品もそのシートの分だけを返します。
#[test]
fn a_sheet_view_keeps_only_its_parts_that_are_not_calculated() {
    let mut p = project(2);
    battery(&mut p, 0, "BT1", "DC24V", "P", "N");
    lamp(&mut p, 0, "L1", "X", "Y");
    lamp(&mut p, 1, "L2", "Q", "R");
    lamp(&mut p, 1, "L3", "P", "N");
    let Some(r) = ok(&p, Some(1)) else { return };
    let names: Vec<&str> = r.not_calculated.iter().map(|n| n.reference.as_str()).collect();
    assert_eq!(names, ["L2"]);
}

/// Without a usable supply the plain call still fails, and the screen's call returns a result that is not calculated, with the parts and the supply to fix.
/// 使える電源がないと、通常の呼び出しは失敗のままで、画面の呼び出しは「計算していない」結果と部品、直す電源を返します。
#[test]
fn without_a_usable_supply_only_the_screen_gets_a_result() {
    use crate::not_calculated::SkipReason;
    let mut p = project(1);
    battery(&mut p, 0, "BT1", "abc", "P", "N");
    lamp(&mut p, 0, "L1", "P", "N");
    let Some(plain) = solve(&p, None, &SimOptions::default()) else { return };
    assert!(plain.is_err());
    let screen = SimOptions { list_without_source: true, ..Default::default() };
    let r = solve(&p, None, &screen).unwrap().unwrap();
    assert!(matches!(r.status, crate::verify::SolveStatus::NotRun { .. }), "{:?}", r.status);
    assert!(r.devices.is_empty() && r.components.is_empty());
    let part = &r.not_calculated[0];
    assert_eq!((part.reference.as_str(), part.reason, part.supply.as_deref()), ("L1", SkipReason::UnreadableSupply, Some("BT1")));
}

/// A drawing with loads and no supply at all is reported as not calculated, with every load not connected to one.
/// 電源が1つもない図面は「計算していない」になり、どの負荷も電源につながっていない理由になります。
#[test]
fn a_drawing_without_any_supply_lists_its_loads() {
    use crate::not_calculated::SkipReason;
    let mut p = project(1);
    lamp(&mut p, 0, "L1", "P", "N");
    let screen = SimOptions { list_without_source: true, ..Default::default() };
    let Some(r) = solve(&p, None, &screen) else { return };
    let r = r.unwrap();
    assert!(matches!(r.status, crate::verify::SolveStatus::NotRun { .. }));
    assert_eq!(r.not_calculated.iter().map(|n| n.reason).collect::<Vec<_>>(), [SkipReason::NotFed]);
}

/// A coil that opens through its own contact is reported with the passes and the device, and fixing its state removes the report.
/// 自分の接点で切れるコイルは、解いた回数と機器を知らせ、状態を固定すると知らせなくなります。
#[test]
fn unstable_contacts_name_the_passes_and_the_device() {
    let mut p = project(1);
    battery(&mut p, 0, "BT1", "DC24V", "P", "N");
    part(&mut p, 0, "relay_contact_nc", "K1", "", &[], &[("1", "P"), ("2", "C")]);
    coil(&mut p, 0, &[], "C", "N");
    let Some(r) = ok(&p, None) else { return };
    let found = r.unstable.expect("安定しない");
    assert!(found.passes >= 2);
    assert_eq!(found.devices.iter().map(|d| d.reference.as_str()).collect::<Vec<_>>(), ["K1"]);
    let fixed = SimOptions { open_switches: vec!["K1".into()], ..Default::default() };
    assert!(solve(&p, None, &fixed).unwrap().unwrap().unstable.is_none());
}

/// With a readable alternating supply and an unreadable direct one, the screen gets the alternating values, the unreadable supply by name, and the parts behind it.
/// 計算できる交流の電源と読み取れない直流の電源があると、画面は交流の値、読み取れない電源、その先の部品を受け取ります。
#[test]
fn the_screen_keeps_the_alternating_values_beside_an_unreadable_supply() {
    use crate::not_calculated::SkipReason;
    let mut p = project(1);
    part(&mut p, 0, "ac_source", "G1", "AC100V", &[], &[("1", "U"), ("2", "V")]);
    lamp(&mut p, 0, "H1", "U", "V");
    battery(&mut p, 0, "BT1", "abc", "P", "N");
    lamp(&mut p, 0, "L1", "P", "N");
    let screen = SimOptions { list_without_source: true, ..Default::default() };
    let Some(r) = solve(&p, None, &screen) else { return };
    let r = r.unwrap();
    assert!(r.ac.is_some(), "{r:?}");
    let lit = r.devices.iter().find(|d| d.reference == "H1").and_then(|d| d.amps);
    assert_eq!(lit, Some(1.0), "{:?}", r.devices);
    let left: Vec<_> = r.not_calculated.iter().map(|n| (n.reference.as_str(), n.reason)).collect();
    assert_eq!(left, [("L1", SkipReason::UnreadableSupply)]);
    assert!(r.warnings.iter().any(|w| w.contains("BT1")), "{:?}", r.warnings);
}

/// Every unreadable supply is named in the notes when nothing can be calculated.
/// 何も計算できないときは、読み取れない電源をすべて注意に示します。
#[test]
fn every_unreadable_supply_is_named_when_nothing_is_calculated() {
    let mut p = project(1);
    battery(&mut p, 0, "BT1", "abc", "P", "N");
    battery(&mut p, 0, "BT2", "xyz", "Q", "R");
    lamp(&mut p, 0, "L1", "P", "N");
    let screen = SimOptions { list_without_source: true, ..Default::default() };
    let Some(r) = solve(&p, None, &screen) else { return };
    let r = r.unwrap();
    for name in ["BT1", "BT2"] {
        assert!(r.warnings.iter().any(|w| w.contains(name)), "{name}: {:?}", r.warnings);
    }
}

/// An alternating supply whose voltage cannot be read is not a success: nothing has a value and the loads name the supply.
/// 電圧を読み取れない交流の電源だけの図面は計算済みにならず、値はなく、負荷の理由にその電源を示します。
#[test]
fn an_unreadable_alternating_supply_is_not_a_success() {
    use crate::not_calculated::SkipReason;
    let mut p = project(1);
    part(&mut p, 0, "ac_source", "G1", "AC??", &[], &[("1", "U"), ("2", "V")]);
    lamp(&mut p, 0, "H1", "U", "V");
    let screen = SimOptions { list_without_source: true, ..Default::default() };
    let Some(r) = solve(&p, None, &screen) else { return };
    let r = r.unwrap();
    assert!(matches!(r.status, crate::verify::SolveStatus::NotRun { .. }), "{:?}", r.status);
    assert!(r.devices.iter().all(|d| d.amps.is_none()), "{:?}", r.devices);
    let part = &r.not_calculated[0];
    assert_eq!((part.reference.as_str(), part.reason, part.supply.as_deref()), ("H1", SkipReason::UnreadableSupply, Some("G1")));
}

/// A tidy variant with only an alternating supply, or only an unreadable one, is listed as not calculated with that reason.
/// 交流の電源だけ、または読み取れない電源だけの整えバリアントは、その理由とともに「計算していない」結果になります。
#[test]
fn a_variant_without_a_usable_supply_is_listed_with_its_reason() {
    use crate::not_calculated::SkipReason;
    for (symbol, value, reason) in [("ac_source", "AC100V", SkipReason::Alternating), ("battery", "abc", SkipReason::UnreadableSupply)] {
        let mut p = project(2);
        p.sheets[1].variant_of = Some(p.sheets[0].id);
        part(&mut p, 1, symbol, "G1", value, &[], &[("1", "U"), ("2", "V")]);
        lamp(&mut p, 1, "H1", "U", "V");
        let screen = SimOptions { list_without_source: true, ..Default::default() };
        let Some(r) = solve(&p, Some(1), &screen) else { return };
        let r = r.unwrap();
        assert!(matches!(r.status, crate::verify::SolveStatus::NotRun { .. }), "{:?}", r.status);
        assert_eq!(r.not_calculated.iter().map(|n| n.reason).collect::<Vec<_>>(), [reason], "{symbol}");
        assert!(r.warnings.iter().any(|w| w.contains("G1")), "{:?}", r.warnings);
    }
}

/// Unstable contacts and parts that are not calculated are both reported, and every part named in a note is also in the list.
/// 安定しない接点と計算していない部品は両方を知らせ、注意に名前のある部品はすべて一覧にもあります。
#[test]
fn the_notes_never_name_a_part_that_the_list_leaves_out() {
    let mut p = project(1);
    battery(&mut p, 0, "BT1", "DC24V", "P", "N");
    part(&mut p, 0, "relay_contact_nc", "K1", "", &[], &[("1", "P"), ("2", "C")]);
    coil(&mut p, 0, &[], "C", "N");
    for i in 0..25 {
        lamp(&mut p, 0, &format!("L{i}"), "X", "Y");
    }
    let Some(r) = ok(&p, None) else { return };
    assert!(r.unstable.is_some());
    let listed: std::collections::BTreeSet<EntityId> = r.not_calculated.iter().map(|n| n.entity_id).collect();
    let noted: Vec<EntityId> = r.findings.iter().filter(|f| f.code == "sim.not_judged").flat_map(|f| f.entity_ids.clone()).collect();
    assert_eq!(noted.len(), 25, "{:?}", r.findings);
    assert!(noted.iter().all(|id| listed.contains(id)), "{:?}", r.findings);
}

/// On a drawing with only alternating supplies, a calculated load is not listed, and one without a current is listed with that reason.
/// 交流の電源だけの図面では、計算した負荷は一覧に出さず、電流の値がない負荷はその理由とともに出します。
#[test]
fn a_calculated_alternating_load_is_not_listed_as_left_out() {
    use crate::not_calculated::SkipReason;
    let mut p = project(1);
    part(&mut p, 0, "ac_source", "G1", "AC100V", &[], &[("1", "U"), ("2", "V")]);
    lamp(&mut p, 0, "H1", "U", "V");
    part(&mut p, 0, "lamp", "H2", "", &[], &[("1", "U"), ("2", "V")]);
    let Some(r) = ok(&p, None) else { return };
    let left: Vec<_> = r.not_calculated.iter().map(|n| (n.reference.as_str(), n.reason)).collect();
    assert_eq!(left, [("H2", SkipReason::NoCurrent)]);
}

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
    r.components.iter().find(|c| c.reference == reference).map(|c| c.amps).unwrap_or(f64::NAN)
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
    let volts = |id| all.loads.iter().find(|l| l.entity_id == id).unwrap().volts.clone();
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

/// An AC supply on another sheet does not stop the DC calculation, and it is reported as not calculated.
/// 別のシートに交流の電源があっても直流の計算は止まらず、交流は計算していないと知らせます。
#[test]
fn an_ac_supply_elsewhere_does_not_stop_the_dc_calculation() {
    let mut p = project(2);
    battery(&mut p, 0, "BT1", "DC24V", "P", "N");
    lamp(&mut p, 0, "L1", "P", "N");
    let ac = battery(&mut p, 1, "BT2", "AC100V", "U", "V");
    let (Some(all), Some(first)) = (ok(&p, None), ok(&p, Some(0))) else { return };
    assert!(all.findings.iter().any(|f| f.code == "sim.not_judged" && f.entity_ids == [ac]), "{:?}", all.findings);
    assert!((amps(&first, "L1") - 1.0).abs() < 0.01);
    assert!(first.warnings.iter().any(|w| w.contains("BT2")), "{:?}", first.warnings);
    let Some(second) = solve(&p, Some(1), &SimOptions::default()) else { return };
    assert!(second.unwrap_err().to_string().contains("交流"));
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

//! [`crate::ac_calc`] のテスト。式の値は、各テストの中に手計算を書く。

use std::collections::BTreeMap;

use uuid::Uuid;

use crate::ac_calc::{calculate, AcCode, AcReport};
use crate::cable::test_support::{insert, wire};
use crate::geometry::Point;
use crate::model::*;
use crate::spice::{ContactMode, DeckOptions};
use crate::symbol::sheet_symbol_defs;
use crate::EntityId;

/// 端子1つの配線: (ピン番号, ネット名, 長さ m, 太さ sq)。長さか太さが 0 は未入力。
type Lead<'a> = (&'a str, &'a str, f64, f64);

fn project() -> Project {
    let mut p = Project::new("t");
    p.sheets = vec![Sheet::new("1", PaperSize::A3, Orientation::Landscape)];
    p
}

/// 部品を置き、ピンから短い線を引いてネットラベルを付ける。長さは線に入力した値。
fn part(p: &mut Project, symbol_id: &str, reference: &str, value: &str, attrs: &[(&str, &str)], leads: &[Lead]) -> EntityId {
    let sheet = &mut p.sheets[0];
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
    for &(no, net, length, sq) in leads {
        let at = pins.iter().find(|(n, _)| n == no).unwrap_or_else(|| panic!("{symbol_id} のピン{no}")).1;
        let (dx, dy) = match def.pins.iter().find(|p| p.number == no).expect("ピン").dir {
            crate::symbol::PinDir::Left => (-5.0, 0.0),
            crate::symbol::PinDir::Right => (5.0, 0.0),
            crate::symbol::PinDir::Up => (0.0, -5.0),
            crate::symbol::PinDir::Down => (0.0, 5.0),
        };
        let end = Point::new(at.x + dx, at.y + dy);
        let mut w = wire(&[(at.x, at.y), (end.x, end.y)]);
        w.length_m = (length > 0.0).then_some(length);
        w.sq = sq;
        insert(sheet, Entity::Wire(w));
        insert(sheet, Entity::NetLabel(NetLabel { id: Uuid::new_v4(), at: end, name: net.into(), rotation: 0, attrs: BTreeMap::new() }));
    }
    id
}

/// 単相200Vの電源。電線は1本 `length` m の `sq`。
fn source1(p: &mut Project, length: f64, sq: f64) -> EntityId {
    part(p, "ac_source", "G1", "AC200V", &[], &[("1", "U", length, sq), ("2", "V", length, sq)])
}

/// 三相200Vの電源。
fn source3(p: &mut Project, length: f64, sq: f64) -> EntityId {
    part(p, "ac3_source", "G1", "AC200V", &[], &[("L1", "R", length, sq), ("L2", "S", length, sq), ("L3", "T", length, sq), ("N", "N", length, sq)])
}

fn load1(p: &mut Project, reference: &str, attrs: &[(&str, &str)], nets: (&str, &str), length: f64, sq: f64) -> EntityId {
    part(p, "lamp", reference, "", attrs, &[("1", nets.0, length, sq), ("2", nets.1, length, sq)])
}

fn run(p: &Project) -> AcReport {
    calculate(p, &DeckOptions { contacts: ContactMode::AllClosed { changeover: crate::symbol::ContactPosition::Operated }, ..Default::default() })
}

fn sink(r: &AcReport, reference: &str) -> (Option<f64>, Option<f64>) {
    let s = r.sinks.iter().find(|s| s.reference == reference).unwrap_or_else(|| panic!("{reference}: {:?}", r.sinks));
    (s.amps, s.drop_percent)
}

fn close(found: Option<f64>, expected: f64) {
    assert!(found.is_some_and(|f| (f - expected).abs() < 1e-6), "{found:?} != {expected}");
}

fn of(r: &AcReport, code: AcCode) -> Vec<&str> {
    r.findings.iter().filter(|f| f.code == code).map(|f| f.message.as_str()).collect()
}

fn not_judged(r: &AcReport, part: &str) {
    assert!(of(r, AcCode::NotJudged).iter().any(|m| m.contains(part)), "{part}: {:#?}", r.findings);
}

/// A project without an AC source is left alone.
/// 交流の電源がないプロジェクトでは、何も計算しません。
#[test]
fn a_dc_project_is_left_alone() {
    let mut p = project();
    part(&mut p, "battery", "BT1", "DC24V", &[], &[("1", "A", 1.0, 2.0), ("2", "B", 1.0, 2.0)]);
    let r = run(&p);
    assert!(!r.active && r.findings.is_empty() && r.sinks.is_empty());
}

/// The single-phase drop is 35.6 x length x current / (1000 x size), and passes within the limit.
/// 単相2線式の電圧降下は 35.6×長さ×電流÷(1000×太さ) で、上限の内側なら指摘しません。
#[test]
fn single_phase_drop_within_the_limit() {
    let mut p = project();
    source1(&mut p, 20.0, 2.0);
    load1(&mut p, "H1", &[("current_a", "10")], ("U", "V"), 10.0, 2.0);
    let r = run(&p);
    // 片道 20 + 10 = 30 m。e = 35.6 × 30 × 10 ÷ (1000 × 2) = 5.34 V、200 V の 2.67%
    close(sink(&r, "H1").0, 10.0);
    close(sink(&r, "H1").1, 35.6 * 30.0 * 10.0 / 2000.0 / 200.0 * 100.0);
    assert!(of(&r, AcCode::VoltageDrop).is_empty() && of(&r, AcCode::NotJudged).is_empty(), "{:#?}", r.findings);
}

/// A drop above the project limit is reported.
/// 電圧降下がプロジェクトの上限を超えると指摘します。
#[test]
fn single_phase_drop_over_the_limit() {
    let mut p = project();
    source1(&mut p, 30.0, 2.0);
    load1(&mut p, "H1", &[("current_a", "10")], ("U", "V"), 10.0, 2.0);
    // e = 35.6 × 40 × 10 ÷ 2000 = 7.12 V = 3.56% > 3%
    let r = run(&p);
    let found = of(&r, AcCode::VoltageDrop);
    assert!(found.len() == 1 && found[0].contains("3.56%") && found[0].contains("7.12V"), "{found:?}");
}

/// The three-phase drop is 30.8 x length x line current / (1000 x size) of the line voltage.
/// 三相3線式の電圧降下は 30.8×長さ×線電流÷(1000×太さ) を線間電圧と比べます。
#[test]
fn three_phase_drop_and_motor_current() {
    let mut p = project();
    source3(&mut p, 30.0, 3.5);
    part(&mut p, "motor_3ph", "M1", "", &[("current_a", "15")], &[("U", "R", 10.0, 3.5), ("V", "S", 10.0, 3.5), ("W", "T", 10.0, 3.5)]);
    // e = 30.8 × 40 × 15 ÷ (1000 × 3.5) = 5.28 V = 2.64%
    let r = run(&p);
    close(sink(&r, "M1").1, 30.8 * 40.0 * 15.0 / 3500.0 / 200.0 * 100.0);
    assert!(of(&r, AcCode::VoltageDrop).is_empty() && of(&r, AcCode::NotJudged).is_empty(), "{:#?}", r.findings);
}

/// The current from power is P / (V x pf) for single phase and P / (sqrt3 x V x pf) for three phase.
/// 消費電力からの電流は、単相が P÷(V×力率)、三相が P÷(√3×V×力率) です。
#[test]
fn current_from_power_and_power_factor() {
    let mut p = project();
    source3(&mut p, 1.0, 3.5);
    load1(&mut p, "H1", &[("rated_w", "2000"), ("power_factor", "0.8")], ("R", "S"), 1.0, 3.5);
    part(&mut p, "lamp", "H2", "", &[("rated_w", "1000"), ("power_factor", "0.5")], &[("1", "R", 1.0, 3.5), ("2", "N", 1.0, 3.5)]);
    let r = run(&p);
    close(sink(&r, "H1").0, 2000.0 / (200.0 * 0.8)); // 12.5 A
    close(sink(&r, "H2").0, 1000.0 / (200.0 / 3f64.sqrt() * 0.5)); // 相電圧 115.47 V
}

/// A load without current or power, or with power but no power factor, is not judged.
/// 電流も電力もない負荷と、力率のない電力だけの負荷は、判定しません。
#[test]
fn missing_current_or_power_factor_is_not_judged() {
    let mut p = project();
    source1(&mut p, 1.0, 2.0);
    load1(&mut p, "H1", &[], ("U", "V"), 1.0, 2.0);
    load1(&mut p, "H2", &[("rated_w", "100")], ("U", "V"), 1.0, 2.0);
    let r = run(&p);
    not_judged(&r, "H1: 電流も消費電力も未入力");
    not_judged(&r, "H2: 力率が未入力");
    not_judged(&r, "G1: 判定していない負荷がある");
    assert_eq!(sink(&r, "H2"), (None, None));
}

/// A motor with only its power is not judged: the power is its output and the efficiency is unknown.
/// 定格電力だけの電動機は、出力と効率が分からないため判定しません。
#[test]
fn a_motor_with_power_only_is_not_judged() {
    let mut p = project();
    source3(&mut p, 1.0, 2.0);
    part(&mut p, "motor_3ph", "M1", "", &[("rated_w", "750"), ("power_factor", "0.8")], &[("U", "R", 1.0, 2.0), ("V", "S", 1.0, 2.0), ("W", "T", 1.0, 2.0)]);
    let r = run(&p);
    not_judged(&r, "M1: 電動機の定格電力は出力");
}

/// Without a wire length the drop is not judged, while the current is still compared.
/// 電線の長さがなければ電圧降下は判定せず、電流の比較は行います。
#[test]
fn no_length_leaves_the_drop_unjudged() {
    let mut p = project();
    source1(&mut p, 0.0, 2.0);
    load1(&mut p, "H1", &[("current_a", "10")], ("U", "V"), 5.0, 2.0);
    let r = run(&p);
    assert_eq!(sink(&r, "H1"), (Some(10.0), None));
    not_judged(&r, "H1: 長さが未入力の電線");
}

/// A load fed through two paths is not judged.
/// 2つの経路で給電される負荷は判定しません。
#[test]
fn two_paths_are_not_judged() {
    let mut p = project();
    source1(&mut p, 1.0, 2.0);
    load1(&mut p, "H1", &[("current_a", "1")], ("U1", "V"), 1.0, 2.0);
    for _ in 0..2 {
        part(&mut p, "switch_spst", "S1", "", &[], &[("1", "U", 1.0, 2.0), ("2", "U1", 1.0, 2.0)]);
    }
    let r = run(&p);
    not_judged(&r, "H1: 電源からの経路が2つ以上");
    assert!(r.wires.iter().all(|w| w.amps == 0.0 || w.partial), "{:?}", r.wires);
}

/// Currents on a shared conductor add up, per phase of a three-phase supply.
/// 共用する電線の電流は、三相の相ごとに足し合わせます。
#[test]
fn single_phase_loads_add_per_phase() {
    let mut p = project();
    source3(&mut p, 1.0, 2.0);
    load1(&mut p, "H1", &[("current_a", "4")], ("R", "S"), 1.0, 2.0);
    load1(&mut p, "H2", &[("current_a", "6")], ("S", "T"), 1.0, 2.0);
    let r = run(&p);
    let mut amps: Vec<f64> = r.wires.iter().map(|w| w.amps).filter(|a| *a > 0.0).collect();
    amps.sort_by(f64::total_cmp);
    // R相 4、S相 4+6、T相 6 (電源の線)。負荷の線は 4, 4, 6, 6
    assert_eq!(amps, [4.0, 4.0, 4.0, 6.0, 6.0, 6.0, 10.0]);
}

/// A conductor above its ampacity times the reduction factor is reported.
/// 許容電流 (低減係数を掛けた値) を超える電線は指摘します。
#[test]
fn ampacity_is_compared_with_the_sum() {
    let cap = crate::rating::ampacity(2.0).expect("2sq は表にある");
    let mut p = project();
    source1(&mut p, 1.0, 2.0);
    let amps = (cap * 0.6).to_string();
    load1(&mut p, "H1", &[("current_a", &amps)], ("U", "V"), 1.0, 2.0);
    load1(&mut p, "H2", &[("current_a", &amps)], ("U", "V"), 1.0, 2.0);
    assert_eq!(of(&run(&p), AcCode::WireAmpacity).len(), 2, "電源の2本だけ");
    p.electrical.reduction_factor = 0.5;
    assert_eq!(of(&run(&p), AcCode::WireAmpacity).len(), 6);
}

/// A current above a fuse, breaker or contact rating is reported, and a missing rating is not judged.
/// ヒューズ・遮断器・接点の定格を超える電流は指摘し、定格がなければ判定しません。
#[test]
fn fuse_and_contact_ratings() {
    let mut p = project();
    source1(&mut p, 1.0, 2.0);
    part(&mut p, "fuse", "F1", "5A", &[], &[("1", "U", 1.0, 2.0), ("2", "U1", 1.0, 2.0)]);
    part(&mut p, "relay_contact_no", "K1", "", &[("contact_a", "3")], &[("1", "U1", 1.0, 2.0), ("2", "U2", 1.0, 2.0)]);
    part(&mut p, "switch_spst", "S1", "", &[], &[("1", "U2", 1.0, 2.0), ("2", "U3", 1.0, 2.0)]);
    load1(&mut p, "H1", &[("current_a", "6")], ("U3", "V"), 1.0, 2.0);
    let r = run(&p);
    assert!(of(&r, AcCode::FuseRating)[0].starts_with("F1:"), "{:#?}", r.findings);
    assert!(of(&r, AcCode::ContactRating)[0].starts_with("K1:"));
    not_judged(&r, "S1: 接点の定格電流が未入力");
}

/// With contacts as drawn, a load behind an open contact is not judged.
/// 図面の状態で計算するとき、開いた接点の先の負荷は判定しません。
#[test]
fn a_load_behind_an_open_contact_is_not_judged() {
    let mut p = project();
    source1(&mut p, 1.0, 2.0);
    part(&mut p, "relay_contact_no", "K1", "", &[], &[("1", "U", 1.0, 2.0), ("2", "U1", 1.0, 2.0)]);
    load1(&mut p, "H1", &[("current_a", "1")], ("U1", "V"), 1.0, 2.0);
    let drawn = calculate(&p, &DeckOptions::default());
    not_judged(&drawn, "H1: 開いている接点か開閉器の先");
    let operated = calculate(&p, &DeckOptions { operated: vec!["K1".into()], ..Default::default() });
    close(sink(&operated, "H1").0, 1.0);
}

/// The transformer primary takes the larger of the rated current and the reflected load current.
/// 変圧器の一次電流は、定格容量の電流と、二次の負荷を換算した電流の大きいほうです。
#[test]
fn a_transformer_reflects_to_the_primary() {
    let mut p = project();
    source1(&mut p, 1.0, 2.0);
    let attrs: &[(&str, &str)] = &[("primary_v", "200"), ("secondary_v", "100"), ("rated_va", "500")];
    part(&mut p, "transformer", "T1", "", attrs, &[("1", "U", 1.0, 2.0), ("2", "V", 1.0, 2.0), ("3", "A", 1.0, 2.0), ("4", "B", 1.0, 2.0)]);
    load1(&mut p, "H1", &[("current_a", "3")], ("A", "B"), 9.0, 2.0);
    let r = run(&p);
    close(sink(&r, "T1").0, 500.0 / 200.0); // 換算は 3×100÷200 = 1.5 A で、定格の 2.5 A が大きい
    // 二次側: e = 35.6 × 10 × 3 ÷ 2000 = 0.534 V = 0.534%
    close(sink(&r, "H1").1, 35.6 * 10.0 * 3.0 / 2000.0 / 100.0 * 100.0);
    assert!(of(&r, AcCode::NotJudged).is_empty(), "{:#?}", r.findings);
}

/// Loads behind a transformer without its data are not judged and the transformer is named.
/// データのない変圧器の先の負荷は、変圧器の名前を付けて判定しません。
#[test]
fn a_transformer_without_data_is_not_judged() {
    let mut p = project();
    source1(&mut p, 1.0, 2.0);
    part(&mut p, "transformer", "T1", "", &[("primary_v", "200"), ("secondary_v", "100")], &[("1", "U", 1.0, 2.0), ("2", "V", 1.0, 2.0), ("3", "A", 1.0, 2.0), ("4", "B", 1.0, 2.0)]);
    load1(&mut p, "H1", &[("current_a", "3")], ("A", "B"), 1.0, 2.0);
    let r = run(&p);
    not_judged(&r, "T1: 変圧器の定格容量が未入力");
    not_judged(&r, "H1: 変圧器 T1 のデータが未入力");
    assert_eq!(sink(&r, "H1"), (None, None));
}

/// A rectifier and a source without a readable voltage are named as not judged.
/// 整流器と、電圧を読み取れない電源は、名前を付けて判定していないことを知らせます。
#[test]
fn unknown_consumers_and_sources_are_named() {
    let mut p = project();
    source1(&mut p, 1.0, 2.0);
    part(&mut p, "rectifier_bridge", "BR1", "", &[], &[("1", "U", 1.0, 2.0), ("2", "V", 1.0, 2.0)]);
    part(&mut p, "ac_source", "G2", "AC", &[], &[("1", "X", 1.0, 2.0), ("2", "Y", 1.0, 2.0)]);
    let r = run(&p);
    not_judged(&r, "BR1: 電源装置と整流器");
    not_judged(&r, "G2: 電源 G2 の電圧を読み取れない");
}

/// A neutral used by loads of two phases leaves their drop unjudged.
/// 2つの相の負荷が中性線を共用すると、その負荷の電圧降下は判定しません。
#[test]
fn a_shared_neutral_is_not_judged() {
    let mut p = project();
    source3(&mut p, 1.0, 2.0);
    load1(&mut p, "H1", &[("current_a", "1")], ("R", "N"), 1.0, 2.0);
    load1(&mut p, "H2", &[("current_a", "1")], ("S", "N"), 1.0, 2.0);
    let r = run(&p);
    not_judged(&r, "H1: 中性線を複数の相");
}

/// The project verification reports an AC voltage drop and states the assumptions, without a solver.
/// プロジェクトの検証は、回路計算プログラムなしで交流の電圧降下を指摘し、計算の前提を示します。
#[test]
fn the_verification_reports_the_ac_drop() {
    let mut p = project();
    source1(&mut p, 30.0, 2.0);
    load1(&mut p, "H1", &[("current_a", "10")], ("U", "V"), 10.0, 2.0);
    let r = crate::verify::verify_project_report(&p);
    assert_eq!(r.solve, crate::verify::SolveStatus::Solved);
    let codes: Vec<&str> = r.diagnostics.iter().map(|d| d.code.as_str()).collect();
    assert!(codes.contains(&"elec.voltage_drop") && !codes.contains(&"elec.not_judged"), "{codes:?}");
    assert!(r.assumptions.iter().any(|a| a.contains("35.6")), "{:?}", r.assumptions);
    let sheet = crate::device_function::verify_sheet_report_named(&p, &p.sheets[0]);
    assert!(sheet.diagnostics.iter().any(|d| d.code == "elec.voltage_drop"), "{:?}", sheet.diagnostics);
}

/// The simulation of an AC-only project returns currents, wire ratios and drop, without a solver.
/// 交流だけのプロジェクトのシミュレーションは、ngspiceなしで電流、電線の負荷率、電圧降下を返します。
#[test]
fn the_simulation_returns_the_ac_results() {
    let mut p = project();
    source1(&mut p, 30.0, 2.0);
    load1(&mut p, "H1", &[("current_a", "10")], ("U", "V"), 10.0, 2.0);
    let r = crate::project_sim::simulate_project(&p, None, &Default::default()).expect("計算できる");
    let ac = r.ac.as_ref().expect("交流の要約");
    assert!(!ac.with_dc);
    close(ac.parts[0].drop_percent, 35.6 * 40.0 * 10.0 / 2000.0 / 200.0 * 100.0);
    assert!(r.findings.iter().any(|f| f.code == "sim.voltage_drop"), "{:?}", r.findings);
    assert!(r.loads.iter().all(|l| l.amps == Some(10.0) && l.ratio.is_some()), "{:?}", r.loads);
    close(r.devices.iter().find(|d| d.reference == "H1").and_then(|d| d.volts), 200.0 - 7.12);
}

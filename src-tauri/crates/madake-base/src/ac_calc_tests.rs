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

/// The transformer primary carries the secondary load current reflected by the voltage ratio.
/// 変圧器の一次電流は、二次の負荷の電流を電圧の比で換算した値です。
#[test]
fn a_transformer_reflects_to_the_primary() {
    let mut p = project();
    source1(&mut p, 1.0, 2.0);
    let attrs: &[(&str, &str)] = &[("primary_v", "200"), ("secondary_v", "100"), ("rated_va", "500")];
    part(&mut p, "transformer", "T1", "", attrs, &[("1", "U", 1.0, 2.0), ("2", "V", 1.0, 2.0), ("3", "A", 1.0, 2.0), ("4", "B", 1.0, 2.0)]);
    load1(&mut p, "H1", &[("current_a", "3")], ("A", "B"), 9.0, 2.0);
    let r = run(&p);
    close(sink(&r, "T1").0, 3.0 * 100.0 / 200.0); // 1.5 A。定格容量の電流は 500÷200 = 2.5 A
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
    assert!(codes.contains(&"elec.voltage_drop"), "{codes:?}");
    // 残る「判定していません」は、保護機器のない図面の電線についての1件だけ
    let skipped: Vec<&str> = r.diagnostics.iter().filter(|d| d.code == "elec.not_judged").map(|d| d.message.as_str()).collect();
    assert!(skipped.len() == 1 && skipped[0].starts_with("保護機器がないため、電線"), "{skipped:?}");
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

/// 200/100V、500VA の変圧器 T1。一次は `primary` と V、二次は A と B。
fn transformer(p: &mut Project, primary: &str) -> EntityId {
    let attrs: &[(&str, &str)] = &[("primary_v", "200"), ("secondary_v", "100"), ("rated_va", "500")];
    part(p, "transformer", "T1", "", attrs, &[("1", primary, 1.0, 2.0), ("2", "V", 1.0, 2.0), ("3", "A", 1.0, 2.0), ("4", "B", 1.0, 2.0)])
}

/// 3極の電磁接触器。`nets` はピン1〜6のネット。
fn contactor(p: &mut Project, reference: &str, nets: [&str; 6]) {
    let numbers = ["1", "2", "3", "4", "5", "6"];
    let leads: Vec<Lead> = numbers.iter().zip(nets).map(|(n, net)| (*n, net, 1.0, 2.0)).collect();
    part(p, "contactor_3p", reference, "", &[("contact_a", "20")], &leads);
}

/// A primary fuse between the load current and the rated current of a transformer is neither passed nor called overloaded.
/// 変圧器の一次側のヒューズの定格が、負荷の電流と定格容量の電流の間なら、合格にも超過にもせず、判定していないと示します。
#[test]
fn a_fuse_below_the_rated_current_of_a_light_transformer_is_not_judged() {
    let build = |fuse: &str, load: &str| {
        let mut p = project();
        source1(&mut p, 1.0, 2.0);
        part(&mut p, "fuse", "F1", fuse, &[], &[("1", "U", 1.0, 2.0), ("2", "U1", 1.0, 2.0)]);
        transformer(&mut p, "U1");
        load1(&mut p, "H1", &[("current_a", load)], ("A", "B"), 1.0, 2.0);
        run(&p)
    };
    // 負荷 1A の換算は 0.5 A、定格容量の電流は 2.5 A
    let between = build("2A", "1");
    assert!(of(&between, AcCode::FuseRating).is_empty(), "{:#?}", between.findings);
    not_judged(&between, "F1: 変圧器の定格容量の電流では 2.50A");
    // 3A なら、どちらの電流でも内側
    let above = build("3A", "1");
    assert!(above.findings.is_empty(), "{:#?}", above.findings);
    // 負荷 5A の換算は 2.5 A で、2A を超える
    let over = build("2A", "5");
    assert!(of(&over, AcCode::FuseRating)[0].contains("2.50A"), "{:#?}", over.findings);
}

/// A secondary load above the rated capacity is reported with its volt-amperes.
/// 二次側の負荷が定格容量を超えると、VAの値を示して指摘します。
#[test]
fn an_overloaded_transformer_is_reported() {
    let mut p = project();
    source1(&mut p, 1.0, 2.0);
    transformer(&mut p, "U");
    load1(&mut p, "H1", &[("current_a", "6")], ("A", "B"), 1.0, 2.0); // 6 × 100 = 600 VA
    let r = run(&p);
    assert!(of(&r, AcCode::TransformerRating)[0].contains("600VA"), "{:#?}", r.findings);
    close(sink(&r, "T1").0, 3.0);
}

/// The loads of a transformer whose primary is behind an open contact have no current.
/// 変圧器の一次側が開いた接点の先にあれば、二次側の負荷に電流の値は付きません。
#[test]
fn a_transformer_behind_an_open_contact_feeds_nothing() {
    let mut p = project();
    source1(&mut p, 1.0, 2.0);
    part(&mut p, "relay_contact_no", "K1", "", &[("contact_a", "5")], &[("1", "U", 1.0, 2.0), ("2", "U1", 1.0, 2.0)]);
    transformer(&mut p, "U1");
    load1(&mut p, "H1", &[("current_a", "1")], ("A", "B"), 1.0, 2.0);
    let r = calculate(&p, &DeckOptions::default());
    assert_eq!(sink(&r, "H1"), (None, None));
    not_judged(&r, "T1: 開いている接点か開閉器の先");
    close(sink(&run(&p), "H1").0, 1.0);
}

/// A chain of transformers whose first primary voltage differs from the circuit leaves the last loads unjudged too.
/// 変圧器が2段つながるとき、1段目の一次電圧が回路と違えば、2段目の先の負荷も判定しません。
#[test]
fn a_wrong_primary_voltage_reaches_the_second_transformer() {
    let mut p = project();
    part(&mut p, "ac_source", "G1", "AC400V", &[], &[("1", "U", 1.0, 2.0), ("2", "V", 1.0, 2.0)]);
    transformer(&mut p, "U");
    let attrs: &[(&str, &str)] = &[("primary_v", "100"), ("secondary_v", "24"), ("rated_va", "50")];
    part(&mut p, "transformer", "T2", "", attrs, &[("1", "A", 1.0, 2.0), ("2", "B", 1.0, 2.0), ("3", "C", 1.0, 2.0), ("4", "D", 1.0, 2.0)]);
    load1(&mut p, "H1", &[("current_a", "1")], ("C", "D"), 1.0, 2.0);
    let r = run(&p);
    not_judged(&r, "T1: 一次電圧 200V が回路の電圧 400V と違う");
    assert_eq!((sink(&r, "T2"), sink(&r, "H1")), ((None, None), (None, None)));
}

/// The neutral pole of a breaker used by several phases is not judged, because its current is not the sum of the magnitudes.
/// 複数の相の負荷で使う中性線の遮断器は、大きさの合計では比べず、判定していないと示します。
#[test]
fn a_neutral_breaker_is_not_charged_with_the_sum() {
    let mut p = project();
    source3(&mut p, 1.0, 2.0);
    part(&mut p, "breaker_1p", "QN", "15A", &[], &[("1", "N", 1.0, 2.0), ("2", "N1", 1.0, 2.0)]);
    for (reference, phase) in [("H1", "R"), ("H2", "S"), ("H3", "T")] {
        load1(&mut p, reference, &[("current_a", "10")], (phase, "N1"), 1.0, 2.0);
    }
    let r = run(&p);
    assert!(of(&r, AcCode::FuseRating).is_empty(), "{:#?}", r.findings);
    not_judged(&r, "G1: 複数の相の負荷で使う中性線の電流は計算しない");
    assert!(r.devices.iter().all(|d| d.partial), "{:?}", r.devices);
}

/// A forward and a reverse contactor are not closed together, so the motor and the other loads on the supply are judged.
/// 正転と逆転の電磁接触器は同時に閉じないものとして計算し、電動機と、同じ電源のほかの負荷を判定します。
#[test]
fn a_reversing_circuit_is_calculated_one_contactor_at_a_time() {
    let mut p = project();
    source3(&mut p, 1.0, 2.0);
    contactor(&mut p, "KMF", ["R", "U1", "S", "V1", "T", "W1"]);
    contactor(&mut p, "KMR", ["R", "W1", "S", "V1", "T", "U1"]);
    part(&mut p, "motor_3ph", "M1", "", &[("current_a", "10")], &[("U", "U1", 1.0, 2.0), ("V", "V1", 1.0, 2.0), ("W", "W1", 1.0, 2.0)]);
    let r = run(&p);
    close(sink(&r, "M1").0, 10.0);
    // e = 30.8 × 4 m (電源 1、接触器の前後 1+1、電動機 1) × 10 ÷ 2000 = 0.616 V
    close(sink(&r, "M1").1, 30.8 * 4.0 * 10.0 / 2000.0 / 200.0 * 100.0);
    assert!(r.findings.is_empty(), "{:#?}", r.findings);
    assert_eq!(r.devices.iter().map(|d| d.amps).collect::<Vec<_>>(), [10.0, 10.0]);
    let report = crate::verify::verify_project_report(&p);
    let told = report.diagnostics.iter().find(|d| d.code == "elec.exclusive_contacts").expect("同時に閉じないことの通知");
    assert!(told.message.contains("KMF・KMR"), "{}", told.message);
}

/// Phases joined by the drawing itself are named as the reason, instead of a current.
/// 図面で相どうしがつながっていれば、電流を示さず、そのことを理由にします。
#[test]
fn a_drawn_short_between_phases_is_the_reason() {
    let mut p = project();
    source3(&mut p, 1.0, 2.0);
    part(&mut p, "switch_spst", "S1", "", &[], &[("1", "R", 1.0, 2.0), ("2", "S", 1.0, 2.0)]);
    load1(&mut p, "H1", &[("current_a", "1")], ("R", "T"), 1.0, 2.0);
    not_judged(&run(&p), "H1: G1 の違う端子どうしが、負荷を通らずにつながっている");
}

/// Loads on both sides of a changeover contact are judged, and the common wire carries only the larger one.
/// 切り替え接点の両側の負荷を判定し、共通の電線には大きいほうの電流だけが流れます。
#[test]
fn both_sides_of_a_changeover_are_judged() {
    let mut p = project();
    source1(&mut p, 1.0, 2.0);
    part(&mut p, "relay_contact_co", "K1", "", &[("contact_a", "10")], &[("11", "U", 1.0, 2.0), ("12", "B1", 1.0, 2.0), ("14", "A1", 1.0, 2.0)]);
    load1(&mut p, "H1", &[("current_a", "3")], ("A1", "V"), 1.0, 2.0);
    load1(&mut p, "H2", &[("current_a", "5")], ("B1", "V"), 1.0, 2.0);
    let r = run(&p);
    assert!(r.findings.is_empty(), "{:#?}", r.findings);
    assert_eq!((sink(&r, "H1").0, sink(&r, "H2").0), (Some(3.0), Some(5.0)));
    assert_eq!(r.devices[0].amps, 5.0);
    assert!(r.wires.iter().all(|w| w.amps <= 5.0 && !w.partial), "{:?}", r.wires);
}

/// With one load missing its current, the drop of the others is not shown as a value.
/// 電流の分からない負荷が1つあれば、ほかの負荷の電圧降下は値として示しません。
#[test]
fn a_drop_from_an_incomplete_sum_is_not_shown() {
    let mut p = project();
    source1(&mut p, 1.0, 2.0);
    load1(&mut p, "H1", &[("current_a", "1")], ("U", "V"), 1.0, 2.0);
    load1(&mut p, "H2", &[], ("U", "V"), 1.0, 2.0);
    let r = run(&p);
    assert_eq!(sink(&r, "H1"), (Some(1.0), None));
    not_judged(&r, "G1: 判定していない負荷がある");
}

/// A connector leaves its supply incomplete, because loads on the mated side are not added.
/// コネクタの相手側の負荷は合計に入らないので、その電源の電流が足りないことを示します。
#[test]
fn a_connector_leaves_the_sum_incomplete() {
    let mut p = project();
    source1(&mut p, 1.0, 2.0);
    load1(&mut p, "H1", &[("current_a", "1")], ("U", "V"), 1.0, 2.0);
    for net in ["U", "V"] {
        part(&mut p, "connector_plug", "CN1", "", &[], &[("1", net, 1.0, 2.0)]);
    }
    let r = run(&p);
    not_judged(&r, "CN1: コネクタの相手側");
    assert!(r.wires.iter().all(|w| w.partial), "{:?}", r.wires);
}

/// A rated voltage is met by a range that contains the circuit voltage, by one of several listed values, or by the same value.
/// 定格電圧は、範囲が回路の電圧を含むとき、並べた値の1つが同じとき、値が同じときに合うとみなします。
#[test]
fn rated_voltages_may_be_ranges_or_lists() {
    let mut p = project();
    source1(&mut p, 1.0, 2.0);
    let texts = [("AC100-240V", true), ("200/220V", true), ("200", true), ("AC100/110V", false), ("210V", false)];
    for (i, (text, _)) in texts.iter().enumerate() {
        load1(&mut p, &format!("H{i}"), &[("rated_w", "1000"), ("power_factor", "1"), ("rated_v", text)], ("U", "V"), 1.0, 2.0);
    }
    let r = run(&p);
    for (i, (text, fits)) in texts.iter().enumerate() {
        assert_eq!(sink(&r, &format!("H{i}")).0, fits.then_some(5.0), "{text}"); // 1000 ÷ 200
    }
    not_judged(&r, "H3: 定格電圧が回路の電圧 200V と違う");
}

/// A load with a rated current on another voltage keeps its current, and the difference is told.
/// 定格電流のある負荷の定格電圧が回路と違えば、電流は定格電流で計算し、電圧が違うことを知らせます。
#[test]
fn a_rated_current_on_another_voltage_is_told() {
    let mut p = project();
    source1(&mut p, 1.0, 2.0);
    load1(&mut p, "H1", &[("current_a", "2"), ("rated_v", "100")], ("U", "V"), 1.0, 2.0);
    part(&mut p, "relay_coil", "K1", "AC100V", &[("current_a", "0.02")], &[("A1", "U", 1.0, 2.0), ("A2", "V", 1.0, 2.0)]);
    let r = run(&p);
    close(sink(&r, "H1").0, 2.0);
    not_judged(&r, "H1: 定格電圧が回路の電圧 200V と違います");
    not_judged(&r, "K1: 定格電圧が回路の電圧 200V と違います");
}

/// Volt-amperes in the power field and a power factor above one are refused with their own reasons.
/// 消費電力の欄のVAと、1を超える力率は、それぞれの理由で判定しません。
#[test]
fn volt_amperes_and_a_power_factor_above_one_are_refused() {
    let mut p = project();
    source1(&mut p, 1.0, 2.0);
    load1(&mut p, "H1", &[("rated_w", "500VA"), ("power_factor", "0.5")], ("U", "V"), 1.0, 2.0);
    load1(&mut p, "H2", &[("rated_w", "500"), ("power_factor", "1.2")], ("U", "V"), 1.0, 2.0);
    let r = run(&p);
    not_judged(&r, "H1: 消費電力が皮相電力 (VA)");
    not_judged(&r, "H2: 力率が 1 を超えている");
}

/// When no AC load can be calculated, the verification and the simulation are not called calculated.
/// 計算できた交流の負荷がなければ、検証もシミュレーションも「計算済み」にしません。
#[test]
fn a_supply_that_cannot_be_read_is_never_called_calculated() {
    let mut p = project();
    part(&mut p, "ac_source", "G1", "AC", &[], &[("1", "U", 1.0, 2.0), ("2", "V", 1.0, 2.0)]);
    load1(&mut p, "H1", &[("current_a", "5")], ("U", "V"), 1.0, 2.0);
    let not_run = |status: &crate::verify::SolveStatus| matches!(status, crate::verify::SolveStatus::NotRun { reason, .. } if reason.contains("交流の負荷"));
    let whole = crate::verify::verify_project_report(&p);
    assert!(not_run(&whole.solve), "{:?}", whole.solve);
    let sheet = crate::device_function::verify_sheet_report_named(&p, &p.sheets[0]);
    assert!(not_run(&sheet.solve), "{:?}", sheet.solve);
    let sim = crate::project_sim::simulate_project(&p, None, &Default::default()).expect("理由を返す");
    assert!(not_run(&sim.status), "{:?}", sim.status);
}

/// A load judged by its power is not also told to have no current.
/// 消費電力から計算した負荷に、電流が未入力という指摘は出しません。
#[test]
fn a_load_judged_by_power_is_not_called_excluded() {
    let mut p = project();
    source1(&mut p, 1.0, 2.0);
    load1(&mut p, "H1", &[("rated_w", "100"), ("power_factor", "1")], ("U", "V"), 1.0, 2.0);
    let r = crate::verify::verify_project_report(&p);
    assert!(r.diagnostics.iter().all(|d| d.code != "elec.no_current_attr"), "{:?}", r.diagnostics);
}

/// The DC result of a power supply with an AC input stays in the result table.
/// 入力が交流の電源装置について、直流の回路で計算した出力の結果は、部品の表に残ります。
#[test]
fn the_dc_result_of_a_converter_is_kept() {
    let id = Uuid::new_v4();
    let device = |amps, rating| crate::sim::DeviceResult {
        entity_id: id,
        reference: "PS1".into(),
        symbol_id: "ps".into(),
        volts: Some(24.0),
        amps,
        rating,
        rating_unit: None,
        unjudged: None,
    };
    let sink = crate::ac_calc::AcSink { entity_id: id, reference: "PS1".into(), symbol_id: "ps".into(), amps: None, volts: None, drop_percent: None };
    let mut ac = AcReport::default();
    (ac.active, ac.sinks) = (true, vec![sink]);
    for (amps, kept) in [(Some(2.0), Some(2.0)), (None, None)] {
        let mut result = crate::ac_calc::simulation_of(&AcReport::default());
        result.devices = vec![device(amps, Some(5.0))];
        crate::ac_calc::apply_to_simulation(&ac, &mut result, true);
        assert_eq!(result.devices.len(), 1);
        assert_eq!((result.devices[0].amps, result.devices[0].rating), (kept, kept.map(|_| 5.0)));
    }
}

/// The reduced ampacity is shown without a rounding tail.
/// 低減した許容電流は、計算の端数なしで表示します。
#[test]
fn a_reduced_ampacity_has_no_tail() {
    let mut p = project();
    p.electrical.reduction_factor = 0.7;
    source1(&mut p, 1.0, 3.5);
    load1(&mut p, "H1", &[("current_a", "30")], ("U", "V"), 1.0, 3.5);
    let r = run(&p);
    let cap = crate::rating::ampacity(3.5).expect("3.5sq は表にある") * 0.7;
    assert!(of(&r, AcCode::WireAmpacity)[0].contains(&format!("許容電流 {cap:.1}A を")), "{:#?}", r.findings);
}

/// Loads on two sheets joined by net labels add up on the wire of the source sheet.
/// ネットラベルでつながる別のシートの負荷も、電源の電線の電流に合計します。
#[test]
fn a_load_on_another_sheet_is_added() {
    let mut p = project();
    source1(&mut p, 1.0, 2.0);
    load1(&mut p, "H1", &[("current_a", "2")], ("U", "V"), 1.0, 2.0);
    let mut other = project();
    load1(&mut other, "H2", &[("current_a", "3")], ("U", "V"), 1.0, 2.0);
    other.sheets[0].name = "2".into();
    p.sheets.append(&mut other.sheets);
    let r = run(&p);
    assert_eq!(r.wires.iter().filter(|w| w.amps == 5.0).count(), 2, "{:?}", r.wires);
    assert!(of(&r, AcCode::NotJudged).is_empty(), "{:#?}", r.findings);
}

/// Two wires in parallel are not judged: the current is neither doubled nor halved.
/// 並列の2本の電線は判定せず、電流を2倍にも半分にもしません。
#[test]
fn parallel_wires_are_not_judged() {
    let mut p = project();
    let id = source1(&mut p, 1.0, 2.0);
    load1(&mut p, "H1", &[("current_a", "2")], ("U", "V"), 1.0, 2.0);
    // 電源の1番の端子から U のネットラベルへ、もう1本引く
    let sheet = &mut p.sheets[0];
    let Some(Entity::Symbol(s)) = sheet.entities.get(&id).cloned() else { panic!("電源") };
    let defs = sheet_symbol_defs(sheet);
    let def = defs.iter().find(|d| d.id == "ac_source").expect("同梱");
    let at = crate::netlist::pin_positions(&s, def)[0].1;
    // U のネットラベルは電源側と負荷側にある。電源に近いほうを使う
    let distance = |x: f64, y: f64| (x - at.x).hypot(y - at.y);
    let labels = sheet.entities.values().filter_map(|e| match e {
        Entity::NetLabel(l) if l.name == "U" => Some(l.at),
        _ => None,
    });
    let end = labels.min_by(|a, b| distance(a.x, a.y).total_cmp(&distance(b.x, b.y))).expect("U");
    insert(sheet, Entity::Wire(wire(&[(at.x, at.y), (at.x + 7.5, at.y), (at.x + 7.5, end.y), (end.x, end.y)])));
    let r = run(&p);
    not_judged(&r, "H1: 電源からの経路が2つ以上");
}

/// The time to calculate a project of 48 sheets with a supply, reversing contactors and loads is printed (run by hand).
/// 電源、正転・逆転の接触器、負荷のある48枚のプロジェクトの計算時間を表示します (手動で実行する計測用です)。
#[test]
#[ignore = "計測用"]
fn the_time_to_calculate_48_sheets_is_printed() {
    for ac in [false, true] {
        let mut p = project();
        p.sheets.clear();
        for n in 0..48 {
            let mut one = project();
            let net = |name: &str| format!("{name}{n}");
            let (r, s, t, u, v, w) = (net("R"), net("S"), net("T"), net("U"), net("V"), net("W"));
            if ac {
                part(&mut one, "ac3_source", &net("G"), "AC200V", &[], &[("L1", &r, 1.0, 2.0), ("L2", &s, 1.0, 2.0), ("L3", &t, 1.0, 2.0)]);
            } else {
                part(&mut one, "battery", &net("BT"), "DC24V", &[], &[("1", &r, 1.0, 2.0), ("2", &s, 1.0, 2.0)]);
            }
            contactor(&mut one, &net("KMF"), [&r, &u, &s, &v, &t, &w]);
            contactor(&mut one, &net("KMR"), [&r, &w, &s, &v, &t, &u]);
            for i in 0..30 {
                load1(&mut one, &format!("H{n}_{i}"), &[("current_a", "0.1")], (&r, &s), 1.0, 2.0);
            }
            p.sheets.append(&mut one.sheets);
        }
        let start = std::time::Instant::now();
        let r = run(&p);
        println!("交流 {ac}: {:?} (負荷 {})", start.elapsed(), r.sinks.len());
        let start = std::time::Instant::now();
        crate::device_function::verify_sheet_report_named(&p, &p.sheets[0]);
        println!("シート1枚の検証: {:?}", start.elapsed());
    }
}

/// In a drawing with both DC and AC, a fuse without a rating on the AC circuit is reported once.
/// 直流と交流のある図面で、交流の回路にある定格のないヒューズの指摘は1件だけです。
#[test]
fn an_ac_fuse_without_a_rating_is_reported_once() {
    let mut p = project();
    source1(&mut p, 1.0, 2.0);
    let fuse = part(&mut p, "fuse", "F1", "", &[], &[("1", "U", 1.0, 2.0), ("2", "U1", 1.0, 2.0)]);
    load1(&mut p, "H1", &[("current_a", "1")], ("U1", "V"), 1.0, 2.0);
    part(&mut p, "battery", "BT1", "DC24V", &[], &[("1", "P24", 1.0, 2.0), ("2", "N24", 1.0, 2.0)]);
    load1(&mut p, "H2", &[("current_a", "1")], ("P24", "N24"), 1.0, 2.0);
    let r = crate::verify::verify_project_report(&p);
    let told: Vec<_> = r.diagnostics.iter().filter(|d| d.code == "elec.not_judged" && d.entity_ids == [fuse]).collect();
    assert_eq!(told.len(), 1, "{told:#?}");
    assert!(told[0].message.contains("電流 1.00A"), "{}", told[0].message);
}

/// 電源 G1 → TB1 =区間ケーブル W1 (0.75sq、芯の太さは `sizes`)= TB2 → ランプ H1。
fn cabled(sizes: [Option<f64>; 2], length_m: f64, amps: f64) -> (Project, EntityId) {
    use crate::cable::test_support::{core, pin_end, run_cable};
    let mut p = project();
    source1(&mut p, 0.0, 0.0);
    let a = part(&mut p, "terminal_block_3p", "TB1", "", &[], &[("1", "U", 0.0, 0.0), ("2", "V", 0.0, 0.0)]);
    let b = part(&mut p, "terminal_block_3p", "TB2", "", &[], &[("1", "U2", 0.0, 0.0), ("2", "V2", 0.0, 0.0)]);
    load1(&mut p, "H1", &[("current_a", &amps.to_string())], ("U2", "V2"), 0.0, 0.0);
    let mut cable = run_cable("W1", 0.75, vec![
        core("1", "red", pin_end(a, "1"), pin_end(b, "1")),
        core("2", "blue", pin_end(a, "2"), pin_end(b, "2")),
    ]);
    let Entity::Cable(c) = &mut cable else { unreachable!() };
    c.length_m = Some(length_m);
    for (core, sq) in c.cores.iter_mut().zip(sizes) {
        core.sq = sq;
    }
    let id = insert(&mut p.sheets[0], cable);
    // 電線は長さと太さを入力済みにして、ケーブルだけを見る
    for e in p.sheets[0].entities.values_mut() {
        if let Entity::Wire(w) = e {
            (w.length_m, w.sq) = (Some(0.001), 5.5);
        }
    }
    (p, id)
}

/// Every core of a cable is compared with the ampacity of its own size, and the finding names the cable and the core.
/// ケーブルの芯は、1本ずつその芯の太さの許容電流と比べ、ケーブルと芯の名前を示して指摘します。
#[test]
fn each_core_is_compared_by_its_own_size() {
    let (thin, thick) = (crate::rating::ampacity(0.3).unwrap(), crate::rating::ampacity(0.75).unwrap());
    let amps = thin + 0.5;
    assert!(amps < thick);
    let (p, _) = cabled([None, None], 1.0, amps);
    assert!(of(&run(&p), AcCode::WireAmpacity).is_empty());
    // 太い芯が先でも後でも、細い芯だけを指摘する
    for (sizes, core) in [([None, Some(0.3)], "2"), ([Some(0.3), None], "1")] {
        let (p, id) = cabled(sizes, 1.0, amps);
        let r = run(&p);
        let found = of(&r, AcCode::WireAmpacity);
        assert_eq!(found.len(), 1, "{:#?}", r.findings);
        assert!(found[0].contains(&format!("ケーブル W1 の芯 {core} (0.3sq)")), "{}", found[0]);
        let wire = r.wires.iter().find(|w| w.entity_id == id).unwrap();
        assert_eq!(wire.limit, Some(thin), "負荷の表示は、余裕のない芯の値");
    }
    let (p, _) = cabled([Some(0.3), Some(0.3)], 1.0, amps);
    assert_eq!(of(&run(&p), AcCode::WireAmpacity).len(), 2, "超えた芯はすべて指摘する");
}

/// The voltage drop through a cable uses the size of each core.
/// ケーブルの電圧降下は、芯ごとの太さで計算します。
#[test]
fn the_drop_uses_the_size_of_each_core() {
    // 17.8 × 10m × 1A × (1/0.75 + 1/0.3) / 1000 = 0.83067V、200V の 0.41533%。電線 0.001m の分は無視できる
    let (p, _) = cabled([None, Some(0.3)], 10.0, 1.0);
    let found = sink(&run(&p), "H1").1.unwrap();
    assert!((found - 0.415333).abs() < 1e-3, "{found}");
}

/// An on-delay timer with an alternating coil is calculated with its timed contacts before the set time, says so, and operating the timer switches them.
/// 交流のコイルの限時動作タイマは、限時接点を経過前の状態で計算して知らせます。タイマを操作すると切り替えます。
#[test]
fn an_alternating_on_delay_timer_waits_to_be_operated() {
    let mut p = project();
    source1(&mut p, 1.0, 2.0);
    part(&mut p, "timer_on_coil", "K1", "AC200V", &[("current_a", "0.02")], &[("A1", "U", 1.0, 2.0), ("A2", "V", 1.0, 2.0)]);
    part(&mut p, "timer_on_contact_no", "K1", "", &[], &[("1", "U", 1.0, 2.0), ("2", "U1", 1.0, 2.0)]);
    load1(&mut p, "H1", &[("current_a", "1")], ("U1", "V"), 1.0, 2.0);
    let drawn = calculate(&p, &DeckOptions::default());
    not_judged(&drawn, "K1: 限時接点は、設定時間の経過前の状態で計算しています");
    assert!(of(&drawn, AcCode::NotJudged).iter().all(|m| !m.contains("交流のコイル")), "{:#?}", drawn.findings);
    not_judged(&drawn, "H1: 開いている接点か開閉器の先");
    let operated = calculate(&p, &DeckOptions { operated: vec!["K1".into()], ..Default::default() });
    close(sink(&operated, "H1").0, 1.0);
}

/// An on-delay contact on an alternating contactor coil, such as a timer block, is said to be calculated before the set time, not only for a timer coil.
/// 交流の電磁接触器のコイルに付けた限時動作の接点 (タイマブロックなど) も、設定時間の経過前の状態で計算したことを知らせます。
#[test]
fn an_on_delay_contact_on_an_alternating_contactor_is_named() {
    let mut p = project();
    source1(&mut p, 1.0, 2.0);
    part(&mut p, "relay_coil", "K1", "AC200V", &[("current_a", "0.02")], &[("A1", "U", 1.0, 2.0), ("A2", "V", 1.0, 2.0)]);
    part(&mut p, "timer_on_contact_no", "K1", "", &[], &[("1", "U", 1.0, 2.0), ("2", "U1", 1.0, 2.0)]);
    load1(&mut p, "H1", &[("current_a", "1")], ("U1", "V"), 1.0, 2.0);
    let drawn = calculate(&p, &DeckOptions::default());
    not_judged(&drawn, "K1: 限時接点は、設定時間の経過前の状態で計算しています");
    assert!(of(&drawn, AcCode::NotJudged).iter().all(|m| !m.contains("交流のコイル")), "{:#?}", drawn.findings);
}

/// A six-terminal motor on an alternating supply is listed as not judged with the reason, never as a load of its first two terminals.
/// 交流の電源につながる6端子の電動機は、理由を付けて未判定にします。最初の2端子の負荷にはしません。
#[test]
fn a_six_terminal_motor_is_not_judged() {
    let mut p = project();
    source3(&mut p, 1.0, 2.0);
    let leads = [("U1", "R"), ("V1", "S"), ("W1", "T"), ("U2", "X"), ("V2", "Y"), ("W2", "Z")].map(|(no, net)| (no, net, 1.0, 2.0));
    part(&mut p, "motor_3ph_6t", "M1", "", &[("current_a", "5")], &leads);
    let r = run(&p);
    not_judged(&r, "M1: 6端子の電動機は、結線 (スター、デルタ) ごとの計算に対応していないため、判定していません");
    assert!(r.sinks.iter().filter(|s| s.reference == "M1").all(|s| s.amps.is_none()), "{:?}", r.sinks);
}

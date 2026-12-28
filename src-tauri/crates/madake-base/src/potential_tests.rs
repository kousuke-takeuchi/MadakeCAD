//! [`crate::potential`] のテスト: ネットの電位と、電位の食い違い。

use std::collections::BTreeMap;

use uuid::Uuid;

use crate::cable::test_support::{insert, wire};
use crate::command::{Command, Engine};
use crate::geometry::Point;
use crate::model::*;
use crate::potential::{potential_list, project_potentials, FactSource, NetPotential, PotentialList, PotentialRow, Origin, Pole, PotentialDef, PotentialKind, PowerSystem, Potentials, POTENTIAL_ATTR};
use crate::symbol::sheet_symbol_defs;
use crate::EntityId;

fn project(count: usize) -> Project {
    let mut p = Project::new("t");
    p.sheets = (1..=count).map(|i| Sheet::new(&i.to_string(), PaperSize::A3, Orientation::Landscape)).collect();
    p
}

fn label_with(sheet: &mut Sheet, name: &str, at: Point, potential: Option<&str>) -> EntityId {
    let attrs = potential.map(|v| (POTENTIAL_ATTR.to_string(), v.to_string())).into_iter().collect();
    insert(sheet, Entity::NetLabel(NetLabel { id: Uuid::new_v4(), at, name: name.into(), rotation: 0, attrs }))
}

/// シート `index` に部品を置き、ピンから短い電線を引いて、その先にネットラベルを付ける。
fn part(p: &mut Project, index: usize, symbol_id: &str, reference: &str, value: &str, attrs: &[(&str, &str)], nets: &[(&str, &str)]) -> EntityId {
    let sheet = &mut p.sheets[index];
    let x = 50.0 + 60.0 * sheet.entities.len() as f64;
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
        let dir = def.pins.iter().find(|p| p.number == *no).expect("ピン").dir;
        let (dx, dy) = match dir {
            crate::symbol::PinDir::Left => (-5.0, 0.0),
            crate::symbol::PinDir::Right => (5.0, 0.0),
            crate::symbol::PinDir::Up => (0.0, -5.0),
            crate::symbol::PinDir::Down => (0.0, 5.0),
        };
        let end = Point::new(at.x + dx, at.y + dy);
        insert(sheet, Entity::Wire(wire(&[(at.x, at.y), (end.x, end.y)])));
        label_with(sheet, net, end, None);
    }
    id
}

/// ネット名 `name` に、電位の指定を付けたラベルを置く。
fn define(p: &mut Project, index: usize, name: &str, potential: &str) -> EntityId {
    let sheet = &mut p.sheets[index];
    let y = 300.0 + 10.0 * sheet.entities.len() as f64;
    insert(sheet, Entity::Wire(wire(&[(10.0, y), (20.0, y)])));
    label_with(sheet, name, Point::new(20.0, y), Some(potential))
}

fn net<'a>(r: &'a Potentials, name: &str) -> &'a NetPotential {
    r.nets.iter().find(|n| n.name == name).unwrap_or_else(|| panic!("ネット {name}: {:?}", r.nets))
}

fn messages(r: &Potentials) -> Vec<&str> {
    r.conflicts.iter().map(|d| d.message.as_str()).collect()
}

const P24: &str = r#"{"kind":"dc","nominal_v":24.0,"pole":"plus"}"#;
const N24: &str = r#"{"kind":"dc","nominal_v":0.0,"pole":"minus"}"#;

/// A battery gives its positive net its voltage and its negative net 0 V, as a DC supply.
/// 電池は、+側のネットに電源の電圧、−側のネットに0Vの直流の電位を与えます。
#[test]
fn a_battery_gives_two_dc_potentials() {
    let mut p = project(1);
    part(&mut p, 0, "battery", "BT1", "DC24V", &[], &[("1", "A"), ("2", "B")]);
    let r = project_potentials(&p);
    let (a, b) = (net(&r, "A"), net(&r, "B"));
    assert_eq!((a.kind, a.pole, a.nominal_v, a.system), (PotentialKind::Dc, Some(Pole::Plus), Some(24.0), Some(PowerSystem::Dc)));
    assert_eq!((b.kind, b.pole, b.nominal_v), (PotentialKind::Dc, Some(Pole::Minus), Some(0.0)));
    assert_eq!((a.origin, a.supplies.as_slice()), (Origin::Supply, ["BT1".to_string()].as_slice()));
    assert!(r.conflicts.is_empty(), "{:?}", messages(&r));
}

/// A single-phase AC source gives a phase net and a neutral net.
/// 単相の交流電源は、相のネットと中性線のネットを与えます。
#[test]
fn an_ac_source_gives_a_phase_and_a_neutral() {
    let mut p = project(1);
    part(&mut p, 0, "ac_source", "G1", "AC100V", &[], &[("1", "U"), ("2", "V")]);
    let r = project_potentials(&p);
    let (u, v) = (net(&r, "U"), net(&r, "V"));
    assert_eq!((u.kind, u.pole, u.nominal_v, u.system), (PotentialKind::Ac, Some(Pole::L), Some(100.0), Some(PowerSystem::Ac1)));
    assert_eq!((v.pole, v.nominal_v), (Some(Pole::N), Some(0.0)));
}

/// A three-phase source gives L1, L2, L3 with the line voltage, the neutral and the protective earth.
/// 三相の交流電源は、線間電圧を持つL1・L2・L3と、中性線、保護接地を与えます。
#[test]
fn a_three_phase_source_gives_three_phases() {
    let mut p = project(1);
    part(&mut p, 0, "ac3_source", "G1", "AC200V", &[], &[("L1", "R"), ("L2", "S"), ("L3", "T"), ("N", "X"), ("PE", "Y")]);
    let r = project_potentials(&p);
    for (name, pole) in [("R", Pole::L1), ("S", Pole::L2), ("T", Pole::L3)] {
        let n = net(&r, name);
        assert_eq!((n.kind, n.pole, n.nominal_v, n.system), (PotentialKind::Ac, Some(pole), Some(200.0), Some(PowerSystem::Ac3)), "{name}");
    }
    assert_eq!(net(&r, "Y").kind, PotentialKind::Pe);
    assert!(r.conflicts.is_empty(), "{:?}", messages(&r));
}

/// A potential entered on a label is the potential of the whole net on every sheet, and a power symbol carries one the same way.
/// ラベルに指定した電位は、全シートのそのネットの電位になり、電源の印の指定も同じように使います。
#[test]
fn an_entered_potential_applies_to_the_whole_net() {
    let mut p = project(2);
    part(&mut p, 0, "lamp", "H1", "", &[], &[("1", "P24")]);
    define(&mut p, 1, "P24", P24);
    part(&mut p, 1, "power_rail", "", "V5", &[(POTENTIAL_ATTR, r#"{"kind":"dc","nominal_v":5.0}"#)], &[("1", "V5")]);
    part(&mut p, 1, "lamp", "H2", "", &[], &[("1", "V5")]);
    let r = project_potentials(&p);
    let n = net(&r, "P24");
    assert_eq!((n.kind, n.nominal_v, n.origin, n.sheets.len()), (PotentialKind::Dc, Some(24.0), Origin::Entered, 2));
    assert_eq!(net(&r, "V5").nominal_v, Some(5.0));
}

/// Names alone never give a potential: L1, N, E, P10 and COM stay unknown.
/// ネット名だけでは電位を決めません。L1・N・E・P10・COMは不明のままです。
#[test]
fn a_name_alone_gives_no_potential() {
    let mut p = project(1);
    for (i, name) in ["L1", "N", "E", "P10", "COM"].into_iter().enumerate() {
        part(&mut p, 0, "lamp", &format!("H{i}"), "", &[], &[("1", name)]);
    }
    let r = project_potentials(&p);
    assert!(r.nets.iter().all(|n| n.kind == PotentialKind::Unknown && n.origin == Origin::Unknown), "{:?}", r.nets);
    assert!(r.conflicts.is_empty());
}

/// Two entered voltages on one net are an error that names both values and both sheets.
/// 1つのネットに異なる電圧を指定すると、両方の値とシートを示すエラーになります。
#[test]
fn two_entered_potentials_on_one_net_are_an_error() {
    let mut p = project(2);
    define(&mut p, 0, "P", P24);
    define(&mut p, 1, "P", N24);
    let r = project_potentials(&p);
    assert_eq!(r.conflicts.len(), 1);
    let d = &r.conflicts[0];
    assert_eq!((d.code.as_str(), d.entity_ids.len()), ("potential.conflict", 2));
    for word in ["24 V", "0 V", "シート「1」", "シート「2」"] {
        assert!(d.message.contains(word), "{word}: {}", d.message);
    }
}

/// Joining the two poles of one source, a DC and an AC supply, or two phases is an error.
/// 1つの電源の+と−、直流と交流の電源、または異なる相をつなぐとエラーになります。
#[test]
fn joining_different_supply_potentials_is_an_error() {
    let mut short = project(1);
    part(&mut short, 0, "battery", "BT1", "DC24V", &[], &[("1", "A"), ("2", "A")]);
    let mut mixed = project(1);
    part(&mut mixed, 0, "battery", "BT1", "DC24V", &[], &[("1", "A"), ("2", "B")]);
    part(&mut mixed, 0, "ac_source", "G1", "AC100V", &[], &[("1", "A"), ("2", "C")]);
    let mut phases = project(1);
    part(&mut phases, 0, "ac3_source", "G1", "AC200V", &[], &[("L1", "A"), ("L2", "A")]);
    for p in [short, mixed, phases] {
        assert_eq!(project_potentials(&p).conflicts.len(), 1);
    }
}

/// Batteries in series or in parallel with the same polarity, and a protective earth on the 0 V side, are not errors.
/// 直列の電池、同じ向きの並列の電池、0V側の保護接地は、エラーにしません。
#[test]
fn ordinary_dc_arrangements_are_not_errors() {
    let mut p = project(1);
    part(&mut p, 0, "battery", "BT1", "DC24V", &[], &[("1", "M"), ("2", "G")]);
    part(&mut p, 0, "battery", "BT2", "DC24V", &[], &[("1", "H"), ("2", "M")]);
    part(&mut p, 0, "battery", "BT3", "DC24V", &[], &[("1", "M"), ("2", "G")]);
    part(&mut p, 0, "earth_protective", "", "", &[], &[("1", "G")]);
    let r = project_potentials(&p);
    assert!(r.conflicts.is_empty(), "{:?}", messages(&r));
}

/// Voltages entered on both sides of a source must differ by its voltage.
/// 電源の両側に電圧を指定したときは、その差が電源の電圧と合わなければエラーになります。
#[test]
fn entered_voltages_must_match_the_source_between_them() {
    let mut p = project(1);
    part(&mut p, 0, "battery", "BT1", "DC48V", &[], &[("1", "A"), ("2", "B")]);
    define(&mut p, 0, "A", P24);
    define(&mut p, 0, "B", N24);
    let r = project_potentials(&p);
    assert_eq!(r.conflicts.len(), 1, "{:?}", messages(&r));
    assert!(r.conflicts[0].message.contains("48 V"), "{}", r.conflicts[0].message);
}

/// When both sides of a source are given the same voltage, the error names the source voltage, the entered difference and both sides, and selects all three.
/// 電源の両側に同じ電圧を指定すると、エラーは電源の電圧、指定の差、両側の場所を示し、3つとも選択できます。
#[test]
fn the_same_voltage_on_both_sides_of_a_source_names_what_conflicts() {
    let mut p = project(1);
    let source = part(&mut p, 0, "battery", "PS1", "DC24V", &[], &[("1", "P24"), ("2", "N24")]);
    let plus = define(&mut p, 0, "P24", P24);
    let minus = define(&mut p, 0, "N24", P24);
    let r = project_potentials(&p);
    assert_eq!(r.conflicts.len(), 1, "{:?}", messages(&r));
    let d = &r.conflicts[0];
    assert_eq!((d.code.as_str(), d.severity), ("potential.conflict", crate::verify::Severity::Error));
    assert_eq!(d.entity_ids, [plus, minus, source]);
    for word in ["電源PS1", "電源の電圧は 24 V", "指定の差は 0 V", "+側は 直流 + 24 V (シート「1」のネットラベル「P24」)", "−側は 直流 + 24 V (シート「1」のネットラベル「N24」)"] {
        assert!(d.message.contains(word), "{word}: {}", d.message);
    }
    assert!(!d.message.contains("と 直流"), "同じ文字の電位を並べない: {}", d.message);
}

/// A phase follows a breaker to the net behind it, and two supplies that could reach one net through switches are not an error.
/// 相の電位は遮断器の先のネットに引き継ぎ、接点を通じて2つの電源が届くネットはエラーにせず不明にします。
#[test]
fn a_potential_follows_protective_devices_without_raising_errors() {
    let mut p = project(1);
    part(&mut p, 0, "ac3_source", "G1", "AC200V", &[], &[("L1", "R"), ("L2", "S"), ("L3", "T")]);
    part(&mut p, 0, "breaker_1p", "QF1", "", &[], &[("1", "R"), ("2", "R2")]);
    part(&mut p, 0, "switch_spst", "SW1", "", &[], &[("1", "R"), ("2", "X")]);
    part(&mut p, 0, "switch_spst", "SW2", "", &[], &[("1", "S"), ("2", "X")]);
    let r = project_potentials(&p);
    let n = net(&r, "R2");
    assert_eq!((n.pole, n.nominal_v, n.origin), (Some(Pole::L1), Some(200.0), Origin::Followed));
    assert_eq!(net(&r, "X").pole, None);
    assert!(r.conflicts.is_empty(), "{:?}", messages(&r));
}

/// A rectifier or a transformer in a drawing never raises a conflict by itself.
/// 整流器や変圧器を置いただけでは、電位の食い違いにしません。
#[test]
fn a_rectifier_or_transformer_raises_no_conflict() {
    let mut p = project(1);
    part(&mut p, 0, "battery", "BT1", "DC24V", &[], &[("1", "A"), ("2", "B")]);
    part(&mut p, 0, "rectifier_bridge", "D1", "", &[], &[("1", "A"), ("2", "B"), ("3", "C"), ("4", "D")]);
    part(&mut p, 0, "transformer", "T1", "", &[], &[("1", "A"), ("2", "B")]);
    let r = project_potentials(&p);
    assert!(r.conflicts.is_empty(), "{:?}", messages(&r));
    assert_eq!(net(&r, "C").kind, PotentialKind::Dc);
}

/// A potential whose fields do not fit its kind is refused.
/// 種類に合わない項目を持つ電位の指定は受け付けません。
#[test]
fn a_potential_definition_is_checked() {
    let def = |kind, nominal_v, pole| PotentialDef { kind, nominal_v, pole };
    assert!(def(PotentialKind::Dc, Some(-15.0), Some(Pole::Minus)).validate().is_ok());
    assert!(def(PotentialKind::Ac, Some(200.0), Some(Pole::L2)).validate().is_ok());
    assert!(def(PotentialKind::Dc, None, Some(Pole::L1)).validate().is_err());
    assert!(def(PotentialKind::Ac, Some(-1.0), None).validate().is_err());
    assert!(def(PotentialKind::Pe, Some(0.0), None).validate().is_err());
    assert!(def(PotentialKind::Dc, Some(f64::NAN), None).validate().is_err());
}

/// Setting a potential writes it on the label, undo puts the label back, and clearing removes it.
/// 電位を指定するとラベルに書き込み、元に戻すと指定前の状態になり、解除すると指定が消えます。
#[test]
fn set_potential_is_one_undo_step() {
    let mut p = project(1);
    let id = define(&mut p, 0, "P24", "");
    let sheet_id = p.sheets[0].id;
    let mut engine = Engine::new(p);
    let read = |e: &Engine| match &e.project().sheets[0].entities[&id] {
        Entity::NetLabel(l) => PotentialDef::of(&l.attrs),
        _ => unreachable!(),
    };
    let potential = Some(PotentialDef { kind: PotentialKind::Dc, nominal_v: Some(24.0), pole: Some(Pole::Plus) });
    engine.execute(Command::SetPotential { sheet_id, id, potential: potential.clone() }).unwrap();
    assert_eq!(read(&engine), potential.clone().map(Ok));
    engine.execute(Command::SetPotential { sheet_id, id, potential: None }).unwrap();
    assert_eq!(read(&engine), None);
    engine.undo().unwrap();
    assert_eq!(read(&engine), potential.map(Ok));
    engine.undo().unwrap();
    assert_eq!(read(&engine), None);
}

/// A potential is refused on a part that is not a label or a power symbol, and when its fields do not fit.
/// ラベルでも電源の印でもない部品と、項目が合わない指定は受け付けません。
#[test]
fn set_potential_refuses_other_targets_and_bad_fields() {
    let mut p = project(1);
    let lamp = part(&mut p, 0, "lamp", "H1", "", &[], &[]);
    let id = define(&mut p, 0, "P24", "");
    let sheet_id = p.sheets[0].id;
    let mut engine = Engine::new(p);
    let good = PotentialDef { kind: PotentialKind::Dc, nominal_v: Some(24.0), pole: None };
    let bad = PotentialDef { kind: PotentialKind::Pe, nominal_v: Some(24.0), pole: None };
    assert!(engine.execute(Command::SetPotential { sheet_id, id: lamp, potential: Some(good) }).is_err());
    assert!(engine.execute(Command::SetPotential { sheet_id, id, potential: Some(bad) }).is_err());
    assert_eq!(engine.undo_depth(), 0);
}

/// Verification reports a potential conflict once, for one sheet and for the whole project.
/// 検証は、電位の食い違いをシート1枚でもプロジェクト全体でも1件だけ指摘します。
#[test]
fn verification_reports_the_conflict_once() {
    let mut p = project(1);
    define(&mut p, 0, "P", P24);
    define(&mut p, 0, "P", N24);
    let count = |d: &[crate::verify::Diagnostic]| d.iter().filter(|d| d.code == "potential.conflict").count();
    assert_eq!(count(&crate::verify::verify_project(&p)), 1);
    let defs = sheet_symbol_defs(&p.sheets[0]);
    assert_eq!(count(&crate::verify::verify_sheet(&p.sheets[0], &defs)), 1);
}

const PE: &str = r#"{"kind":"pe"}"#;

/// The neutral and the protective earth joined at the source, an earthed 0 V beside an earthed neutral, and an earthed inverter output are not errors.
/// 電源でつないだ中性線と保護接地、接地した0Vと中性線、接地したインバータの出力は、エラーにしません。
#[test]
fn ordinary_earthing_is_not_an_error() {
    let mut pen = project(1);
    part(&mut pen, 0, "ac3_source", "G1", "AC200V", &[], &[("L1", "R"), ("N", "X"), ("PE", "X")]);
    let mut common = project(1);
    part(&mut common, 0, "battery", "BT1", "DC24V", &[], &[("1", "P"), ("2", "E")]);
    part(&mut common, 0, "ac_source", "G1", "AC100V", &[], &[("1", "U"), ("2", "E")]);
    part(&mut common, 0, "earth_protective", "", "", &[], &[("1", "E")]);
    let mut entered = project(2);
    define(&mut entered, 0, "E", N24);
    define(&mut entered, 1, "E", PE);
    let mut neutral = project(1);
    define(&mut neutral, 0, "E", r#"{"kind":"ac","pole":"n"}"#);
    define(&mut neutral, 0, "E", PE);
    for p in [pen, common, entered, neutral] {
        let r = project_potentials(&p);
        assert!(r.conflicts.is_empty(), "{:?}", messages(&r));
    }
}

/// Without an earth on it, a net that joins a DC 0 V to an AC neutral is an error, and so is an earth on a phase or on an entered 24 V.
/// 接地のないネットで直流の0Vと交流の中性線をつなぐとエラーです。相や、指定した24Vを接地してもエラーです。
#[test]
fn wrong_joins_with_earth_or_neutral_are_errors() {
    let mut neutral = project(1);
    part(&mut neutral, 0, "battery", "BT1", "DC24V", &[], &[("1", "P"), ("2", "E")]);
    part(&mut neutral, 0, "ac_source", "G1", "AC100V", &[], &[("1", "U"), ("2", "E")]);
    let mut phase = project(1);
    part(&mut phase, 0, "ac3_source", "G1", "AC200V", &[], &[("L1", "R"), ("PE", "R")]);
    let mut plus = project(1);
    define(&mut plus, 0, "P", P24);
    define(&mut plus, 0, "P", PE);
    for p in [neutral, phase, plus] {
        assert_eq!(project_potentials(&p).conflicts.len(), 1);
    }
}

/// An entered voltage that differs from the AC source on the net is an error, and an entered single-phase L agrees with any phase.
/// 指定した電圧が、そのネットの交流電源の電圧と違えばエラーです。相を決めないLの指定は、どの相とも食い違いません。
#[test]
fn an_entered_ac_voltage_must_match_the_source() {
    let mut p = project(1);
    part(&mut p, 0, "ac_source", "G1", "AC200V", &[], &[("1", "U"), ("2", "V")]);
    define(&mut p, 0, "U", r#"{"kind":"ac","nominal_v":100.0}"#);
    let r = project_potentials(&p);
    assert_eq!(r.conflicts.len(), 1);
    assert!(r.conflicts[0].message.contains("100 V") && r.conflicts[0].message.contains("200 V"), "{:?}", messages(&r));
    let mut same = project(2);
    define(&mut same, 0, "R", r#"{"kind":"ac","nominal_v":200.0,"pole":"l"}"#);
    define(&mut same, 1, "R", r#"{"kind":"ac","nominal_v":200.0,"pole":"l1"}"#);
    assert!(project_potentials(&same).conflicts.is_empty());
}

/// An entered voltage on the positive net alone is checked against the DC source, but not when the source may be one of several in series.
/// +側だけに指定した電圧も直流電源の電圧と比べます。ただし、直列の電源の1つかもしれないときは比べません。
#[test]
fn an_entered_positive_voltage_is_checked_without_the_negative_one() {
    for (volts, errors) in [("DC48V", 1), ("DC12V", 1), ("DC24V", 0), ("", 0)] {
        let mut p = project(1);
        part(&mut p, 0, "battery", "BT1", volts, &[], &[("1", "A"), ("2", "B")]);
        define(&mut p, 0, "A", P24);
        let r = project_potentials(&p);
        assert_eq!(r.conflicts.len(), errors, "{volts}: {:?}", messages(&r));
    }
    // ヒューズをはさんだ直列の電池
    let mut series = project(1);
    part(&mut series, 0, "battery", "BT1", "DC12V", &[], &[("1", "M"), ("2", "G")]);
    part(&mut series, 0, "fuse", "F1", "5A", &[], &[("1", "M"), ("2", "M2")]);
    part(&mut series, 0, "battery", "BT2", "DC12V", &[], &[("1", "A"), ("2", "M2")]);
    define(&mut series, 0, "A", P24);
    let r = project_potentials(&series);
    assert!(r.conflicts.is_empty(), "{:?}", messages(&r));
}

/// Sources of different voltage in parallel are a warning that names both. Equal voltages, or a voltage that is not entered, are not.
/// 電圧の違う電源を並列につなぐと、両方を示す警告になります。同じ電圧や、電圧の指定がない電源では警告しません。
#[test]
fn parallel_sources_of_different_voltage_are_a_warning() {
    for (symbol, first, second, warnings) in [
        ("battery", "DC24V", "DC12V", 1),
        ("battery", "DC24V", "DC24V", 0),
        ("battery", "DC24V", "", 0),
        ("ac_source", "AC200V", "AC100V", 1),
    ] {
        let mut p = project(2);
        part(&mut p, 0, symbol, "S1", first, &[], &[("1", "A"), ("2", "B")]);
        part(&mut p, 1, symbol, "S2", second, &[], &[("1", "A"), ("2", "B")]);
        let r = project_potentials(&p);
        assert_eq!(r.conflicts.len(), warnings, "{symbol} {second}: {:?}", messages(&r));
        for d in &r.conflicts {
            assert_eq!(d.severity, crate::diagnostic::Severity::Warning);
            assert!(d.message.contains("S1") && d.message.contains("S2"), "{}", d.message);
        }
    }
}

/// The outputs of an AC converter may be earthed, but joining the two output terminals is an error.
/// 交流を出力する変換器の出力は接地できますが、2つの出力端子をつなぐとエラーになります。
#[test]
fn an_ac_converter_output_may_be_earthed_but_not_shorted() {
    for (nets, errors) in [(["A", "E"], 0), (["A", "A"], 1)] {
        let mut p = project(1);
        part(&mut p, 0, "earth_protective", "", "", &[], &[("1", "E")]);
        let sheet = &mut p.sheets[0];
        let s = SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: "u_inv".into(),
            at: Point::new(400.0, 100.0),
            rotation: 0,
            mirror: false,
            reference: "INV1".into(),
            value: String::new(),
            attrs: [("v_out".to_string(), "AC100V".to_string())].into(),
        };
        insert(sheet, Entity::Symbol(s));
        for (net, y) in nets.into_iter().zip([100.0, 110.0]) {
            label_with(sheet, net, Point::new(420.0, y), None);
        }
        let defs = |sheet: &Sheet| {
            let mut defs = sheet_symbol_defs(sheet);
            let pins = [("i+", 0.0, 0.0), ("i-", 0.0, 10.0), ("o+", 20.0, 0.0), ("o-", 20.0, 10.0)];
            defs.push(crate::sim::tests::role_def("u_inv", crate::symbol::SimRole::Converter, &pins, &["i+", "i-", "o+", "o-"]));
            defs
        };
        let r = crate::potential::potentials_with(&p, &defs);
        assert_eq!(r.conflicts.len(), errors, "{:?}", messages(&r));
    }
}

/// A net with a conflict stays unknown and does not take the potential of the net behind a breaker.
/// 食い違いのあるネットは不明のままで、遮断器の先のネットの電位を引き継ぎません。
#[test]
fn a_net_with_a_conflict_stays_unknown() {
    let mut p = project(1);
    part(&mut p, 0, "battery", "BT1", "DC24V", &[], &[("1", "A"), ("2", "B")]);
    part(&mut p, 0, "ac_source", "G1", "AC100V", &[], &[("1", "A"), ("2", "C")]);
    part(&mut p, 0, "ac_source", "G2", "AC100V", &[], &[("1", "D"), ("2", "E")]);
    part(&mut p, 0, "breaker_1p", "QF1", "", &[], &[("1", "A"), ("2", "D")]);
    part(&mut p, 0, "breaker_1p", "QF2", "", &[], &[("1", "A"), ("2", "F")]);
    let r = project_potentials(&p);
    assert_eq!(r.conflicts.len(), 1);
    assert_eq!((net(&r, "A").kind, net(&r, "F").kind), (PotentialKind::Unknown, PotentialKind::Unknown));
}

/// A potential reaches the net behind a terminal jumper and a cable core on another sheet, so a wrong join there is reported.
/// 電位は、端子台のジャンパと、別のシートの区間ケーブルの芯の先にも届きます。そこで食い違うとエラーになります。
#[test]
fn jumpers_and_cable_cores_carry_a_potential() {
    use crate::cable::test_support::{core, pin_end, run_cable};
    let mut p = project(2);
    part(&mut p, 0, "battery", "BT1", "DC24V", &[], &[("1", "A"), ("2", "B")]);
    part(&mut p, 0, "terminal_block_3p", "TB1", "", &[("jumpers", "1-2")], &[("1", "A"), ("2", "C")]);
    let a = part(&mut p, 1, "terminal_block_3p", "TB2", "", &[], &[("1", "C")]);
    let b = part(&mut p, 1, "terminal_block_3p", "TB3", "", &[], &[("1", "D")]);
    insert(&mut p.sheets[1], run_cable("W1", 0.75, vec![core("1", "red", pin_end(a, "1"), pin_end(b, "1"))]));
    let r = project_potentials(&p);
    assert!(r.conflicts.is_empty(), "{:?}", messages(&r));
    assert_eq!(r.nets.iter().filter(|n| n.nominal_v == Some(24.0)).count(), 1, "{:?}", r.nets);
    part(&mut p, 1, "ac_source", "G1", "AC100V", &[], &[("1", "D"), ("2", "E")]);
    let r = project_potentials(&p);
    assert_eq!(r.conflicts.len(), 1, "{:?}", messages(&r));
    for word in ["シート「1」のBT1", "シート「2」のG1"] {
        assert!(r.conflicts[0].message.contains(word), "{}", r.conflicts[0].message);
    }
}

/// Copies of a label, a duplicated sheet and a tidy variant repeat the same potential, so none of them is a conflict.
/// ラベルの写し、複製したシート、整えバリアントは同じ電位を持つので、食い違いになりません。
#[test]
fn copies_of_a_potential_are_not_conflicts() {
    let mut p = project(1);
    let id = define(&mut p, 0, "P24", P24);
    let sheet_id = p.sheets[0].id;
    let mut engine = Engine::new(p);
    let Entity::NetLabel(mut copy) = engine.project().sheets[0].entities[&id].clone() else { unreachable!() };
    (copy.id, copy.at) = (Uuid::new_v4(), Point::new(200.0, 200.0));
    engine.execute(Command::AddEntity { sheet_id, entity: Entity::NetLabel(copy) }).unwrap();
    engine.execute(Command::DuplicateSheet { sheet_id, name: None }).unwrap();
    let mut p = engine.project().clone();
    let mut variant = p.sheets[0].clone();
    (variant.id, variant.variant_of) = (Uuid::new_v4(), Some(sheet_id));
    p.sheets.push(variant);
    let r = project_potentials(&p);
    assert!(r.conflicts.is_empty(), "{:?}", messages(&r));
    // 複製したシートのラベルは名前が変わることがあるが、電位は同じ
    assert_eq!(r.nets.iter().map(|n| n.labels.len()).sum::<usize>(), 4, "{:?}", r.nets);
    assert!(r.nets.iter().all(|n| n.nominal_v == Some(24.0)), "{:?}", r.nets);
}

/// Undoing and redoing a potential on a power symbol restores the project exactly, and the same potential again adds no undo step.
/// 電源の印の電位の指定を元に戻すと、図面は完全に元どおりになり、やり直すと同じ結果になります。同じ指定の繰り返しは履歴を増やしません。
#[test]
fn undo_and_redo_of_a_potential_are_exact() {
    let mut p = project(1);
    let id = part(&mut p, 0, "power_rail", "", "V5", &[("memo", "x"), (POTENTIAL_ATTR, "broken")], &[("1", "V5")]);
    let sheet_id = p.sheets[0].id;
    let mut engine = Engine::new(p);
    let text = |e: &Engine| serde_json::to_string(e.project()).unwrap();
    let before = text(&engine);
    let set = Command::SetPotential { sheet_id, id, potential: Some(PotentialDef { kind: PotentialKind::Dc, nominal_v: Some(5.0), pole: None }) };
    engine.execute(set.clone()).unwrap();
    let after = text(&engine);
    engine.execute(set).unwrap();
    assert_eq!(engine.undo_depth(), 1);
    engine.undo().unwrap();
    assert_eq!(text(&engine), before);
    engine.redo().unwrap();
    assert_eq!(text(&engine), after);
}

/// A single-phase source drawn between two phases takes the phase entered on its second terminal instead of N.
/// 2つの相の間に描いた単相電源は、2番の端子をNとせず、そこに指定した相を使います。
#[test]
fn an_entered_phase_overrides_the_neutral_of_a_single_phase_source() {
    let mut p = project(1);
    part(&mut p, 0, "ac_source", "G1", "AC200V", &[], &[("1", "U"), ("2", "V")]);
    define(&mut p, 0, "U", r#"{"kind":"ac","nominal_v":200.0,"pole":"l1"}"#);
    define(&mut p, 0, "V", r#"{"kind":"ac","nominal_v":200.0,"pole":"l2"}"#);
    let r = project_potentials(&p);
    assert_eq!(net(&r, "V").pole, Some(Pole::L2));
    assert!(r.conflicts.is_empty(), "{:?}", messages(&r));
    assert!(!net(&r, "V").conflicted);
}

/// A net whose potentials disagree is marked as conflicted.
/// 電位が食い違うネットには、不一致の印が付きます。
#[test]
fn a_conflicted_net_is_marked() {
    let mut p = project(1);
    part(&mut p, 0, "battery", "BT1", "DC24V", &[], &[("1", "A"), ("2", "B")]);
    define(&mut p, 0, "A", r#"{"kind":"ac","nominal_v":100.0,"pole":"l"}"#);
    let r = project_potentials(&p);
    assert!(net(&r, "A").conflicted);
    assert!(!net(&r, "B").conflicted);
}

fn row<'a>(list: &'a PotentialList, name: &str) -> &'a PotentialRow {
    list.nets.iter().find(|n| n.net.name == name).unwrap_or_else(|| panic!("ネット {name}: {:?}", list.nets))
}

/// Selecting a row of the potential list goes to the label that holds the entered potential, before other labels and wires.
/// 電位の一覧の行を選ぶと、ほかのラベルや配線より先に、電位を指定したラベルを選びます。
#[test]
fn a_row_points_at_the_label_with_the_entered_potential() {
    let mut p = project(2);
    part(&mut p, 0, "lamp", "H1", "", &[], &[("1", "P24")]);
    let entered = define(&mut p, 1, "P24", P24);
    let list = potential_list(&p);
    let r = row(&list, "P24");
    assert_eq!(r.sheet_ids, [p.sheets[0].id, p.sheets[1].id]);
    assert!(r.targets.contains(&crate::potential::LabelRef { sheet_id: p.sheets[1].id, entity_id: entered }), "{:?}", r.targets);
    assert_eq!(r.targets.len(), 2);
    assert_eq!(r.wires.values().map(Vec::len).sum::<usize>(), 2);
    assert!(r.sheet_ids.iter().all(|id| r.wires.contains_key(id)));
    assert!(!r.unnamed && r.facts.is_empty());
}

/// A net with no label and no wire number is listed as unnamed with one of its pins, and selecting it goes to a wire.
/// ラベルも線番もないネットは、名前のないネットとしてピンを1つ添えて一覧にし、選ぶと配線を選びます。
#[test]
fn an_unnamed_net_is_told_apart_by_a_pin() {
    let mut p = project(1);
    let a = part(&mut p, 0, "lamp", "H1", "", &[], &[]);
    let b = part(&mut p, 0, "lamp", "H2", "", &[], &[]);
    let sheet = &mut p.sheets[0];
    let defs = sheet_symbol_defs(sheet);
    let pin = |id: EntityId, no: &str| {
        let Entity::Symbol(s) = &sheet.entities[&id] else { panic!("シンボル") };
        let def = defs.iter().find(|d| d.id == s.symbol_id).expect("同梱シンボル");
        crate::netlist::pin_positions(s, def).into_iter().find(|(n, _)| n == no).expect("ピン").1
    };
    let (from, to) = (pin(a, "2"), pin(b, "1"));
    let joined = insert(sheet, Entity::Wire(wire(&[(from.x, from.y), (to.x, to.y)])));
    let list = potential_list(&p);
    assert_eq!(list.nets.len(), 1);
    let r = &list.nets[0];
    assert_eq!((r.unnamed, r.first_pin.as_deref()), (true, Some("H1:2")));
    assert_eq!(r.targets[0].entity_id, joined);
}

/// A net whose potentials disagree lists every entered potential and supply terminal with its sheet and zone.
/// 電位が食い違うネットは、指定と電源の端子のすべてを、シートとゾーンを添えて示します。
#[test]
fn a_conflicted_row_lists_every_specification() {
    let mut p = project(2);
    let entered = define(&mut p, 0, "X", P24);
    let source = part(&mut p, 1, "ac_source", "G1", "AC100V", &[], &[("1", "X")]);
    let list = potential_list(&p);
    let r = row(&list, "X");
    assert!(r.net.conflicted);
    assert_eq!(r.facts.len(), 2, "{:?}", r.facts);
    let label = r.facts.iter().find(|f| f.entered).expect("指定");
    assert_eq!((label.source, label.entity_id, label.name.as_str(), label.sheet_name.as_str()), (FactSource::NetLabel, entered, "X", "1"));
    assert!(!label.zone.is_empty());
    let terminal = r.facts.iter().find(|f| !f.entered).expect("端子");
    assert_eq!((terminal.source, terminal.entity_id, terminal.name.as_str(), terminal.pin.as_str()), (FactSource::Pin, source, "G1", "1"));
    assert_eq!((terminal.kind, terminal.nominal_v, terminal.sheet_name.as_str()), (PotentialKind::Ac, Some(100.0), "2"));
}

/// A drawing without any net gives an empty list.
/// ネットがない図面の電位の一覧は空です。
#[test]
fn a_drawing_without_nets_gives_an_empty_list() {
    assert!(potential_list(&project(1)).nets.is_empty());
}

/// Entering a potential changes the list, and undo and redo take it back and bring it again.
/// 電位の指定は一覧に反映され、元に戻すと消え、やり直すと戻ります。
#[test]
fn the_list_follows_set_potential_undo_and_redo() {
    let mut p = project(1);
    part(&mut p, 0, "lamp", "H1", "", &[], &[("1", "N24")]);
    let sheet_id = p.sheets[0].id;
    let label = p.sheets[0].entities.values().find(|e| matches!(e, Entity::NetLabel(_))).expect("ラベル").id();
    let mut engine = Engine::new(p);
    let kind = |e: &Engine| row(&potential_list(e.project()), "N24").net.kind;
    let potential: Option<PotentialDef> = serde_json::from_str(N24).ok();
    engine.execute(Command::SetPotential { sheet_id, id: label, potential }).expect("指定");
    assert_eq!(kind(&engine), PotentialKind::Dc);
    engine.undo().expect("元に戻す");
    assert_eq!(kind(&engine), PotentialKind::Unknown);
    engine.redo().expect("やり直す");
    assert_eq!(kind(&engine), PotentialKind::Dc);
}

/// A protective earth mark that disagrees with another potential is listed as an earth mark with a name, also when it has no reference.
/// 食い違いの相手が保護接地の印のときは、参照記号がなくても、名前を添えた接地の印として示します。
#[test]
fn an_earth_mark_in_a_conflict_is_listed_with_a_name() {
    let mut p = project(1);
    let earth = part(&mut p, 0, "earth_protective", "", "", &[], &[("1", "X")]);
    define(&mut p, 0, "X", r#"{"kind":"ac","nominal_v":200,"pole":"l1"}"#);
    let list = potential_list(&p);
    let r = list.nets.iter().find(|n| n.net.conflicted).expect("食い違い");
    let mark = r.facts.iter().find(|f| f.entity_id == earth).expect("印");
    assert_eq!((mark.source, mark.name.as_str(), mark.entered), (FactSource::EarthMark, "PE", false));
}

/// An unnamed net is told apart by the terminal number printed on the drawing, not by the pin number of the symbol.
/// 名前のないネットは、シンボルのピン番号ではなく、図面に印字する端子番号で見分けます。
#[test]
fn an_unnamed_net_shows_the_printed_terminal_number() {
    let mut p = project(1);
    let block = part(&mut p, 0, "terminal_block_2p", "TB1", "", &[("terminal_numbers", "13,14")], &[("1", "A")]);
    let sheet = &mut p.sheets[0];
    sheet.entities.retain(|_, e| !matches!(e, Entity::NetLabel(_)));
    let printed = crate::conn::pin_label(&Default::default(), sheet, block, "1");
    assert_ne!(printed, "1");
    let list = potential_list(&p);
    assert_eq!(list.nets[0].first_pin, Some(format!("TB1:{printed}")));
}

/// A potential can be entered at the earth symbols of the library; it applies to the net the symbol is wired to, selecting the row goes to the symbol, and undo takes it back.
/// 同梱の接地のシンボルにも電位を指定できます。つながっているネットの電位になり、一覧の行はそのシンボルを選び、元に戻すと消えます。
#[test]
fn a_potential_can_be_entered_at_an_earth_symbol() {
    for symbol_id in ["ground", "earth_protective", "frame_ground"] {
        let mut p = project(1);
        let earth = part(&mut p, 0, symbol_id, "GND1", "", &[], &[("1", "N24")]);
        let sheet_id = p.sheets[0].id;
        let before = project_potentials(&p);
        assert!(net(&before, "N24").labels.iter().any(|l| l.entity_id == earth), "{symbol_id}");
        let was = (net(&before, "N24").kind, net(&before, "N24").origin);
        let mut engine = Engine::new(p);
        let potential: Option<PotentialDef> = serde_json::from_str(N24).ok();
        engine.execute(Command::SetPotential { sheet_id, id: earth, potential }).expect("指定");
        let list = potential_list(engine.project());
        let r = row(&list, "N24");
        assert_eq!((r.net.kind, r.net.nominal_v, r.net.origin), (PotentialKind::Dc, Some(0.0), Origin::Entered), "{symbol_id}");
        assert_eq!(r.targets[0].entity_id, earth);
        engine.undo().expect("元に戻す");
        let after = project_potentials(engine.project());
        assert_eq!((net(&after, "N24").kind, net(&after, "N24").origin), was);
    }
}

/// Clearing the potential removes the attribute from the symbol or label instead of leaving an empty one.
/// 指定を解除すると、属性そのものを削除します。
#[test]
fn clearing_a_potential_removes_the_attribute() {
    let mut p = project(1);
    let label = define(&mut p, 0, "P24", P24);
    let sheet_id = p.sheets[0].id;
    let mut engine = Engine::new(p);
    engine.execute(Command::SetPotential { sheet_id, id: label, potential: None }).expect("解除");
    let Entity::NetLabel(l) = &engine.project().sheets[0].entities[&label] else { panic!("ラベル") };
    assert!(!l.attrs.contains_key(POTENTIAL_ATTR));
    assert_eq!(net(&project_potentials(engine.project()), "P24").origin, Origin::Unknown);
}

/// The name, the tag and the potential of a label are changed as one step: a potential that is not valid leaves the name as it was, and one undo takes everything back.
/// ラベルの名前と電位は1回の操作で変わります。電位が正しくないときは名前も変わらず、元に戻す操作1回ですべて戻ります。
#[test]
fn the_name_and_the_potential_of_a_label_change_together() {
    let mut p = project(1);
    let id = define(&mut p, 0, "OLD", P24);
    let sheet_id = p.sheets[0].id;
    let mut renamed = p.sheets[0].entities[&id].clone();
    if let Entity::NetLabel(l) = &mut renamed {
        l.name = "NEW".into();
    }
    let mut engine = Engine::new(p);
    let before = serde_json::to_value(engine.project()).unwrap();
    let batch = |volts: f64, kind| {
        let potential = Some(PotentialDef { kind, nominal_v: Some(volts), pole: None });
        vec![Command::UpdateEntity { sheet_id, entity: renamed.clone() }, Command::SetPotential { sheet_id, id, potential }]
    };
    assert!(engine.execute_batch(batch(-200.0, PotentialKind::Ac), crate::command::EditOrigin::User).is_err());
    assert_eq!(serde_json::to_value(engine.project()).unwrap(), before);
    engine.execute_batch(batch(48.0, PotentialKind::Dc), crate::command::EditOrigin::User).expect("適用");
    assert_eq!(net(&project_potentials(engine.project()), "NEW").nominal_v, Some(48.0));
    engine.undo().expect("元に戻す");
    assert_eq!(serde_json::to_value(engine.project()).unwrap(), before);
}

/// Labels of the same name on several sheets are one row, the copy of a sheet for comparing layouts adds nothing to it, and different values of two of its labels are a mismatch that lists both.
/// 複数のシートの同じ名前のラベルは1行になり、配置案の複製シートは数えません。2つのラベルの値が違えば、両方を挙げて不一致にします。
#[test]
fn labels_on_several_sheets_are_one_row_without_layout_copies() {
    let mut p = project(3);
    let first = define(&mut p, 0, "P24", P24);
    let second = define(&mut p, 1, "P24", r#"{"kind":"dc","nominal_v":12,"pole":"plus"}"#);
    define(&mut p, 2, "P24", r#"{"kind":"ac","nominal_v":200}"#);
    p.sheets[2].variant_of = Some(p.sheets[0].id);
    let list = potential_list(&p);
    assert_eq!(list.nets.len(), 1);
    let r = row(&list, "P24");
    assert_eq!(r.sheet_ids, [p.sheets[0].id, p.sheets[1].id]);
    assert!(r.net.conflicted);
    let ids: Vec<EntityId> = r.facts.iter().map(|f| f.entity_id).collect();
    assert_eq!(ids, [first, second]);
}

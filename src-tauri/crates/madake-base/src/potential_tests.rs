//! [`crate::potential`] のテスト: ネットの電位と、電位の食い違い。

use std::collections::BTreeMap;

use uuid::Uuid;

use crate::cable::test_support::{insert, wire};
use crate::command::{Command, Engine};
use crate::geometry::Point;
use crate::model::*;
use crate::potential::{project_potentials, NetPotential, Origin, Pole, PotentialDef, PotentialKind, PowerSystem, Potentials, POTENTIAL_ATTR};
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

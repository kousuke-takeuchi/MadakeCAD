//! [`crate::voltage_drop`] のテスト: 「電圧降下」の表の値と、検証の指摘との一致。

use std::collections::{BTreeMap, BTreeSet};

use uuid::Uuid;

use super::*;
use crate::cable::test_support::{insert, wire};
use crate::geometry::Point;
use crate::model::*;
use crate::symbol::sheet_symbol_defs;

fn label(sheet: &mut Sheet, name: &str, at: Point) {
    let l = NetLabel { id: Uuid::new_v4(), at, name: name.into(), rotation: 0, attrs: Default::default() };
    insert(sheet, Entity::NetLabel(l));
}

/// 部品を置き、ピンにネットラベルを付ける。
fn part(p: &mut Project, symbol_id: &str, reference: &str, value: &str, attrs: &[(&str, &str)], nets: &[(&str, &str)]) -> EntityId {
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
    for (no, net) in nets {
        let at = pins.iter().find(|(n, _)| n == no).unwrap_or_else(|| panic!("{symbol_id} のピン{no}")).1;
        label(sheet, net, at);
    }
    id
}

fn line(p: &mut Project, from: &str, to: &str, length_m: Option<f64>) {
    let sheet = &mut p.sheets[0];
    let y = 200.0 + 10.0 * sheet.entities.len() as f64;
    let mut w = wire(&[(50.0, y), (90.0, y)]);
    (w.sq, w.length_m, w.color) = (0.75, length_m, "red".into());
    label(sheet, from, Point::new(50.0, y));
    label(sheet, to, Point::new(90.0, y));
    insert(sheet, Entity::Wire(w));
}

/// 24V の電池と、往復の電線でつないだ 1A のランプ。
fn lamp_circuit(out_m: Option<f64>, back_m: Option<f64>, current: &str) -> (Project, EntityId) {
    let mut p = Project::new("t");
    part(&mut p, "battery", "BT1", "DC24V", &[], &[("1", "P"), ("2", "N")]);
    let attrs: &[(&str, &str)] = if current.is_empty() { &[] } else { &[("current_a", current)] };
    let lamp = part(&mut p, "lamp", "L1", "", attrs, &[("1", "L"), ("2", "M")]);
    line(&mut p, "P", "L", out_m);
    line(&mut p, "M", "N", back_m);
    (p, lamp)
}

fn drops(p: &Project, detail: Option<EntityId>) -> Option<VoltageDrops> {
    let Some(exe) = crate::ngspice::find_ngspice() else {
        eprintln!("ngspice未検出のためスキップ");
        return None;
    };
    Some(voltage_drops_with(Some(&exe), p, None, &Default::default(), detail))
}

fn only(d: &VoltageDrops) -> &LoadDrop {
    assert_eq!(d.loads.len(), 1, "{:?}", d.loads);
    &d.loads[0]
}

/// 検証の電圧降下の指摘が出た負荷。
fn warned(p: &Project) -> BTreeSet<EntityId> {
    let diags = crate::verify::verify_project(p);
    diags.iter().filter(|d| d.code == "elec.voltage_drop").map(|d| d.entity_ids[0]).collect()
}

/// A load over the limit is listed with its supply and load voltage, and verification warns about the same load with the same drop.
/// 限度を超える負荷は電源と負荷の電圧とともに示し、検証も同じ負荷を同じ電圧降下で指摘します。
#[test]
fn a_load_over_the_limit_matches_the_verification() {
    let (p, lamp) = lamp_circuit(Some(30.0), Some(30.0), "1");
    let Some(d) = drops(&p, None) else { return };
    assert_eq!(d.limit_percent, 3.0);
    let load = only(&d);
    let drop = load.drop.unwrap();
    assert!(load.over && load.reason.is_none(), "{load:?}");
    assert!((drop - 1.4).abs() < 0.05, "{load:?}");
    assert!((load.supply_volts.unwrap() - load.load_volts.unwrap() - drop).abs() < 1e-9);
    assert!((load.percent.unwrap() - drop / load.supply_volts.unwrap() * 100.0).abs() < 1e-9);
    assert!(load.sections.is_empty(), "内訳は求めた負荷だけ");
    assert_eq!(warned(&p), BTreeSet::from([lamp]));
    let message = crate::verify::verify_project(&p).into_iter().find(|d| d.code == "elec.voltage_drop").unwrap().message;
    assert!(message.contains(&format!("{drop:.2}V")), "{message}");
}

/// A load within the limit is listed too, and verification does not warn about it.
/// 限度内の負荷も一覧に示し、検証は指摘しません。
#[test]
fn a_load_within_the_limit_is_listed_without_a_warning() {
    let (p, _) = lamp_circuit(Some(1.0), Some(1.0), "1");
    let Some(d) = drops(&p, None) else { return };
    assert!(!only(&d).over && only(&d).percent.unwrap() < 3.0, "{d:?}");
    assert!(warned(&p).is_empty());
}

/// The requested load has its sections from the supply to the load and back, and they add up to the drop.
/// 指定した負荷は電源から負荷へ、負荷から電源への区間の内訳を返し、合計が電圧降下になります。
#[test]
fn the_requested_load_lists_the_sections_in_order() {
    let (p, lamp) = lamp_circuit(Some(10.0), Some(20.0), "1");
    let Some(d) = drops(&p, Some(lamp)) else { return };
    let load = only(&d);
    let ends: Vec<(&str, &str)> = load.sections.iter().map(|s| (s.from.as_str(), s.to.as_str())).collect();
    assert_eq!(ends, [("BT1:1", "L1:1"), ("L1:2", "BT1:2")], "{load:?}");
    assert_eq!(load.sections.iter().map(|s| s.length_m).collect::<Vec<_>>(), [Some(10.0), Some(20.0)]);
    let total: f64 = load.sections.iter().map(|s| s.drop).sum();
    assert!((total - load.drop.unwrap()).abs() < 0.01, "{total} {load:?}");
}

/// A wire without a length on the way leaves the load unjudged, unless the known lengths already exceed the limit.
/// 経路に長さのない電線があると判定せず、分かっている長さだけで限度を超える場合は超過にします。
#[test]
fn a_wire_without_a_length_leaves_the_load_unjudged_unless_already_over() {
    let (p, _) = lamp_circuit(Some(1.0), None, "1");
    let Some(d) = drops(&p, None) else { return };
    let load = only(&d);
    assert_eq!((load.reason, load.drop, load.load_volts), (Some(DropReason::NoLength), None, None));
    assert!(load.supply_volts.is_some());
    let (p, lamp) = lamp_circuit(Some(100.0), None, "1");
    let d = drops(&p, None).unwrap();
    assert!(only(&d).over && only(&d).reason.is_none(), "{d:?}");
    assert_eq!(warned(&p), BTreeSet::from([lamp]));
}

/// A load whose current is unknown is listed as not judged.
/// 電流の値がない負荷は、判定していない負荷として示します。
#[test]
fn a_load_without_a_current_is_not_judged() {
    let (p, _) = lamp_circuit(Some(1.0), Some(1.0), "");
    let Some(d) = drops(&p, None) else { return };
    assert_eq!(only(&d).reason, Some(DropReason::NoCurrent), "{d:?}");
}

/// A load that no supply reaches is not listed.
/// 電源につながらない負荷は、一覧に出しません。
#[test]
fn a_load_without_a_supply_is_not_listed() {
    let (mut p, _) = lamp_circuit(Some(1.0), Some(1.0), "1");
    part(&mut p, "lamp", "L2", "", &[("current_a", "1")], &[("1", "X"), ("2", "Y")]);
    let Some(d) = drops(&p, None) else { return };
    assert_eq!(only(&d).reference, "L1");
}

/// The attributes of a study case change the current used for the drop.
/// 計算ケースの属性の置き換えは、電圧降下の計算に使う電流を変えます。
#[test]
fn a_case_override_changes_the_drop() {
    let (p, _) = lamp_circuit(Some(5.0), Some(5.0), "1");
    let Some(exe) = crate::ngspice::find_ngspice() else { return };
    let base = only(&voltage_drops_with(Some(&exe), &p, None, &Default::default(), None)).drop.unwrap();
    let overrides = BTreeMap::from([("L1".to_string(), BTreeMap::from([("current_a".to_string(), "3".to_string())]))]);
    let changed = only(&voltage_drops_with(Some(&exe), &p, None, &overrides, None)).drop.unwrap();
    assert!((changed / base - 3.0).abs() < 0.05, "{base} {changed}");
}

/// Single phase alternating current adds both ways by the formula, with the same value verification uses.
/// 単相の交流は式で往復を合計し、検証と同じ値を示します。
#[test]
fn an_alternating_load_adds_both_ways_and_matches_the_verification() {
    let mut p = Project::new("t");
    part(&mut p, "ac_source", "G1", "AC100V", &[], &[("1", "P"), ("2", "N")]);
    let lamp = part(&mut p, "lamp", "L1", "", &[("current_a", "5")], &[("1", "L"), ("2", "M")]);
    line(&mut p, "P", "L", Some(20.0));
    line(&mut p, "M", "N", Some(20.0));
    let d = voltage_drops_with(None, &p, None, &Default::default(), Some(lamp));
    let load = only(&d);
    assert!((load.drop.unwrap() - 17.8 * 40.0 * 5.0 / 0.75 / 1000.0).abs() < 1e-9, "{load:?}");
    assert!(load.over && !load.three_phase);
    assert_eq!(load.sections.len(), 2, "{load:?}");
    assert!((load.sections.iter().map(|s| s.drop).sum::<f64>() - load.drop.unwrap()).abs() < 1e-9);
    assert_eq!(warned(&p), BTreeSet::from([lamp]));
}

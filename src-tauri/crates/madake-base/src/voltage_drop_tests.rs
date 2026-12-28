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
    sized_line(p, from, to, length_m, 0.75);
}

fn sized_line(p: &mut Project, from: &str, to: &str, length_m: Option<f64>, sq: f64) {
    let sheet = &mut p.sheets[0];
    let y = 200.0 + 10.0 * sheet.entities.len() as f64;
    let mut w = wire(&[(50.0, y), (90.0, y)]);
    (w.sq, w.length_m, w.color) = (sq, length_m, "red".into());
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

/// `lamp_circuit` の負荷だけで、電線のない回路。
fn bare_circuit() -> Project {
    let mut p = Project::new("t");
    part(&mut p, "battery", "BT1", "DC24V", &[], &[("1", "P"), ("2", "N")]);
    part(&mut p, "lamp", "L1", "", &[("current_a", "1")], &[("1", "L"), ("2", "M")]);
    p
}

fn drop_of(d: &VoltageDrops, reference: &str) -> f64 {
    let load = d.loads.iter().find(|l| l.reference == reference).unwrap_or_else(|| panic!("{reference}: {d:?}"));
    load.drop.unwrap_or_else(|| panic!("{load:?}"))
}

/// Two wires in parallel share the current, so the drop follows their combined resistance.
/// 並列の2本の電線は電流を分け合い、電圧降下は合成した抵抗で決まります。
#[test]
fn parallel_wires_share_the_current() {
    let mut p = bare_circuit();
    line(&mut p, "P", "L", Some(10.0));
    line(&mut p, "P", "L", Some(30.0));
    line(&mut p, "M", "N", Some(10.0));
    let Some(d) = drops(&p, None) else { return };
    // 手計算: 0.2333Ω と 0.7Ω の並列 0.175Ω + 戻り 0.2333Ω = 0.4083Ω に 1A
    assert!((drop_of(&d, "L1") - 0.4083).abs() < 1e-3, "{d:?}");
}

/// A wire without a length in parallel with the way to the load leaves the load unjudged, in every order of the two ways.
/// 負荷までの道と並列の電線に長さがないと、どちらの道をたどっても判定しません。
#[test]
fn a_parallel_wire_without_a_length_leaves_the_load_unjudged() {
    for lengths in [[Some(1.0), None], [None, Some(1.0)]] {
        let mut p = bare_circuit();
        line(&mut p, "P", "L", lengths[0]);
        // もう一方の道は電線2本
        line(&mut p, "P", "X", lengths[1]);
        line(&mut p, "X", "L", lengths[1]);
        line(&mut p, "M", "N", Some(1.0));
        let Some(d) = drops(&p, None) else { return };
        assert_eq!(only(&d).reason, Some(DropReason::NoLength), "{lengths:?} {d:?}");
    }
}

/// A wire without a length that only feeds another load does not affect the judgement of this one.
/// 別の負荷だけにつながる電線に長さがなくても、この負荷は判定します。
#[test]
fn a_branch_without_a_length_does_not_affect_the_other_load() {
    let (mut p, _) = lamp_circuit(Some(1.0), Some(1.0), "1");
    part(&mut p, "lamp", "L2", "", &[("current_a", "1")], &[("1", "Q"), ("2", "N")]);
    line(&mut p, "P", "Q", None);
    let Some(d) = drops(&p, None) else { return };
    let reason = |name: &str| d.loads.iter().find(|l| l.reference == name).unwrap().reason;
    assert_eq!((reason("L1"), reason("L2")), (None, Some(DropReason::NoLength)), "{d:?}");
}

/// Two supplies in parallel share the current, and a wire without a length to either of them leaves the load unjudged.
/// 並列の2つの電源は電流を分け合い、どちらかの電源までの電線に長さがないと判定しません。
#[test]
fn two_supplies_feed_one_load() {
    for (far, expected) in [(Some(30.0), Some(0.35)), (None, None)] {
        let mut p = bare_circuit();
        part(&mut p, "battery", "BT2", "DC24V", &[], &[("1", "P2"), ("2", "N2")]);
        for (plus, minus, length) in [("P", "N", Some(10.0)), ("P2", "N2", far)] {
            line(&mut p, plus, "L", length);
            line(&mut p, "M", minus, length);
        }
        let Some(d) = drops(&p, None) else { return };
        // 手計算: 往復 0.4667Ω と 1.4Ω の並列 0.35Ω に 1A
        match expected {
            Some(volts) => assert!((drop_of(&d, "L1") - volts).abs() < 1e-3, "{d:?}"),
            None => assert_eq!(only(&d).reason, Some(DropReason::NoLength), "{d:?}"),
        }
    }
}

/// The drop on a common return wire counts the current of every load that uses it.
/// 共通の戻りの電線の電圧降下には、その電線を使うすべての負荷の電流が入ります。
#[test]
fn a_common_return_wire_carries_the_current_of_every_load() {
    let mut p = bare_circuit();
    part(&mut p, "lamp", "L2", "", &[("current_a", "2")], &[("1", "L2P"), ("2", "M")]);
    line(&mut p, "P", "L", Some(5.0));
    line(&mut p, "P", "L2P", Some(5.0));
    line(&mut p, "M", "N", Some(20.0));
    let Some(d) = drops(&p, None) else { return };
    // 手計算: 戻り 0.4667Ω に 3A で 1.4V。行き 0.1167Ω に L1 は 1A、L2 は 2A
    assert!((drop_of(&d, "L1") - 1.5167).abs() < 1e-3, "{d:?}");
    assert!((drop_of(&d, "L2") - 1.6333).abs() < 1e-3, "{d:?}");
}

/// A wire without a size is never within the limit, in the solved and in the approximate calculation.
/// 太さのない電線があると、回路計算でも近似計算でも「限度内」にしません。
#[test]
fn a_wire_without_a_size_leaves_the_load_unjudged() {
    let mut p = bare_circuit();
    sized_line(&mut p, "P", "L", Some(1.0), 0.0);
    line(&mut p, "M", "N", Some(1.0));
    let approximate = voltage_drops_with(None, &p, None, &Default::default(), None);
    assert_eq!(only(&approximate).reason, Some(DropReason::NoSize), "{approximate:?}");
    let Some(d) = drops(&p, None) else { return };
    assert_eq!(only(&d).reason, Some(DropReason::NoSize), "{d:?}");
}

/// A value from the approximate calculation says so, and a solved one does not.
/// 近似計算の値には近似計算の印が付き、回路計算の値には付きません。
#[test]
fn an_approximate_value_is_marked() {
    let (p, _) = lamp_circuit(Some(1.0), Some(1.0), "1");
    assert!(only(&voltage_drops_with(None, &p, None, &Default::default(), None)).approximate);
    let Some(d) = drops(&p, None) else { return };
    assert!(!only(&d).approximate);
}

/// When one side of a changeover contact feeds the load through a wire without a length, the load is not within the limit.
/// 切り替え接点の片側の道に長さのない電線があると、もう片側が限度内でも「限度内」にしません。
#[test]
fn an_unmeasured_side_of_a_changeover_is_not_hidden() {
    for lengths in [[Some(1.0), None], [None, Some(1.0)]] {
        let mut p = bare_circuit();
        let defs = crate::symbol::builtin_symbols();
        let def = defs.iter().find(|d| d.id == "relay_contact_co").expect("c接点");
        let pins: Vec<&str> = def.pins.iter().map(|p| p.number.as_str()).collect();
        let nets: Vec<(&str, &str)> = pins.iter().copied().zip(["L", "A", "B"]).collect();
        part(&mut p, "relay_contact_co", "K1", "", &[], &nets);
        line(&mut p, "P", "A", lengths[0]);
        line(&mut p, "P", "B", lengths[1]);
        line(&mut p, "M", "N", Some(1.0));
        let Some(d) = drops(&p, None) else { return };
        assert_eq!(only(&d).reason, Some(DropReason::NoLength), "{pins:?} {lengths:?} {d:?}");
    }
}

/// The load report and the panel give the same drop, and leave the same loads unjudged.
/// 負荷の一覧の帳票とパネルは、同じ電圧降下を示し、同じ負荷を判定していません。
#[test]
fn the_load_report_gives_the_same_drop() {
    let Some(exe) = crate::ngspice::find_ngspice() else { return };
    let mut p = bare_circuit();
    line(&mut p, "P", "L", Some(10.0));
    line(&mut p, "M", "N", Some(20.0));
    for (name, from, length, sq) in [("L2", "Q", None, 0.75), ("L3", "R", Some(1.0), 0.0), ("L4", "S", Some(60.0), 0.75)] {
        part(&mut p, "lamp", name, "", &[("current_a", "1")], &[("1", from), ("2", "N")]);
        sized_line(&mut p, "P", from, length, sq);
    }
    let d = voltage_drops_with(Some(&exe), &p, None, &Default::default(), None);
    let columns = crate::protection_report::LOAD_TABLE_COLUMNS;
    let rows = crate::protection_report::load_table_rows_with(&p, Some(&exe));
    let at = |name: &str| columns.iter().position(|c| *c == name).unwrap();
    assert_eq!(d.loads.len(), 4, "{d:?}");
    for load in &d.loads {
        let row = rows.iter().find(|r| r[1] == load.reference).unwrap();
        let verdict = if load.over { "超過" } else if load.reason.is_some() { "未判定" } else { "適合" };
        assert_eq!(row[at("電圧降下の判定")], verdict, "{load:?} {row:?}");
        match load.percent {
            Some(percent) => assert!((row[at("電圧降下(%)")].parse::<f64>().unwrap() - percent).abs() < 0.006, "{load:?} {row:?}"),
            None => assert!(row[at("電圧降下(%)")].is_empty(), "{row:?}"),
        }
    }
    let over: Vec<&str> = d.loads.iter().filter(|l| l.over).map(|l| l.reference.as_str()).collect();
    assert_eq!(over, ["L4"], "{d:?}");
}

/// An alternating load without a current is listed as not judged, like a direct current one.
/// 電流の値がない交流の負荷も、直流と同じく判定していない負荷として示します。
#[test]
fn an_alternating_load_without_a_current_is_listed() {
    let mut p = Project::new("t");
    part(&mut p, "ac_source", "G1", "AC100V", &[], &[("1", "P"), ("2", "N")]);
    part(&mut p, "lamp", "L1", "", &[], &[("1", "P"), ("2", "N")]);
    let d = voltage_drops_with(None, &p, None, &Default::default(), None);
    assert_eq!(only(&d).reason, Some(DropReason::NoCurrent), "{d:?}");
}

/// With two devices of the same reference on different panels, a case that names one of them changes only that one.
/// 別の盤に同じ参照記号のデバイスが2つあるとき、片方を指定した計算ケースは、その片方だけを変えます。
#[test]
fn a_case_names_one_of_two_devices_with_the_same_reference() {
    let (mut p, first) = lamp_circuit(Some(5.0), Some(5.0), "1");
    let second = part(&mut p, "lamp", "L1", "", &[("current_a", "1")], &[("1", "L"), ("2", "M")]);
    for (load, location) in [(first, "MP1"), (second, "MP2")] {
        let id = Uuid::new_v4();
        let device = serde_json::json!({"id": id, "tag": {"location": location, "product": "L1"}});
        p.devices.insert(id, serde_json::from_value(device).unwrap());
        let Some(Entity::Symbol(s)) = p.sheets[0].entities.get_mut(&load) else { panic!() };
        s.device = Some(id);
    }
    let case = |name: &str| {
        let base = crate::sim::SimOptions {
            overrides: BTreeMap::from([(name.to_string(), BTreeMap::from([("current_a".to_string(), "3".to_string())]))]),
            ..Default::default()
        };
        crate::project_sim::options_for_view(&p, None, None, base).unwrap().overrides
    };
    let Some(exe) = crate::ngspice::find_ngspice() else { return };
    // 共通の往復 0.2333Ω に流れる電流の合計
    for (name, amps) in [("+MP2-L1", 4.0), ("L1", 6.0)] {
        let d = voltage_drops_with(Some(&exe), &p, None, &case(name), None);
        let drop = d.loads[0].drop.unwrap();
        assert!((drop - 0.23333 * amps).abs() < 2e-3, "{name}: {d:?}");
    }
}

/// The core of a cable counts in the drop, in the solved and in the approximate calculation, and a cable without a length leaves the load unjudged.
/// ケーブルの芯の電圧降下は、回路計算でも近似計算でも数え、長さのないケーブルがあると判定しません。
#[test]
fn a_cable_core_counts_in_the_drop() {
    use crate::cable::test_support::{core, pin_end, run_cable};
    for length in [Some(30.0), None] {
        let mut p = bare_circuit();
        let a = part(&mut p, "terminal_block_3p", "TB1", "", &[], &[("1", "P")]);
        let b = part(&mut p, "terminal_block_3p", "TB2", "", &[], &[("1", "L")]);
        let mut cable = run_cable("W1", 0.75, vec![core("1", "red", pin_end(a, "1"), pin_end(b, "1"))]);
        if let Entity::Cable(c) = &mut cable {
            c.length_m = length;
        }
        insert(&mut p.sheets[0], cable);
        line(&mut p, "M", "N", Some(1.0));
        let solved = drops(&p, None);
        for d in std::iter::once(voltage_drops_with(None, &p, None, &Default::default(), None)).chain(solved) {
            match length {
                // 手計算: 31m × 0.0175 ÷ 0.75 = 0.7233Ω に 1A
                Some(_) => assert!((drop_of(&d, "L1") - 0.7233).abs() < 2e-3, "{d:?}"),
                None => assert_eq!(only(&d).reason, Some(DropReason::NoLength), "{d:?}"),
            }
        }
    }
}

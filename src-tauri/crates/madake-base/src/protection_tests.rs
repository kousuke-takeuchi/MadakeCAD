//! [`crate::protection`] のテスト。指摘は、プロジェクト全体の検証の結果で調べる。

use std::collections::BTreeMap;

use uuid::Uuid;

use crate::cable::test_support::{core, insert, pin_end, run_cable, wire};
use crate::diagnostic::{Diagnostic, Severity};
use crate::geometry::Point;
use crate::model::*;
use crate::symbol::{sheet_symbol_defs, DefIndex, PinDir};
use crate::verify::verify_project_report;
use crate::EntityId;

pub(crate) fn project() -> Project {
    let mut p = Project::new("t");
    p.sheets = vec![Sheet::new("1", PaperSize::A3, Orientation::Landscape)];
    p
}

/// 部品を置き、ピンから短い線を引いてネットラベルを付ける。`leads` は (ピン番号, ネット名, 太さ sq)。
/// 返すのは部品と、ピンごとの電線。
pub(crate) fn place(
    p: &mut Project,
    sheet: usize,
    symbol_id: &str,
    reference: &str,
    value: &str,
    attrs: &[(&str, &str)],
    leads: &[(&str, &str, f64)],
) -> (EntityId, Vec<EntityId>) {
    let sheet = &mut p.sheets[sheet];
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
    let index = DefIndex::new(&defs);
    let def = index.get(&s).expect("シンボル");
    let pins = crate::netlist::pin_positions(&s, &def);
    let mut wires = Vec::new();
    for &(no, net, sq) in leads {
        let at = pins.iter().find(|(n, _)| n == no).unwrap_or_else(|| panic!("{symbol_id} のピン{no}")).1;
        let (dx, dy) = match def.pins.iter().find(|p| p.number == no).expect("ピン").dir {
            PinDir::Left => (-5.0, 0.0),
            PinDir::Right => (5.0, 0.0),
            PinDir::Up => (0.0, -5.0),
            PinDir::Down => (0.0, 5.0),
        };
        let end = Point::new(at.x + dx, at.y + dy);
        let mut w = wire(&[(at.x, at.y), (end.x, end.y)]);
        w.sq = sq;
        wires.push(insert(sheet, Entity::Wire(w)));
        insert(sheet, Entity::NetLabel(NetLabel { id: Uuid::new_v4(), at: end, name: net.into(), rotation: 0, attrs: BTreeMap::new() }));
    }
    (id, wires)
}

/// 直流24Vの電源。電線は 2sq (許容電流 22A)。
fn battery(p: &mut Project, attrs: &[(&str, &str)]) -> EntityId {
    place(p, 0, "battery", "G1", "DC24V", attrs, &[("1", "P", 2.0), ("2", "M", 2.0)]).0
}

fn battery_on(p: &mut Project, sheet: usize) {
    place(p, sheet, "battery", "G1", "DC24V", &[], &[("1", "P", 2.0), ("2", "M", 2.0)]);
}

fn fuse(p: &mut Project, reference: &str, value: &str, nets: (&str, &str), sq: f64) -> (EntityId, Vec<EntityId>) {
    place(p, 0, "fuse", reference, value, &[], &[("1", nets.0, sq), ("2", nets.1, sq)])
}

fn lamp(p: &mut Project, reference: &str, value: &str, nets: (&str, &str), sq: f64) -> (EntityId, Vec<EntityId>) {
    place(p, 0, "lamp", reference, value, &[], &[("1", nets.0, sq), ("2", nets.1, sq)])
}

/// 保護機器のある回路を1つ足す。
fn fused_circuit(p: &mut Project) {
    fuse(p, "F9", "3A", ("P", "Z"), 2.0);
    lamp(p, "PL9", "0.1A", ("Z", "M"), 2.0);
}

fn found(p: &Project, code: &str) -> Vec<Diagnostic> {
    verify_project_report(p).diagnostics.into_iter().filter(|d| d.code == code).collect()
}

fn exceeds(p: &Project) -> Vec<Diagnostic> {
    found(p, "elec.protection_exceeds_wire")
}

/// 保護の確認の「判定していません」のうち、`text` を含むもの。
fn unjudged(p: &Project, text: &str) -> Vec<Diagnostic> {
    found(p, "elec.not_judged").into_iter().filter(|d| d.message.contains(text)).collect()
}

fn names(d: &[Diagnostic], id: EntityId) -> bool {
    d.iter().any(|d| d.entity_ids.contains(&id))
}

const NO_DEVICE: &str = "保護機器を通らずに";
const MERGED: &str = "合流する";

/// A wire behind a protective device rated above the wire's ampacity is reported, naming the wire and the device.
/// 電線の許容電流より定格の大きい保護機器の下流にある電線は、電線と保護機器を示して指摘する。
#[test]
fn a_wire_thinner_than_its_protective_device_is_reported() {
    let mut p = project();
    battery(&mut p, &[]);
    let (f1, _) = fuse(&mut p, "F1", "10A", ("P", "Q"), 2.0);
    let (_, wires) = lamp(&mut p, "PL1", "0.1A", ("Q", "M"), 0.5);
    let found = exceeds(&p);
    for w in &wires {
        assert!(names(&found, *w), "{found:?}");
    }
    assert!(found.iter().all(|d| d.severity == Severity::Warning && d.entity_ids.contains(&f1)));
    assert!(found[0].message.contains("F1") && found[0].message.contains("10A") && found[0].message.contains("5A"));
}

/// A circuit whose wires, including the return to the source, carry at least the fuse rating raises nothing.
/// 戻りの電線を含め、すべての電線の許容電流がヒューズの定格以上なら、超過も判定していない指摘もない。
#[test]
fn wires_that_carry_the_rating_pass_including_the_return_wire() {
    let mut p = project();
    battery(&mut p, &[]);
    fuse(&mut p, "F1", "10A", ("P", "Q"), 0.75);
    let (_, load) = lamp(&mut p, "PL1", "0.1A", ("Q", "M"), 0.75);
    assert!(exceeds(&p).is_empty());
    let skipped = found(&p, "elec.not_judged");
    assert!(load.iter().all(|w| !names(&skipped, *w)), "{skipped:?}");
}

/// The return wire of a single fused circuit is compared with that fuse.
/// 1つのヒューズから給電する負荷の戻りの電線は、そのヒューズの定格と比べる。
#[test]
fn the_return_wire_is_compared_with_the_device_that_feeds_the_load() {
    let mut p = project();
    battery(&mut p, &[]);
    fuse(&mut p, "F1", "10A", ("P", "Q"), 0.75);
    let (_, load) = place(&mut p, 0, "lamp", "PL1", "0.1A", &[], &[("1", "Q", 0.75), ("2", "M", 0.5)]);
    let found = exceeds(&p);
    assert!(names(&found, load[1]) && !names(&found, load[0]), "{found:?}");
}

/// Only the nearest device upstream counts: behind a small fuse fed from a large one, a thin wire passes.
/// 一番近い上流の保護機器だけと比べる。大きいヒューズの先の小さいヒューズより下流では、細い電線も適合する。
#[test]
fn only_the_nearest_upstream_device_counts() {
    let mut p = project();
    battery(&mut p, &[]);
    let (f0, between) = fuse(&mut p, "F0", "20A", ("P", "A"), 0.75);
    fuse(&mut p, "F1", "3A", ("A", "Q"), 0.75);
    let (_, load) = lamp(&mut p, "PL1", "0.1A", ("Q", "M"), 0.5);
    let found = exceeds(&p);
    assert!(load.iter().all(|w| !names(&found, *w)), "{found:?}");
    // F0とF1の間の電線は、F0と比べる
    assert!(names(&found, between[1]) && found.iter().all(|d| d.entity_ids.contains(&f0)), "{found:?}");
}

/// A circuit without a protective device, next to a protected one, is reported as not judged with a wire count.
/// 保護機器のある回路の隣の、保護機器のない回路の電線は、超過ではなく「判定していません」と本数を示して知らせる。
#[test]
fn wires_without_a_protective_device_are_not_judged() {
    let mut p = project();
    battery(&mut p, &[]);
    fused_circuit(&mut p);
    let (_, load) = lamp(&mut p, "PL1", "0.1A", ("P", "M"), 0.5);
    assert!(exceeds(&p).is_empty());
    let skipped = unjudged(&p, NO_DEVICE);
    assert_eq!(skipped.len(), 1, "{skipped:?}");
    assert!(load.iter().all(|w| names(&skipped, *w)));
}

/// The lead between the source and the first device has nothing upstream, so it is reported as not judged, in one entry.
/// 電源と最初の保護機器の間の電線は上流に保護機器がないので、1件の「判定していません」にまとめて知らせる。
#[test]
fn the_lead_from_the_source_to_the_first_device_is_not_judged() {
    let mut p = project();
    battery(&mut p, &[]);
    let (_, f) = fuse(&mut p, "F1", "10A", ("P", "Q"), 0.75);
    let (_, load) = lamp(&mut p, "PL1", "0.1A", ("Q", "M"), 0.75);
    assert!(exceeds(&p).is_empty());
    let skipped = unjudged(&p, "電源と最初の保護機器の間の電線 2本");
    assert!(skipped.len() == 1 && names(&skipped, f[0]), "{skipped:?}");
    assert!(load.iter().chain([&f[1]]).all(|w| !names(&found(&p, "elec.not_judged"), *w)));
}

/// A drawing without any protective device says in one entry per sheet that no wire was compared with a rating.
/// 保護機器が1つもない図面では、どの電線も定格と比較していないことを、シートごとに1件の「判定していません」で知らせる。
#[test]
fn a_drawing_without_protective_devices_says_nothing_was_compared() {
    let mut p = project();
    battery(&mut p, &[]);
    let (_, load) = lamp(&mut p, "PL1", "0.1A", ("P", "M"), 0.5);
    assert!(exceeds(&p).is_empty() && unjudged(&p, NO_DEVICE).is_empty());
    let skipped = unjudged(&p, "保護機器がないため、電線 4本");
    assert!(skipped.len() == 1 && skipped[0].severity == Severity::Info && load.iter().all(|w| names(&skipped, *w)), "{skipped:?}");
}

/// A three-phase motor with a breaker in only two phases has an unprotected third phase, which is never passed.
/// 三相のうち2相だけに遮断器がある場合、残りの1相の電線は適合とせず「判定していません」と知らせる。
#[test]
fn a_phase_without_a_breaker_is_not_passed() {
    let mut p = project();
    place(&mut p, 0, "ac3_source", "G1", "AC200V", &[], &[("L1", "R", 2.0), ("L2", "S", 2.0), ("L3", "T", 2.0)]);
    place(&mut p, 0, "breaker_2p", "CB1", "5A", &[], &[("1", "R", 2.0), ("2", "U", 2.0), ("3", "S", 2.0), ("4", "V", 2.0)]);
    let (_, load) = place(&mut p, 0, "motor_3ph", "M1", "", &[], &[("U", "U", 2.0), ("V", "V", 2.0), ("W", "T", 2.0)]);
    let skipped = unjudged(&p, NO_DEVICE);
    assert!(names(&skipped, load[2]) && !names(&skipped, load[0]), "{skipped:?}");
}

/// A fuse only in the 0 V side does not make the wire on the supply side count as protected.
/// 0V側だけにヒューズがある場合、電源の＋側から負荷までの電線は適合とせず「判定していません」と知らせる。
#[test]
fn a_device_only_in_the_return_does_not_protect_the_supply_side() {
    let mut p = project();
    battery(&mut p, &[]);
    let (_, load) = lamp(&mut p, "PL1", "0.1A", ("P", "X"), 2.0);
    fuse(&mut p, "F1", "3A", ("X", "M"), 2.0);
    assert!(names(&unjudged(&p, NO_DEVICE), load[0]));
}

/// 両極を切る主遮断器 CB1 (30A) と、その先のヒューズ F1 (3A)。戻りの電線は主遮断器の極を通る。
fn main_breaker_with_branch(branch: bool) -> (Project, Vec<EntityId>) {
    let mut p = project();
    battery(&mut p, &[]);
    place(&mut p, 0, "breaker_2p", "CB1", "30A", &[], &[("1", "P", 5.5), ("2", "A", 5.5), ("3", "M", 5.5), ("4", "B", 5.5)]);
    if branch {
        fuse(&mut p, "F1", "3A", ("A", "Q"), 5.5);
    }
    let (_, load) = lamp(&mut p, "PL1", "0.1A", (if branch { "Q" } else { "A" }, "B"), 0.5);
    (p, load)
}

/// Behind a two-pole main breaker, the return wire of a branch is compared with the branch fuse, not the main breaker.
/// 両極の主遮断器がある回路では、分岐の戻りの電線は主遮断器ではなく分岐のヒューズの定格と比べる。
#[test]
fn a_branch_return_behind_a_two_pole_main_breaker_is_compared_with_the_branch_fuse() {
    let (p, load) = main_breaker_with_branch(true);
    assert!(exceeds(&p).is_empty(), "{:?}", exceeds(&p));
    assert!(!names(&found(&p, "elec.not_judged"), load[1]));
    // 分岐のヒューズがなければ、往復とも主遮断器と比べる
    let (p, load) = main_breaker_with_branch(false);
    let found = exceeds(&p);
    assert!(load.iter().all(|w| names(&found, *w)), "{found:?}");
}

/// A return wire that also serves a connector may carry the current of the unseen side, so it is not passed.
/// コネクタの相手側の回路と共用する戻りの電線は、見えない回路の電流が流れるかもしれないので適合としない。
#[test]
fn a_return_wire_shared_with_a_connector_is_not_judged() {
    for symbol in ["connector_plug", "connector_4p"] {
        let mut p = project();
        battery(&mut p, &[]);
        fuse(&mut p, "F1", "3A", ("P", "Q"), 2.0);
        let (_, load) = lamp(&mut p, "PL1", "0.1A", ("Q", "M"), 2.0);
        place(&mut p, 0, symbol, "J1", "", &[], &[("1", "M", 2.0)]);
        let skipped = unjudged(&p, "コネクタの相手側の回路");
        assert!(names(&skipped, load[1]) && !names(&skipped, load[0]), "{symbol}: {skipped:?}");
    }
}

/// A wire from an output of a block, such as a PLC output, is said to be fed through a part, not to lack a device.
/// PLCの出力のように部品を通して給電する電線は、「保護機器を通らない」ではなく、部品を通すため判定していないと知らせる。
#[test]
fn a_wire_fed_through_a_part_is_named_as_such() {
    let mut p = project();
    battery(&mut p, &[]);
    fuse(&mut p, "F1", "10A", ("P", "Q"), 2.0);
    let pins = r#"{"left":[{"no":"1"},{"no":"2"},{"no":"3"}]}"#;
    place(&mut p, 0, "block", "U1", "", &[("block_pins", pins)], &[("1", "Q", 2.0), ("2", "M", 2.0), ("3", "Y", 0.5)]);
    let (_, load) = lamp(&mut p, "PL1", "0.1A", ("Y", "M"), 0.5);
    assert!(!names(&exceeds(&p), load[0]));
    assert!(names(&unjudged(&p, "部品を通して"), load[0]));
    assert!(unjudged(&p, NO_DEVICE).is_empty());
}

/// Poles of one breaker wired in parallel can pass more than its rating, so a wire is passed only for the sum.
/// 1台の遮断器の極を並列に使うと定格より大きい電流が流れるので、極の数だけ足した定格が許容電流以下のときだけ適合とする。
#[test]
fn parallel_poles_of_one_breaker_are_added_up() {
    for (rating, open) in [("8A", true), ("5A", false)] {
        let mut p = project();
        battery(&mut p, &[]);
        place(&mut p, 0, "breaker_2p", "CB1", rating, &[], &[("1", "P", 2.0), ("2", "Q", 2.0), ("3", "P", 2.0), ("4", "Q", 2.0)]);
        let (_, load) = lamp(&mut p, "PL1", "0.1A", ("Q", "M"), 0.75);
        assert!(exceeds(&p).is_empty(), "{rating}");
        assert_eq!(names(&unjudged(&p, "極を並列"), load[0]), open, "{rating}");
    }
}

/// When contacts can join the fused side to 0 V, as in a reversing circuit, the wires are still reported as not judged.
/// 正逆転の回路のように、接点がヒューズの先と0V側をつなぐ場合も、電線を黙って通さず「判定していません」と知らせる。
#[test]
fn wires_of_a_reversing_circuit_are_not_silently_passed() {
    let mut p = project();
    battery(&mut p, &[]);
    fuse(&mut p, "F1", "10A", ("P", "Q"), 2.0);
    for (reference, a, b) in [("K1", "Q", "X"), ("K2", "X", "M"), ("K3", "Q", "Y"), ("K4", "Y", "M")] {
        place(&mut p, 0, "relay_contact_no", reference, "", &[], &[("1", a, 2.0), ("2", b, 2.0)]);
    }
    let (_, load) = place(&mut p, 0, "motor_dc", "M1", "", &[], &[("1", "X", 0.5), ("2", "Y", 0.5)]);
    assert!(load.iter().all(|w| names(&found(&p, "elec.not_judged"), *w)));
}

/// A copied layout variant gets the same wire comparison, whether it is checked alone or with the project.
/// 整えバリアントの複製シートは、そのシートだけの検証でも、プロジェクト全体の検証と同じく電線と保護機器を比べる。
#[test]
fn a_layout_variant_is_compared_in_both_checks() {
    let mut p = project();
    battery(&mut p, &[]);
    fuse(&mut p, "F1", "10A", ("P", "Q"), 2.0);
    lamp(&mut p, "PL1", "0.1A", ("Q", "M"), 0.5);
    let mut copy = Sheet::new("1-2", PaperSize::A3, Orientation::Landscape);
    copy.variant_of = Some(p.sheets[0].id);
    p.sheets.push(copy);
    battery_on(&mut p, 1);
    place(&mut p, 1, "fuse", "F1", "10A", &[], &[("1", "P", 2.0), ("2", "Q", 2.0)]);
    let (_, load) = place(&mut p, 1, "lamp", "PL1", "0.1A", &[], &[("1", "Q", 0.5), ("2", "M", 0.5)]);
    let alone = crate::device_function::verify_sheet_report_named(&p, &p.sheets[1]).diagnostics;
    for all in [exceeds(&p), alone] {
        let count = all.iter().filter(|d| d.code == "elec.protection_exceeds_wire" && d.entity_ids.contains(&load[0])).count();
        assert_eq!(count, 1, "{all:?}");
    }
}

/// Checking one sheet alone applies the same wire comparison as the project check.
/// シート1枚だけの検証でも、プロジェクト全体と同じく電線と保護機器を比べる。
#[test]
fn a_single_sheet_check_compares_the_wires_too() {
    let mut p = project();
    battery(&mut p, &[]);
    fuse(&mut p, "F1", "10A", ("P", "Q"), 2.0);
    let (_, load) = lamp(&mut p, "PL1", "0.1A", ("Q", "M"), 0.5);
    let sheet = &p.sheets[0];
    let report = crate::verify::verify_sheet_report(sheet, &sheet_symbol_defs(sheet));
    assert!(report.diagnostics.iter().any(|d| d.code == "elec.protection_exceeds_wire" && d.entity_ids.contains(&load[0])), "{:?}", report.diagnostics);
    let named = crate::device_function::verify_sheet_report_named(&p, sheet);
    let count = named.diagnostics.iter().filter(|d| d.code == "elec.protection_exceeds_wire" && d.entity_ids.contains(&load[0])).count();
    assert_eq!(count, 1, "{:?}", named.diagnostics);
}

/// Two fuses in parallel whose ratings add up to more than the wire's ampacity are not judged; a sum within it passes.
/// 並列のヒューズは、定格の合計が許容電流を超えれば判定せず、合計が許容電流以内なら適合とする。
#[test]
fn parallel_devices_are_judged_only_when_their_sum_fits() {
    for (rating, merged) in [("10A", true), ("5A", false)] {
        let mut p = project();
        battery(&mut p, &[]);
        fuse(&mut p, "F1", rating, ("P", "Q"), 2.0);
        fuse(&mut p, "F2", rating, ("P", "Q"), 2.0);
        let (_, load) = lamp(&mut p, "PL1", "0.1A", ("Q", "M"), 0.75);
        assert!(exceeds(&p).is_empty(), "{rating}");
        assert_eq!(names(&unjudged(&p, MERGED), load[0]), merged, "{rating}");
    }
}

/// With two parallel fuses, one rated above the wire is already an excess.
/// 並列のヒューズのうち1つでも定格が許容電流を超えれば、超過として指摘する。
#[test]
fn one_parallel_device_above_the_ampacity_is_an_excess() {
    let mut p = project();
    battery(&mut p, &[]);
    fuse(&mut p, "F1", "20A", ("P", "Q"), 2.0);
    fuse(&mut p, "F2", "3A", ("P", "Q"), 2.0);
    let (_, load) = lamp(&mut p, "PL1", "0.1A", ("Q", "M"), 0.75);
    assert!(names(&exceeds(&p), load[0]));
}

/// A return wire shared by two fused circuits carries both currents, so it is never reported as an excess from one fuse.
/// 2つのヒューズの回路が共用する戻りの電線は、片方の定格では超過にせず、合計が許容電流を超えれば判定しない。
#[test]
fn a_shared_return_wire_is_not_judged_against_one_fuse() {
    let mut p = project();
    battery(&mut p, &[]);
    fuse(&mut p, "F1", "20A", ("P", "Q"), 2.0);
    fuse(&mut p, "F2", "3A", ("P", "R"), 2.0);
    lamp(&mut p, "PL1", "0.1A", ("Q", "M"), 2.0);
    let (_, second) = lamp(&mut p, "PL2", "0.1A", ("R", "M"), 0.5);
    assert!(!names(&exceeds(&p), second[1]));
    assert!(names(&unjudged(&p, MERGED), second[1]));
}

/// A device without a rating is named as not judged for the wires behind it, and no excess is claimed.
/// 定格電流のない保護機器の下流の電線は、機器を示して「判定していません」とする。超過とはしない。
#[test]
fn a_device_without_a_rating_is_not_judged() {
    let mut p = project();
    battery(&mut p, &[]);
    fuse(&mut p, "F1", "", ("P", "Q"), 2.0);
    let (_, load) = lamp(&mut p, "PL1", "0.1A", ("Q", "M"), 0.5);
    assert!(exceeds(&p).is_empty());
    // 機器の定格の指摘が1件あり、電線の指摘は重ねない
    let skipped = unjudged(&p, "F1");
    assert!(skipped.len() == 1 && !names(&skipped, load[0]), "{skipped:?}");
}

/// An open push button between the fuse and the wire does not hide the wire from the check.
/// ヒューズと電線の間に開いた押しボタンがあっても、その先の電線を判定する。
#[test]
fn open_contacts_do_not_hide_a_wire() {
    let mut p = project();
    battery(&mut p, &[]);
    fuse(&mut p, "F1", "10A", ("P", "Q"), 2.0);
    place(&mut p, 0, "pushbutton_no", "PB1", "", &[], &[("1", "Q", 2.0), ("2", "S", 2.0)]);
    let (_, load) = lamp(&mut p, "PL1", "0.1A", ("S", "M"), 0.5);
    assert!(names(&exceeds(&p), load[0]));
}

/// A disconnector is not a protective device, so the wire behind it is compared with the fuse before it.
/// 断路器は保護機器とみなさず、その先の電線は手前のヒューズと比べる。
#[test]
fn a_disconnector_is_not_a_protective_device() {
    let mut p = project();
    battery(&mut p, &[]);
    let (f1, _) = fuse(&mut p, "F1", "10A", ("P", "Q"), 2.0);
    place(&mut p, 0, "disconnector_1p", "DS1", "", &[], &[("1", "Q", 2.0), ("2", "S", 2.0)]);
    let (_, load) = lamp(&mut p, "PL1", "0.1A", ("S", "M"), 0.5);
    let found = exceeds(&p);
    assert!(names(&found, load[0]) && names(&found, f1), "{found:?}");
}

/// A fuse on the primary side of a transformer does not judge the wires on the secondary side.
/// 変圧器の一次側のヒューズは、二次側の電線の保護機器とみなさない。
#[test]
fn a_device_before_a_transformer_does_not_protect_the_secondary() {
    let mut p = project();
    place(&mut p, 0, "ac_source", "G1", "AC200V", &[], &[("1", "U", 2.0), ("2", "V", 2.0)]);
    fuse(&mut p, "F1", "20A", ("U", "U1"), 2.0);
    place(&mut p, 0, "transformer", "T1", "", &[], &[("1", "U1", 2.0), ("2", "V", 2.0), ("3", "A", 0.5), ("4", "B", 0.5)]);
    let (_, load) = lamp(&mut p, "PL1", "0.1A", ("A", "B"), 0.5);
    assert!(!names(&exceeds(&p), load[0]));
    assert!(names(&unjudged(&p, NO_DEVICE), load[0]));
}

/// The output limit of a power supply is not treated as a protective device.
/// 電源装置の出力の制限値は保護機器とみなさず、出力側の電線は判定していないと知らせる。
#[test]
fn a_current_limit_of_a_supply_is_not_a_protective_device() {
    let mut p = project();
    battery(&mut p, &[("i_limit_a", "1A")]);
    fused_circuit(&mut p);
    let (_, load) = lamp(&mut p, "PL1", "0.1A", ("P", "M"), 0.5);
    let skipped = unjudged(&p, NO_DEVICE);
    assert!(names(&skipped, load[0]) && skipped[0].message.contains("出力の制限"), "{skipped:?}");
}

/// The project's reduction factor lowers the ampacity used for the comparison.
/// 低減係数を掛けた許容電流と比べる。
#[test]
fn the_reduction_factor_applies() {
    let mut p = project();
    p.electrical.reduction_factor = 0.5;
    for s in &mut p.sheets {
        s.electrical = p.electrical.clone();
    }
    battery(&mut p, &[]);
    fuse(&mut p, "F1", "10A", ("P", "Q"), 2.0);
    let (_, load) = lamp(&mut p, "PL1", "0.1A", ("Q", "M"), 0.75);
    assert!(names(&exceeds(&p), load[0]));
}

/// A size outside the ampacity table and a missing size are each reported once as not judged.
/// 表の範囲外の太さと未入力の太さは、超過にせず、電線ごとに1回だけ知らせる。
#[test]
fn a_size_that_cannot_be_judged_is_reported_once() {
    let mut p = project();
    battery(&mut p, &[]);
    fuse(&mut p, "F1", "10A", ("P", "Q"), 2.0);
    let (_, load) = place(&mut p, 0, "lamp", "PL1", "0.1A", &[], &[("1", "Q", 400.0), ("2", "M", 0.0)]);
    assert!(exceeds(&p).is_empty());
    let all = verify_project_report(&p).diagnostics;
    for w in &load {
        let about = all.iter().filter(|d| ["elec.not_judged", "elec.wire_unchecked"].contains(&d.code.as_str()) && d.entity_ids.contains(w)).count();
        assert_eq!(about, 1, "{all:?}");
    }
}

/// Each cable core is compared with the device using the core's own size.
/// ケーブルは、芯ごとの太さで保護機器と比べる。
#[test]
fn a_cable_core_is_judged_with_its_own_size() {
    let mut p = project();
    battery(&mut p, &[]);
    let (f1, _) = fuse(&mut p, "F1", "10A", ("P", "Q"), 2.0);
    let (l1, _) = place(&mut p, 0, "lamp", "PL1", "0.1A", &[], &[("2", "M", 2.0)]);
    let (q, _) = place(&mut p, 0, "terminal", "TB1", "", &[], &[("1", "Q", 2.0)]);
    let mut thin = core("1", "black", pin_end(q, "1"), pin_end(l1, "1"));
    thin.sq = Some(0.5);
    let cable = insert(&mut p.sheets[0], run_cable("W1", 2.0, vec![thin]));
    let found = exceeds(&p);
    assert!(names(&found, cable) && names(&found, f1), "{found:?}");
    assert!(found.iter().any(|d| d.message.contains("ケーブル W1 の芯 1 (0.5sq)")), "{found:?}");
}

/// A device on one sheet protects wires on another sheet joined by a net label.
/// 別のシートにある保護機器も、ネットラベルでつながる電線の上流として扱う。
#[test]
fn devices_apply_across_sheets() {
    let mut p = project();
    p.sheets.push(Sheet::new("2", PaperSize::A3, Orientation::Landscape));
    battery(&mut p, &[]);
    fuse(&mut p, "F1", "10A", ("P", "Q"), 2.0);
    let (_, load) = place(&mut p, 1, "lamp", "PL1", "0.1A", &[], &[("1", "Q", 0.5), ("2", "M", 0.5)]);
    let found = exceeds(&p);
    assert!(names(&found, load[0]), "{found:?}");
    assert!(found.iter().all(|d| d.sheet_id == p.sheets[1].id), "{found:?}");
}

/// The assumptions state that coordination and trip curves are not judged.
/// 計算の前提に、保護協調と動作特性曲線は判定しないことを書く。
#[test]
fn the_assumptions_say_coordination_is_not_judged() {
    let mut p = project();
    battery(&mut p, &[]);
    fuse(&mut p, "F1", "10A", ("P", "Q"), 2.0);
    let report = verify_project_report(&p);
    assert!(report.assumptions.iter().any(|a| a.contains("保護協調") && a.contains("動作特性曲線")), "{:?}", report.assumptions);
}

fn breaker(p: &mut Project, value: &str, nets: (&str, &str)) -> EntityId {
    place(p, 0, "breaker_1p", "CB1", value, &[], &[("1", nets.0, 2.0), ("2", nets.1, 2.0)]).0
}

/// A circuit breaker rated below the load current of a direct current circuit is reported like a fuse.
/// 直流の回路で定格が負荷電流より小さい遮断器は、ヒューズと同じく指摘する。
#[test]
fn a_breaker_below_its_load_current_is_reported() {
    let mut p = project();
    battery(&mut p, &[]);
    let cb = breaker(&mut p, "1A", ("P", "Q"));
    lamp(&mut p, "PL1", "2A", ("Q", "M"), 2.0);
    let found = found(&p, "elec.fuse_rating");
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(names(&found, cb) && found[0].message.contains("保護機器"), "{found:?}");
}

/// A circuit breaker without a readable rating is reported as not judged.
/// 定格電流を読み取れない遮断器は、判定していないと知らせる。
#[test]
fn a_breaker_without_a_rating_is_not_judged() {
    let mut p = project();
    battery(&mut p, &[]);
    let cb = breaker(&mut p, "", ("P", "Q"));
    lamp(&mut p, "PL1", "2A", ("Q", "M"), 2.0);
    assert!(found(&p, "elec.fuse_rating").is_empty());
    let skipped = unjudged(&p, "CB1: 定格電流");
    assert!(skipped.len() == 1 && names(&skipped, cb), "{skipped:?}");
}

/// 遮断器の遮断容量と電源の短絡電流 (kA) を、部品DBの値として持たせた回路。
fn breaking_circuit(breaking: Option<f64>, short: Option<f64>) -> (Project, EntityId) {
    let values = |key: &str, ka: Option<f64>| ka.map(|ka| format!("{{\"{key}\":{ka}}}"));
    let mut p = project();
    let source = values("short_circuit_ka", short);
    battery(&mut p, &source.as_deref().map(|v| vec![("part_ratings", v)]).unwrap_or_default());
    let part = values("breaking_ka", breaking);
    let attrs = part.as_deref().map(|v| vec![("part_ratings", v)]).unwrap_or_default();
    let cb = place(&mut p, 0, "breaker_1p", "CB1", "10A", &attrs, &[("1", "P", 2.0), ("2", "Q", 2.0)]).0;
    lamp(&mut p, "PL1", "0.1A", ("Q", "M"), 2.0);
    (p, cb)
}

/// A breaking capacity below the short-circuit value entered for the source is an error; at or above it passes.
/// 遮断容量が電源に入力した短絡電流より小さければエラーにし、以上なら指摘しない。
#[test]
fn a_breaking_capacity_below_the_short_circuit_value_is_reported() {
    let (p, cb) = breaking_circuit(Some(5.0), Some(10.0));
    let found = found(&p, "elec.breaking_capacity");
    assert!(found.len() == 1 && names(&found, cb) && found[0].severity == Severity::Error, "{found:?}");
    assert!(found[0].message.contains("5kA") && found[0].message.contains("10kA"), "{found:?}");
    for breaking in [10.0, 25.0] {
        let (p, _) = breaking_circuit(Some(breaking), Some(10.0));
        assert!(self::found(&p, "elec.breaking_capacity").is_empty());
        assert!(unjudged(&p, "遮断容量").is_empty() && unjudged(&p, "短絡電流").is_empty());
    }
}

/// Breaking capacity and short-circuit value written as symbol attributes, for example by the Link API or an agent, are
/// compared like the values entered in the panel; a text that cannot be read is not judged.
/// 遮断容量と短絡電流をシンボルの属性に書いた場合 (Link APIやエージェント) も、画面で入力した値と同じく比較する。
/// 読み取れない文字は「判定していません」と知らせる。
#[test]
fn a_breaking_capacity_written_as_an_attribute_is_compared() {
    let circuit = |breaking: &str| {
        let mut p = project();
        battery(&mut p, &[("short_circuit_ka", "10kA")]);
        let attrs = [("breaking_ka", breaking)];
        let cb = place(&mut p, 0, "breaker_1p", "CB1", "10A", &attrs, &[("1", "P", 2.0), ("2", "Q", 2.0)]).0;
        lamp(&mut p, "PL1", "0.1A", ("Q", "M"), 2.0);
        (p, cb)
    };
    let (p, cb) = circuit("5");
    let short = found(&p, "elec.breaking_capacity");
    assert!(short.len() == 1 && names(&short, cb), "{short:?}");
    let (p, _) = circuit("25 kA");
    assert!(found(&p, "elec.breaking_capacity").is_empty() && unjudged(&p, "遮断容量").is_empty());
    let (p, cb) = circuit("不明");
    assert!(names(&unjudged(&p, "遮断容量が未入力か読み取れない"), cb));
}

/// With only one of the two values entered the breaking capacity is not judged; with neither nothing is said.
/// 遮断容量と短絡電流の片方だけなら「判定していません」と知らせ、どちらもなければ何も出さない。
#[test]
fn a_breaking_capacity_with_one_value_is_not_judged() {
    let (p, cb) = breaking_circuit(Some(5.0), None);
    assert!(names(&unjudged(&p, "短絡電流が未入力"), cb));
    let (p, cb) = breaking_circuit(None, Some(5.0));
    assert!(names(&unjudged(&p, "遮断容量が未入力"), cb));
    let (p, _) = breaking_circuit(None, None);
    assert!(found(&p, "elec.breaking_capacity").is_empty());
    assert!(unjudged(&p, "遮断容量").is_empty() && unjudged(&p, "短絡電流").is_empty());
}

/// A breaker behind a rectifier that only shares 0 V with another source is not compared with that source.
/// 整流器の出力側の遮断器が、別の電源と0Vだけを共用する場合、その電源の短絡電流とは比べない。
#[test]
fn a_shared_zero_volt_does_not_make_a_source_feed_the_breaker() {
    let mut p = project();
    battery(&mut p, &[("part_ratings", r#"{"short_circuit_ka":10}"#)]);
    fused_circuit(&mut p);
    place(&mut p, 0, "ac_source", "G2", "AC24V", &[], &[("1", "U", 2.0), ("2", "V", 2.0)]);
    place(&mut p, 0, "rectifier_bridge", "BD1", "", &[], &[("1", "U", 2.0), ("2", "V", 2.0), ("3", "C", 2.0), ("4", "M", 2.0)]);
    let leads = [("1", "C", 2.0), ("2", "D", 2.0), ("3", "M", 2.0), ("4", "E", 2.0)];
    let (cb, _) = place(&mut p, 0, "breaker_2p", "CB1", "5A", &[("part_ratings", r#"{"breaking_ka":5}"#)], &leads);
    lamp(&mut p, "PL1", "0.1A", ("D", "E"), 2.0);
    assert!(found(&p, "elec.breaking_capacity").is_empty(), "{:?}", found(&p, "elec.breaking_capacity"));
    assert!(names(&unjudged(&p, "変圧器と電源装置の出力側"), cb));
}

/// A thermal relay does not interrupt a short circuit, so it is not asked for a breaking capacity.
/// サーマルリレーは短絡電流を遮断する機器ではないので、遮断容量を求めない。
#[test]
fn a_thermal_relay_has_no_breaking_capacity_check() {
    let mut p = project();
    battery(&mut p, &[("part_ratings", r#"{"short_circuit_ka":10}"#)]);
    let (th, _) = place(&mut p, 0, "breaker_1p", "THR1", "5A", &[("protective_kind", "thermal")], &[("1", "P", 2.0), ("2", "Q", 2.0)]);
    lamp(&mut p, "PL1", "0.1A", ("Q", "M"), 2.0);
    assert!(!names(&unjudged(&p, "遮断容量"), th));
    let rows = protection_table_rows(&p);
    assert_eq!(cell(&PROTECTION_TABLE_COLUMNS, row_of(&rows, "THR1"), "遮断容量の判定"), "対象外");
}

/// Devices without a breaking capacity are gathered into one entry per sheet, naming the first five.
/// 遮断容量のない保護機器は、シートごとに1件にまとめ、先頭の5台の参照記号と残りの台数を示す。
#[test]
fn missing_breaking_capacities_are_one_entry_per_sheet() {
    let mut p = project();
    battery(&mut p, &[("part_ratings", r#"{"short_circuit_ka":10}"#)]);
    let ids: Vec<EntityId> = (1..=7).map(|i| fuse(&mut p, &format!("F{i}"), "3A", ("P", &format!("Q{i}")), 2.0).0).collect();
    let skipped = unjudged(&p, "遮断容量が未入力");
    assert!(skipped.len() == 1 && ids.iter().all(|id| names(&skipped, *id)), "{skipped:?}");
    assert!(skipped[0].message.contains("ほか2台"), "{skipped:?}");
}

/// An AC supply and a DC coil on the same net are reported as mixed voltage classes, once.
/// 交流の電源の線に直流のコイルをつなぐと、電圧の区分の混在を1件指摘する。
#[test]
fn alternating_and_direct_parts_on_one_net_are_reported() {
    let mut p = project();
    place(&mut p, 0, "ac_source", "G1", "AC200V", &[], &[("1", "U", 2.0), ("2", "V", 2.0)]);
    let (k, _) = place(&mut p, 0, "relay_coil", "K1", "DC24V", &[], &[("A1", "U", 2.0), ("A2", "V", 2.0)]);
    let found = found(&p, "elec.voltage_class_mixed");
    assert!(found.len() == 1 && names(&found, k) && found[0].severity == Severity::Warning, "{found:?}");
    assert!(found[0].message.contains("交流") && found[0].message.contains("直流"), "{found:?}");
}

/// Different voltages of the same kind on one net are not called a mix, because no voltage bands are defined.
/// 同じ交流や直流どうしで電圧が違うだけなら、区分の混在とはしない (電圧の高さの区分は定めていない)。
#[test]
fn different_voltages_of_one_kind_are_not_a_mix() {
    let mut p = project();
    battery(&mut p, &[]);
    lamp(&mut p, "PL1", "DC12V 1W", ("P", "M"), 2.0);
    lamp(&mut p, "PL2", "DC24V 1W", ("P", "M"), 2.0);
    assert!(found(&p, "elec.voltage_class_mixed").is_empty());
}

/// A contact rating written on a coil, such as AC250V 5A, is not read as the coil's supply.
/// コイルの値の欄の接点の定格 (AC250V 5A) は、コイルの電圧とみなさない。
#[test]
fn a_contact_rating_on_a_coil_is_not_a_voltage_class() {
    let mut p = project();
    battery(&mut p, &[]);
    place(&mut p, 0, "relay_coil", "K1", "AC250V 5A", &[], &[("A1", "P", 2.0), ("A2", "M", 2.0)]);
    assert!(found(&p, "elec.voltage_class_mixed").is_empty());
}

fn block_with_pe(p: &mut Project, leads: &[(&str, &str, f64)]) -> EntityId {
    let pins = r#"{"left":[{"no":"1"},{"no":"2"},{"no":"PE"}]}"#;
    place(p, 0, "block", "U1", "", &[("block_pins", pins)], leads).0
}

/// A part with a PE pin that reaches no protective earth is reported.
/// PEのピンが保護接地につながらない部品は指摘する。
#[test]
fn a_pe_pin_without_protective_earth_is_reported() {
    let mut p = project();
    let u = block_with_pe(&mut p, &[("PE", "X", 2.0)]);
    let found = found(&p, "elec.pe_missing");
    assert!(found.len() == 1 && names(&found, u) && found[0].message.contains("U1"), "{found:?}");
}

/// A PE pin wired to the protective earth mark passes.
/// PEのピンが保護接地の印につながれば指摘しない。
#[test]
fn a_pe_pin_on_the_protective_earth_passes() {
    let mut p = project();
    block_with_pe(&mut p, &[("PE", "PE", 2.0)]);
    place(&mut p, 0, "earth_protective", "", "", &[], &[("1", "PE", 2.0)]);
    assert!(found(&p, "elec.pe_missing").is_empty());
}

/// A net only named PE, with no earth mark or potential, is not judged rather than passed.
/// ネット名がPEだけで保護接地の印も電位もないときは、判定していないと知らせる。
#[test]
fn a_net_only_named_pe_is_not_judged() {
    let mut p = project();
    let u = block_with_pe(&mut p, &[("PE", "PE", 2.0)]);
    assert!(found(&p, "elec.pe_missing").is_empty());
    assert!(names(&unjudged(&p, "ネット名がPE"), u));
}

/// An AC supply in a drawing with no protective earth anywhere is reported.
/// 交流の電源があるのに、図面に保護接地がひとつもなければ指摘する。
#[test]
fn an_ac_supply_without_any_protective_earth_is_reported() {
    let mut p = project();
    let (g, _) = place(&mut p, 0, "ac_source", "G1", "AC200V", &[], &[("1", "U", 2.0), ("2", "V", 2.0)]);
    lamp(&mut p, "PL1", "AC200V 0.1A", ("U", "V"), 2.0);
    assert!(names(&found(&p, "elec.pe_missing"), g));
    place(&mut p, 0, "earth_protective", "", "", &[], &[("1", "E", 2.0)]);
    assert!(found(&p, "elec.pe_missing").is_empty());
}

/// Protective conductors are not compared with protective devices.
/// 保護接地の電線は、保護機器の定格とは比べない。
#[test]
fn protective_conductors_are_left_out_of_the_wire_check() {
    let mut p = project();
    battery(&mut p, &[]);
    fuse(&mut p, "F1", "10A", ("P", "Q"), 0.75);
    lamp(&mut p, "PL1", "0.1A", ("Q", "M"), 0.75);
    let (_, earth) = place(&mut p, 0, "earth_protective", "", "", &[], &[("1", "E", 0.5)]);
    assert!(exceeds(&p).is_empty());
    assert!(!names(&found(&p, "elec.not_judged"), earth[0]));
}

use crate::protection_report::{
    load_table_csv, load_table_rows_with, protection_table_csv, protection_table_rows, LOAD_TABLE_COLUMNS,
    PROTECTION_TABLE_COLUMNS,
};

fn cell<'a>(columns: &[&str], row: &'a [String], name: &str) -> &'a str {
    &row[columns.iter().position(|c| *c == name).unwrap_or_else(|| panic!("列 {name}"))]
}

fn row_of<'a>(rows: &'a [Vec<String>], reference: &str) -> &'a [String] {
    rows.iter().find(|r| r[1] == reference).unwrap_or_else(|| panic!("{reference}: {rows:?}"))
}

fn lengths(p: &mut Project, metres: f64) {
    for e in p.sheets[0].entities.values_mut() {
        if let Entity::Wire(w) = e {
            w.length_m = Some(metres);
        }
    }
}

/// The protection table lists each device with its rating, the wires behind it and the smallest ampacity.
/// 保護機器一覧には、機器ごとに定格、下流の電線の本数、一番小さい太さと許容電流を載せる。
#[test]
fn the_protection_table_lists_the_device_and_its_thinnest_wire() {
    let mut p = project();
    battery(&mut p, &[]);
    fuse(&mut p, "F1", "10A", ("P", "Q"), 2.0);
    lamp(&mut p, "PL1", "0.1A", ("Q", "M"), 0.5);
    let rows = protection_table_rows(&p);
    let row = row_of(&rows, "F1");
    let get = |name| cell(&PROTECTION_TABLE_COLUMNS, row, name);
    assert_eq!(get("定格電流(A)"), "10");
    assert_eq!(get("保護する電線"), "4本");
    assert_eq!(get("最小の太さ(sq)"), "0.5");
    assert_eq!(get("最小の許容電流(A)"), "5");
    assert_eq!(get("電線の判定"), "超過");
    assert!(get("理由").contains("0.5sq"), "{row:?}");
    assert!(protection_table_csv(&p).starts_with(&PROTECTION_TABLE_COLUMNS.join(",")));
}

/// A device whose wires all carry its rating is listed as passing, and one without a rating as not judged.
/// 下流の電線がすべて定格以上の機器は「適合」、定格が分からない機器は「未判定」と理由を載せる。
#[test]
fn the_protection_table_tells_passing_from_not_judged() {
    let mut p = project();
    battery(&mut p, &[]);
    fuse(&mut p, "F1", "10A", ("P", "Q"), 2.0);
    lamp(&mut p, "PL1", "0.1A", ("Q", "M"), 2.0);
    fuse(&mut p, "F2", "", ("P", "R"), 2.0);
    lamp(&mut p, "PL2", "0.1A", ("R", "M2"), 2.0);
    place(&mut p, 0, "battery", "G2", "DC24V", &[], &[("1", "P2", 2.0), ("2", "M2", 2.0)]);
    let rows = protection_table_rows(&p);
    assert_eq!(cell(&PROTECTION_TABLE_COLUMNS, row_of(&rows, "F1"), "電線の判定"), "適合");
    let unrated = row_of(&rows, "F2");
    assert_eq!(cell(&PROTECTION_TABLE_COLUMNS, unrated, "電線の判定"), "未判定");
    assert!(cell(&PROTECTION_TABLE_COLUMNS, unrated, "理由").contains("定格電流"), "{unrated:?}");
}

/// Without the circuit solver the load table still lists direct-current loads and says they are not judged.
/// 回路計算プログラムがなくても、直流の負荷は一覧に載せ、判定していない理由を示す。
#[test]
fn the_load_table_without_a_solver_says_why_it_is_not_judged() {
    let mut p = project();
    battery(&mut p, &[]);
    lamp(&mut p, "PL1", "0.1A", ("P", "M"), 0.75);
    let rows = load_table_rows_with(&p, None);
    let row = row_of(&rows, "PL1");
    assert_eq!(cell(&LOAD_TABLE_COLUMNS, row, "定格電流(A)"), "0.1");
    assert_eq!(cell(&LOAD_TABLE_COLUMNS, row, "電圧降下の判定"), "未判定");
    assert!(cell(&LOAD_TABLE_COLUMNS, row, "理由").contains("ngspice"), "{row:?}");
    assert!(load_table_csv(&p).starts_with(&LOAD_TABLE_COLUMNS.join(",")));
}

/// With wire lengths entered, the load table gives the current, the voltage at the load and the drop.
/// 電線の長さを入力すると、負荷の一覧に計算電流、負荷の電圧、電圧降下を載せる。
#[test]
fn the_load_table_gives_the_direct_current_drop() {
    let Some(exe) = crate::ngspice::find_ngspice() else { return };
    let mut p = project();
    battery(&mut p, &[]);
    lamp(&mut p, "PL1", "1A", ("P", "M"), 0.75);
    lengths(&mut p, 1.0);
    let rows = load_table_rows_with(&p, Some(&exe));
    let row = row_of(&rows, "PL1");
    assert_eq!(cell(&LOAD_TABLE_COLUMNS, row, "電源方式"), "直流");
    assert!(cell(&LOAD_TABLE_COLUMNS, row, "計算電流(A)").starts_with('0') || cell(&LOAD_TABLE_COLUMNS, row, "計算電流(A)").starts_with('1'), "{row:?}");
    assert!(!cell(&LOAD_TABLE_COLUMNS, row, "負荷の電圧(V)").is_empty(), "{row:?}");
    assert!(!cell(&LOAD_TABLE_COLUMNS, row, "電圧降下(%)").is_empty(), "{row:?}");
    // 手計算: 2m × 0.0175 ÷ 0.75 + 2m × 0.0175 ÷ 2 = 0.0642Ω、負荷 24Ω。0.0642 ÷ 24.0642 = 0.27%
    assert_eq!(cell(&LOAD_TABLE_COLUMNS, row, "電圧降下(%)"), "0.27", "{row:?}");
    assert_eq!(cell(&LOAD_TABLE_COLUMNS, row, "負荷の電圧(V)"), "23.94", "{row:?}");
    assert_eq!(cell(&LOAD_TABLE_COLUMNS, row, "電圧降下の判定"), "適合");
}

/// A load whose wires have no length is not judged for its drop, never passed.
/// 長さが未入力の電線で給電する負荷は、電圧降下を「適合」にせず「未判定」にする。
#[test]
fn a_load_behind_wires_without_length_is_not_passed() {
    let Some(exe) = crate::ngspice::find_ngspice() else { return };
    let mut p = project();
    battery(&mut p, &[]);
    lamp(&mut p, "PL1", "1A", ("P", "M"), 0.75);
    let rows = load_table_rows_with(&p, Some(&exe));
    let row = row_of(&rows, "PL1");
    assert_eq!(cell(&LOAD_TABLE_COLUMNS, row, "電圧降下の判定"), "未判定");
    assert!(cell(&LOAD_TABLE_COLUMNS, row, "理由").contains("長さ"), "{row:?}");
    assert!(cell(&LOAD_TABLE_COLUMNS, row, "電圧降下(%)").is_empty(), "{row:?}");
}

/// An alternating-current load is listed with its drop, without the circuit solver.
/// 交流の負荷は、回路計算プログラムがなくても電圧降下を一覧に載せる。
#[test]
fn the_load_table_gives_the_alternating_current_drop() {
    let mut p = project();
    place(&mut p, 0, "ac_source", "G1", "AC100V", &[], &[("1", "U", 2.0), ("2", "V", 2.0)]);
    lamp(&mut p, "H1", "", ("U", "V"), 2.0);
    for e in p.sheets[0].entities.values_mut() {
        if let Entity::Symbol(s) = e {
            if s.reference == "H1" {
                s.attrs.insert("current_a".into(), "10".into());
            }
        }
    }
    lengths(&mut p, 10.0);
    let rows = load_table_rows_with(&p, None);
    let row = row_of(&rows, "H1");
    assert_eq!(cell(&LOAD_TABLE_COLUMNS, row, "電源方式"), "交流");
    assert_eq!(cell(&LOAD_TABLE_COLUMNS, row, "計算電流(A)"), "10");
    // 手計算: 片道 20m、35.6 × 20 × 10 ÷ (1000 × 2) = 3.56V (100V の 3.56%)
    assert_eq!(cell(&LOAD_TABLE_COLUMNS, row, "電圧降下(%)"), "3.56");
    assert_eq!(cell(&LOAD_TABLE_COLUMNS, row, "負荷の電圧(V)"), "96.44");
    assert_eq!(cell(&LOAD_TABLE_COLUMNS, row, "電圧降下の判定"), "超過", "{row:?}");
}

/// The protection table judges wires and breaking capacity in separate columns, each never passed without its values.
/// 保護機器一覧は、電線と遮断容量を別の列で判定する。遮断容量と短絡電流がなければ、遮断容量は「未判定」になる。
#[test]
fn the_protection_table_judges_wires_and_breaking_capacity_apart() {
    for (values, expected) in [((None, None), "未判定"), ((Some(5.0), Some(10.0)), "超過"), ((Some(10.0), Some(5.0)), "適合")] {
        let (p, _) = breaking_circuit(values.0, values.1);
        let rows = protection_table_rows(&p);
        let row = row_of(&rows, "CB1");
        assert_eq!(cell(&PROTECTION_TABLE_COLUMNS, row, "電線の判定"), "適合", "{row:?}");
        assert_eq!(cell(&PROTECTION_TABLE_COLUMNS, row, "遮断容量の判定"), expected, "{row:?}");
        assert_eq!(cell(&PROTECTION_TABLE_COLUMNS, row, "理由").is_empty(), expected == "適合", "{row:?}");
    }
}

/// A device whose return wire is shared with an unprotected circuit is listed as not judged, with the reason.
/// 戻りの電線を保護機器のない回路と共用する機器は、一覧で「適合」にせず「未判定」と理由を載せる。
#[test]
fn the_protection_table_does_not_pass_a_device_with_unjudged_wires() {
    let mut p = project();
    battery(&mut p, &[]);
    fused_circuit(&mut p);
    lamp(&mut p, "PL1", "0.1A", ("P", "M"), 2.0);
    let rows = protection_table_rows(&p);
    let row = row_of(&rows, "F9");
    assert_eq!(cell(&PROTECTION_TABLE_COLUMNS, row, "電線の判定"), "未判定", "{row:?}");
    assert!(cell(&PROTECTION_TABLE_COLUMNS, row, "理由").contains("共用"), "{row:?}");
}

/// A load behind a second load, with almost no current, is not listed as passing.
/// 電流がほとんど流れない負荷は、電圧降下がなくても「適合」にせず「未判定」にする。
#[test]
fn a_load_without_current_is_not_passed() {
    let Some(exe) = crate::ngspice::find_ngspice() else { return };
    let mut p = project();
    battery(&mut p, &[]);
    // 電流の分からない負荷 (1 MΩ) と直列
    lamp(&mut p, "PL1", "1A", ("P", "X"), 0.75);
    lamp(&mut p, "PL2", "", ("X", "M"), 0.75);
    lengths(&mut p, 1.0);
    let rows = load_table_rows_with(&p, Some(&exe));
    let row = row_of(&rows, "PL1");
    assert_eq!(cell(&LOAD_TABLE_COLUMNS, row, "電圧降下の判定"), "未判定", "{row:?}");
    assert!(cell(&LOAD_TABLE_COLUMNS, row, "計算電流(A)").is_empty(), "{row:?}");
}

/// A current worked out from the power is shown as calculated; the rated current stays blank when it was not entered.
/// 消費電力から求めた電流は計算電流に載せ、入力していない定格電流は空欄にする。
#[test]
fn a_rated_current_that_was_not_entered_is_blank() {
    let mut p = project();
    place(&mut p, 0, "ac_source", "G1", "AC100V", &[], &[("1", "U", 2.0), ("2", "V", 2.0)]);
    let attrs = [("rated_v", "100V"), ("rated_w", "500W"), ("power_factor", "1")];
    place(&mut p, 0, "lamp", "H1", "", &attrs, &[("1", "U", 2.0), ("2", "V", 2.0)]);
    let rows = load_table_rows_with(&p, None);
    let row = row_of(&rows, "H1");
    assert_eq!(cell(&LOAD_TABLE_COLUMNS, row, "計算電流(A)"), "5", "{row:?}");
    assert_eq!(cell(&LOAD_TABLE_COLUMNS, row, "定格電流(A)"), "", "{row:?}");
}

/// A part number in the value field is not listed as a rated voltage, while a written voltage is.
/// 値の欄が型番だけなら定格電圧は空欄にし、電圧が書かれていればその文字を載せる。名称は日本語で載せる。
#[test]
fn a_part_number_is_not_listed_as_a_rated_voltage() {
    for (value, shown) in [("SAMPLE-RY-24", ""), ("DC24V", "DC24V")] {
        let mut p = project();
        battery(&mut p, &[]);
        place(&mut p, 0, "relay_coil", "K1", value, &[], &[("A1", "P", 2.0), ("A2", "M", 2.0)]);
        let rows = load_table_rows_with(&p, None);
        let row = row_of(&rows, "K1");
        assert_eq!(cell(&LOAD_TABLE_COLUMNS, row, "定格電圧"), shown);
        assert!(!cell(&LOAD_TABLE_COLUMNS, row, "名称").is_ascii(), "{row:?}");
    }
}

/// A device without a rating and without wires says both in the protection table.
/// 定格がなく下流の電線もたどれない保護機器は、保護機器一覧に両方の理由を載せる。
#[test]
fn a_device_without_rating_or_wires_gives_both_reasons() {
    let mut p = project();
    fuse(&mut p, "F1", "", ("P", "Q"), 2.0);
    let rows = protection_table_rows(&p);
    let reason = cell(&PROTECTION_TABLE_COLUMNS, row_of(&rows, "F1"), "理由");
    assert!(reason.contains("定格電流が未入力") && reason.contains("下流の電線をたどれません"), "{reason}");
}

/// English notes about wires that are not judged write one wire as "1 wire" and several as "2 wires".
/// 判定していない電線の英語の知らせは、1本なら "1 wire"、複数なら "2 wires" と書きます。
#[test]
fn unjudged_wires_are_counted_in_singular_and_plural_in_english() {
    // 電源とヒューズを1本の電線でつなぐか、名前の同じ2本の電線でつなぐ
    for (direct, wires) in [(true, "1 wire"), (false, "2 wires")] {
        let mut p = project();
        let lead: &[(&str, &str, f64)] = if direct { &[] } else { &[("1", "P", 2.0)] };
        let (g, _) = place(&mut p, 0, "battery", "G1", "DC24V", &[], &[&[("2", "M", 2.0)], lead].concat());
        let (f, _) = place(&mut p, 0, "fuse", "F1", "3A", &[], &[&[("2", "Q", 2.0)], lead].concat());
        lamp(&mut p, "PL1", "0.1A", ("Q", "M"), 2.0);
        if direct {
            let ends = [g, f].map(|id| {
                let Entity::Symbol(s) = &p.sheets[0].entities[&id] else { unreachable!() };
                let def = crate::symbol::resolve_symbol(&s.symbol_id).unwrap();
                let at = crate::netlist::pin_positions(s, &def).into_iter().find(|(n, _)| n == "1").unwrap().1;
                (at.x, at.y)
            });
            let [a, b] = ends;
            let mut w = wire(&[a, (a.0, 200.0), (b.0, 200.0), b]);
            w.sq = 2.0;
            insert(&mut p.sheets[0], Entity::Wire(w));
        }
        let all = found(&p, "elec.not_judged");
        let text = format!("Not compared with a protective device rating: {wires} between the supply and the first protective device");
        assert!(all.iter().any(|d| d.message.get(crate::lang::Lang::En).starts_with(&text)), "{text}: {all:?}");
    }
}

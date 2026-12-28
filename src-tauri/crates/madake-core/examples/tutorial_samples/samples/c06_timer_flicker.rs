//! 回路6: 限時動作タイマとフリッカ。上がタイマ (a接点、b接点、c接点)、下が2つのタイマのフリッカ。

use super::*;
use madake_core::device::FunctionKind;

pub fn project() -> Result<Project> {
    let mut b = Builder::new(6, "タイマとフリッカ", "SMP-006", "限時動作タイマとフリッカの回路", &["タイマ回路"])?;
    let ps = b.symbol("battery", "PS1", "SAMPLE-PS24", (240.0, 50.0), 0, "制御電源")?;
    b.electrical(&ps, &[(Field::System, text("dc")), (Field::NominalV, number(24.0))])?;
    let fuse = b.symbol("fuse", "F1", "SAMPLE-FU1A", (130.0, 50.0), 0, "")?;
    b.electrical(&fuse, &[(Field::RatedA, number(1.0))])?;

    let sw1 = b.symbol("switch_spst", "SW1", "SAMPLE-SW", (100.0, 85.0), 0, "タイマ起動")?;
    let k1 = b.symbol("timer_on_coil", "K1", "SAMPLE-TM-24", (300.0, 85.0), 0, "5秒")?;
    b.electrical(&k1, &coil_ratings())?;
    let inst = b.symbol("relay_contact_no", "K1", "", (200.0, 160.0), 0, "瞬時接点")?;
    let l1 = b.symbol("lamp", "L1", "SAMPLE-PL-24", (300.0, 160.0), 0, "タイマ通電")?;
    b.electrical(&l1, &lamp_ratings())?;
    let change = b.symbol("timer_on_contact_co", "K1", "", (200.0, 117.5), 0, "限時接点")?;
    let l2 = b.symbol("lamp", "L2", "SAMPLE-PL-24", (300.0, 115.0), 0, "時間経過後")?;
    b.electrical(&l2, &lamp_ratings())?;
    let l3 = b.symbol("lamp", "L3", "SAMPLE-PL-24", (300.0, 135.0), 0, "時間経過前")?;
    b.electrical(&l3, &lamp_ratings())?;

    let sw2 = b.symbol("switch_spst", "SW2", "SAMPLE-SW", (100.0, 195.0), 0, "点滅起動")?;
    let k3_break = b.symbol("timer_on_contact_nc", "K3", "", (200.0, 195.0), 0, "")?;
    let k2 = b.symbol("timer_on_coil", "K2", "SAMPLE-TM-24", (300.0, 195.0), 0, "1秒")?;
    b.electrical(&k2, &coil_ratings())?;
    let k2_first = b.symbol("timer_on_contact_no", "K2", "", (200.0, 220.0), 0, "")?;
    let k3 = b.symbol("timer_on_coil", "K3", "SAMPLE-TM-24", (300.0, 220.0), 0, "1秒")?;
    b.electrical(&k3, &coil_ratings())?;
    let k2_second = b.symbol("timer_on_contact_no", "K2", "", (200.0, 242.5), 0, "")?;
    let l4 = b.symbol("lamp", "L4", "SAMPLE-PL-24", (300.0, 242.5), 0, "点滅")?;
    b.electrical(&l4, &lamp_ratings())?;

    let delayed = |b: &mut Builder, coil, list: &[(&SymbolInstance, FunctionKind, &[&str])]| b.relay_terminals(coil, list);
    delayed(&mut b, &k1, &[
        (&inst, FunctionKind::ContactNo, &["13", "14"]),
        (&change, FunctionKind::ContactCo, &["15", "18", "16"]),
    ])?;
    delayed(&mut b, &k2, &[
        (&k2_first, FunctionKind::ContactNo, &["17", "18"]),
        (&k2_second, FunctionKind::ContactNo, &["27", "28"]),
    ])?;
    delayed(&mut b, &k3, &[(&k3_break, FunctionKind::ContactNc, &["15", "16"])])?;

    b.wire(DC_P, &[(232.5, 50.0), pin(&fuse, "2")?])?;
    b.wire(DC_P, &[pin(&fuse, "1")?, (60.0, 50.0)])?;
    b.wire(DC_P, &[(60.0, 50.0), (60.0, 195.0)])?;
    b.wire(DC_N, &[(247.5, 50.0), (360.0, 50.0)])?;
    b.wire(DC_N, &[(360.0, 50.0), (360.0, 242.5)])?;
    b.rail("P24", (60.0, 50.0), Some((24.0, Pole::Plus)))?;
    b.rail("N24", (360.0, 50.0), Some((0.0, Pole::Minus)))?;

    // タイマの回路
    b.wire(DC_P, &[(60.0, 85.0), pin(&sw1, "1")?])?;
    b.wire(DC_P, &[pin(&sw1, "2")?, pin(&k1, "A1")?])?;
    b.wire(DC_P, &[(60.0, 160.0), pin(&inst, "1")?])?;
    b.wire(DC_P, &[pin(&inst, "2")?, pin(&l1, "1")?])?;
    let (com, no, nc) = (pin(&change, "15")?, pin(&change, "18")?, pin(&change, "16")?);
    // c接点の共通はSW1の先から取る。SW1が開いている間は、L2もL3も点灯しない
    b.wire(DC_P, &[(150.0, 85.0), (150.0, com.1), com])?;
    b.wire(DC_P, &[no, (no.0, no.1), (230.0, no.1), pin(&l2, "1")?])?;
    b.wire(DC_P, &[nc, (220.0, nc.1), (220.0, 135.0), pin(&l3, "1")?])?;
    for y in [85.0, 115.0, 135.0, 160.0] {
        b.wire(DC_N, &[(307.5, y), (360.0, y)])?;
    }

    // フリッカの回路。SW2の先を分けて、2つのコイルと表示灯に使う
    b.wire(DC_P, &[(60.0, 195.0), pin(&sw2, "1")?])?;
    b.wire(DC_P, &[pin(&sw2, "2")?, pin(&k3_break, "1")?])?;
    b.wire(DC_P, &[pin(&k3_break, "2")?, pin(&k2, "A1")?])?;
    for (contact, load, previous) in [(&k2_first, &k3, 195.0), (&k2_second, &l4, 220.0)] {
        let y = contact.at.y;
        b.wire(DC_P, &[(140.0, previous), (140.0, y), pin(contact, "1")?])?;
        let first = if load.symbol_id == "lamp" { "1" } else { "A1" };
        b.wire(DC_P, &[pin(contact, "2")?, pin(load, first)?])?;
    }
    for y in [195.0, 220.0, 242.5] {
        b.wire(DC_N, &[(307.5, y), (360.0, y)])?;
    }
    b.junctions(&[(60.0, 85.0), (60.0, 160.0), (150.0, 85.0), (360.0, 85.0), (360.0, 115.0), (360.0, 135.0)])?;
    b.junctions(&[(360.0, 160.0), (360.0, 195.0), (360.0, 220.0), (140.0, 195.0), (140.0, 220.0)])?;

    b.note((80.0, 67.5), "SW1を閉じて5秒後に、K1の限時接点が切り替わる。瞬時接点はすぐに閉じる")?;
    b.note((80.0, 177.5), "SW2を閉じている間、K2とK3が交互に動作して、L4が点滅する")?;

    b.case("SW1を閉じる (経過前)", &["SW1"], Vec::new())?;
    b.case("SW1を閉じて時間が経過", &["SW1", "K1"], Vec::new())?;
    b.case("フリッカ1 (開始直後)", &["SW2"], Vec::new())?;
    b.case("フリッカ2 (K2が動作)", &["SW2", "K2"], Vec::new())?;
    b.case("フリッカ3 (K3が動作)", &["SW2", "K2", "K3"], Vec::new())?;
    b.finish()
}

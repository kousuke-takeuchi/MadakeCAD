//! 回路5: 三相電動機の正逆転。電磁接触器を2台使い、電気的なインターロックを組む。

use super::*;
use madake_core::device::FunctionKind;

pub fn project() -> Result<Project> {
    let mut b = Builder::new(5, "電動機の正逆転", "SMP-005", "三相電動機の正逆転回路", &["正逆転回路"])?;

    // ---- 主回路 ----
    let g1 = b.symbol("ac3_source", "G1", "SAMPLE-AC200", (85.0, 35.0), 270, "")?;
    let g1 = b.mirrored(g1)?;
    b.electrical(&g1, &[(Field::System, text("ac3")), (Field::NominalV, number(200.0)), (Field::FrequencyHz, number(50.0))])?;
    let cb = b.symbol("breaker_3p", "CB1", "SAMPLE-CB3P", (80.0, 70.0), 0, "")?;
    b.electrical(&cb, &[(Field::RatedA, number(15.0))])?;
    let forward = b.symbol("contactor_3p", "K1", "", (80.0, 115.0), 0, "")?;
    let reverse = b.symbol("contactor_3p", "K2", "", (130.0, 115.0), 0, "")?;
    let thr = b.symbol("thermal_overload_3p", "F2", "SAMPLE-THR", (80.0, 160.0), 0, "")?;
    b.electrical(&thr, &[(Field::RatedA, number(4.0))])?;
    let x1 = b.symbol("terminal_block_4p", "X1", "SAMPLE-TB-4P", (82.5, 197.5), 270, "")?;
    let m1 = b.symbol("motor_3ph", "M1", "SAMPLE-MT075", (80.0, 247.5), 0, "")?;
    b.electrical(&m1, &[(Field::System, text("ac3")), (Field::RatedV, number(200.0)), (Field::RatedA, number(3.8))])?;
    let panel_pe = b.symbol("earth_protective", "", "", (160.0, 195.0), 0, "")?;
    let motor_pe = b.symbol("earth_protective", "", "", (110.0, 260.0), 0, "")?;

    for (x, phase) in [(75.0, "L1"), (80.0, "L2"), (85.0, "L3")] {
        b.wire(MAIN, &[pin(&g1, phase)?, (x, 62.5)])?;
        b.wire(MAIN, &[(x, 77.5), (x, 107.5)])?;
        b.wire(MAIN, &[(x, 122.5), (x, 152.5)])?;
    }
    // 逆転の接触器は、遮断器の後で分けて、出力側でL1とL3を入れ替える
    for (from, to, y) in [(75.0, 125.0, 85.0), (80.0, 130.0, 92.5), (85.0, 135.0, 100.0)] {
        b.wire(MAIN, &[(from, y), (to, y), (to, 107.5)])?;
        b.junctions(&[(from, y)])?;
    }
    for (from, to, y) in [(125.0, 85.0, 127.5), (130.0, 80.0, 135.0), (135.0, 75.0, 142.5)] {
        b.wire(MAIN, &[(from, 122.5), (from, y), (to, y)])?;
        b.junctions(&[(to, y)])?;
    }
    for (i, x) in [75.0, 80.0, 85.0].into_iter().enumerate() {
        let terminal = (i + 1).to_string();
        b.wire(MAIN, &[(x, thr.at.y + 7.5), pin_at(&x1, &terminal, 1)?])?;
        let bottom = pin_at(&x1, &terminal, 0)?;
        let motor = pin(&m1, ["U", "V", "W"][i])?;
        b.wire(MAIN, &[bottom, (bottom.0, 230.0), (motor.0, 230.0), motor])?;
    }
    let (pe_top, pe_bottom) = (pin_at(&x1, "4", 1)?, pin_at(&x1, "4", 0)?);
    let earth = pin(&panel_pe, "1")?;
    b.wire(PE, &[pe_top, (pe_top.0, 180.0), (earth.0, 180.0), earth])?;
    let g1_pe = pin(&g1, "PE")?;
    b.wire(PE, &[g1_pe, (g1_pe.0, 50.0), (150.0, 50.0), (150.0, 180.0)])?;
    b.junctions(&[(150.0, 180.0)])?;
    let earth = pin(&motor_pe, "1")?;
    b.wire(PE, &[pe_bottom, (pe_bottom.0, 240.0), (earth.0, 240.0), earth])?;
    b.cable("W1", "SAMPLE-CV4C", 2.0, (70.0, 222.5), (95.0, 212.5))?;

    // ---- 制御回路 ----
    let ps = b.symbol("battery", "PS1", "SAMPLE-PS24", (290.0, 50.0), 0, "制御電源")?;
    b.electrical(&ps, &[(Field::System, text("dc")), (Field::NominalV, number(24.0))])?;
    let fuse = b.symbol("fuse", "F1", "SAMPLE-FU1A", (240.0, 50.0), 0, "")?;
    b.electrical(&fuse, &[(Field::RatedA, number(1.0))])?;
    let trip = b.symbol("thermal_overload_contact_nc", "F2", "", (220.0, 90.0), 0, "")?;
    b.symbol("pushbutton_nc", "PB1", "SAMPLE-PB-B", (250.0, 90.0), 0, "停止")?;

    b.symbol("pushbutton_no", "PB2", "SAMPLE-PB-A", (290.0, 90.0), 0, "正転")?;
    let k2_interlock = b.symbol("relay_contact_nc", "K2", "", (325.0, 90.0), 0, "インターロック")?;
    let coil1 = b.symbol("relay_coil", "K1", "SAMPLE-MC-24", (360.0, 90.0), 0, "正転")?;
    b.electrical(&coil1, &coil_ratings())?;
    b.fix_number(&coil1)?;
    let hold1 = b.symbol("relay_contact_no", "K1", "", (290.0, 115.0), 0, "自己保持")?;

    b.symbol("pushbutton_no", "PB3", "SAMPLE-PB-A", (290.0, 150.0), 0, "逆転")?;
    let k1_interlock = b.symbol("relay_contact_nc", "K1", "", (325.0, 150.0), 0, "インターロック")?;
    let coil2 = b.symbol("relay_coil", "K2", "SAMPLE-MC-24", (360.0, 150.0), 0, "逆転")?;
    b.electrical(&coil2, &coil_ratings())?;
    b.fix_number(&coil2)?;
    let hold2 = b.symbol("relay_contact_no", "K2", "", (290.0, 175.0), 0, "自己保持")?;

    let run1 = b.symbol("relay_contact_no", "K1", "", (220.0, 200.0), 0, "")?;
    let l1 = b.symbol("lamp", "L1", "SAMPLE-PL-24", (360.0, 200.0), 0, "正転中")?;
    b.electrical(&l1, &lamp_ratings())?;
    let run2 = b.symbol("relay_contact_no", "K2", "", (220.0, 220.0), 0, "")?;
    let l2 = b.symbol("lamp", "L2", "SAMPLE-PL-24", (360.0, 220.0), 0, "逆転中")?;
    b.electrical(&l2, &lamp_ratings())?;
    b.symbol("thermal_overload_contact_no", "F2", "", (220.0, 240.0), 0, "")?;
    let l3 = b.symbol("lamp", "L3", "SAMPLE-PL-24", (360.0, 240.0), 0, "過負荷")?;
    b.electrical(&l3, &lamp_ratings())?;

    b.relay_terminals(&coil1, &[
        (&forward, FunctionKind::MainPole, Builder::MAIN_TERMINALS),
        (&hold1, FunctionKind::ContactNo, &["13", "14"]),
        (&run1, FunctionKind::ContactNo, &["23", "24"]),
        (&k1_interlock, FunctionKind::ContactNc, &["31", "32"]),
    ])?;
    b.relay_terminals(&coil2, &[
        (&reverse, FunctionKind::MainPole, Builder::MAIN_TERMINALS),
        (&hold2, FunctionKind::ContactNo, &["13", "14"]),
        (&run2, FunctionKind::ContactNo, &["23", "24"]),
        (&k2_interlock, FunctionKind::ContactNc, &["31", "32"]),
    ])?;

    b.wire(DC_P, &[(282.5, 50.0), pin(&fuse, "2")?])?;
    b.wire(DC_P, &[pin(&fuse, "1")?, (200.0, 50.0)])?;
    b.wire(DC_P, &[(200.0, 50.0), (200.0, 240.0)])?;
    b.wire(DC_N, &[(297.5, 50.0), (390.0, 50.0)])?;
    b.wire(DC_N, &[(390.0, 50.0), (390.0, 240.0)])?;
    b.rail("P24", (200.0, 50.0), Some((24.0, Pole::Plus)))?;
    b.rail("N24", (390.0, 50.0), Some((0.0, Pole::Minus)))?;

    b.wire(DC_P, &[(200.0, 90.0), pin(&trip, "95")?])?;
    b.wire(DC_P, &[pin(&trip, "96")?, (242.5, 90.0)])?;
    b.wire(DC_P, &[(257.5, 90.0), (282.5, 90.0)])?;
    for y in [90.0, 150.0] {
        b.wire(DC_P, &[(297.5, y), (317.5, y)])?;
        b.wire(DC_P, &[(332.5, y), (352.5, y)])?;
        b.wire(DC_N, &[(367.5, y), (390.0, y)])?;
        b.wire(DC_P, &[(270.0, y), (270.0, y + 25.0), (282.5, y + 25.0)])?;
        b.wire(DC_P, &[(297.5, y + 25.0), (310.0, y + 25.0), (310.0, y)])?;
    }
    // 逆転の回路は、正転の自己保持の角から分ける (縦の線を重ねない)
    b.wire(DC_P, &[(270.0, 115.0), (270.0, 150.0), (282.5, 150.0)])?;
    for y in [200.0, 220.0, 240.0] {
        b.wire(DC_P, &[(200.0, y), (212.5, y)])?;
        b.wire(DC_P, &[(227.5, y), (352.5, y)])?;
        b.wire(DC_N, &[(367.5, y), (390.0, y)])?;
    }
    b.junctions(&[(200.0, 90.0), (200.0, 200.0), (200.0, 220.0), (390.0, 90.0), (390.0, 150.0), (390.0, 200.0)])?;
    b.junctions(&[(390.0, 220.0), (270.0, 90.0), (270.0, 115.0), (270.0, 150.0), (310.0, 90.0), (310.0, 150.0)])?;

    b.case("正転 (PB2を押す)", &["PB2"], Vec::new())?;
    b.case("逆転 (PB3を押す)", &["PB3"], Vec::new())?;
    b.case("正転中にPB3を押す", &["K1", "PB3"], Vec::new())?;
    b.case("逆転中にPB2を押す", &["K2", "PB2"], Vec::new())?;
    b.case("過負荷で停止", &["PB2", "F2"], Vec::new())?;
    b.finish()
}

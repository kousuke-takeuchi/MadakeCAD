//! 回路4: 三相電動機の直入れ始動。左が主回路 (AC200V)、右が制御回路 (DC24V)。

use super::*;
use madake_core::device::FunctionKind;

pub fn project() -> Result<Project> {
    let mut b = Builder::new(4, "電動機の直入れ始動", "SMP-004", "三相電動機の直入れ始動回路", &["始動回路"])?;

    // ---- 主回路 (縦。3本の線は5mm間隔) ----
    let g1 = b.symbol("ac3_source", "G1", "SAMPLE-AC200", (85.0, 35.0), 270, "")?;
    let g1 = b.mirrored(g1)?;
    b.electrical(&g1, &[(Field::System, text("ac3")), (Field::NominalV, number(200.0)), (Field::FrequencyHz, number(50.0))])?;
    let cb = b.symbol("breaker_3p", "CB1", "SAMPLE-CB3P", (80.0, 70.0), 0, "")?;
    b.electrical(&cb, &[(Field::RatedA, number(15.0))])?;
    let main = b.symbol("contactor_3p", "K1", "", (80.0, 105.0), 0, "")?;
    let thr = b.symbol("thermal_overload_3p", "F1", "SAMPLE-THR", (80.0, 140.0), 0, "")?;
    let x1 = b.symbol("terminal_block_4p", "X1", "SAMPLE-TB-4P", (82.5, 175.0), 270, "")?;
    let m1 = b.symbol("motor_3ph", "M1", "SAMPLE-MT075", (80.0, 230.0), 0, "")?;
    b.electrical(&thr, &[(Field::RatedA, number(4.0))])?;
    b.electrical(&m1, &[(Field::System, text("ac3")), (Field::RatedV, number(200.0)), (Field::RatedA, number(3.8))])?;
    let panel_pe = b.symbol("earth_protective", "", "", (140.0, 175.0), 0, "")?;
    let motor_pe = b.symbol("earth_protective", "", "", (110.0, 240.0), 0, "")?;

    for (x, phase) in [(75.0, "L1"), (80.0, "L2"), (85.0, "L3")] {
        b.wire(MAIN, &[pin(&g1, phase)?, (x, 62.5)])?;
        b.wire(MAIN, &[(x, 77.5), (x, 97.5)])?;
        b.wire(MAIN, &[(x, 112.5), (x, 132.5)])?;
    }
    for (i, x) in [75.0, 80.0, 85.0].into_iter().enumerate() {
        let terminal = (i + 1).to_string();
        let top = pin_at(&x1, &terminal, 1)?;
        b.wire(MAIN, &[(x, thr.at.y + 7.5), top])?;
        let bottom = pin_at(&x1, &terminal, 0)?;
        let motor = pin(&m1, ["U", "V", "W"][i])?;
        b.wire(MAIN, &[bottom, (bottom.0, 210.0), (motor.0, 210.0), motor])?;
    }
    let (pe_top, pe_bottom) = (pin_at(&x1, "4", 1)?, pin_at(&x1, "4", 0)?);
    let earth = pin(&panel_pe, "1")?;
    b.wire(PE, &[pe_top, (pe_top.0, 160.0), (earth.0, 160.0), earth])?;
    let g1_pe = pin(&g1, "PE")?;
    b.wire(PE, &[g1_pe, (g1_pe.0, 50.0), (105.0, 50.0), (105.0, 160.0)])?;
    let earth = pin(&motor_pe, "1")?;
    b.wire(PE, &[pe_bottom, (pe_bottom.0, 220.0), (earth.0, 220.0), earth])?;
    b.cable("W1", "SAMPLE-CV4C", 2.0, (70.0, 200.0), (95.0, 190.0))?;

    // ---- 制御回路 (横。P24が左、N24が右) ----
    let ps = b.symbol("battery", "PS1", "SAMPLE-PS24", (290.0, 50.0), 0, "制御電源")?;
    b.electrical(&ps, &[(Field::System, text("dc")), (Field::NominalV, number(24.0))])?;
    let f2 = b.symbol("fuse", "F2", "SAMPLE-FU1A", (240.0, 50.0), 0, "")?;
    b.electrical(&f2, &[(Field::RatedA, number(1.0))])?;
    let trip = b.symbol("thermal_overload_contact_nc", "F1", "", (220.0, 90.0), 0, "")?;
    b.symbol("pushbutton_nc", "PB1", "SAMPLE-PB-B", (250.0, 90.0), 0, "停止")?;
    b.symbol("pushbutton_no", "PB2", "SAMPLE-PB-A", (290.0, 90.0), 0, "起動")?;
    let coil = b.symbol("relay_coil", "K1", "SAMPLE-MC-24", (360.0, 90.0), 0, "電動機運転")?;
    b.electrical(&coil, &coil_ratings())?;
    let hold = b.symbol("relay_contact_no", "K1", "", (290.0, 115.0), 0, "自己保持")?;
    let run = b.symbol("relay_contact_no", "K1", "", (220.0, 150.0), 0, "")?;
    b.relay_terminals(&coil, &[
        (&main, FunctionKind::MainPole, Builder::MAIN_TERMINALS),
        (&hold, FunctionKind::ContactNo, &["13", "14"]),
        (&run, FunctionKind::ContactNo, &["23", "24"]),
    ])?;
    let l1 = b.symbol("lamp", "L1", "SAMPLE-PL-24", (360.0, 150.0), 0, "運転中")?;
    b.electrical(&l1, &lamp_ratings())?;
    b.symbol("thermal_overload_contact_no", "F1", "", (220.0, 180.0), 0, "")?;
    let l2 = b.symbol("lamp", "L2", "SAMPLE-PL-24", (360.0, 180.0), 0, "過負荷")?;
    b.electrical(&l2, &lamp_ratings())?;

    b.wire(DC_P, &[(282.5, 50.0), pin(&f2, "2")?])?;
    b.wire(DC_P, &[pin(&f2, "1")?, (200.0, 50.0)])?;
    b.wire(DC_P, &[(200.0, 50.0), (200.0, 180.0)])?;
    b.wire(DC_N, &[(297.5, 50.0), (390.0, 50.0)])?;
    b.wire(DC_N, &[(390.0, 50.0), (390.0, 180.0)])?;
    b.rail("P24", (200.0, 50.0), Some((24.0, Pole::Plus)))?;
    b.rail("N24", (390.0, 50.0), Some((0.0, Pole::Minus)))?;

    b.wire(DC_P, &[(200.0, 90.0), pin(&trip, "95")?])?;
    b.wire(DC_P, &[pin(&trip, "96")?, (242.5, 90.0)])?;
    b.wire(DC_P, &[(257.5, 90.0), (282.5, 90.0)])?;
    b.wire(DC_P, &[(297.5, 90.0), (352.5, 90.0)])?;
    b.wire(DC_N, &[(367.5, 90.0), (390.0, 90.0)])?;
    b.wire(DC_P, &[(270.0, 90.0), (270.0, 115.0), (282.5, 115.0)])?;
    b.wire(DC_P, &[(297.5, 115.0), (320.0, 115.0), (320.0, 90.0)])?;
    b.wire(DC_P, &[(200.0, 150.0), (212.5, 150.0)])?;
    b.wire(DC_P, &[(227.5, 150.0), (352.5, 150.0)])?;
    b.wire(DC_N, &[(367.5, 150.0), (390.0, 150.0)])?;
    b.wire(DC_P, &[(200.0, 180.0), (212.5, 180.0)])?;
    b.wire(DC_P, &[(227.5, 180.0), (352.5, 180.0)])?;
    b.wire(DC_N, &[(367.5, 180.0), (390.0, 180.0)])?;
    b.junctions(&[(200.0, 90.0), (200.0, 150.0), (390.0, 90.0), (390.0, 150.0), (270.0, 90.0), (320.0, 90.0), (105.0, 160.0)])?;

    b.case("PB2を押す", &["PB2"], Vec::new())?;
    b.case("運転中", &["K1"], Vec::new())?;
    b.case("PB1とPB2を同時に押す", &["PB1", "PB2"], Vec::new())?;
    b.case("過負荷で停止", &["PB2", "F1"], Vec::new())?;
    b.finish()
}

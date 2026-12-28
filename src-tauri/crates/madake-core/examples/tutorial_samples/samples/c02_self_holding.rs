//! 回路2: リレーの自己保持回路 (停止優先)。

use super::*;
use madake_core::device::FunctionKind;

pub fn project() -> Result<Project> {
    let mut b = Builder::new(2, "リレーの自己保持回路", "SMP-002", "リレーの自己保持回路", &["制御回路"])?;
    let ps = b.symbol("battery", "PS1", "SAMPLE-PS24", (190.0, 50.0), 0, "制御電源")?;
    b.electrical(&ps, &[(Field::System, text("dc")), (Field::NominalV, number(24.0))])?;

    b.symbol("pushbutton_nc", "PB1", "SAMPLE-PB-B", (130.0, 90.0), 0, "停止")?;
    b.symbol("pushbutton_no", "PB2", "SAMPLE-PB-A", (180.0, 90.0), 0, "起動")?;
    let coil = b.symbol("relay_coil", "K1", "SAMPLE-RY-24", (250.0, 90.0), 0, "運転")?;
    b.electrical(&coil, &coil_ratings())?;
    let hold = b.symbol("relay_contact_no", "K1", "", (180.0, 115.0), 0, "自己保持")?;
    let run = b.symbol("relay_contact_no", "K1", "", (130.0, 160.0), 0, "")?;
    b.relay_terminals(&coil, &[(&hold, FunctionKind::ContactNo, &["13", "14"]), (&run, FunctionKind::ContactNo, &["23", "24"])])?;
    let l1 = b.symbol("lamp", "L1", "SAMPLE-PL-24", (250.0, 160.0), 0, "運転表示")?;
    b.electrical(&l1, &lamp_ratings())?;

    b.wire(DC_P, &[(182.5, 50.0), (80.0, 50.0)])?;
    b.wire(DC_P, &[(80.0, 50.0), (80.0, 160.0)])?;
    b.wire(DC_N, &[(197.5, 50.0), (300.0, 50.0)])?;
    b.wire(DC_N, &[(300.0, 50.0), (300.0, 160.0)])?;
    b.rail("P24", (80.0, 50.0), Some((24.0, Pole::Plus)))?;
    b.rail("N24", (300.0, 50.0), Some((0.0, Pole::Minus)))?;

    b.wire(DC_P, &[(80.0, 90.0), (122.5, 90.0)])?;
    b.wire(DC_P, &[(137.5, 90.0), (172.5, 90.0)])?;
    b.wire(DC_P, &[(187.5, 90.0), (242.5, 90.0)])?;
    b.wire(DC_N, &[(257.5, 90.0), (300.0, 90.0)])?;
    // 自己保持: PB2 と並列の K1 a接点
    b.wire(DC_P, &[(165.0, 90.0), (165.0, 115.0), (172.5, 115.0)])?;
    b.wire(DC_P, &[(187.5, 115.0), (205.0, 115.0), (205.0, 90.0)])?;
    b.wire(DC_P, &[(80.0, 160.0), (122.5, 160.0)])?;
    b.wire(DC_P, &[(137.5, 160.0), (242.5, 160.0)])?;
    b.wire(DC_N, &[(257.5, 160.0), (300.0, 160.0)])?;
    b.junctions(&[(80.0, 90.0), (300.0, 90.0), (165.0, 90.0), (205.0, 90.0)])?;

    b.case("PB2を押す", &["PB2"], Vec::new())?;
    b.case("保持中", &["K1"], Vec::new())?;
    b.case("PB1とPB2を同時に押す", &["PB1", "PB2"], Vec::new())?;
    b.finish()
}

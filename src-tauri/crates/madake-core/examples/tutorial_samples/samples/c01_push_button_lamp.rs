//! 回路1: 押しボタンと表示灯 (AND回路とOR回路)。

use super::*;

pub fn project() -> Result<Project> {
    let mut b = Builder::new(1, "押しボタンと表示灯", "SMP-001", "押しボタンと表示灯 (AND・OR)", &["制御回路"])?;
    let ps = b.symbol("battery", "PS1", "SAMPLE-PS24", (190.0, 50.0), 0, "制御電源")?;
    b.electrical(&ps, &[(Field::NominalV, number(24.0))])?;

    // AND回路: PB1 と PB2 の両方を押すと L1 が点灯する
    b.symbol("pushbutton_no", "PB1", "SAMPLE-PB-A", (130.0, 90.0), 0, "AND 条件1")?;
    b.symbol("pushbutton_no", "PB2", "SAMPLE-PB-A", (180.0, 90.0), 0, "AND 条件2")?;
    let l1 = b.symbol("lamp", "L1", "SAMPLE-PL-24", (250.0, 90.0), 0, "AND 表示")?;
    b.electrical(&l1, &lamp_ratings())?;

    // OR回路: PB3 か PB4 のどちらかを押すと L2 が点灯する
    b.symbol("pushbutton_no", "PB3", "SAMPLE-PB-A", (130.0, 130.0), 0, "OR 条件1")?;
    b.symbol("pushbutton_no", "PB4", "SAMPLE-PB-A", (130.0, 160.0), 0, "OR 条件2")?;
    let l2 = b.symbol("lamp", "L2", "SAMPLE-PL-24", (250.0, 130.0), 0, "OR 表示")?;
    b.electrical(&l2, &lamp_ratings())?;

    b.wire(DC_P, &[(182.5, 50.0), (80.0, 50.0)])?;
    b.wire(DC_P, &[(80.0, 50.0), (80.0, 90.0)])?;
    b.wire(DC_P, &[(80.0, 90.0), (80.0, 130.0)])?;
    b.wire(DC_N, &[(197.5, 50.0), (300.0, 50.0)])?;
    b.wire(DC_N, &[(300.0, 50.0), (300.0, 90.0)])?;
    b.wire(DC_N, &[(300.0, 90.0), (300.0, 130.0)])?;
    b.rail("P24", (80.0, 50.0), Some((24.0, Pole::Plus)))?;
    b.rail("N24", (300.0, 50.0), Some((0.0, Pole::Minus)))?;

    b.wire(DC_P, &[(80.0, 90.0), (122.5, 90.0)])?;
    b.wire(DC_P, &[(137.5, 90.0), (172.5, 90.0)])?;
    b.wire(DC_P, &[(187.5, 90.0), (242.5, 90.0)])?;
    b.wire(DC_N, &[(257.5, 90.0), (300.0, 90.0)])?;

    b.wire(DC_P, &[(80.0, 130.0), (122.5, 130.0)])?;
    b.wire(DC_P, &[(137.5, 130.0), (242.5, 130.0)])?;
    b.wire(DC_P, &[(112.5, 130.0), (112.5, 160.0), (122.5, 160.0)])?;
    b.wire(DC_P, &[(137.5, 160.0), (155.0, 160.0), (155.0, 130.0)])?;
    b.wire(DC_N, &[(257.5, 130.0), (300.0, 130.0)])?;
    b.junctions(&[(80.0, 90.0), (300.0, 90.0), (112.5, 130.0), (155.0, 130.0)])?;

    b.case("PB1とPB2を押す", &["PB1", "PB2"], Vec::new())?;
    b.case("PB3を押す", &["PB3"], Vec::new())?;
    b.finish()
}

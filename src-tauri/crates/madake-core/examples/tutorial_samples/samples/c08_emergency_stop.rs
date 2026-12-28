//! 回路8: 非常停止とリセット。作図の練習用で、安全回路の設計例ではない。

use super::*;
use madake_core::device::FunctionKind;

pub fn project() -> Result<Project> {
    let mut b = Builder::new(8, "非常停止とリセット", "SMP-008", "非常停止とリセットの回路", &["制御回路"])?;
    let ps = b.symbol("battery", "PS1", "SAMPLE-PS24", (190.0, 50.0), 0, "制御電源")?;
    b.electrical(&ps, &[(Field::System, text("dc")), (Field::NominalV, number(24.0))])?;

    b.symbol("emergency_stop", "ES1", "SAMPLE-ES-B", (130.0, 90.0), 0, "非常停止")?;
    b.symbol("pushbutton_no", "PB1", "SAMPLE-PB-A", (180.0, 90.0), 0, "リセット")?;
    let coil = b.symbol("relay_coil", "K1", "SAMPLE-RY-24", (250.0, 90.0), 0, "運転準備")?;
    b.electrical(&coil, &coil_ratings())?;
    let hold = b.symbol("relay_contact_no", "K1", "", (180.0, 115.0), 0, "自己保持")?;
    let ready = b.symbol("relay_contact_no", "K1", "", (130.0, 160.0), 0, "")?;
    let l1 = b.symbol("lamp", "L1", "SAMPLE-PL-24", (250.0, 160.0), 0, "運転準備")?;
    b.electrical(&l1, &lamp_ratings())?;
    let stopped = b.symbol("relay_contact_nc", "K1", "", (130.0, 200.0), 0, "")?;
    b.relay_terminals(&coil, &[
        (&hold, FunctionKind::ContactNo, &["13", "14"]),
        (&ready, FunctionKind::ContactNo, &["23", "24"]),
        (&stopped, FunctionKind::ContactNc, &["31", "32"]),
    ])?;
    let l2 = b.symbol("lamp", "L2", "SAMPLE-PL-24", (250.0, 200.0), 0, "停止中")?;
    b.electrical(&l2, &lamp_ratings())?;

    b.wire(DC_P, &[(182.5, 50.0), (80.0, 50.0)])?;
    b.wire(DC_P, &[(80.0, 50.0), (80.0, 200.0)])?;
    b.wire(DC_N, &[(197.5, 50.0), (300.0, 50.0)])?;
    b.wire(DC_N, &[(300.0, 50.0), (300.0, 200.0)])?;
    b.rail("P24", (80.0, 50.0), Some((24.0, Pole::Plus)))?;
    b.rail("N24", (300.0, 50.0), Some((0.0, Pole::Minus)))?;

    b.wire(DC_P, &[(80.0, 90.0), (122.5, 90.0)])?;
    let after_stop = b.wire(DC_P, &[(137.5, 90.0), (172.5, 90.0)])?;
    b.wire(DC_P, &[(187.5, 90.0), (242.5, 90.0)])?;
    b.wire(DC_N, &[(257.5, 90.0), (300.0, 90.0)])?;
    b.wire(DC_P, &[(165.0, 90.0), (165.0, 115.0), (172.5, 115.0)])?;
    b.wire(DC_P, &[(187.5, 115.0), (205.0, 115.0), (205.0, 90.0)])?;
    b.wire(DC_P, &[(80.0, 160.0), (122.5, 160.0)])?;
    b.wire(DC_P, &[(137.5, 160.0), (242.5, 160.0)])?;
    b.wire(DC_N, &[(257.5, 160.0), (300.0, 160.0)])?;
    b.wire(DC_P, &[(80.0, 200.0), (122.5, 200.0)])?;
    b.wire(DC_P, &[(137.5, 200.0), (242.5, 200.0)])?;
    b.wire(DC_N, &[(257.5, 200.0), (300.0, 200.0)])?;
    b.junctions(&[(80.0, 90.0), (80.0, 160.0), (300.0, 90.0), (300.0, 160.0), (165.0, 90.0), (205.0, 90.0)])?;

    let sheet_id = b.sheet_id();
    b.engine.execute(Command::SetRevisions {
        sheet_id,
        revisions: vec![Revision {
            mark: "A".into(),
            date: "2026-01-01".into(),
            description: "初版".into(),
            by: "サンプル".into(),
            rev_no: String::new(),
            approved: String::new(),
            count: String::new(),
        }],
    })?;
    b.case("PB1を押す", &["PB1"], Vec::new())?;
    b.case("運転準備中", &["K1"], Vec::new())?;
    b.case("非常停止を押してPB1を押す", &["ES1", "PB1"], Vec::new())?;
    b.case("配線の断線", &["PB1"], vec![SimFault::Open { wire_id: after_stop }])?;
    b.finish()
}

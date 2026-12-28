//! 回路7: スターデルタ始動。6端子の三相電動機を、主 (K1)、デルタ (K2)、スター (K3) の電磁接触器で始動する。
//! 切り替えはタイマ (K4)。

use super::*;
use madake_core::device::FunctionKind;

/// 主回路の電線 (黒 5.5sq)。
const POWER: Line = Line("black", 5.5);
/// 保護接地 (緑 5.5sq。主回路と同じ太さ)。
const POWER_PE: Line = Line("green", 5.5);

pub fn project() -> Result<Project> {
    let mut b = Builder::new(7, "スターデルタ始動", "SMP-007", "三相電動機のスターデルタ始動回路", &["始動回路"])?;

    // ---- 主回路 ----
    let g1 = b.symbol("ac3_source", "G1", "SAMPLE-AC200", (85.0, 35.0), 270, "")?;
    let g1 = b.mirrored(g1)?;
    b.electrical(&g1, &[(Field::System, text("ac3")), (Field::NominalV, number(200.0)), (Field::FrequencyHz, number(50.0))])?;
    let cb = b.symbol("breaker_3p", "CB1", "SAMPLE-CB3P", (80.0, 70.0), 0, "")?;
    b.electrical(&cb, &[(Field::RatedA, number(40.0))])?;
    let main = b.symbol("contactor_3p", "K1", "", (80.0, 105.0), 0, "")?;
    let thr = b.symbol("thermal_overload_3p", "F1", "SAMPLE-THR", (80.0, 135.0), 0, "")?;
    b.electrical(&thr, &[(Field::RatedA, number(22.0))])?;
    let m1 = b.symbol("motor_3ph_6t", "M1", "SAMPLE-MT550", (80.0, 200.0), 0, "")?;
    b.electrical(&m1, &[(Field::System, text("ac3")), (Field::RatedV, number(200.0)), (Field::RatedA, number(22.0))])?;
    let delta = b.symbol("contactor_3p", "K2", "", (130.0, 180.0), 0, "")?;
    let star = b.symbol("contactor_3p", "K3", "", (130.0, 250.0), 0, "")?;
    let earth = b.symbol("earth_protective", "", "", (160.0, 220.0), 0, "電動機の接地")?;

    for (x, phase) in [(75.0, "L1"), (80.0, "L2"), (85.0, "L3")] {
        b.wire(POWER, &[pin(&g1, phase)?, (x, 62.5)])?;
        b.wire(POWER, &[(x, 77.5), (x, 97.5)])?;
        b.wire(POWER, &[(x, 112.5), (x, 127.5)])?;
        b.wire(POWER, &[(x, 142.5), (x, 190.0)])?;
    }
    // デルタの接触器へは、サーマルリレーの後で分ける (サーマルリレーには線電流が流れる)
    for (from, to, y) in [(75.0, 125.0, 152.5), (80.0, 130.0, 157.5), (85.0, 135.0, 162.5)] {
        b.wire(POWER, &[(from, y), (to, y), (to, 172.5)])?;
        b.junctions(&[(from, y)])?;
    }
    // デルタ結線は U1-W2、V1-U2、W1-V2。K2の出力とK3の入力は同じ縦の線
    for x in [125.0, 130.0, 135.0] {
        b.wire(POWER, &[(x, 187.5), (x, 242.5)])?;
    }
    for (terminal, to, y) in [("W2", 125.0, 217.5), ("V2", 135.0, 222.5), ("U2", 130.0, 227.5)] {
        let from = pin(&m1, terminal)?;
        b.wire(POWER, &[from, (from.0, y), (to, y)])?;
        b.junctions(&[(to, y)])?;
    }
    // スターの接触器の出力側は短絡する
    b.wire(POWER, &[(125.0, 257.5), (125.0, 265.0), (135.0, 265.0), (135.0, 257.5)])?;
    b.wire(POWER, &[(130.0, 257.5), (130.0, 265.0)])?;
    b.junctions(&[(130.0, 265.0)])?;
    let g1_pe = pin(&g1, "PE")?;
    let ground = pin(&earth, "1")?;
    b.wire(POWER_PE, &[g1_pe, (g1_pe.0, 50.0), (ground.0, 50.0), ground])?;

    // ---- 制御回路 ----
    let ps = b.symbol("battery", "PS1", "SAMPLE-PS24", (290.0, 50.0), 0, "制御電源")?;
    b.electrical(&ps, &[(Field::System, text("dc")), (Field::NominalV, number(24.0))])?;
    let fuse = b.symbol("fuse", "F2", "SAMPLE-FU1A", (240.0, 50.0), 0, "")?;
    b.electrical(&fuse, &[(Field::RatedA, number(1.0))])?;
    let trip = b.symbol("thermal_overload_contact_nc", "F1", "", (220.0, 90.0), 0, "")?;
    b.symbol("pushbutton_nc", "PB1", "SAMPLE-PB-B", (250.0, 90.0), 0, "停止")?;
    b.symbol("pushbutton_no", "PB2", "SAMPLE-PB-A", (290.0, 90.0), 0, "始動")?;
    let coil1 = b.symbol("relay_coil", "K1", "SAMPLE-MC-24", (377.5, 90.0), 0, "主")?;
    b.electrical(&coil1, &coil_ratings())?;
    let hold = b.symbol("relay_contact_no", "K1", "", (290.0, 115.0), 0, "自己保持")?;
    let timer = b.symbol("timer_on_coil", "K4", "SAMPLE-TM-24", (377.5, 145.0), 0, "10秒")?;
    b.electrical(&timer, &coil_ratings())?;
    let t_break = b.symbol("timer_on_contact_nc", "K4", "", (322.5, 175.0), 0, "")?;
    let delta_lock = b.symbol("relay_contact_nc", "K2", "", (350.0, 175.0), 0, "インターロック")?;
    let coil3 = b.symbol("relay_coil", "K3", "SAMPLE-MC-24", (377.5, 175.0), 0, "スター")?;
    b.electrical(&coil3, &coil_ratings())?;
    let t_make = b.symbol("timer_on_contact_no", "K4", "", (322.5, 205.0), 0, "")?;
    let star_lock = b.symbol("relay_contact_nc", "K3", "", (350.0, 205.0), 0, "インターロック")?;
    let coil2 = b.symbol("relay_coil", "K2", "SAMPLE-MC-24", (377.5, 205.0), 0, "デルタ")?;
    b.electrical(&coil2, &coil_ratings())?;
    b.symbol("thermal_overload_contact_no", "F1", "", (220.0, 235.0), 0, "")?;
    let l1 = b.symbol("lamp", "L1", "SAMPLE-PL-24", (377.5, 235.0), 0, "過負荷")?;
    b.electrical(&l1, &lamp_ratings())?;

    b.relay_terminals(&coil1, &[
        (&main, FunctionKind::MainPole, Builder::MAIN_TERMINALS),
        (&hold, FunctionKind::ContactNo, &["13", "14"]),
    ])?;
    b.relay_terminals(&coil2, &[
        (&delta, FunctionKind::MainPole, Builder::MAIN_TERMINALS),
        (&delta_lock, FunctionKind::ContactNc, &["21", "22"]),
    ])?;
    b.relay_terminals(&coil3, &[
        (&star, FunctionKind::MainPole, Builder::MAIN_TERMINALS),
        (&star_lock, FunctionKind::ContactNc, &["21", "22"]),
    ])?;
    b.relay_terminals(&timer, &[
        (&t_break, FunctionKind::ContactNc, &["15", "16"]),
        (&t_make, FunctionKind::ContactNo, &["17", "18"]),
    ])?;

    b.wire(DC_P, &[(282.5, 50.0), pin(&fuse, "2")?])?;
    b.wire(DC_P, &[pin(&fuse, "1")?, (200.0, 50.0)])?;
    b.wire(DC_P, &[(200.0, 50.0), (200.0, 235.0)])?;
    b.wire(DC_N, &[(297.5, 50.0), (400.0, 50.0)])?;
    b.wire(DC_N, &[(400.0, 50.0), (400.0, 235.0)])?;
    b.rail("P24", (200.0, 50.0), Some((24.0, Pole::Plus)))?;
    b.rail("N24", (400.0, 50.0), Some((0.0, Pole::Minus)))?;

    b.wire(DC_P, &[(200.0, 90.0), pin(&trip, "95")?])?;
    b.wire(DC_P, &[pin(&trip, "96")?, (242.5, 90.0)])?;
    b.wire(DC_P, &[(257.5, 90.0), (282.5, 90.0)])?;
    b.wire(DC_P, &[(270.0, 90.0), (270.0, 115.0), (282.5, 115.0)])?;
    b.wire(DC_P, &[(297.5, 90.0), (370.0, 90.0)])?;
    b.wire(DC_P, &[(297.5, 115.0), (305.0, 115.0), (305.0, 90.0)])?;
    // 自己保持の先が、タイマと2つの接触器の共通の線
    b.wire(DC_P, &[(305.0, 115.0), (305.0, 205.0), (315.0, 205.0)])?;
    b.wire(DC_P, &[(305.0, 145.0), (370.0, 145.0)])?;
    b.wire(DC_P, &[(305.0, 175.0), (315.0, 175.0)])?;
    for y in [175.0, 205.0] {
        b.wire(DC_P, &[(330.0, y), (342.5, y)])?;
        b.wire(DC_P, &[(357.5, y), (370.0, y)])?;
    }
    for y in [90.0, 145.0, 175.0, 205.0, 235.0] {
        b.wire(DC_N, &[(385.0, y), (400.0, y)])?;
    }
    b.wire(DC_P, &[(200.0, 235.0), (212.5, 235.0)])?;
    b.wire(DC_P, &[(227.5, 235.0), (370.0, 235.0)])?;
    b.junctions(&[(200.0, 90.0), (270.0, 90.0), (305.0, 90.0), (305.0, 115.0), (305.0, 145.0), (305.0, 175.0)])?;
    b.junctions(&[(400.0, 90.0), (400.0, 145.0), (400.0, 175.0), (400.0, 205.0)])?;

    // 接続順: サーマルリレーの出力から、盤内はK2へ、盤の外は電動機へ接続する (図面の順は電動機が中央)
    for (heater, pole, motor) in [("2", "1", "U1"), ("4", "3", "V1"), ("6", "5", "W1")] {
        b.connection_order(&[(&delta, pole), (&thr, heater), (&m1, motor)])?;
    }

    b.case("始動直後 (PB2を押す)", &["PB2"], Vec::new())?;
    b.case("スター運転中", &["K1"], Vec::new())?;
    b.case("時間が経過 (デルタ運転)", &["K1", "K4"], Vec::new())?;
    b.case("デルタ運転中にPB1を押す", &["PB1", "K4"], Vec::new())?;
    b.case("過負荷で停止", &["PB2", "F1"], Vec::new())?;
    b.finish()
}

//! 回路3: 制御電源 (AC200VからDC24V)。2枚目のシートは直流の分配。

use super::*;

/// 交流200Vの側 (黒 2sq)、中性線側 (水色 2sq)、二次側の交流 (赤 1.25sq)、保護接地 (緑 2sq)。
const AC_L: Line = Line("black", 2.0);
const AC_N: Line = Line("light_blue", 2.0);
const AC2: Line = Line("red", 1.25);
const PE: Line = Line("green", 2.0);

pub fn project() -> Result<Project> {
    let mut b = Builder::new(3, "制御電源", "SMP-003", "制御電源 (AC200V / DC24V)", &["電源回路", "直流分配"])?;
    let g = b.symbol("ac_source", "G1", "SAMPLE-AC", (60.0, 120.0), 90, "受電")?;
    b.electrical(&g, &[(Field::System, text("ac1")), (Field::NominalV, number(200.0)), (Field::FrequencyHz, number(50.0))])?;
    let cb = b.symbol("breaker_2p", "CB1", "SAMPLE-CB2P", (110.0, 120.0), 270, "主電源")?;
    b.electrical(&cb, &[(Field::RatedA, number(3.0))])?;
    let t = b.symbol("transformer", "T1", "SAMPLE-TR50", (160.0, 120.0), 0, "")?;
    b.electrical(&t, &[(Field::PrimaryV, number(200.0)), (Field::SecondaryV, number(18.0)), (Field::RatedVa, number(50.0))])?;
    let d = b.symbol("rectifier_bridge", "D1", "SAMPLE-BR", (210.0, 120.0), 0, "")?;
    let c = b.symbol("capacitor_polarized", "C1", "SAMPLE-C1000", (270.0, 135.0), 0, "平滑")?;
    let f1 = b.symbol("fuse", "F1", "SAMPLE-FU2A", (300.0, 80.0), 0, "直流主ヒューズ")?;
    b.electrical(&f1, &[(Field::RatedA, number(2.0))])?;
    // 接地の記号の上の文字に重ならないように、配線は横から接続する
    let pe = b.symbol("earth_protective", "", "", (200.0, 165.0), 0, "")?;

    let (l, n) = (pin(&g, "1")?, pin(&g, "2")?);
    let (l_in, n_in) = (pin(&cb, "3")?, pin(&cb, "1")?);
    let (l_out, n_out) = (pin(&cb, "4")?, pin(&cb, "2")?);
    let (p1, p2, s1, s2) = (pin(&t, "1")?, pin(&t, "2")?, pin(&t, "3")?, pin(&t, "4")?);
    // 記号の上の文字に重ならないように、上下の端子の配線は端子の位置ですぐに横へ曲げる
    b.wire(AC_L, &[l, (70.0, l.1), (70.0, 95.0), (95.0, 95.0), (95.0, l_in.1), l_in])?;
    b.wire(AC_N, &[n, (70.0, n.1), (70.0, 145.0), (95.0, 145.0), (95.0, n_in.1), n_in])?;
    b.wire(AC_L, &[l_out, (125.0, l_out.1), (125.0, p1.1), p1])?;
    b.wire(AC_N, &[n_out, (125.0, n_out.1), (125.0, p2.1), p2])?;
    let (a1, a2, plus, minus) = (pin(&d, "1")?, pin(&d, "2")?, pin(&d, "3")?, pin(&d, "4")?);
    b.wire(AC2, &[s1, (185.0, s1.1), (185.0, a1.1), a1])?;
    b.wire(AC2, &[s2, (170.0, s2.1), (170.0, 180.0), (235.0, 180.0), (235.0, a2.1), a2])?;
    let (cp, cn) = (pin(&c, "1")?, pin(&c, "2")?);
    b.wire(DC_P, &[plus, (245.0, plus.1), (245.0, 80.0), pin(&f1, "1")?])?;
    b.wire(DC_P, &[pin(&f1, "2")?, (350.0, 80.0)])?;
    b.wire(DC_N, &[minus, (245.0, minus.1), (245.0, 170.0), (350.0, 170.0)])?;
    // 保護接地は整流器の−端子から分ける (配線の途中で色と太さを変えない)
    b.wire(PE, &[minus, (minus.0, 165.0), pin(&pe, "1")?])?;
    b.wire(DC_P, &[(255.0, 80.0), (255.0, cp.1), cp])?;
    b.wire(DC_N, &[cn, (285.0, cn.1), (285.0, 170.0)])?;
    b.junctions(&[(255.0, 80.0), (285.0, 170.0)])?;
    b.rail("P24", (350.0, 80.0), Some((24.0, Pole::Plus)))?;
    b.rail("N24", (350.0, 170.0), Some((0.0, Pole::Minus)))?;

    b.on_sheet(1);
    b.rail("P24", (80.0, 70.0), Some((24.0, Pole::Plus)))?;
    b.rail("N24", (300.0, 70.0), Some((0.0, Pole::Minus)))?;
    let f2 = b.symbol("fuse", "F2", "SAMPLE-FU1A", (130.0, 100.0), 0, "表示灯")?;
    b.electrical(&f2, &[(Field::RatedA, number(1.0))])?;
    let l1 = b.symbol("lamp", "L1", "SAMPLE-PL-24", (230.0, 100.0), 0, "電源表示")?;
    b.electrical(&l1, &lamp_ratings())?;
    let f3 = b.symbol("fuse", "F3", "SAMPLE-FU1A", (130.0, 140.0), 0, "制御回路")?;
    b.electrical(&f3, &[(Field::RatedA, number(1.0))])?;
    let x1 = b.symbol("terminal_block_2p", "X1", "SAMPLE-TB-2P", (230.0, 160.0), 0, "制御回路へ")?;

    b.wire(DC_P, &[(80.0, 70.0), (80.0, 140.0)])?;
    b.wire(DC_N, &[(300.0, 70.0), (300.0, 180.0)])?;
    b.wire(DC_P, &[(80.0, 100.0), pin(&f2, "1")?])?;
    b.wire(DC_P, &[pin(&f2, "2")?, pin(&l1, "1")?])?;
    b.wire(DC_N, &[pin(&l1, "2")?, (300.0, 100.0)])?;
    b.wire(DC_P, &[(80.0, 140.0), pin(&f3, "1")?])?;
    let out_p = pin_at(&x1, "1", 0)?;
    let out_n = pin_at(&x1, "2", 0)?;
    b.wire(DC_P, &[pin(&f3, "2")?, (180.0, 140.0), (180.0, out_p.1), out_p])?;
    b.wire(DC_N, &[out_n, (180.0, out_n.1), (180.0, 180.0), (300.0, 180.0)])?;
    b.junctions(&[(80.0, 100.0), (300.0, 100.0)])?;
    b.finish()
}

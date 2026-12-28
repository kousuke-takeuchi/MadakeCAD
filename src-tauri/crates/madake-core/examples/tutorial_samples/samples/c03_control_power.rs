//! 回路3: 制御電源 (AC200VからDC24V)。2枚目のシートは直流の分配。

use super::*;

/// 交流200Vの1次側 (黒 2sq。単相200Vは2本とも電圧側なので同じ色)、変圧器の2次側 (黄 1.25sq)、保護接地 (緑 2sq)。
const AC1: Line = Line("black", 2.0);
const AC2: Line = Line("yellow", 1.25);
const PE: Line = Line("green", 2.0);

pub fn project() -> Result<Project> {
    let mut b = Builder::new(3, "制御電源", "SMP-003", "制御電源 (AC200V / DC24V)", &["電源回路", "直流分配"])?;
    let g = b.symbol("ac_source", "G1", "SAMPLE-AC", (60.0, 135.0), 90, "受電")?;
    b.electrical(&g, &[(Field::System, text("ac1")), (Field::NominalV, number(200.0)), (Field::FrequencyHz, number(50.0))])?;
    let cb = b.symbol("breaker_2p", "CB1", "SAMPLE-CB2P", (110.0, 130.0), 270, "主電源")?;
    b.electrical(&cb, &[(Field::RatedA, number(3.0))])?;
    let t = b.symbol("transformer", "T1", "SAMPLE-TR50", (160.0, 135.0), 0, "")?;
    b.electrical(&t, &[(Field::PrimaryV, number(200.0)), (Field::SecondaryV, number(18.0)), (Field::RatedVa, number(50.0))])?;
    // 交流の端子を上下に向けて、変圧器の2次側とまっすぐつなぐ
    let d = b.symbol("rectifier_bridge", "D1", "SAMPLE-BR", (210.0, 135.0), 90, "")?;
    // −の端子をN24の母線の上に置く。N24の接地はこの端子から分ける (配線の途中で色と太さを変えない)
    let c = b.symbol("capacitor_polarized", "C1", "SAMPLE-C10000", (250.0, 155.0), 90, "")?;
    let f1 = b.symbol("fuse", "F1", "SAMPLE-FU2A", (300.0, 135.0), 0, "直流主ヒューズ")?;
    b.electrical(&f1, &[(Field::RatedA, number(2.0))])?;
    let pe = b.symbol("earth_protective", "", "", (270.0, 175.0), 0, "")?;

    let (l, n) = (pin(&g, "1")?, pin(&g, "2")?);
    let (p1, p2, s1, s2) = (pin(&t, "1")?, pin(&t, "2")?, pin(&t, "3")?, pin(&t, "4")?);
    let n_in = pin(&cb, "1")?;
    let n_out = pin(&cb, "2")?;
    b.wire(AC1, &[l, pin(&cb, "3")?])?;
    b.wire(AC1, &[n, (85.0, n.1), (85.0, n_in.1), n_in])?;
    b.wire(AC1, &[pin(&cb, "4")?, p1])?;
    b.wire(AC1, &[n_out, (135.0, n_out.1), (135.0, p2.1), p2])?;
    b.wire(AC2, &[s1, pin(&d, "1")?])?;
    b.wire(AC2, &[s2, pin(&d, "2")?])?;

    let (plus, minus) = (pin(&d, "3")?, pin(&d, "4")?);
    let (cp, cn) = (pin(&c, "1")?, pin(&c, "2")?);
    b.wire(DC_P, &[plus, pin(&f1, "1")?])?;
    b.wire(DC_P, &[pin(&f1, "2")?, (350.0, plus.1)])?;
    // 記号の上の文字に重ならないように、上の端子の配線は横から接続する
    b.wire(DC_P, &[(230.0, plus.1), (230.0, cp.1), cp])?;
    b.wire(DC_N, &[minus, (minus.0, cn.1), cn])?;
    b.wire(DC_N, &[cn, (350.0, cn.1)])?;
    let earth = pin(&pe, "1")?;
    b.wire(PE, &[cn, (cn.0, earth.1), earth])?;
    b.junctions(&[(230.0, plus.1), cn])?;
    b.rail("P24", (350.0, plus.1), Some((24.0, Pole::Plus)))?;
    b.rail("N24", (350.0, cn.1), Some((0.0, Pole::Minus)))?;

    b.on_sheet(1);
    b.rail("P24", (80.0, 70.0), Some((24.0, Pole::Plus)))?;
    b.rail("N24", (300.0, 70.0), Some((0.0, Pole::Minus)))?;
    let f2 = b.symbol("fuse", "F2", "SAMPLE-FU1A", (130.0, 100.0), 0, "表示灯")?;
    b.electrical(&f2, &[(Field::RatedA, number(1.0))])?;
    let l1 = b.symbol("lamp", "L1", "SAMPLE-PL-24", (230.0, 100.0), 0, "電源表示")?;
    b.electrical(&l1, &lamp_ratings())?;
    let f3 = b.symbol("fuse", "F3", "SAMPLE-FU1A", (130.0, 140.0), 0, "制御回路")?;
    b.electrical(&f3, &[(Field::RatedA, number(1.0))])?;
    // 端子台は盤内の配線が左、外部の配線が右になるように、N24の母線の外側に置く
    let x1 = b.symbol("terminal_block_2p", "X1", "SAMPLE-TB-2P", (340.0, 142.5), 0, "制御回路へ")?;

    let (out_p, out_n) = (pin_at(&x1, "1", 0)?, pin_at(&x1, "2", 0)?);
    b.wire(DC_P, &[(80.0, 70.0), (80.0, 100.0), pin(&f2, "1")?])?;
    b.wire(DC_P, &[(80.0, 100.0), (80.0, 140.0), pin(&f3, "1")?])?;
    b.wire(DC_N, &[(300.0, 70.0), (300.0, 100.0), pin(&l1, "2")?])?;
    b.wire(DC_N, &[(300.0, 100.0), (300.0, out_n.1), out_n])?;
    b.wire(DC_P, &[pin(&f2, "2")?, pin(&l1, "1")?])?;
    b.wire(DC_P, &[pin(&f3, "2")?, out_p])?;
    b.junctions(&[(80.0, 100.0), (300.0, 100.0)])?;
    b.finish()
}

//! 回路10: コンベヤ制御盤 (総合例)。回路3 (制御電源の保護)、回路4 (直入れ始動)、回路8 (非常停止)、回路9 (PLC) を組み合わせる。
//!
//! 1枚目は主回路、2枚目は制御電源、3枚目は制御回路、4、5枚目はPLCの入出力、6枚目は盤レイアウト。

use super::c09_plc_io::{add_io_sheet, common_note, in_line, sensor, spare};
use super::*;
use madake_core::device::FunctionKind;
use madake_core::plc::{PlcAddressStyle, PlcIoKind, PlcModuleSpec};

const INPUTS: &str = include_str!("../../../../../../manual/samples/10-conveyor-panel-PLC1.csv");
const OUTPUTS: &str = include_str!("../../../../../../manual/samples/10-conveyor-panel-PLC2.csv");

pub fn project() -> Result<Project> {
    let mut b = Builder::new(10, "コンベヤ制御盤", "SMP-010", "コンベヤ制御盤", &["主回路", "制御電源", "制御回路"])?;
    let main = main_circuit(&mut b)?;
    b.on_sheet(1);
    control_power(&mut b)?;
    b.on_sheet(2);
    let control = control_circuit(&mut b)?;

    // ---- PLC: 監視の入力とストッパの出力 ----
    for (reference, symbol_id, value, csv, kind, prefix) in [
        ("PLC1", "plc_di_16p", "MDK-PLC-DI16-MITSUBISHI", INPUTS, PlcIoKind::Di, "X"),
        ("PLC2", "plc_do_16p", "MDK-PLC-DO16-MITSUBISHI", OUTPUTS, PlcIoKind::Do, "Y"),
    ] {
        let spec =
            PlcModuleSpec { points: 16, kind, address_prefix: prefix.into(), address_style: PlcAddressStyle::Mitsubishi };
        add_io_sheet(&mut b, reference, symbol_id, value, csv, &spec)?;
    }
    b.sheets = b.engine.project().sheets.iter().map(|s| s.id).collect();
    b.on_sheet(3);
    let ready_in = in_line(&mut b, 0, "relay_contact_no", "K2", "")?;
    let run_in = in_line(&mut b, 2, "relay_contact_no", "K1", "")?;
    sensor(&mut b, 4, "PX1")?;
    spare(&mut b, &[1, 3, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15], 2)?;
    common_note(&mut b)?;
    b.on_sheet(4);
    in_line(&mut b, 0, "solenoid_valve", "SV1", "SAMPLE-SV-24")?;
    let stopper_lamp = in_line(&mut b, 2, "lamp", "L4", "SAMPLE-PL-24")?;
    b.electrical(&stopper_lamp, &lamp_ratings())?;
    spare(&mut b, &[1, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15], 2)?;
    common_note(&mut b)?;

    b.relay_terminals(&control.run_coil, &[
        (&main, FunctionKind::MainPole, Builder::MAIN_TERMINALS),
        (&control.run_hold, FunctionKind::ContactNo, &["13", "14"]),
        (&control.run_lamp, FunctionKind::ContactNo, &["23", "24"]),
        (&run_in, FunctionKind::ContactNo, &["33", "34"]),
    ])?;
    b.relay_terminals(&control.ready_coil, &[
        (&control.ready_hold, FunctionKind::ContactNo, &["13", "14"]),
        (&control.ready_run, FunctionKind::ContactNo, &["23", "24"]),
        (&control.ready_lamp, FunctionKind::ContactNo, &["33", "34"]),
        (&ready_in, FunctionKind::ContactNo, &["43", "44"]),
    ])?;
    panel_layout(&mut b)?;

    b.case("リセットを押す", &["PB1"], Vec::new())?;
    b.case("運転準備中に起動を押す", &["K2", "PB3"], Vec::new())?;
    b.case("運転中", &["K2", "K1"], Vec::new())?;
    b.case("停止を押す", &["K2", "K1", "PB2"], Vec::new())?;
    b.case("非常停止", &["ES1", "PB1", "PB3"], Vec::new())?;
    b.case("過負荷", &["K2", "K1", "F1"], Vec::new())?;
    b.finish()
}

/// 制御電源を取り出す、遮断器CB1の2次側のネット名 (L1相とL3相)。
const CONTROL_L1: &str = "1L1";
const CONTROL_L3: &str = "1L3";

/// 主回路 (回路4と同じ) と、遮断器CB1の2次側から制御電源への分岐。保護接地の縦の配線は、分岐の右に通す。
fn main_circuit(b: &mut Builder) -> Result<SymbolInstance> {
    let g1 = b.symbol("ac3_source", "G1", "SAMPLE-AC200", (85.0, 35.0), 270, "")?;
    let g1 = b.mirrored(g1)?;
    b.electrical(&g1, &[(Field::System, text("ac3")), (Field::NominalV, number(200.0)), (Field::FrequencyHz, number(50.0))])?;
    let cb = b.symbol("breaker_3p", "CB1", "SAMPLE-CB3P", (80.0, 70.0), 0, "")?;
    b.electrical(&cb, &[(Field::RatedA, number(15.0))])?;
    let main = b.symbol("contactor_3p", "K1", "", (80.0, 115.0), 0, "")?;
    let thr = b.symbol("thermal_overload_3p", "F1", "SAMPLE-THR", (80.0, 145.0), 0, "")?;
    let x1 = b.symbol("terminal_block_4p", "X1", "SAMPLE-TB-4P", (82.5, 175.0), 270, "")?;
    let m1 = b.symbol("motor_3ph", "M1", "SAMPLE-MT075", (80.0, 230.0), 0, "コンベヤ")?;
    b.electrical(&thr, &[(Field::RatedA, number(4.0))])?;
    b.electrical(&m1, &[(Field::System, text("ac3")), (Field::RatedV, number(200.0)), (Field::RatedA, number(3.8))])?;
    let panel_pe = b.symbol("earth_protective", "", "", (140.0, 175.0), 0, "")?;
    let motor_pe = b.symbol("earth_protective", "", "", (110.0, 240.0), 0, "")?;

    for (x, phase) in [(75.0, "L1"), (80.0, "L2"), (85.0, "L3")] {
        b.wire(MAIN, &[pin(&g1, phase)?, (x, 62.5)])?;
        b.wire(MAIN, &[(x, 77.5), (x, 107.5)])?;
        b.wire(MAIN, &[(x, 122.5), (x, 137.5)])?;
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
    b.wire(PE, &[g1_pe, (g1_pe.0, 50.0), (125.0, 50.0), (125.0, 160.0)])?;
    let earth = pin(&motor_pe, "1")?;
    b.wire(PE, &[pe_bottom, (pe_bottom.0, 220.0), (earth.0, 220.0), earth])?;
    b.cable("W1", "SAMPLE-CV4C", 2.0, (70.0, 200.0), (95.0, 190.0))?;

    // 制御電源への分岐。CB1を切ると、制御電源も切れる
    b.wire(MAIN, &[(75.0, 85.0), (50.0, 85.0)])?;
    b.net_label(CONTROL_L1, (50.0, 85.0))?;
    b.wire(MAIN, &[(85.0, 85.0), (110.0, 85.0)])?;
    b.net_label(CONTROL_L3, (110.0, 85.0))?;

    b.junctions(&[(125.0, 160.0), (75.0, 85.0), (85.0, 85.0)])?;
    Ok(main)
}

/// 制御電源。主回路の遮断器CB1の2次側から、遮断器CB2を通して端子台X2へ接続する。
/// 直流電源装置は直流電源の記号で描き、交流の入力は端子台X2で示す (直流の計算は交流から直流への変換を扱わない)。
fn control_power(b: &mut Builder) -> Result<()> {
    let cb = b.symbol("breaker_2p", "CB2", "SAMPLE-CB2P", (130.0, 85.0), 270, "")?;
    b.electrical(&cb, &[(Field::RatedA, number(3.0))])?;
    let x2 = b.symbol("terminal_block_2p", "X2", "SAMPLE-TB-2P", (210.0, 92.5), 0, "PS1の入力へ")?;
    let (l1_in, l3_in) = (pin(&cb, "3")?, pin(&cb, "1")?);
    b.wire(MAIN, &[(60.0, l1_in.1), l1_in])?;
    b.net_label(CONTROL_L1, (60.0, l1_in.1))?;
    b.wire(MAIN, &[(60.0, 97.5), (85.0, 97.5), (85.0, l3_in.1), l3_in])?;
    b.net_label(CONTROL_L3, (60.0, 97.5))?;
    let (in1, in2) = (pin_at(&x2, "1", 0)?, pin_at(&x2, "2", 0)?);
    let (out1, out2) = (pin(&cb, "4")?, pin(&cb, "2")?);
    b.wire(MAIN, &[out1, (170.0, out1.1), (170.0, in1.1), in1])?;
    b.wire(MAIN, &[out2, (155.0, out2.1), (155.0, in2.1), in2])?;

    let ps = b.symbol("battery", "PS1", "SAMPLE-PS24", (200.0, 160.0), 0, "直流電源装置")?;
    b.electrical(&ps, &[(Field::System, text("dc")), (Field::NominalV, number(24.0))])?;
    let f = b.symbol("fuse", "F2", "SAMPLE-FU2A", (140.0, 160.0), 0, "直流主ヒューズ")?;
    b.electrical(&f, &[(Field::RatedA, number(2.0))])?;
    b.wire(DC_P, &[pin(&f, "1")?, (100.0, 160.0)])?;
    b.wire(DC_P, &[pin(&f, "2")?, (192.5, 160.0)])?;
    b.wire(DC_N, &[(207.5, 160.0), (260.0, 160.0)])?;
    b.rail("P24", (100.0, 160.0), Some((24.0, Pole::Plus)))?;
    b.rail("N24", (260.0, 160.0), Some((0.0, Pole::Minus)))?;
    Ok(())
}

/// 制御回路の接点とコイル (端子番号を後で登録する)。
struct Control {
    ready_coil: SymbolInstance,
    ready_hold: SymbolInstance,
    ready_run: SymbolInstance,
    ready_lamp: SymbolInstance,
    run_coil: SymbolInstance,
    run_hold: SymbolInstance,
    run_lamp: SymbolInstance,
}

/// 非常停止とリセット (回路8) の後に、起動と停止の自己保持 (回路4) を置く。
fn control_circuit(b: &mut Builder) -> Result<Control> {
    b.symbol("emergency_stop", "ES1", "SAMPLE-ES-B", (130.0, 90.0), 0, "非常停止")?;
    b.symbol("pushbutton_no", "PB1", "SAMPLE-PB-A", (190.0, 90.0), 0, "リセット")?;
    let ready_coil = b.symbol("relay_coil", "K2", "SAMPLE-RY-24", (360.0, 90.0), 0, "運転準備")?;
    b.electrical(&ready_coil, &coil_ratings())?;
    let ready_hold = b.symbol("relay_contact_no", "K2", "", (190.0, 115.0), 0, "自己保持")?;

    let ready_run = b.symbol("relay_contact_no", "K2", "", (110.0, 150.0), 0, "")?;
    let trip = b.symbol("thermal_overload_contact_nc", "F1", "", (150.0, 150.0), 0, "")?;
    b.symbol("pushbutton_nc", "PB2", "SAMPLE-PB-B", (200.0, 150.0), 0, "停止")?;
    b.symbol("pushbutton_no", "PB3", "SAMPLE-PB-A", (260.0, 150.0), 0, "起動")?;
    let run_coil = b.symbol("relay_coil", "K1", "SAMPLE-MC-24", (360.0, 150.0), 0, "コンベヤ運転")?;
    b.electrical(&run_coil, &coil_ratings())?;
    let run_hold = b.symbol("relay_contact_no", "K1", "", (260.0, 175.0), 0, "自己保持")?;

    let ready_lamp = b.symbol("relay_contact_no", "K2", "", (130.0, 195.0), 0, "")?;
    let run_lamp = b.symbol("relay_contact_no", "K1", "", (130.0, 220.0), 0, "")?;
    b.symbol("thermal_overload_contact_no", "F1", "", (130.0, 245.0), 0, "")?;
    for (reference, y, label) in [("L1", 195.0, "運転準備"), ("L2", 220.0, "運転中"), ("L3", 245.0, "過負荷")] {
        let lamp = b.symbol("lamp", reference, "SAMPLE-PL-24", (360.0, y), 0, label)?;
        b.electrical(&lamp, &lamp_ratings())?;
    }

    b.wire(DC_P, &[(80.0, 50.0), (80.0, 245.0)])?;
    b.wire(DC_N, &[(390.0, 50.0), (390.0, 245.0)])?;
    b.rail("P24", (80.0, 50.0), Some((24.0, Pole::Plus)))?;
    b.rail("N24", (390.0, 50.0), Some((0.0, Pole::Minus)))?;

    b.wire(DC_P, &[(80.0, 90.0), (122.5, 90.0)])?;
    b.wire(DC_P, &[(137.5, 90.0), (182.5, 90.0)])?;
    b.wire(DC_P, &[(197.5, 90.0), (352.5, 90.0)])?;
    b.wire(DC_P, &[(165.0, 90.0), (165.0, 115.0), (182.5, 115.0)])?;
    b.wire(DC_P, &[(197.5, 115.0), (220.0, 115.0), (220.0, 90.0)])?;

    b.wire(DC_P, &[(80.0, 150.0), (102.5, 150.0)])?;
    b.wire(DC_P, &[(117.5, 150.0), pin(&trip, "95")?])?;
    b.wire(DC_P, &[pin(&trip, "96")?, (192.5, 150.0)])?;
    b.wire(DC_P, &[(207.5, 150.0), (252.5, 150.0)])?;
    b.wire(DC_P, &[(267.5, 150.0), (352.5, 150.0)])?;
    b.wire(DC_P, &[(235.0, 150.0), (235.0, 175.0), (252.5, 175.0)])?;
    b.wire(DC_P, &[(267.5, 175.0), (290.0, 175.0), (290.0, 150.0)])?;

    for y in [195.0, 220.0, 245.0] {
        b.wire(DC_P, &[(80.0, y), (122.5, y)])?;
        b.wire(DC_P, &[(137.5, y), (352.5, y)])?;
    }
    for y in [90.0, 150.0, 195.0, 220.0, 245.0] {
        b.wire(DC_N, &[(367.5, y), (390.0, y)])?;
    }
    b.junctions(&[
        (80.0, 90.0), (80.0, 150.0), (80.0, 195.0), (80.0, 220.0),
        (390.0, 90.0), (390.0, 150.0), (390.0, 195.0), (390.0, 220.0),
        (165.0, 90.0), (220.0, 90.0), (235.0, 150.0), (290.0, 150.0),
    ])?;
    Ok(Control { ready_coil, ready_hold, ready_run, ready_lamp, run_coil, run_hold, run_lamp })
}

/// 盤の部品の外形 (mm)。部品表と同じ参照記号で回路図と対応する。
/// 左と上は、バルーンがダクトと隣の部品に重ならない間隔 (17mm以上) を空け、幅は型番の文字が入る大きさにする。
const PARTS: &[(&str, &str, f64, f64, f64, f64)] = &[
    // 参照記号、型番、左端x、取付線y、幅、高さ
    ("CB1", "SAMPLE-CB3P", 130.0, 165.0, 75.0, 90.0),
    ("CB2", "SAMPLE-CB2P", 225.0, 165.0, 35.0, 80.0),
    ("PS1", "SAMPLE-PS24", 280.0, 165.0, 60.0, 90.0),
    ("X2", "SAMPLE-TB-2P", 360.0, 165.0, 35.0, 40.0),
    ("K1", "SAMPLE-MC-24", 130.0, 310.0, 45.0, 80.0),
    ("F1", "SAMPLE-THR", 195.0, 310.0, 45.0, 60.0),
    ("K2", "SAMPLE-RY-24", 260.0, 310.0, 35.0, 70.0),
    ("F2", "SAMPLE-FU2A", 315.0, 310.0, 35.0, 75.0),
    ("X1", "SAMPLE-TB-4P", 130.0, 450.0, 40.0, 40.0),
    ("PLC1", "MDK-PLC-DI16-MITSUBISHI", 190.0, 450.0, 90.0, 90.0),
    ("PLC2", "MDK-PLC-DO16-MITSUBISHI", 300.0, 450.0, 90.0, 90.0),
];

/// 扉に取り付ける部品 (幅と高さは35mm)。参照記号、型番、左端x、上端y。
const DOOR: &[(&str, &str, f64, f64)] = &[
    ("L1", "SAMPLE-PL-24", 507.5, 80.0),
    ("L2", "SAMPLE-PL-24", 562.5, 80.0),
    ("L3", "SAMPLE-PL-24", 507.5, 135.0),
    ("L4", "SAMPLE-PL-24", 562.5, 135.0),
    ("PB1", "SAMPLE-PB-A", 507.5, 190.0),
    ("ES1", "SAMPLE-ES-B", 562.5, 190.0),
    ("PB2", "SAMPLE-PB-B", 507.5, 245.0),
    ("PB3", "SAMPLE-PB-A", 562.5, 245.0),
];

/// 盤レイアウト (尺度1:2)。盤の中と扉を描き、アイテム番号と部品表を付ける。
fn panel_layout(b: &mut Builder) -> Result<()> {
    let mut sheet = Sheet::new_kind("盤レイアウト", PaperSize::A3, Orientation::Landscape, SheetKind::Panel);
    sheet.id = b.id();
    sheet.scale = 2;
    // 表題欄は1枚目と同じ
    sheet.title_block = b.engine.project().sheets[0].title_block.clone();
    let sheet_id = sheet.id;
    let index = b.engine.project().sheets.len();
    b.engine.execute(Command::RestoreSheet { index, sheet: Box::new(sheet) })?;
    b.sheet = sheet_id;

    for (at, w, h, name) in [((60.0, 50.0), 400.0, 500.0, "CP-1"), ((480.0, 50.0), 130.0, 280.0, "扉")] {
        let id = b.id();
        b.add(Entity::PanelOutline(PanelOutline { id, at: pt(at.0, at.1), w, h, name: name.into() }))?;
    }
    // 上下と段の間の横ダクト、左右の縦ダクト
    for (x, y, w, h) in [
        (80.0, 70.0, 360.0, 30.0),
        (110.0, 220.0, 300.0, 30.0),
        (110.0, 355.0, 300.0, 30.0),
        (80.0, 500.0, 360.0, 30.0),
        (80.0, 100.0, 30.0, 400.0),
        (410.0, 100.0, 30.0, 400.0),
    ] {
        let id = b.id();
        b.add(Entity::Duct(Duct { id, at: pt(x, y), w, h }))?;
    }
    for y in [165.0, 310.0, 450.0] {
        let id = b.id();
        b.add(Entity::DinRail(DinRail { id, y, x1: 110.0, x2: 410.0 }))?;
    }
    let placed = PARTS
        .iter()
        .map(|&(r, part, x, y, w, h)| (r, part, x, y - h / 2.0, w, h))
        .chain(DOOR.iter().map(|&(r, part, x, y)| (r, part, x, y, 35.0, 35.0)));
    for (reference, part_no, x, y, w, h) in placed {
        let id = b.id();
        b.add(Entity::Footprint(Footprint {
            id,
            at: pt(x, y),
            w,
            h,
            rotation: 0,
            reference: reference.into(),
            part_no: part_no.into(),
            item_no: None,
            device: None,
        }))?;
    }
    b.engine.execute(Command::RenumberPanelItems { sheet_id })?;
    let id = b.id();
    b.add(Entity::PanelLegend(PanelLegend { id, at: pt(640.0, 50.0) }))?;
    Ok(())
}

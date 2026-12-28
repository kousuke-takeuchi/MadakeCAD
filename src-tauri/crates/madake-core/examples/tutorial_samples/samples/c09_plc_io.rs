//! 回路9: PLCの入出力。割付表をCSVから読み込み、I/O図面を生成して、各点に機器を接続する。
//!
//! 1枚目は直流電源、2枚目は入力16点 (PLC1)、3枚目は出力16点 (PLC2)。予備の点は配線しない。

use super::*;
use madake_core::plc::{generate_plc_sheet, import_assignments_csv, PlcAddressStyle, PlcIoKind, PlcModuleSpec, PlcSheetOptions};
use madake_core::EditOrigin;

/// 割付表のCSV。見本の図面の隣に置き、ページの手順で読み込む。
const INPUTS: &str = include_str!("../../../../../../manual/samples/09-plc-io-PLC1.csv");
const OUTPUTS: &str = include_str!("../../../../../../manual/samples/09-plc-io-PLC2.csv");

/// I/O図面のラング間隔 (mm)。
pub(super) const SPACING: f64 = 12.5;
/// I/O図面の母線の位置 (mm) と1段目の高さ (生成する図面の決まり)。
const BUS: f64 = 40.0;
const TOP: f64 = 40.0;
/// 機器を置く横の位置。段の見出しと線番より右。
const DEVICE: f64 = 140.0;

pub fn project() -> Result<Project> {
    let mut b = Builder::new(9, "PLCの入出力", "SMP-009", "PLCの入出力回路", &["電源"])?;

    let ps = b.symbol("battery", "PS1", "SAMPLE-PS24", (200.0, 90.0), 0, "制御電源")?;
    b.electrical(&ps, &[(Field::System, text("dc")), (Field::NominalV, number(24.0))])?;
    let fuse = b.symbol("fuse", "F1", "SAMPLE-FU2A", (140.0, 90.0), 0, "")?;
    b.electrical(&fuse, &[(Field::RatedA, number(2.0))])?;
    b.wire(DC_P, &[pin(&fuse, "1")?, (100.0, 90.0)])?;
    b.wire(DC_P, &[pin(&fuse, "2")?, (192.5, 90.0)])?;
    b.wire(DC_N, &[(207.5, 90.0), (260.0, 90.0)])?;
    b.rail("P24", (100.0, 90.0), Some((24.0, Pole::Plus)))?;
    b.rail("N24", (260.0, 90.0), Some((0.0, Pole::Minus)))?;

    // I/O図面は別の場所で生成して、固定のidを付け直してから取り込む (生成は毎回違うidを使う)
    for (reference, symbol_id, value, csv, kind, prefix) in [
        ("PLC1", "plc_di_16p", "MDK-PLC-DI16-MITSUBISHI", INPUTS, PlcIoKind::Di, "X"),
        ("PLC2", "plc_do_16p", "MDK-PLC-DO16-MITSUBISHI", OUTPUTS, PlcIoKind::Do, "Y"),
    ] {
        let spec =
            PlcModuleSpec { points: 16, kind, address_prefix: prefix.into(), address_style: PlcAddressStyle::Mitsubishi };
        add_io_sheet(&mut b, reference, symbol_id, value, csv, &spec)?;
    }
    b.sheets = b.engine.project().sheets.iter().map(|s| s.id).collect();

    // ---- 入力: 母線P24から機器を通してPLCの入力へ ----
    b.on_sheet(1);
    for (row, symbol_id, reference, value) in [
        (0, "pushbutton_no", "PB1", "SAMPLE-PB-A"),
        (2, "pushbutton_nc", "PB2", "SAMPLE-PB-B"),
        (4, "emergency_stop", "ES1", "SAMPLE-ES-B"),
        (6, "switch_spst", "SW1", "SAMPLE-SW"),
    ] {
        in_line(&mut b, row, symbol_id, reference, value)?;
    }
    for (row, reference) in [(8, "PX1"), (11, "PX2")] {
        sensor(&mut b, row, reference)?;
    }
    spare(&mut b, &[1, 3, 5, 7, 9, 10, 12, 13, 14, 15], 6)?;
    common_note(&mut b)?;

    // ---- 出力: 母線P24から負荷を通してPLCの出力へ (シンク出力) ----
    b.on_sheet(2);
    for (row, symbol_id, reference, value) in [
        (0, "solenoid_valve", "SV1", "SAMPLE-SV-24"),
        (2, "solenoid_valve", "SV2", "SAMPLE-SV-24"),
        (4, "lamp", "L1", "SAMPLE-PL-24"),
        (6, "lamp", "L2", "SAMPLE-PL-24"),
    ] {
        in_line(&mut b, row, symbol_id, reference, value)?;
    }
    spare(&mut b, &[1, 3, 5, 7, 8, 9, 10, 11, 12, 13, 14, 15], 6)?;
    common_note(&mut b)?;
    b.finish()
}

/// 画面の操作と同じ順 (モジュールを置く、CSVを読み込む、I/O図面を生成する) で作ったシートを取り込む。
pub(super) fn add_io_sheet(b: &mut Builder, reference: &str, symbol_id: &str, value: &str, csv: &str, spec: &PlcModuleSpec) -> Result<()> {
    // 表題欄の会社名と図番は、取り込み先の1枚目のシートと同じにする (生成したシートが引き継ぐ)
    let drawing_no = b.engine.project().sheets[0].title_block.drawing_no.clone();
    let mut scratch = Builder::new(9, "scratch", &drawing_no, "scratch", &["scratch"])?;
    scratch.symbol(symbol_id, reference, value, (200.0, 150.0), 0, "")?;
    import_assignments_csv(&mut scratch.engine, reference, csv, EditOrigin::User)?;
    let options = PlcSheetOptions { rung_spacing_mm: SPACING, ..Default::default() };
    generate_plc_sheet(&mut scratch.engine, reference, spec, &options, EditOrigin::User)?;

    let mut sheet = scratch.engine.project().sheets.last().ok_or("no sheet")?.clone();
    sheet.id = b.id();
    // idは、内容 (idを除く) の順で付け直す
    let mut entities: Vec<(String, Entity)> = sheet
        .entities
        .values()
        .map(|e| {
            let mut key = serde_json::to_value(e)?;
            key.as_object_mut().ok_or("entity")?.remove("id");
            Ok((key.to_string(), e.clone()))
        })
        .collect::<Result<_>>()?;
    entities.sort_by(|a, b| a.0.cmp(&b.0));
    sheet.entities.clear();
    for (_, mut entity) in entities {
        let id = b.id();
        set_id(&mut entity, id);
        sheet.entities.insert(id, entity);
    }
    let index = b.engine.project().sheets.len();
    b.engine.execute(Command::RestoreSheet { index, sheet: Box::new(sheet) })?;

    let mut assignments = b.engine.project().plc_assignments.clone();
    for mut row in scratch.engine.project().plc_assignments.clone() {
        row.id = b.id();
        assignments.push(row);
    }
    b.engine.execute(Command::SetPlcAssignments { assignments })?;
    Ok(())
}

fn set_id(entity: &mut Entity, id: Uuid) {
    match entity {
        Entity::Symbol(e) => e.id = id,
        Entity::Wire(e) => e.id = id,
        Entity::Junction(e) => e.id = id,
        Entity::NetLabel(e) => e.id = id,
        Entity::Text(e) => e.id = id,
        _ => unreachable!("the generated sheet has no other entity"),
    }
}

/// モジュールの記号に無いコモン端子の接続先を、記号の下に書く。
pub(super) fn common_note(b: &mut Builder) -> Result<()> {
    b.note((250.0, 130.0), "コモン端子はN24に接続する (端子は省略)")
}

fn height(row: usize) -> f64 {
    TOP + row as f64 * SPACING
}

/// I/O図面の`row`段目の配線 (母線からモジュールの点まで)。
fn rung(b: &Builder, row: usize) -> Result<Wire> {
    let sheet = b.engine.project().sheet(b.sheet).ok_or("no sheet")?;
    let start = pt(BUS, height(row));
    let found = sheet.entities.values().find_map(|e| match e {
        // 母線は縦の線なので、横へ進む線が段の配線
        Entity::Wire(w) if w.points[0] == start && w.points[1].y == start.y => Some(w.clone()),
        _ => None,
    });
    found.ok_or_else(|| format!("no rung {row}").into())
}

/// 段の配線を消して、母線と点の間に部品を入れる。
pub(super) fn in_line(b: &mut Builder, row: usize, symbol_id: &str, reference: &str, value: &str) -> Result<SymbolInstance> {
    let wire = rung(b, row)?;
    b.engine.execute(Command::DeleteEntities { sheet_id: b.sheet, ids: vec![wire.id] })?;
    let symbol = b.symbol(symbol_id, reference, value, (DEVICE, height(row)), 0, "")?;
    let mut ends = [pin(&symbol, "1")?, pin(&symbol, "2")?];
    ends.sort_by(|a, b| a.0.total_cmp(&b.0));
    b.wire(DC_P, &[(BUS, height(row)), ends[0]])?;
    let mut rest = vec![ends[1]];
    rest.extend(wire.points[1..].iter().map(|p| (p.x, p.y)));
    b.wire(DC_P, &rest)?;
    Ok(symbol)
}

/// 段の配線を消して、直流3線式の近接スイッチを置く。出力は点へ、電源の2本は電源の印へ接続する。
pub(super) fn sensor(b: &mut Builder, row: usize, reference: &str) -> Result<()> {
    let wire = rung(b, row)?;
    // 母線の接続点は、この段では使わない
    delete_junction(b, row)?;
    b.engine.execute(Command::DeleteEntities { sheet_id: b.sheet, ids: vec![wire.id] })?;
    let y = height(row);
    let px = b.symbol("proximity_pnp", reference, "SAMPLE-PX-PNP", (DEVICE, y), 0, "")?;
    let mut rest = vec![pin(&px, "4")?];
    rest.extend(wire.points[1..].iter().map(|p| (p.x, p.y)));
    b.wire(DC_P, &rest)?;
    let (plus, minus) = (pin(&px, "1")?, pin(&px, "3")?);
    b.wire(DC_P, &[plus, (170.0, plus.1)])?;
    b.rail("P24", (170.0, plus.1), None)?;
    b.wire(DC_N, &[minus, (172.5, minus.1)])?;
    // 印は線の下側に描く (上の出力の線と注記に重ねない)
    b.symbol("power_rail", "", "N24", (172.5, minus.1), 180, "")?;
    Ok(())
}

fn delete_junction(b: &mut Builder, row: usize) -> Result<()> {
    let at = pt(BUS, height(row));
    let sheet = b.engine.project().sheet(b.sheet).ok_or("no sheet")?;
    let ids: Vec<Uuid> = sheet
        .entities
        .values()
        .filter_map(|e| match e {
            Entity::Junction(j) if j.at == at => Some(j.id),
            _ => None,
        })
        .collect();
    b.engine.execute(Command::DeleteEntities { sheet_id: b.sheet, ids })?;
    Ok(())
}

/// 予備の段の見出しを削除する。見出しは、その段の配線と1つ上の段の間にある。
fn delete_heading(b: &mut Builder, row: usize) -> Result<()> {
    let (above, y) = (height(row) - SPACING, height(row));
    let sheet = b.engine.project().sheet(b.sheet).ok_or("no sheet")?;
    let ids: Vec<Uuid> = sheet
        .entities
        .values()
        .filter_map(|e| match e {
            Entity::Text(t) if t.at.y > above && t.at.y < y => Some(t.id),
            _ => None,
        })
        .collect();
    b.engine.execute(Command::DeleteEntities { sheet_id: b.sheet, ids })?;
    Ok(())
}

/// 予備の点は配線しない。母線と点が直接つながると、入力は常にONになる。
/// 母線は、母線に接続する最後の段 `last` で終える。
pub(super) fn spare(b: &mut Builder, rows: &[usize], last: usize) -> Result<()> {
    for &row in rows {
        let wire = rung(b, row)?;
        delete_junction(b, row)?;
        delete_heading(b, row)?;
        b.engine.execute(Command::DeleteEntities { sheet_id: b.sheet, ids: vec![wire.id] })?;
    }
    let sheet = b.engine.project().sheet(b.sheet).ok_or("no sheet")?;
    let bus = sheet.entities.values().find_map(|e| match e {
        Entity::Wire(w) if w.points.iter().all(|p| p.x == BUS) => Some(w.clone()),
        _ => None,
    });
    let bus = bus.ok_or("no bus")?;
    b.engine.execute(Command::DeleteEntities { sheet_id: b.sheet, ids: vec![bus.id] })?;
    // 最後の段では母線の端と段の端がつながるので、接続点は要らない
    delete_junction(b, last)?;
    b.wire(DC_P, &[(BUS, bus.points[0].y), (BUS, height(last))])?;
    Ok(())
}

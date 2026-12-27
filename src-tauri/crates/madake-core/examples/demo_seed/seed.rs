//! 手動テストケースが前提にするデモデータの生成。定義は tests/manual_cases/_demo/README.md。
//!
//! プロジェクトは全て [`Engine::execute`] を通して組み立て、id は固定値にする (何度実行しても同じ内容になる)。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use madake_core::model::*;
use madake_core::netlist::pin_positions;
use madake_core::parts::{Part, PartsDb};
use madake_core::{resolve_symbol, Command, Engine, Point, RenumberMode};
use uuid::Uuid;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

const MACRO_ID: &str = "demo_self_holding";
const DATE: &str = "2026-01-01T00:00:00Z";

/// 固定のid。上位の桁はデモデータの目印、下位は用途ごとの番号。
fn fixed(n: u32) -> Uuid {
    Uuid::from_u128(0xde30_0000_0000_4000_8000_0000_0000_0000_u128 + u128::from(n))
}

const CONTROL: u32 = 1;
const IO: u32 = 2;
const PANEL: u32 = 3;

/// 1枚のシートへ順に置く (idは `シート番号 * 1000 + 連番`)。
struct Page<'a> {
    engine: &'a mut Engine,
    sheet: Uuid,
    next: u32,
}

impl<'a> Page<'a> {
    fn new(engine: &'a mut Engine, number: u32) -> Self {
        Page { engine, sheet: fixed(number), next: number * 1000 }
    }

    fn id(&mut self) -> Uuid {
        self.next += 1;
        fixed(self.next)
    }

    fn add(&mut self, entity: Entity) -> Result<()> {
        self.engine.execute(Command::AddEntity { sheet_id: self.sheet, entity })?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn symbol(
        &mut self,
        symbol_id: &str,
        reference: &str,
        value: &str,
        at: (f64, f64),
        rotation: u16,
        attrs: &[(&str, &str)],
    ) -> Result<SymbolInstance> {
        let symbol = SymbolInstance {
            device: None,
            function: None,
            id: self.id(),
            symbol_id: symbol_id.into(),
            at: Point::new(at.0, at.1),
            rotation,
            mirror: false,
            reference: reference.into(),
            value: value.into(),
            attrs: attrs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
        };
        self.add(Entity::Symbol(symbol.clone()))?;
        Ok(symbol)
    }

    fn wire(&mut self, color: &str, points: &[Point]) -> Result<Uuid> {
        let id = self.id();
        self.add(Entity::Wire(Wire {
            id,
            points: points.to_vec(),
            net_fixed: false,
            number: None,
            net_name: None,
            color: color.into(),
            sq: 0.75,
            length_m: None,
            length_source: LengthSource::Manual,
            part_no: None,
            net: None,
            dashed: false,
            weight_mm: None,
        }))?;
        Ok(id)
    }

    fn junction(&mut self, x: f64, y: f64) -> Result<()> {
        let id = self.id();
        self.add(Entity::Junction(Junction { id, at: pt(x, y) }))
    }

    fn label(&mut self, name: &str, x: f64, y: f64) -> Result<()> {
        let id = self.id();
        self.add(Entity::NetLabel(NetLabel {
            id,
            at: pt(x, y),
            name: name.into(),
            rotation: 0,
            attrs: BTreeMap::new(),
        }))
    }
}

fn pt(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

/// ピンの用紙上の位置。`side` は同じ番号のピンが2本ある端子台で、0が左、1が右。
fn pin_at(symbol: &SymbolInstance, number: &str, side: usize) -> Result<Point> {
    let def = resolve_symbol(&symbol.symbol_id).ok_or("unknown symbol")?;
    pin_positions(symbol, &def)
        .into_iter()
        .filter(|(no, _)| no == number)
        .map(|(_, p)| p)
        .nth(side)
        .ok_or_else(|| format!("{}: no pin {number}", symbol.reference).into())
}

fn pin(symbol: &SymbolInstance, number: &str) -> Result<Point> {
    pin_at(symbol, number, 0)
}

/// 指定した名前とidのシートだけを持つプロジェクト。
fn project_with_sheets(name: &str, sheets: &[(u32, &str, SheetKind)]) -> Result<Engine> {
    let project = Project::new(name);
    let initial = project.sheets[0].id;
    let mut engine = Engine::new(project);
    for (index, (number, sheet_name, kind)) in sheets.iter().enumerate() {
        let mut sheet = Sheet::new_kind(sheet_name, PaperSize::A3, Orientation::Landscape, *kind);
        sheet.id = fixed(*number);
        engine.execute(Command::RestoreSheet { index, sheet: Box::new(sheet) })?;
    }
    engine.execute(Command::RemoveSheet { sheet_id: initial })?;
    Ok(engine)
}

/// 「制御回路」シート。F1 のidと、P24 の電線・計測した長さを持たせる電線のidを返す。
fn control_sheet(engine: &mut Engine) -> Result<(Uuid, Uuid, Uuid)> {
    let mut s = Page::new(engine, CONTROL);
    let bt1 = s.symbol("battery", "BT1", "24 V", (40.0, 150.0), 90, &[])?;
    let f1 = s.symbol("fuse", "F1", "DEMO-FU-2A", (70.0, 60.0), 0, &[("rating_a", "2")])?;
    let pb2 = s.symbol("pushbutton_nc", "PB2", "", (120.0, 60.0), 0, &[])?;
    let pb1 = s.symbol("pushbutton_no", "PB1", "", (170.0, 60.0), 0, &[])?;
    let coil = s.symbol("relay_coil", "K1", "DEMO-RY-24", (240.0, 60.0), 0, &[])?;
    // 運転中 (K1 励磁) の状態で計算する。指定しないと L1 に電流が流れず、定格超過を確認できない
    let contact = s.symbol("relay_contact_no", "K1", "", (170.0, 90.0), 0, &[("sim_state", "operated")])?;
    let lamp = s.symbol("lamp", "L1", "", (240.0, 90.0), 0, &[])?;
    let x1 = s.symbol("terminal_block_6p", "X1", "", (120.0, 140.0), 0, &[("jumpers", "1-2")])?;
    let m1 = s.symbol("motor_dc", "M1", "", (170.0, 140.0), 270, &[])?;

    let plus = pin(&bt1, "1")?;
    let minus = pin(&bt1, "2")?;
    s.wire("red", &[plus, pt(plus.x, 60.0), pin(&f1, "1")?])?;
    let p24 = s.wire("red", &[pin(&f1, "2")?, pin(&pb2, "1")?])?;
    s.wire("red", &[pin(&pb2, "2")?, pin(&pb1, "1")?])?;
    s.wire("red", &[pin(&pb1, "2")?, pin(&coil, "A1")?])?;
    // 自己保持: PB1 と並列の K1 a接点
    s.wire("red", &[pt(145.0, 60.0), pt(145.0, 90.0), pin(&contact, "1")?])?;
    s.wire("red", &[pin(&contact, "2")?, pt(200.0, 90.0), pt(200.0, 60.0)])?;
    // K1 のコイルと並列の L1
    s.wire("red", &[pt(215.0, 60.0), pt(215.0, 90.0), pin(&lamp, "1")?])?;
    s.wire("blue", &[pin(&lamp, "2")?, pt(265.0, 90.0), pt(265.0, 60.0)])?;
    s.wire("blue", &[pin(&coil, "A2")?, pt(300.0, 60.0), pt(300.0, 200.0)])?;
    s.wire("blue", &[pt(300.0, 200.0), pt(minus.x, 200.0), minus])?;
    // M1 は X1 の端子3、4を通して電源につなぐ
    let (in3, in4) = (pin_at(&x1, "3", 0)?, pin_at(&x1, "4", 0)?);
    s.wire("red", &[pt(95.0, 60.0), pt(95.0, in3.y), in3])?;
    s.wire("blue", &[in4, pt(105.0, in4.y), pt(105.0, 200.0)])?;
    let motor_wire = s.wire("red", &[pin_at(&x1, "3", 1)?, pin(&m1, "2")?])?;
    s.wire("blue", &[pin_at(&x1, "4", 1)?, pin(&m1, "1")?])?;
    for (x, y) in [(95.0, 60.0), (145.0, 60.0), (200.0, 60.0), (215.0, 60.0), (265.0, 60.0), (105.0, 200.0)] {
        s.junction(x, y)?;
    }
    s.label("P24", 85.0, 60.0)?;
    s.label("N24", 180.0, 200.0)?;
    Ok((f1.id, p24, motor_wire))
}

/// 「入出力」シート。
fn io_sheet(engine: &mut Engine) -> Result<()> {
    let mut s = Page::new(engine, IO);
    let plc1 = s.symbol("plc_di_8p", "PLC1", "", (200.0, 80.0), 0, &[])?;
    let plc2 = s.symbol("plc_do_8p", "PLC2", "", (200.0, 180.0), 0, &[])?;
    let (x0, x1, y0) = (pin(&plc1, "1")?, pin(&plc1, "2")?, pin(&plc2, "1")?);
    let pb3 = s.symbol("pushbutton_no", "PB3", "", (130.0, x0.y), 0, &[])?;
    // 押しボタンの図が重ならないように、PB4 は1段下げて置く
    let pb4 = s.symbol("pushbutton_no", "PB4", "", (130.0, x1.y + 15.0), 0, &[])?;
    let l2 = s.symbol("lamp", "L2", "", (130.0, y0.y), 0, &[])?;
    s.wire("red", &[pin(&pb3, "2")?, x0])?;
    let out4 = pin(&pb4, "2")?;
    s.wire("red", &[out4, pt(170.0, out4.y), pt(170.0, x1.y), x1])?;
    s.wire("red", &[pin(&pb3, "1")?, pt(100.0, x0.y), pt(100.0, out4.y), pin(&pb4, "1")?])?;
    s.label("P24", 100.0, x0.y)?;
    s.wire("red", &[pin(&l2, "2")?, y0])?;
    s.wire("blue", &[pt(100.0, y0.y), pin(&l2, "1")?])?;
    s.label("N24", 100.0, y0.y)?;
    Ok(())
}

/// 「盤レイアウト」シート。
fn panel_sheet(engine: &mut Engine) -> Result<()> {
    let mut s = Page::new(engine, PANEL);
    let id = s.id();
    s.add(Entity::PanelOutline(PanelOutline { id, at: pt(60.0, 40.0), w: 300.0, h: 200.0, name: "制御盤".into() }))?;
    let id = s.id();
    s.add(Entity::DinRail(DinRail { id, y: 120.0, x1: 80.0, x2: 340.0 }))?;
    let (w, h) = madake_core::panel::DEFAULT_FOOTPRINT_SIZE;
    for (reference, part_no, x) in [("K1", "DEMO-RY-24", 100.0), ("F1", "DEMO-FU-2A", 140.0)] {
        let id = s.id();
        s.add(Entity::Footprint(Footprint {
            device: None,
            id,
            at: pt(x, 120.0 - h / 2.0),
            w,
            h,
            rotation: 0,
            reference: reference.into(),
            part_no: part_no.into(),
            item_no: None,
        }))?;
    }
    Ok(())
}

/// `demo-conveyor.mdkproj` の中身。
pub fn conveyor_project() -> Result<Project> {
    let mut engine = project_with_sheets(
        "搬送コンベヤ制御盤",
        &[
            (CONTROL, "制御回路", SheetKind::Schematic),
            (IO, "入出力", SheetKind::Schematic),
            (PANEL, "盤レイアウト", SheetKind::Panel),
        ],
    )?;
    engine.execute(Command::SetProjectMeta {
        name: None,
        no: Some(Some("DEMO-001".into())),
        company: Some("サンプル電機".into()),
        drawing_no: Some("SD-0001".into()),
        title: None,
    })?;
    let (f1, p24_wire, motor_wire) = control_sheet(&mut engine)?;
    io_sheet(&mut engine)?;
    panel_sheet(&mut engine)?;
    engine.execute(Command::RenumberWires { sheet_id: None, mode: RenumberMode::Renumber, start: 1, fixed: Vec::new(), wires: Vec::new() })?;
    engine.execute(Command::SetWireLengths {
        sheet_id: fixed(CONTROL),
        lengths: vec![madake_core::command::WireLength {
            wire_id: motor_wire,
            length_m: Some(1.2),
            source: LengthSource::Freecad,
        }],
    })?;
    engine.execute(Command::SetMechLink {
        link: MechLink {
            entity_id: f1,
            fcstd_path: "demo-panel.FCStd".into(),
            object_name: "F1".into(),
            synced_at: DATE.into(),
            placement: Some(MechPlacement { x_mm: 100.0, y_mm: 50.0, z_mm: 0.0, rotation_deg: 0.0 }),
        },
    })?;
    let case = |n: u32, name: &str, open: &[&str], faults: Vec<SimFault>| Command::SetSimCase {
        case: SimCase {
            id: fixed(9000 + n),
            name: name.into(),
            open_switches: open.iter().map(|s| s.to_string()).collect(),
            overrides: BTreeMap::new(),
            faults,
            operated: Vec::new(),
        },
        at: None,
    };
    engine.execute(case(1, "通常運転", &[], Vec::new()))?;
    engine.execute(case(2, "PB2を開く", &["PB2"], Vec::new()))?;
    engine.execute(case(3, "P24地絡", &[], vec![SimFault::Short { target: FaultTarget::Wire { wire_id: p24_wire } }]))?;
    Ok(engine.project().clone())
}

/// `demo-empty.mdkproj` の中身。
fn empty_project() -> Result<Project> {
    let engine = project_with_sheets("demo-empty", &[(CONTROL, "Sheet1", SheetKind::Schematic)])?;
    Ok(engine.project().clone())
}

/// `demo-import.kicad_sch` の中身 (R1 と R2 を配線でつないだ回路図)。
fn kicad_text() -> Result<String> {
    let mut engine = project_with_sheets("demo-import", &[(CONTROL, "demo-import", SheetKind::Schematic)])?;
    let mut s = Page::new(&mut engine, CONTROL);
    let r1 = s.symbol("resistor", "R1", "1k", (100.0, 100.0), 0, &[])?;
    let r2 = s.symbol("resistor", "R2", "2k", (150.0, 100.0), 0, &[])?;
    s.wire("", &[pin(&r1, "2")?, pin(&r2, "1")?])?;
    let sheet = &engine.project().sheets[0];
    let symbols = madake_core::sheet_symbol_defs(sheet);
    Ok(madake_core::kicad::export_kicad_sch(sheet, &symbols).0)
}

/// DXF R12 相当の最小の文書。線分は (レイヤ, x1, y1, x2, y2)、座標は mm (Y上向き)。
fn dxf_text(lines: &[(&str, f64, f64, f64, f64)], texts: &[(&str, f64, f64, &str)]) -> String {
    let mut out = String::from(
        "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n9\n$LIMMIN\n10\n0\n20\n0\n9\n$LIMMAX\n10\n420\n20\n297\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n",
    );
    for (layer, x1, y1, x2, y2) in lines {
        out.push_str(&format!("0\nLINE\n8\n{layer}\n10\n{x1}\n20\n{y1}\n11\n{x2}\n21\n{y2}\n"));
    }
    for (layer, x, y, text) in texts {
        out.push_str(&format!("0\nTEXT\n8\n{layer}\n10\n{x}\n20\n{y}\n40\n3.5\n1\n{text}\n"));
    }
    out.push_str("0\nENDSEC\n0\nEOF\n");
    out
}

fn pretty(value: &impl serde::Serialize) -> Result<String> {
    Ok(serde_json::to_string_pretty(value)? + "\n")
}

/// `demo-commands.json`: 「制御回路」シートに直流電源 BT2 を1つ配置する。
fn commands_text() -> Result<String> {
    pretty(&[Command::AddEntity {
        sheet_id: fixed(CONTROL),
        entity: Entity::Symbol(SymbolInstance {
            device: None,
            function: None,
            id: fixed(9100),
            symbol_id: "battery".into(),
            at: pt(60.0, 240.0),
            rotation: 90,
            mirror: false,
            reference: "BT2".into(),
            value: "24 V".into(),
            attrs: BTreeMap::new(),
        }),
    }])
}

/// 説明書「機能シートを下書きする」の例と同じ依頼。
const DRAFT: &str = r#"{
  "source_path": "demo-conveyor.mdkproj",
  "name": "電源まわり",
  "columns": [["BT1"], ["F1", "PB2"]],
  "power_nets": ["P24"],
  "ground_nets": ["N24"]
}
"#;

const PLC_CSV: &str = "アドレス,信号名,コメント\nX0,手動送り,\nX1,リセット,盤面\n";

const WIRE_PARTS: &str = "[{\"type\":\"set_wire_parts\",\"wire_parts\":[{\"part_no\":\"SAMPLE0001\",\"color\":\"red\",\"sq\":0.75}]}]\n";

/// デモのファイル一式を `dir` に書き、書いたパスを返す。同じ名前のファイルは作り直す
/// (テストで編集したデモを元に戻すため)。ほかのファイルには触れない。
pub fn write_files(dir: &Path) -> Result<Vec<PathBuf>> {
    std::fs::create_dir_all(dir)?;
    let mut written = Vec::new();
    for (name, project) in [("demo-conveyor.mdkproj", conveyor_project()?), ("demo-empty.mdkproj", empty_project()?)] {
        let path = dir.join(name);
        madake_core::io::save_project_text(&path, &madake_core::io::project_text(&project)?)?;
        written.push(path);
    }
    let with_wires = dxf_text(
        &[("WIRES", 100.0, 150.0, 200.0, 150.0), ("WIRES", 200.0, 150.0, 200.0, 100.0)],
        &[("TEXT", 100.0, 160.0, "搬送コンベヤ")],
    );
    let without_wires = dxf_text(
        &[
            ("LINES", 100.0, 150.0, 200.0, 150.0),
            ("LINES", 200.0, 150.0, 200.0, 100.0),
            ("OUTLINE", 50.0, 50.0, 300.0, 50.0),
            ("OUTLINE", 300.0, 50.0, 300.0, 250.0),
            ("OUTLINE", 300.0, 250.0, 50.0, 250.0),
            ("OUTLINE", 50.0, 250.0, 50.0, 50.0),
        ],
        &[],
    );
    for (name, text) in [
        ("demo-import.kicad_sch", kicad_text()?),
        ("demo-import.dxf", with_wires),
        ("demo-import-nolayer.dxf", without_wires),
        ("demo-plc-io.csv", PLC_CSV.to_string()),
        ("demo-draft.json", DRAFT.to_string()),
        ("demo-commands.json", commands_text()?),
        ("demo-wire-parts.json", WIRE_PARTS.to_string()),
    ] {
        let path = dir.join(name);
        std::fs::write(&path, text)?;
        written.push(path);
    }
    Ok(written)
}

fn demo_parts() -> Vec<Part> {
    let part = |part_no: &str, name: &str, category: &str, symbol_id: &str| Part {
        part_no: part_no.into(),
        maker: "サンプル電機".into(),
        name: name.into(),
        category: category.into(),
        symbol_id: symbol_id.into(),
        currency: "JPY".into(),
        ..Default::default()
    };
    vec![
        part("DEMO-RY-24", "リレー DC24V", "relay", "relay_coil"),
        part("DEMO-FU-2A", "ヒューズ 2A", "protection", "fuse"),
        part("DEMO-TB-6P", "端子台 6極", "connector", "terminal_block_6p"),
    ]
}

/// マクロ「自己保持回路」: デモの PB1、PB2、K1 のコイルと a接点、その間の配線。
fn self_holding_macro() -> Result<madake_core::macros::Macro> {
    let project = conveyor_project()?;
    let control = project.sheet(fixed(CONTROL)).ok_or("no control sheet")?;
    let picked: Vec<&SymbolInstance> = control
        .entities
        .values()
        .filter_map(|e| match e {
            Entity::Symbol(s) if matches!(s.reference.as_str(), "PB1" | "PB2" | "K1") => Some(s),
            _ => None,
        })
        .collect();
    let mut ids: Vec<Uuid> = picked.iter().map(|s| s.id).collect();
    // 選んだ機器の範囲に収まる配線と接続点も含める
    let inside = |p: &Point| (112.5..=247.5).contains(&p.x) && (60.0..=90.0).contains(&p.y);
    for entity in control.entities.values() {
        match entity {
            Entity::Wire(w) if w.points.iter().all(inside) && w.points.iter().any(|p| p.x <= 200.0) => ids.push(w.id),
            Entity::Junction(j) if inside(&j.at) && j.at.x <= 200.0 => ids.push(j.id),
            _ => {}
        }
    }
    let meta = madake_core::macros::MacroMeta {
        id: MACRO_ID.into(),
        name: "自己保持回路".into(),
        name_ja: "自己保持回路".into(),
        category: "デモ".into(),
        ..Default::default()
    };
    Ok(madake_core::macros::save_macro(&project, control.id, &ids, &meta)?)
}

/// 部品DBの3件と利用者マクロ1件を登録する。内容の違う登録がすでにあれば上書きせず、その一覧を返す。
pub fn write_app_data(parts_db: &Path, macros_dir: &Path) -> Result<Vec<String>> {
    let mut skipped = Vec::new();
    let db = PartsDb::open(parts_db)?;
    for part in demo_parts() {
        match db.get_part(&part.part_no)? {
            None => db.upsert_part(&part)?,
            Some(existing) if existing == part => {}
            Some(_) => skipped.push(format!("部品 {} は内容が異なる登録があるため、変更していません", part.part_no)),
        }
    }
    let wanted = self_holding_macro()?;
    let list = madake_core::macros::list_from(Some(macros_dir));
    let file = macros_dir.join(format!("{MACRO_ID}.json"));
    let existing = list.macros.iter().find(|m| m.id == wanted.id || m.name == wanted.name);
    match existing {
        None if !file.exists() => {
            madake_core::macros::write_macro_to(macros_dir, &wanted)?;
        }
        Some(m) if serde_json::to_value(m)? == serde_json::to_value(&wanted)? => {}
        _ => skipped.push(format!("マクロ {} は内容が異なる登録があるため、変更していません", wanted.name)),
    }
    Ok(skipped)
}

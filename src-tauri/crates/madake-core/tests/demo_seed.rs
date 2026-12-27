//! 手動テストケースが前提にするデモデータ (tests/manual_cases/_demo/README.md) の仕様テスト。
//! 生成の本体は examples/demo_seed/seed.rs。

#[path = "../examples/demo_seed/seed.rs"]
mod seed;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use madake_core::model::*;
use madake_core::parts::PartsDb;
use madake_core::Command;

/// テストごとの一時フォルダ (drop で削除する)。
struct Dir(PathBuf);

impl Dir {
    fn new(tag: &str) -> Self {
        let p = std::env::temp_dir().join(format!("madake-demo-{tag}-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&p).unwrap();
        Dir(p)
    }
    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn demo() -> Project {
    seed::conveyor_project().unwrap()
}

fn sheet<'a>(p: &'a Project, name: &str) -> &'a Sheet {
    p.sheets.iter().find(|s| s.name == name).unwrap()
}

fn symbols(s: &Sheet) -> Vec<&SymbolInstance> {
    s.entities
        .values()
        .filter_map(|e| match e {
            Entity::Symbol(s) => Some(s),
            _ => None,
        })
        .collect()
}

fn wires(s: &Sheet) -> Vec<&Wire> {
    s.entities
        .values()
        .filter_map(|e| match e {
            Entity::Wire(w) => Some(w),
            _ => None,
        })
        .collect()
}

fn parts_of(s: &Sheet) -> BTreeSet<(String, String)> {
    symbols(s).iter().map(|s| (s.reference.clone(), s.symbol_id.clone())).collect()
}

fn pairs(list: &[(&str, &str)]) -> BTreeSet<(String, String)> {
    list.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
}

/// The demo project has the sheets 制御回路, 入出力 and 盤レイアウト in that order, all A3 landscape, the last one a panel sheet.
/// デモプロジェクトのシートは順に「制御回路」「入出力」「盤レイアウト」で、すべてA3横、3枚目だけが盤のシートです。
#[test]
fn the_demo_has_three_sheets_in_order() {
    let p = demo();
    let got: Vec<(&str, SheetKind)> = p.sheets.iter().map(|s| (s.name.as_str(), s.kind)).collect();
    assert_eq!(
        got,
        [("制御回路", SheetKind::Schematic), ("入出力", SheetKind::Schematic), ("盤レイアウト", SheetKind::Panel)]
    );
    assert!(p.sheets.iter().all(|s| s.size == PaperSize::A3 && s.orientation == Orientation::Landscape));
}

/// The project information is 搬送コンベヤ制御盤, DEMO-001, サンプル電機 and SD-0001.
/// プロジェクト情報は、プロジェクト名が搬送コンベヤ制御盤、工事番号がDEMO-001、会社名がサンプル電機、図番がSD-0001です。
#[test]
fn the_demo_carries_the_project_information() {
    let p = demo();
    assert_eq!(p.name, "搬送コンベヤ制御盤");
    assert_eq!(p.no.as_deref(), Some("DEMO-001"));
    for s in &p.sheets {
        assert_eq!(s.title_block.company, "サンプル電機");
        assert_eq!(s.title_block.drawing_no, "SD-0001");
    }
}

/// The 制御回路 sheet holds BT1, F1, PB1, PB2, the K1 coil, the K1 contact, L1, M1 and the terminal block X1, with their values.
/// 「制御回路」シートには、BT1、F1、PB1、PB2、K1のコイルと接点、L1、M1、端子台X1が、指定の値で配置されています。
#[test]
fn the_control_sheet_has_the_listed_devices() {
    let p = demo();
    let s = sheet(&p, "制御回路");
    assert_eq!(
        parts_of(s),
        pairs(&[
            ("BT1", "battery"),
            ("F1", "fuse"),
            ("PB1", "pushbutton_no"),
            ("PB2", "pushbutton_nc"),
            ("K1", "relay_coil"),
            ("K1", "relay_contact_no"),
            ("L1", "lamp"),
            ("M1", "motor_dc"),
            ("X1", "terminal_block_6p"),
        ])
    );
    assert_eq!(symbols(s).len(), 9);
    let by_id = |id: &str| *symbols(s).iter().find(|x| x.symbol_id == id).unwrap();
    assert_eq!(by_id("battery").value, "24 V");
    assert_eq!(by_id("fuse").value, "DEMO-FU-2A");
    assert_eq!(by_id("fuse").attrs.get("rating_a").map(String::as_str), Some("2"));
    assert_eq!(by_id("relay_coil").value, "DEMO-RY-24");
    for x in symbols(s) {
        assert!(!x.attrs.contains_key("current_a"), "{} has current_a", x.reference);
    }
}

/// X1 has one jumper between terminals 1 and 2, only terminals 3 and 4 are wired, and terminals 5 and 6 stay spare.
/// X1には端子1と2の間にジャンパが1本あり、配線があるのは端子3と4だけで、端子5と6は予備です。
#[test]
fn the_terminal_block_has_one_jumper_and_two_wired_terminals() {
    let p = demo();
    let control = sheet(&p, "制御回路");
    let x1 = symbols(control).into_iter().find(|s| s.reference == "X1").unwrap();
    let chart = madake_core::terminal_chart::terminal_chart(control, x1.id).unwrap();
    let wired: Vec<&str> = chart
        .rows
        .iter()
        .filter(|r| !r.internal.is_empty() || !r.external.is_empty())
        .map(|r| r.terminal.as_str())
        .collect();
    assert_eq!(wired, ["3", "4"]);
    assert_eq!(chart.jumpers, [("1".to_string(), "2".to_string())]);
}

/// The control circuit connects the way the demo page describes: the contact of K1 holds PB1, L1 is parallel to the coil, and M1 is fed through terminals 3 and 4.
/// 制御回路の接続は定義どおりで、K1の接点がPB1に並列、L1がコイルに並列、M1は端子3と4を通して電源につながります。
#[test]
fn the_control_circuit_is_wired_as_described() {
    let p = demo();
    let nets: Vec<BTreeSet<String>> = madake_core::xref::extract_netlist_project(&p)
        .nets
        .into_iter()
        .map(|n| {
            n.members
                .iter()
                .filter(|m| m.sheet_no == 1)
                .flat_map(|m| m.net.pins.iter().map(|pin| format!("{}.{}", pin.reference, pin.pin)))
                .collect()
        })
        .collect();
    let has = |pins: &[&str]| nets.iter().any(|n| pins.iter().all(|p| n.contains(*p)));
    assert!(has(&["BT1.1", "F1.1"]), "{nets:?}");
    assert!(has(&["F1.2", "PB2.1", "X1.3", "M1.2"]), "{nets:?}");
    assert!(has(&["PB2.2", "PB1.1", "K1.1"]), "{nets:?}");
    assert!(has(&["PB1.2", "K1.2", "K1.A1", "L1.1"]), "{nets:?}");
    assert!(has(&["K1.A2", "L1.2", "BT1.2", "X1.4", "M1.1"]), "{nets:?}");
}

/// The K1 contact is saved as operated (the conveyor is running), so L1 is energised when the circuit is calculated.
/// K1の接点は運転中の状態(操作あり)で保存されているので、計算するとL1に電流が流れます。
#[test]
fn the_k1_contact_is_saved_as_running() {
    let p = demo();
    let operated: Vec<(&str, &str)> = symbols(sheet(&p, "制御回路"))
        .into_iter()
        .filter(|s| s.attrs.get("sim_state").map(String::as_str) == Some("operated"))
        .map(|s| (s.reference.as_str(), s.symbol_id.as_str()))
        .collect();
    assert_eq!(operated, [("K1", "relay_contact_no")]);
}

/// The net names P24 and N24 are on the control sheet and the cross reference table lists both.
/// 「制御回路」シートにはネットラベルP24とN24があり、クロスリファレンス表に両方が出ます。
#[test]
fn the_demo_has_the_p24_and_n24_nets() {
    let p = demo();
    let labels: BTreeSet<&str> = sheet(&p, "制御回路")
        .entities
        .values()
        .filter_map(|e| match e {
            Entity::NetLabel(l) => Some(l.name.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(labels, BTreeSet::from(["P24", "N24"]));
    let rows = madake_core::xref::xref_table_rows(&p);
    for name in ["P24", "N24"] {
        assert!(rows.iter().any(|r| r[0] == name), "{name}: {rows:?}");
    }
}

/// Every wire of the circuit sheets already has its number starting at 1, so numbering again changes nothing.
/// 回路図の電線には1から始まる線番が振ってあり、もう一度採番しても何も変わりません。
#[test]
fn wire_numbers_start_at_one_and_are_complete() {
    let p = demo();
    let numbers: BTreeSet<u32> = p
        .sheets
        .iter()
        .flat_map(|s| wires(s).into_iter().filter_map(|w| w.net.as_ref()?.parse().ok()))
        .collect();
    assert_eq!(numbers.iter().next(), Some(&1));
    for mode in [madake_core::RenumberMode::Append, madake_core::RenumberMode::Renumber] {
        let mut engine = madake_core::Engine::new(p.clone());
        let patch = engine.execute(Command::RenumberWires { sheet_id: None, mode, start: 1, fixed: Vec::new(), wires: Vec::new() }).unwrap();
        assert!(patch.ops.is_empty(), "{mode:?}: {:?}", patch.ops);
    }
}

/// The 入出力 sheet has PLC1 (8 inputs) with PB3 and PB4 on points 1 and 2, and PLC2 (8 outputs) with L2 on point 1.
/// 「入出力」シートはPLC1(入力8点)の点1にPB3、点2にPB4、PLC2(出力8点)の点1にL2がつながります。
#[test]
fn the_io_sheet_connects_the_listed_points() {
    let p = demo();
    let s = sheet(&p, "入出力");
    assert_eq!(
        parts_of(s),
        pairs(&[
            ("PLC1", "plc_di_8p"),
            ("PLC2", "plc_do_8p"),
            ("PB3", "pushbutton_no"),
            ("PB4", "pushbutton_no"),
            ("L2", "lamp"),
        ])
    );
    let nets = madake_core::netlist::extract_netlist(s, &madake_core::sheet_symbol_defs(s));
    let has = |a: &str, b: &str| {
        nets.iter().any(|n| {
            let pins: Vec<String> = n.pins.iter().map(|p| format!("{}.{}", p.reference, p.pin)).collect();
            pins.iter().any(|p| p == a) && pins.iter().any(|p| p == b)
        })
    };
    assert!(has("PB3.2", "PLC1.1"));
    assert!(has("PB4.2", "PLC1.2"));
    assert!(has("L2.2", "PLC2.1"));
}

/// The panel sheet is a 300 by 200 mm enclosure with one DIN rail, K1 to the left of F1 on the rail, and no balloons yet.
/// 盤のシートは幅300mm・高さ200mmの外形とDINレール1本で、K1がF1の左に乗り、バルーンはまだありません。
#[test]
fn the_panel_sheet_has_k1_and_f1_on_one_rail() {
    let p = demo();
    let s = sheet(&p, "盤レイアウト");
    let outlines: Vec<(f64, f64)> = s
        .entities
        .values()
        .filter_map(|e| match e {
            Entity::PanelOutline(o) => Some((o.w, o.h)),
            _ => None,
        })
        .collect();
    assert_eq!(outlines, [(300.0, 200.0)]);
    assert_eq!(madake_core::panel::rails(s).count(), 1);
    let mut fps: Vec<&Footprint> = madake_core::panel::footprints(s).collect();
    fps.sort_by(|a, b| a.at.x.total_cmp(&b.at.x));
    let refs: Vec<&str> = fps.iter().map(|f| f.reference.as_str()).collect();
    assert_eq!(refs, ["K1", "F1"]);
    assert!(fps.iter().all(|f| f.item_no.is_none()));
    let found: Vec<_> = madake_core::panel::panel_diagnostics(&p)
        .into_iter()
        .filter(|d| d.severity != madake_core::verify::Severity::Info)
        .collect();
    assert!(found.is_empty(), "{found:?}");
}

/// The device F1 carries one FreeCAD link with a placement, and exactly one wire has a length measured in FreeCAD.
/// デバイスF1には配置の情報を持つFreeCADとのリンクが1件あり、FreeCADで計測した長さを持つ電線は1本です。
#[test]
fn the_demo_has_one_freecad_link_and_one_measured_length() {
    let p = demo();
    assert_eq!(p.mech_links.len(), 1);
    let f1 = symbols(sheet(&p, "制御回路")).into_iter().find(|s| s.reference == "F1").unwrap();
    assert_eq!(Some(p.mech_links[0].entity_id), f1.device);
    assert!(p.mech_links[0].placement.is_some());
    let measured: Vec<f64> = p
        .sheets
        .iter()
        .flat_map(wires)
        .filter(|w| w.length_source == LengthSource::Freecad)
        .filter_map(|w| w.length_m)
        .collect();
    assert_eq!(measured, [1.2]);
}

/// The three calculation cases 通常運転, PB2を開く and P24地絡 are saved, the last one as a short on a P24 wire.
/// 計算ケース「通常運転」「PB2を開く」「P24地絡」が保存されていて、P24地絡はP24の電線の短絡です。
#[test]
fn the_demo_saves_three_calculation_cases() {
    let p = demo();
    let names: Vec<&str> = p.sim_cases.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["通常運転", "PB2を開く", "P24地絡"]);
    assert!(p.sim_cases[0].open_switches.is_empty() && p.sim_cases[0].faults.is_empty());
    assert_eq!(p.sim_cases[1].open_switches, ["PB2"]);
    let s = sheet(&p, "制御回路");
    let nets = madake_core::netlist::extract_netlist(s, &madake_core::sheet_symbol_defs(s));
    let p24 = nets.iter().find(|n| n.name == "P24").unwrap();
    match p.sim_cases[2].faults.as_slice() {
        [SimFault::Short { target: FaultTarget::Wire { wire_id } }] => assert!(p24.wire_ids.contains(wire_id)),
        other => panic!("{other:?}"),
    }
}

/// Verifying the demo project reports no errors.
/// デモプロジェクトを検証すると、エラーは0件です。
#[test]
fn verifying_the_demo_reports_no_errors() {
    let errors: Vec<_> = madake_core::verify::verify_project(&demo())
        .into_iter()
        .filter(|d| d.severity == madake_core::verify::Severity::Error)
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
}

/// Running the seed writes all nine files of the demo page, and the two projects load again with the same content.
/// シードを実行すると、デモのページの9個のファイルができ、2つのプロジェクトは同じ内容で読み直せます。
#[test]
fn the_seed_writes_every_file_and_the_projects_load_again() {
    let dir = Dir::new("files");
    let written = seed::write_files(dir.path()).unwrap();
    let names: BTreeSet<String> =
        written.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
    assert_eq!(
        names,
        BTreeSet::from(
            [
                "demo-conveyor.mdkproj",
                "demo-empty.mdkproj",
                "demo-import.kicad_sch",
                "demo-import.dxf",
                "demo-import-nolayer.dxf",
                "demo-plc-io.csv",
                "demo-draft.json",
                "demo-commands.json",
                "demo-wire-parts.json",
            ]
            .map(String::from)
        )
    );
    let loaded = madake_core::io::load_project(&dir.path().join("demo-conveyor.mdkproj")).unwrap();
    assert_eq!(serde_json::to_value(&loaded).unwrap(), serde_json::to_value(demo()).unwrap());
    let empty = madake_core::io::load_project(&dir.path().join("demo-empty.mdkproj")).unwrap();
    assert_eq!(empty.sheets.len(), 1);
    assert_eq!(empty.sheets[0].kind, SheetKind::Schematic);
    assert!(empty.sheets[0].entities.is_empty());
}

/// Running the seed twice gives byte-identical files.
/// シードを2回実行しても、ファイルの内容は1バイトも変わりません。
#[test]
fn the_seed_is_deterministic() {
    let (a, b) = (Dir::new("a"), Dir::new("b"));
    let first = seed::write_files(a.path()).unwrap();
    seed::write_files(b.path()).unwrap();
    for path in first {
        let name = path.file_name().unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), std::fs::read(b.path().join(name)).unwrap(), "{name:?}");
    }
}

/// demo-commands.json adds the DC source BT2 to the 制御回路 sheet of the demo project.
/// demo-commands.jsonを実行すると、デモプロジェクトの「制御回路」シートに直流電源BT2が1つ追加されます。
#[test]
fn the_command_file_adds_bt2_to_the_control_sheet() {
    let dir = Dir::new("commands");
    seed::write_files(dir.path()).unwrap();
    let text = std::fs::read_to_string(dir.path().join("demo-commands.json")).unwrap();
    let commands: Vec<Command> = serde_json::from_str(&text).unwrap();
    let mut engine = madake_core::Engine::new(demo());
    for c in commands {
        engine.execute(c).unwrap();
    }
    let s = sheet(engine.project(), "制御回路");
    assert!(symbols(s).iter().any(|x| x.reference == "BT2" && x.symbol_id == "battery"));
}

/// The wire part file registers SAMPLE0001 as the red 0.75 sq wire.
/// 電線品番のファイルを実行すると、赤の0.75sqの品番としてSAMPLE0001が登録されます。
#[test]
fn the_wire_part_file_registers_the_sample_wire() {
    let dir = Dir::new("wire-parts");
    seed::write_files(dir.path()).unwrap();
    let text = std::fs::read_to_string(dir.path().join("demo-wire-parts.json")).unwrap();
    let commands: Vec<Command> = serde_json::from_str(&text).unwrap();
    let mut engine = madake_core::Engine::new(demo());
    for c in commands {
        engine.execute(c).unwrap();
    }
    let project = engine.project();
    let red = wires(sheet(project, "制御回路")).into_iter().find(|w| w.color == "red" && w.sq == 0.75).unwrap();
    assert_eq!(madake_core::wire_part_number(project, red).as_deref(), Some("SAMPLE0001"));
}

/// The PLC CSV file is read as the two assignments X0 手動送り and X1 リセット with the comment 盤面.
/// PLCのCSVは、X0「手動送り」と、X1「リセット」コメント「盤面」の2件として読み込めます。
#[test]
fn the_plc_csv_reads_as_two_assignments() {
    let dir = Dir::new("csv");
    seed::write_files(dir.path()).unwrap();
    let text = std::fs::read_to_string(dir.path().join("demo-plc-io.csv")).unwrap();
    let rows = madake_core::plc::parse_assignments_csv(&text, "PLC1").unwrap();
    let got: Vec<(&str, &str, &str)> =
        rows.iter().map(|r| (r.address.as_str(), r.signal_name.as_str(), r.comment.as_str())).collect();
    assert_eq!(got, [("X0", "手動送り", ""), ("X1", "リセット", "盤面")]);
}

/// The KiCad file imports as the two resistors R1 and R2 joined by wiring.
/// KiCadのファイルを読み込むと、配線でつながった抵抗器R1とR2の2個になります。
#[test]
fn the_kicad_file_imports_two_joined_resistors() {
    let dir = Dir::new("kicad");
    seed::write_files(dir.path()).unwrap();
    let text = std::fs::read_to_string(dir.path().join("demo-import.kicad_sch")).unwrap();
    let (p, _) = madake_core::kicad::import_kicad_sch(&text, "demo-import").unwrap();
    let s = &p.sheets[0];
    assert_eq!(parts_of(s), pairs(&[("R1", "resistor"), ("R2", "resistor")]));
    let nets = madake_core::netlist::extract_netlist(s, &madake_core::sheet_symbol_defs(s));
    assert!(nets.iter().any(|n| {
        let refs: BTreeSet<&str> = n.pins.iter().map(|p| p.reference.as_str()).collect();
        refs == BTreeSet::from(["R1", "R2"])
    }));
}

/// demo-import.dxf gives wires from the WIRES layer and keeps its Japanese text.
/// demo-import.dxfを読み込むと、WIRESレイヤーの線が配線になり、日本語の文字も残ります。
#[test]
fn the_dxf_file_imports_wires_and_text() {
    let dir = Dir::new("dxf");
    seed::write_files(dir.path()).unwrap();
    let text = std::fs::read_to_string(dir.path().join("demo-import.dxf")).unwrap();
    let (p, _) = madake_core::dxf::import_dxf(&text, "demo-import", &Default::default()).unwrap();
    assert_eq!(wires(&p.sheets[0]).len(), 2);
    assert!(p.sheets[0].entities.values().any(|e| matches!(e, Entity::Text(t) if t.text == "搬送コンベヤ")));
}

/// demo-import-nolayer.dxf has no WIRE layer, so all lines of LINES and OUTLINE become wires, and LINES alone can be chosen.
/// demo-import-nolayer.dxfはWIREを含むレイヤーがないので全ての線分が配線になり、LINESだけを選ぶこともできます。
#[test]
fn the_dxf_without_a_wire_layer_imports_every_line() {
    let dir = Dir::new("nolayer");
    seed::write_files(dir.path()).unwrap();
    let text = std::fs::read_to_string(dir.path().join("demo-import-nolayer.dxf")).unwrap();
    let (all, _) = madake_core::dxf::import_dxf(&text, "x", &Default::default()).unwrap();
    assert_eq!(wires(&all.sheets[0]).len(), 6);
    let options = madake_core::dxf::DxfImportOptions { wire_layers: vec!["LINES".into()] };
    let (lines, _) = madake_core::dxf::import_dxf(&text, "x", &options).unwrap();
    assert_eq!(wires(&lines.sheets[0]).len(), 2);
}

/// The draft request of the how-to page drafts a sheet into the empty project, and checking that one sheet against the demo reports missing pins.
/// 説明書の下書きの依頼は空のプロジェクトにシートを作成でき、その1枚だけを元の図と比べると足りないピンが出ます。
#[test]
fn the_draft_request_drafts_into_the_empty_project() {
    let dir = Dir::new("draft");
    seed::write_files(dir.path()).unwrap();
    let text = std::fs::read_to_string(dir.path().join("demo-draft.json")).unwrap();
    let mut value: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(value["source_path"], "demo-conveyor.mdkproj");
    value.as_object_mut().unwrap().remove("source_path");
    let request = serde_json::from_value::<madake_core::draft::DraftRequest>(value).unwrap();
    let source = demo();
    let mut open = madake_core::io::load_project(&dir.path().join("demo-empty.mdkproj")).unwrap();
    let plan = madake_core::draft::plan_function_sheet(&source, &open, &request).unwrap();
    assert_eq!(plan.sheet.name, "電源まわり");
    open.sheets.push(plan.sheet);
    let check = madake_core::draft_check::check_function_sheets(&source, &open, &[]);
    assert!(!check.ok && !check.missing_pins.is_empty());
}

/// Comparing the demo project with its own file reports that the connections match.
/// デモプロジェクトをそのファイル自身と比べると、つながりは一致します。
#[test]
fn the_demo_matches_itself_in_the_draft_check() {
    let check = madake_core::draft_check::check_function_sheets(&demo(), &demo(), &[]);
    assert!(check.ok, "{:?} {:?} {:?}", check.missing_pins, check.split, check.merged);
}

/// The app data option registers the three DEMO parts, and searching DEMO finds only those three.
/// アプリのデータを登録するとデモの部品3件が部品DBに入り、「DEMO」の検索で見つかるのはその3件だけです。
#[test]
fn app_data_registers_the_three_demo_parts() {
    let dir = Dir::new("parts");
    let db = dir.path().join("parts.sqlite");
    seed::write_app_data(&db, &dir.path().join("macros")).unwrap();
    let found = PartsDb::open(&db).unwrap().search_parts("DEMO", None).unwrap();
    let got: BTreeSet<(&str, &str, &str, &str)> = found
        .iter()
        .map(|p| (p.part_no.as_str(), p.maker.as_str(), p.category.as_str(), p.symbol_id.as_str()))
        .collect();
    assert_eq!(
        got,
        BTreeSet::from([
            ("DEMO-RY-24", "サンプル電機", "relay", "relay_coil"),
            ("DEMO-FU-2A", "サンプル電機", "protection", "fuse"),
            ("DEMO-TB-6P", "サンプル電機", "connector", "terminal_block_6p"),
        ])
    );
}

/// The app data option saves the macro 自己保持回路 in the category デモ, and inserting it into the demo gives K2, PB5 and PB6.
/// アプリのデータを登録するとマクロ「自己保持回路」がカテゴリ「デモ」で保存され、挿入するとK2、PB5、PB6になります。
#[test]
fn app_data_saves_the_self_holding_macro() {
    let dir = Dir::new("macro");
    let macros = dir.path().join("macros");
    seed::write_app_data(&dir.path().join("parts.sqlite"), &macros).unwrap();
    let list = madake_core::macros::list_from(Some(&macros));
    assert!(list.issues.is_empty(), "{:?}", list.issues);
    let m = list.macros.iter().find(|m| m.name == "自己保持回路").unwrap();
    assert_eq!(m.category, "デモ");
    let project = demo();
    let target = sheet(&project, "制御回路").id;
    let before = symbols(sheet(&project, "制御回路")).len();
    let mut engine = madake_core::Engine::new(project);
    madake_core::macros::insert_macro(
        &mut engine,
        m,
        None,
        None,
        target,
        madake_core::Point::new(300.0, 230.0),
        0,
        Default::default(),
    )
    .unwrap();
    let s = sheet(engine.project(), "制御回路");
    assert_eq!(symbols(s).len(), before + 4);
    let refs: BTreeSet<&str> = symbols(s).iter().map(|x| x.reference.as_str()).collect();
    for r in ["K2", "PB5", "PB6"] {
        assert!(refs.contains(r), "{r}: {refs:?}");
    }
}

/// Registering the app data never overwrites a part or macro that someone changed, reports it, and leaves the rest registered.
/// 利用者が変更した部品やマクロは上書きせず、その旨を知らせて、残りは登録します。
#[test]
fn app_data_never_overwrites_a_different_entry() {
    let dir = Dir::new("keep");
    let (db, macros) = (dir.path().join("parts.sqlite"), dir.path().join("macros"));
    assert!(seed::write_app_data(&db, &macros).unwrap().is_empty());
    assert!(seed::write_app_data(&db, &macros).unwrap().is_empty(), "a second run changes nothing");

    let parts = PartsDb::open(&db).unwrap();
    let mut mine = parts.get_part("DEMO-FU-2A").unwrap().unwrap();
    mine.model_3d = "/tmp/my.step".into();
    parts.upsert_part(&mine).unwrap();
    let file = std::fs::read_dir(&macros).unwrap().next().unwrap().unwrap().path();
    let changed = std::fs::read_to_string(&file).unwrap().replace("デモ", "別の分類");
    std::fs::write(&file, &changed).unwrap();

    let skipped = seed::write_app_data(&db, &macros).unwrap();
    assert_eq!(skipped.len(), 2, "{skipped:?}");
    assert_eq!(parts.get_part("DEMO-FU-2A").unwrap().unwrap().model_3d, "/tmp/my.step");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), changed);
}

//! 「参照記号だけ」の形式で、+MP1と+MP2に同じ参照記号のデバイスがある図面の、すべての出力の名前。

use std::sync::Arc;

use axum::body::Body;
use axum::http::Request;
use axum::Router;
use http_body_util::BodyExt;
use madake_core::command::EditOrigin;
use madake_core::device::DeviceTag;
use madake_core::model::{Entity, Footprint, Orientation, PaperSize, PlcAssignment, SheetId, SheetKind, Wire};
use madake_core::pin_wiring::{plan_connection, sheet_part_pins};
use madake_core::report_sheet::{ReportFormat, ReportKind};
use madake_core::symbol::sheet_symbol_defs;
use madake_core::{Command, Engine, Project};
use madake_mcp::{SharedDoc, SharedParts};
use serde_json::{json, Value};
use tower::ServiceExt;
use uuid::Uuid;

/// 2つの盤で同じ参照記号を使う部品。
const PRODUCTS: [&str; 4] = ["K1", "TB1", "PLC1", "F1"];

fn setup(tagged: bool) -> (SharedDoc, SharedParts, Router) {
    crate::isolate_user_folders();
    let mut engine = Engine::new(Project::new("盤2面"));
    let first = engine.project().sheets[0].id;
    let second = {
        let command = Command::AddSheet {
            id: None,
            name: "2".into(),
            size: PaperSize::A3,
            orientation: Orientation::Landscape,
            kind: SheetKind::Schematic,
        };
        engine.execute(command).unwrap();
        engine.project().sheets[1].id
    };
    // 2面目は別の参照記号で描いてから、機能と位置を入力して同じ参照記号にする
    draw(&mut engine, first, "");
    draw(&mut engine, second, "9");
    if tagged {
        for (location, suffix) in [("MP1", ""), ("MP2", "9")] {
            for product in PRODUCTS {
                let named = format!("{product}{suffix}");
                let id = engine.project().devices.values().find(|d| d.tag.product == named && d.tag.location.is_empty());
                let id = id.unwrap_or_else(|| panic!("{named}")).id;
                let tag = DeviceTag { function: String::new(), location: location.into(), product: product.into() };
                let command =
                    Command::UpdateDevice { id, tag: Some(tag), parts: None, description: None, attrs: None, tag_fixed: None };
                engine.execute(command).unwrap();
            }
        }
    }
    let doc = SharedDoc::new(engine);
    let parts = madake_mcp::open_parts(&std::env::temp_dir().join(format!("madake-split-{}.sqlite", Uuid::new_v4()))).unwrap();
    let router = madake_mcp::link_api::router(doc.clone(), madake_mcp::agent::manager(&doc, 9310), Arc::clone(&parts));
    (doc, parts, router)
}

/// F1 - K1 - TB1 とPLC1を1枚に描き、盤シートにK1を置き、PLC1に1点割り付ける。
fn draw(engine: &mut Engine, sheet_id: SheetId, suffix: &str) {
    let parts = [("F1", "breaker_1p", 40.0), ("K1", "relay_coil", 90.0), ("TB1", "terminal_block_4p", 140.0), ("PLC1", "plc_di_8p", 220.0)];
    let mut ids = Vec::new();
    for (product, symbol_id, x) in parts {
        let id = Uuid::new_v4();
        let entity = serde_json::from_value(json!({"kind": "symbol", "id": id, "symbol_id": symbol_id,
            "at": {"x": x, "y": 100.0}, "reference": format!("{product}{suffix}"), "value": "DEMO"}))
        .unwrap();
        engine.execute(Command::AddEntity { sheet_id, entity }).unwrap();
        ids.push(id);
    }
    for (from, to) in [((0, 1), (1, 0)), ((1, 1), (2, 0)), ((2, 1), (3, 0))] {
        let sheet = engine.project().sheet(sheet_id).unwrap();
        // 端子台の左右は同じ番号なので、何番目かで指定する
        let pin = |(part, n): (usize, usize)| {
            let pins = sheet_part_pins(sheet, ids[part]).unwrap().pins;
            let nth = if part == 2 { format!("#{}", n + 1) } else { String::new() };
            format!("{}.{}{nth}", ids[part], pins[n].number)
        };
        let (from, to) = (pin(from), pin(to));
        let via = [];
        let points = plan_connection(&engine.project().devices, sheet, &sheet_symbol_defs(sheet), &from, &to, &via);
        let points = points.unwrap_or_else(|e| panic!("{from} {to}: {e}"));
        let wire: Wire = serde_json::from_value(json!({"id": Uuid::new_v4(), "points": points, "color": "red", "sq": 1.25})).unwrap();
        engine.execute(Command::AddEntity { sheet_id, entity: Entity::Wire(wire) }).unwrap();
    }
    let mut assignments = engine.project().plc_assignments.clone();
    assignments.push(PlcAssignment {
        id: Uuid::new_v4(),
        module_ref: format!("PLC1{suffix}"),
        address: "X0".into(),
        signal_name: "start".into(),
        comment: String::new(),
        device: None,
    });
    engine.execute(Command::SetPlcAssignments { assignments }).unwrap();
    let name = format!("panel{suffix}");
    let add = Command::AddSheet { id: None, name, size: PaperSize::A3, orientation: Orientation::Landscape, kind: SheetKind::Panel };
    engine.execute(add).unwrap();
    let panel = engine.project().sheets.last().unwrap().id;
    let footprint: Footprint = serde_json::from_value(json!({"id": Uuid::new_v4(), "at": {"x": 100.0, "y": 100.0},
        "w": 20.0, "h": 40.0, "reference": format!("K1{suffix}"), "part_no": "DEMO"}))
    .unwrap();
    engine.execute(Command::AddEntity { sheet_id: panel, entity: Entity::Footprint(footprint) }).unwrap();
}

/// 位置の付いていない参照記号のある所。
fn bare(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for product in PRODUCTS {
        for (at, _) in text.match_indices(product) {
            let before = &text[..at];
            let part_of_word = before.chars().next_back().is_some_and(|c| c.is_ascii_alphanumeric());
            if !part_of_word && !before.ends_with("+MP1-") && !before.ends_with("+MP2-") {
                let from = before.char_indices().rev().nth(30).map_or(0, |(i, _)| i);
                found.push(format!("{}<{product}>", &text[from..at]));
            }
        }
    }
    found
}

fn check(name: &str, text: &str, products: &[&str]) {
    assert_eq!(bare(text), Vec::<String>::new(), "{name}");
    for product in products {
        for location in ["MP1", "MP2"] {
            assert!(text.contains(&format!("+{location}-{product}")), "{name}: +{location}-{product} がない\n{text}");
        }
    }
}

async fn get(router: &Router, uri: &str) -> Value {
    let request = Request::builder().uri(uri).body(Body::empty()).unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    assert!(response.status().is_success(), "{uri}");
    serde_json::from_slice(&response.into_body().collect().await.unwrap().to_bytes()).unwrap()
}

const REPORTS: [(ReportKind, &[&str]); 12] = [
    (ReportKind::WireList, &["K1", "F1", "TB1", "PLC1"]),
    (ReportKind::TerminalChart, &["TB1"]),
    (ReportKind::Bom, &["K1", "F1", "TB1", "PLC1"]),
    (ReportKind::Xref, &[]),
    (ReportKind::PlcIo, &["PLC1", "TB1"]),
    (ReportKind::PanelPlacement, &["K1"]),
    (ReportKind::CableList, &[]),
    (ReportKind::PanelWiring, &["K1", "F1", "TB1"]),
    (ReportKind::LoadTable, &["K1"]),
    (ReportKind::ProtectionTable, &["F1"]),
    (ReportKind::MarkTubes, &["K1", "F1", "TB1", "PLC1"]),
    (ReportKind::WireCut, &["K1", "F1", "TB1", "PLC1"]),
];

/// Every report names two parts with the same reference by their location, even when the drawing shows the reference alone.
/// 図面に参照記号だけを表示する設定でも、すべての帳票は、参照記号が同じ2つの部品を位置を付けて区別する。
#[test]
fn every_report_tells_two_parts_with_the_same_reference_apart() {
    let (doc, parts, _) = setup(true);
    for (kind, products) in REPORTS {
        let (bytes, _) = doc.report_bytes(&parts, kind, ReportFormat::Csv, None, Default::default()).unwrap_or_else(|e| panic!("{kind:?}: {e}"));
        check(&format!("{kind:?}"), &String::from_utf8(bytes).unwrap(), products);
    }
    check("wire list", std::str::from_utf8(&doc.wire_list_file(Default::default()).unwrap()).unwrap(), &["K1", "F1", "TB1", "PLC1"]);
    check("bom", std::str::from_utf8(&doc.bom_file(&parts, Default::default())).unwrap(), &["K1"]);
}

/// The netlist, lists, search and checks that the app, command line and other programs read name each part by its location as well.
/// アプリ、コマンド、ほかのプログラムが読むネットリスト、一覧、検索、検証も、部品を位置を付けて区別する。
#[tokio::test]
async fn every_answer_for_other_programs_tells_the_parts_apart() {
    let (doc, _, router) = setup(true);
    let sheets: Vec<SheetId> = doc.snapshot().project.sheets.iter().map(|s| s.id).collect();
    let mut nets = String::new();
    for sheet in &sheets[..2] {
        nets += &get(&router, &format!("/api/v1/netlist?sheet_id={sheet}")).await.to_string();
    }
    check("netlist", &nets, &["K1", "F1", "TB1", "PLC1"]);
    for (uri, products) in [
        ("/api/v1/connections", &["K1", "F1", "TB1", "PLC1"][..]),
        ("/api/v1/potentials", &[]),
        ("/api/v1/potentials/list", &[]),
        ("/api/v1/devices", &["K1", "F1", "TB1", "PLC1"]),
        ("/api/v1/search?q=K1", &["K1"]),
        ("/api/v1/terminals", &["TB1"]),
        ("/api/v1/plc/modules", &["PLC1"]),
        ("/api/v1/plc/assignments", &["PLC1", "TB1"]),
        ("/api/v1/panel/unplaced", &["F1", "TB1"]),
        ("/api/v1/verify", &[]),
    ] {
        check(uri, &get(&router, uri).await.to_string(), products);
    }
}

/// Exported drawings (SVG, DXF and KiCad) carry the location too, so the parts stay apart on paper and in other programs.
/// 書き出した図面 (SVG、DXF、KiCad) にも位置が付き、紙の図面やほかのソフトでも部品を区別できる。
#[test]
fn exported_drawings_tell_the_parts_apart() {
    let (doc, _, _) = setup(true);
    let sheets: Vec<SheetId> = doc.snapshot().project.sheets.iter().map(|s| s.id).collect();
    let all = |run: &dyn Fn(SheetId) -> String| sheets[..2].iter().map(|id| run(*id)).collect::<String>();
    check("svg", &all(&|id| doc.sheet_svg(Some(id), Default::default()).unwrap()), &["K1", "F1", "TB1", "PLC1"]);
    check("dxf", &all(&|id| doc.sheet_dxf(Some(id), Default::default()).unwrap().0), &["K1", "F1", "TB1", "PLC1"]);
    check("kicad", &all(&|id| doc.sheet_kicad(Some(id), madake_core::Lang::Ja).unwrap().0), &["K1", "F1", "TB1", "PLC1"]);
}

/// The drawing itself keeps the reference alone, and a drawing without function and location is exported exactly as it is stored.
/// 図面そのものの参照記号は変わらず、機能と位置を使わない図面の出力は、図面の参照記号のままになる。
#[test]
fn the_stored_drawing_and_drawings_without_locations_stay_as_they_are() {
    let (doc, ..) = setup(true);
    let snapshot = doc.snapshot();
    let mut stored = Vec::new();
    for entity in snapshot.project.sheets.iter().flat_map(|s| s.entities.values()) {
        if let Entity::Symbol(s) = entity {
            stored.push(s.reference.clone());
        }
    }
    stored.sort();
    assert_eq!(stored, ["F1", "F1", "K1", "K1", "PLC1", "PLC1", "TB1", "TB1"]);

    let (doc, parts, _) = setup(false);
    let snapshot = doc.snapshot();
    assert!(Arc::ptr_eq(&snapshot.view(), &snapshot.project), "写しを作らない");
    let (csv, _) = doc.report_bytes(&parts, ReportKind::WireList, ReportFormat::Csv, None, Default::default()).unwrap();
    assert_eq!(String::from_utf8(csv).unwrap(), {
        let csv = madake_core::reports::wire_list_csv(&snapshot.project);
        String::from_utf8(madake_core::reports::csv_file_bytes(&csv)).unwrap()
    });
}

/// Importing an exported pair of panels back keeps the two relays apart.
/// 書き出したDXFとKiCadを読み込み直しても、2つの盤のリレーは別の部品のままになる。
#[test]
fn a_round_trip_keeps_the_parts_apart() {
    let (doc, ..) = setup(true);
    let sheets: Vec<SheetId> = doc.snapshot().project.sheets.iter().map(|s| s.id).collect();
    let mut back = Engine::new(Project::new("back"));
    let sheet_id = back.project().sheets[0].id;
    for id in &sheets[..2] {
        let (text, _) = doc.sheet_kicad(Some(*id), madake_core::Lang::Ja).unwrap();
        let (project, _) = madake_core::kicad::import_kicad_sch(&text, "x").unwrap();
        let entities = project.sheets.into_iter().flat_map(|s| s.entities.into_values());
        let commands = entities.map(|entity| Command::AddEntity { sheet_id, entity }).collect();
        back.execute_batch(commands, EditOrigin::User).unwrap();
    }
    let relays: Vec<_> = back.project().devices.values().filter(|d| d.tag.product.ends_with("K1")).collect();
    assert_eq!(relays.len(), 2, "{relays:?}");
}

/// A tool that places or wires parts answers with the full name and takes it back, and refuses the reference that fits two parts.
/// 部品を置くツールとピンを調べるツールは位置を付けた名前を返し、その名前で配線できる。2つの部品に当たる参照記号は断る。
#[tokio::test]
async fn tools_take_the_names_they_print() {
    use madake_agent::tools::ToolBridge;
    let (doc, parts, _) = setup(true);
    let bridge = madake_mcp::tool_bridge::McpToolBridge::new(doc.clone(), parts);
    let second = doc.snapshot().project.sheets.iter().find(|s| s.name == "2").unwrap().id;
    let call = |name: &'static str, input: Value| bridge.call(name, input);
    let pins = call("get_pins", json!({"sheet_id": second, "reference": "+MP2-K1"})).await;
    assert!(!pins.is_error && pins.content.contains("+MP2-K1"), "{}", pins.content);
    let bare = call("connect_pins", json!({"sheet_id": second, "from": "K1.A1", "to": "+MP2-PLC1.2"})).await;
    assert!(bare.is_error, "{}", bare.content);
    let wired = call("connect_pins", json!({"sheet_id": second, "from": "+MP2-TB1.4#2", "to": "+MP2-PLC1.4"})).await;
    assert!(!wired.is_error, "{}", wired.content);
}

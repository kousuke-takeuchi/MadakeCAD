//! 接点の端子番号を付けた図面の、KiCad・DXFへの書き出しと読み込み。

use madake_base::model::{Entity, Project};
use madake_base::{Command, Engine};
use madake_interop::{dxf, kicad};
use serde_json::json;
use uuid::Uuid;

const PART: &str = r#"[{"kind":"coil","terminals":["A1","A2"]},{"kind":"contact_no","terminals":["1/L1","2/T1"]},
    {"kind":"contact_no","terminals":["1-L1","2-T1"]}]"#;

/// リレーK1と接点3個。先に描いた右の接点から番号が付くので、番号は左から順ではない。
fn relay(attrs: serde_json::Value) -> Project {
    let mut engine = Engine::new(Project::new("t"));
    let sheet_id = engine.project().sheets[0].id;
    let drawn = [
        (1u128, "relay_coil", 40.0),
        (2, "relay_contact_no", 160.0),
        (3, "relay_contact_no", 120.0),
        (4, "relay_contact_nc", 80.0),
    ];
    for (n, symbol_id, x) in drawn {
        let attrs = if n == 1 { attrs.clone() } else { json!({}) };
        let entity = serde_json::from_value(json!({"kind": "symbol", "id": Uuid::from_u128(n), "symbol_id": symbol_id,
            "at": {"x": x, "y": 50.0}, "reference": "K1", "value": "", "attrs": attrs}))
        .unwrap();
        engine.execute(Command::AddEntity { sheet_id, entity }).unwrap();
    }
    engine.project().clone()
}

/// 左から順の (シンボル, 端子番号)。
fn printed(project: &Project) -> Vec<(String, String)> {
    let mut found: Vec<(f64, String, String)> = project.sheets[0]
        .entities
        .values()
        .filter_map(|e| match e {
            Entity::Symbol(s) => {
                let labels = madake_base::device_function::pin_labels(&project.devices, s);
                let text = labels.map_or("-".into(), |l| l.into_iter().map(|p| p.1).collect::<Vec<_>>().join(","));
                Some((s.at.x, s.symbol_id.clone(), text))
            }
            _ => None,
        })
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().map(|(_, id, text)| (id, text)).collect()
}

fn defs(project: &Project) -> Vec<madake_base::symbol::SymbolDef> {
    madake_base::symbol::sheet_symbol_defs(&project.sheets[0])
}

fn to_kicad(project: &Project) -> String {
    kicad::export_project_kicad_sch(project, project.sheets[0].id, &defs(project)).unwrap().0
}

fn opened(project: Project) -> Project {
    Engine::new(project).project().clone()
}

/// A drawing exported to KiCad and read back prints the same terminal at every contact.
/// KiCadへ書き出して読み込み直しても、どの接点の端子番号も同じです。
#[test]
fn a_kicad_round_trip_keeps_the_terminals() {
    for attrs in [json!({"contact_config": "2NO+1NC"}), json!({"function_template": PART})] {
        let project = relay(attrs);
        let (read, report) = kicad::import_kicad_sch(&to_kicad(&project), "p").unwrap();
        assert!(report.skipped.is_empty(), "{report:?}");
        assert_eq!(printed(&opened(read)), printed(&project));
    }
}

/// A drawing exported to DXF and read back prints the same terminal at every contact.
/// DXFへ書き出して読み込み直しても、どの接点の端子番号も同じです。
#[test]
fn a_dxf_round_trip_keeps_the_terminals() {
    for attrs in [json!({"contact_config": "2NO+1NC"}), json!({"function_template": PART})] {
        let project = relay(attrs);
        let text = dxf::project_sheet_to_dxf(&project, project.sheets[0].id, &defs(&project)).unwrap().0;
        let read = dxf::import_dxf(&text, "p", &Default::default()).unwrap().0;
        assert_eq!(printed(&opened(read)), printed(&project));
    }
}

/// Terminals that differ only in a sign get their own KiCad symbol, so each contact keeps its own pin numbers.
/// 記号だけが違う端子番号でも、KiCadのシンボルは別になり、接点ごとのピン番号が混ざりません。
#[test]
fn similar_terminals_do_not_share_a_kicad_symbol() {
    let text = to_kicad(&relay(json!({"function_template": PART})));
    let library = &text[text.find("(lib_symbols").unwrap()..];
    for number in ["1/L1", "2/T1", "1-L1", "2-T1"] {
        assert_eq!(library.matches(&format!("(number \"{number}\"")).count(), 1, "{number}");
    }
}

/// A symbol whose terminals equal its own pin numbers is written as the plain symbol, and the file is the same every time.
/// 端子番号がシンボルのピン番号と同じなら、元のシンボルのまま書き出します。何度書き出しても同じ内容です。
#[test]
fn a_coil_with_plain_terminals_keeps_its_kicad_symbol() {
    let project = relay(json!({"contact_config": "2NO+1NC"}));
    let text = to_kicad(&project);
    assert!(text.contains("(lib_id \"MadakeCAD:relay_coil\")"));
    assert_eq!(text, to_kicad(&project));
}

/// タイマ (限時接点と遅延のない接点) と、画面47のほかの記号を置いた図面。
fn tutorial_symbols() -> Project {
    let mut engine = Engine::new(Project::new("t"));
    let sheet_id = engine.project().sheets[0].id;
    let drawn = [
        ("timer_on_coil", "K1"),
        ("timer_on_contact_no", "K1"),
        ("relay_contact_no", "K1"),
        ("timer_on_contact_co", "K1"),
        ("thermal_overload_3p", "F1"),
        ("thermal_overload_contact_nc", "F1"),
        ("motor_3ph_6t", "M1"),
        ("proximity_npn", "PX1"),
        ("proximity_pnp", "PX2"),
        ("solenoid_valve", "SV1"),
    ];
    for (n, (symbol_id, reference)) in drawn.into_iter().enumerate() {
        let attrs = if n == 0 { json!({"contact_config": "2NO+1CO"}) } else { json!({}) };
        let entity = serde_json::from_value(json!({"kind": "symbol", "id": Uuid::from_u128(n as u128 + 1), "symbol_id": symbol_id,
            "at": {"x": 30.0 + 35.0 * n as f64, "y": 50.0}, "reference": reference, "value": "", "attrs": attrs}))
        .unwrap();
        engine.execute(Command::AddEntity { sheet_id, entity }).unwrap();
    }
    engine.project().clone()
}

/// A timer and the other symbols added for the tutorial circuits come back from KiCad and DXF as the same symbols with the same terminals.
/// タイマと、サンプル回路用に追加した記号は、KiCadとDXFから読み込み直しても、同じ記号と端子番号になります。
#[test]
fn the_tutorial_symbols_survive_a_kicad_and_a_dxf_round_trip() {
    let project = tutorial_symbols();
    let (kicad_read, report) = kicad::import_kicad_sch(&to_kicad(&project), "p").unwrap();
    assert!(report.skipped.is_empty(), "{report:?}");
    assert_eq!(printed(&opened(kicad_read)), printed(&project));
    let text = dxf::project_sheet_to_dxf(&project, project.sheets[0].id, &defs(&project)).unwrap().0;
    let dxf_read = dxf::import_dxf(&text, "p", &Default::default()).unwrap().0;
    assert_eq!(printed(&opened(dxf_read)), printed(&project));
}

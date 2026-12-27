//! 三相交流電源のシンボルの書き出し。

use madake_core::command::{Command, Engine};
use madake_core::model::{Entity, Project};
use madake_core::symbol::sheet_symbol_defs;
use serde_json::json;
use uuid::Uuid;

/// The three-phase source is drawn in SVG, DXF and KiCad with its mark, and KiCad gives the same symbol and terminals back.
/// 三相交流電源は、SVG・DXF・KiCadに「3~」の記号で書き出され、KiCadから読み込むと同じシンボルと端子に戻ります。
#[test]
fn the_three_phase_source_is_exported() {
    let mut engine = Engine::new(Project::new("t"));
    let sheet_id = engine.project().sheets[0].id;
    let symbol = json!({"kind": "symbol", "id": Uuid::from_u128(1), "symbol_id": "ac3_source", "at": {"x": 100.0, "y": 100.0},
        "rotation": 0, "mirror": false, "reference": "G1", "value": "AC200V"});
    let add: Command = serde_json::from_value(json!({"type": "add_entity", "sheet_id": sheet_id, "entity": symbol})).unwrap();
    engine.execute(add).unwrap();
    let sheet = &engine.project().sheets[0];
    let defs = sheet_symbol_defs(sheet);
    let kicad = madake_core::kicad::export_kicad_sch(sheet, &defs).0;
    for text in [madake_core::svg::sheet_to_svg(sheet, &defs, &[]), madake_core::dxf::sheet_to_dxf(sheet, &defs, &[]).0, kicad.clone()] {
        assert!(text.contains("3~") && text.contains("G1"), "{}", &text[..200.min(text.len())]);
    }
    for pin in ["L1", "L2", "L3", "N", "PE"] {
        assert!(kicad.contains(&format!("(number \"{pin}\"")), "{pin}");
    }
    let (back, _) = madake_core::kicad::import_kicad_sch(&kicad, "back").unwrap();
    let found = back.sheets[0].entities.values().any(|e| matches!(e, Entity::Symbol(s) if s.symbol_id == "ac3_source" && s.value == "AC200V"));
    assert!(found, "{:?}", back.sheets[0].entities.values().collect::<Vec<_>>());
}

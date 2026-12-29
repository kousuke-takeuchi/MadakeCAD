//! 見本図面には無い表示をそろえた図面: 改訂欄、電線品番凡例と盤の凡例、入力した線色、端末処理、シールド、
//! 旗の中の行き先のシート名、部品表の未割当の電線。言語別の出力を確認するテストで使う。

use madake_core::{Entity, Project, Sheet};
use serde_json::{json, Value};

fn entity(value: Value) -> Entity {
    serde_json::from_value(value).unwrap()
}

/// `project` に、見本図面には無い表示を足す。idは固定なので、出力は毎回同じになる。
pub fn decorated(project: &Project) -> Project {
    let mut p = project.clone();
    p.termination_rules = vec![serde_json::from_value(json!({ "treatment": { "kind": "ferrule", "strip_mm": 8.0 } })).unwrap()];
    // 標準の線色、日本語で入力した線色、独自の線色
    let colors = ["red", "青", "blue", "特注", "gray", "記号"];
    let mut n = 0;
    for sheet in &mut p.sheets {
        for e in sheet.entities.values_mut() {
            match e {
                Entity::Wire(w) => {
                    w.color = colors[n % colors.len()].into();
                    w.sq = 0.75;
                    w.length_m = Some(1.5);
                    n += 1;
                }
                Entity::Cable(c) => c.shield = Some(serde_json::from_value(json!({ "grounded": true })).unwrap()),
                _ => {}
            }
        }
    }
    let label = |id: u32| {
        entity(json!({ "kind": "net_label", "id": format!("00000000-0000-4000-8000-{id:012}"), "at": { "x": 60.0, "y": 60.0 }, "name": "PUMP", "attrs": { "tag": "right" } }))
    };
    let first = &mut p.sheets[0];
    first.revisions = vec![serde_json::from_value(json!({ "mark": "A", "date": "2026-01-01", "description": "記号", "by": "承認" })).unwrap()];
    first.xref_style = serde_json::from_value(json!("sheet_name")).unwrap();
    for e in [
        entity(json!({ "kind": "wire_legend", "id": "00000000-0000-4000-8000-000000000001", "at": { "x": 20.0, "y": 20.0 } })),
        entity(json!({ "kind": "panel_legend", "id": "00000000-0000-4000-8000-000000000002", "at": { "x": 200.0, "y": 20.0 } })),
        label(10),
    ] {
        first.entities.insert(e.id(), e);
    }
    let (size, orientation) = (first.size, first.orientation);
    for i in 1..=3u32 {
        let mut sheet = Sheet::new(&format!("記号{i}"), size, orientation);
        sheet.id = format!("00000000-0000-4000-9000-{i:012}").parse().unwrap();
        let e = label(10 + i);
        sheet.entities.insert(e.id(), e);
        p.sheets.push(sheet);
    }
    p
}

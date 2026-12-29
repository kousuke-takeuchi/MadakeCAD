//! 大きい図面での読み取りと編集の時間の計測。通常の検査では実行しない。
//!
//! ```bash
//! cd src-tauri && cargo test --release -p madake-mcp --test it derived_cost -- --ignored --nocapture
//! ```

use std::time::Instant;

use madake_core::{Command, Engine, Entity, Project};
use madake_mcp::SharedDoc;
use serde_json::json;
use uuid::Uuid;

fn entity(value: serde_json::Value) -> Entity {
    serde_json::from_value(value).expect("entity json")
}

/// 48シート。1シートに部品100個・配線900本・端子台2台・PLCモジュール1台・注記50個。
fn large_project() -> Project {
    let mut project = Project::new("計測");
    let template = project.sheets[0].clone();
    project.sheets = (0..48)
        .map(|s| {
            let mut sheet = template.clone();
            sheet.id = Uuid::new_v4();
            sheet.name = format!("シート{}", s + 1);
            let mut add = |value| {
                let e = entity(value);
                sheet.entities.insert(e.id(), e);
            };
            let mut symbol = |id: &str, reference: String, x: f64, y: f64| {
                add(json!({ "kind": "symbol", "id": Uuid::new_v4(), "symbol_id": id, "at": {"x": x, "y": y},
                    "rotation": 0, "mirror": false, "reference": reference, "value": "" }));
            };
            for i in 0..100 {
                symbol("resistor", format!("R{s}_{i}"), 20.0 + (i % 20) as f64 * 20.0, 20.0 + (i / 20) as f64 * 40.0);
            }
            for i in 0..2 {
                symbol("terminal_block_20p", format!("TB{s}_{i}"), 100.0 + 100.0 * i as f64, 260.0);
            }
            symbol("plc_di_16p", format!("PLC{s}"), 350.0, 260.0);
            for i in 0..100 {
                let (x, y) = (27.5 + (i % 20) as f64 * 20.0, 20.0 + (i / 20) as f64 * 40.0);
                if i % 20 != 19 {
                    add(json!({ "kind": "wire", "id": Uuid::new_v4(), "color": "red", "sq": 0.75,
                        "points": [{"x": x, "y": y}, {"x": x + 5.0, "y": y}] }));
                }
                for k in 0..8 {
                    let from = y + 2.5 * k as f64;
                    add(json!({ "kind": "wire", "id": Uuid::new_v4(), "color": "red", "sq": 0.75,
                        "points": [{"x": x, "y": from}, {"x": x, "y": from + 2.5}] }));
                }
                if i % 2 == 0 {
                    add(json!({ "kind": "text", "id": Uuid::new_v4(), "at": {"x": x, "y": y - 5.0},
                        "text": format!("注記 {i}"), "height": 2.5, "rotation": 0 }));
                }
            }
            sheet
        })
        .collect();
    project
}

fn timed<T>(what: &str, run: impl FnOnce() -> T) -> T {
    let start = Instant::now();
    let value = run();
    println!("| {what} | {:.1} |", start.elapsed().as_secs_f64() * 1e3);
    value
}

/// Measurement only: the time of each read and of an edit on a drawing of 48 sheets and 43,000 wires.
/// 計測用: 48シート・配線43,000本の図面で、読み取りと編集にかかる時間を表示します。
#[test]
#[ignore = "計測用。--release --ignored --nocapture で実行する"]
fn measure_reads_and_edits_of_a_large_drawing() {
    use madake_core as core;
    crate::isolate_user_folders();
    let doc = SharedDoc::new(Engine::new(large_project()));
    let project = doc.snapshot().project;
    let sheet = &project.sheets[0];
    let block = |p: &str| {
        sheet.entities.values().find(|e| matches!(e, Entity::Symbol(s) if s.reference.starts_with(p))).unwrap().id()
    };
    let wires = project.sheets.iter().flat_map(|s| s.entities.values()).filter(|e| matches!(e, Entity::Wire(_))).count();
    println!("配線 {wires}本\n| 処理 | ms |\n|---|---|");
    timed("get_project (JSON)", || serde_json::to_vec(&*project).unwrap().len());
    timed("search_project", || core::search::search_project(&project, "R1", &[]).len());
    timed("device_tree", || core::search::device_tree(&project).len());
    timed("terminal_block_infos", || core::terminal_chart::terminal_block_infos(&project, None).len());
    timed("terminal_block_infos (1シート)", || core::terminal_chart::terminal_block_infos(&project, Some(sheet.id)).len());
    timed("terminal_chart", || core::terminal_chart::terminal_chart_in_project(&project, block("TB")).is_some());
    timed("plc_modules", || core::plc::plc_modules(&project).len());
    timed("plc_points", || core::plc::plc_points(&project, "PLC0").len());
    timed("tidy_metrics", || core::tidy::tidy_metrics(sheet, &core::sheet_symbol_defs(sheet)));
    timed("unplaced_components", || core::panel::unplaced_components(&project, &Default::default()).len());
    timed("connection_table", || core::connection::connection_table(&project).connections.len());
    timed("project_potentials", || core::potential::project_potentials(&project).nets.len());
    let list = timed("potential_list", || core::potential::potential_list(&project));
    let bytes = timed("potential_list (JSON)", || serde_json::to_vec(&list).unwrap().len());
    println!("| potential_list の行と大きさ | {}行 {bytes}バイト |", list.nets.len());
    timed("全シートの図面 (SVG)", || {
        let svg = |s: &core::Sheet| core::svg::project_sheet_to_svg(&project, s.id, &core::sheet_symbol_defs(s));
        project.sheets.iter().filter_map(svg).map(|p| p.len()).sum::<usize>()
    });
    timed("project clone", || Project::clone(&project));
    timed("verify (1回目)", || doc.verify_report(None).unwrap());
    timed("verify (2回目)", || doc.verify_report(None).unwrap());
    timed("wire_number_labels (1回目)", || doc.wire_number_labels(None).unwrap().len());
    timed("wire_number_labels (2回目)", || doc.wire_number_labels(None).unwrap().len());
    timed("wire_list (1回目)", || doc.wire_list_file(Default::default()).unwrap().len());
    let id = block("R");
    let sheet_id = sheet.id;
    let mv = || Command::MoveEntities { sheet_id, ids: vec![id], dx: 2.5, dy: 0.0 };
    timed("編集 (写しあり、覚えあり)", || doc.execute_user(mv()).unwrap());
    drop(project);
    timed("編集 (写しなし)", || doc.execute_user(mv()).unwrap());
    timed("元に戻す", || doc.undo().unwrap());
    for n in 0..3 {
        timed(&format!("編集+電位の一覧 {n}"), || {
            doc.execute_user(mv()).unwrap();
            let snapshot = doc.snapshot();
            serde_json::to_vec(&doc.compute(&snapshot, core::potential::potential_list)).unwrap().len()
        });
    }
}

/// Measurement only: an edit followed by the wire number refresh of one sheet on a numbered drawing of 48 sheets whose supplies continue over every sheet.
/// 計測用: 電源のラベルが全シートへ続く、番号を付けた48シートの図面で、編集1回と画面の線番の問い合わせにかかる時間を表示します。
#[test]
#[ignore = "計測用。--release --ignored --nocapture で実行する"]
fn measure_wire_numbers_across_sheets() {
    crate::isolate_user_folders();
    let mut project = large_project();
    for sheet in &mut project.sheets {
        for (name, y) in [("P24", 20.0), ("N24", 60.0)] {
            let label = entity(json!({ "kind": "net_label", "id": Uuid::new_v4(), "at": {"x": 27.5, "y": y},
                "name": name, "rotation": 0 }));
            sheet.entities.insert(label.id(), label);
        }
    }
    let doc = SharedDoc::new(Engine::new(project));
    let (sheet_id, other) = {
        let p = doc.snapshot().project;
        (p.sheets[0].id, p.sheets[1].id)
    };
    let symbol = doc.snapshot().project.sheets[0]
        .entities
        .values()
        .find(|e| matches!(e, Entity::Symbol(s) if s.reference.starts_with('R')))
        .unwrap()
        .id();
    let command = |value: serde_json::Value| -> Command { serde_json::from_value(value).unwrap() };
    println!("| 処理 | ms |\n|---|---|");
    let edit = || {
        doc.execute_user(Command::MoveEntities { sheet_id, ids: vec![symbol], dx: 2.5, dy: 0.0 }).unwrap();
    };
    let measure = |what: &str| {
        for n in 0..3 {
            timed(&format!("{what}: 編集+線番の問い合わせ {n}"), || {
                edit();
                doc.wire_number_labels(Some(sheet_id)).unwrap().len()
            });
        }
    };
    measure("番号なし");
    timed("採番 (プロジェクト全体)", || doc.execute_user(command(json!({"type": "renumber_wires", "mode": "append"}))).unwrap());
    measure("全配線に番号");
    let stub = Uuid::new_v4();
    doc.execute_user(command(json!({"type": "add_entity", "sheet_id": sheet_id, "entity": {"kind": "wire", "id": stub,
        "color": "red", "sq": 0.75, "points": [{"x": 10.0, "y": 280.0}, {"x": 20.0, "y": 280.0}]}})))
    .unwrap();
    doc.execute_user(command(json!({"type": "add_entity", "sheet_id": sheet_id, "entity": {"kind": "net_label",
        "id": Uuid::new_v4(), "at": {"x": 10.0, "y": 280.0}, "name": "P24", "rotation": 0}})))
    .unwrap();
    measure("番号を借りる配線あり");
    // 選択を変えるたびのプロパティの問い合わせと、採番の画面の件数 (同じ版の図面)
    let picked: Vec<Uuid> = {
        let p = doc.snapshot().project;
        p.sheets[0].entities.values().filter(|e| matches!(e, Entity::Wire(_))).take(4).map(Entity::id).collect()
    };
    for id in &picked {
        timed("プロパティの線番 (選択の変更)", || {
            let snapshot = doc.snapshot();
            doc.compute(&snapshot, |p| madake_core::number_query::wire_number_info(p, *id, "")).unwrap().net_wires
        });
    }
    for _ in 0..2 {
        timed("採番の画面の件数", || {
            let snapshot = doc.snapshot();
            doc.compute(&snapshot, |p| madake_core::number_query::number_counts(p, None, &[])).auto
        });
    }
    let numbered = doc.snapshot().project.sheets[0]
        .entities
        .values()
        .find_map(|e| match e {
            Entity::Wire(w) if w.net.is_some() => Some(w.id),
            _ => None,
        })
        .unwrap();
    for text in ["900001", "900002"] {
        timed("線番の手入力 (1件)", || {
            doc.execute_user(command(json!({"type": "set_wire_number", "anchors": [numbered], "text": text,
                "state": "manual"})))
            .unwrap()
        });
    }
    for y in [281.0, 283.0] {
        timed("番号を持つ配線の追加 (貼り付け)", || {
            doc.execute_user(command(json!({"type": "add_entity", "sheet_id": sheet_id, "entity": {"kind": "wire",
                "id": Uuid::new_v4(), "color": "red", "sq": 0.75, "net": "900002",
                "points": [{"x": 10.0, "y": y}, {"x": 20.0, "y": y}]}})))
            .unwrap()
        });
    }
    timed("ラベルでつながる配線の追加 (番号あり)", || {
        doc.execute_user(command(json!({"type": "add_entity", "sheet_id": sheet_id, "entity": {"kind": "wire",
            "id": Uuid::new_v4(), "color": "red", "sq": 0.75, "net": "1",
            "points": [{"x": 10.0, "y": 280.0}, {"x": 10.0, "y": 285.0}]}})))
        .unwrap()
    });
    timed("配線1本の削除", || {
        doc.execute_user(Command::DeleteEntities { sheet_id, ids: vec![numbered] }).unwrap()
    });
    for sheet in doc.snapshot().project.sheets.iter().map(|s| s.id).collect::<Vec<_>>() {
        for (kind, extra) in [("wire", json!({"color": "red", "sq": 0.75, "points": [{"x": 10.0, "y": 290.0}, {"x": 20.0, "y": 290.0}]})),
            ("net_label", json!({"at": {"x": 10.0, "y": 290.0}, "name": "P24", "rotation": 0}))]
        {
            let mut entity = extra;
            entity["kind"] = json!(kind);
            entity["id"] = json!(Uuid::new_v4());
            doc.execute_user(command(json!({"type": "add_entity", "sheet_id": sheet, "entity": entity}))).unwrap();
        }
    }
    let project = doc.snapshot().project;
    timed("全シートの図面 (SVG、番号を借りる配線が全シートにある)", || {
        let memo = std::sync::Arc::new(madake_core::derived::Memo::default());
        let pages = || project.sheets.iter().filter_map(|s| {
            madake_core::svg::project_sheet_to_svg(&project, s.id, &madake_core::sheet_symbol_defs(s))
        });
        memo.scope(&project, || pages().map(|p| p.len()).sum::<usize>())
    });
    timed("検索 (線番)", || madake_core::search::search_project(&project, "900002", &[]).len());
    assert_ne!(sheet_id, other);
}

/// Measurement only: the DC calculation of a drawing of 48 sheets with one supply and a chain of 12 relays spread over the sheets.
/// 計測用: 電源1つと、シートにまたがる12個のリレーの連鎖がある48シートの図面で、直流の計算にかかる時間を表示します。
#[test]
#[ignore = "計測用。--release --ignored --nocapture で実行する"]
fn measure_the_project_wide_simulation() {
    crate::isolate_user_folders();
    if madake_core::ngspice::find_ngspice().is_none() {
        return;
    }
    let mut project = large_project();
    let mut place = |sheet: usize, symbol: &str, reference: String, value: &str, nets: [String; 2]| {
        let def = madake_core::symbol::builtin_symbols().into_iter().find(|d| d.id == symbol).unwrap();
        let at = 1000.0 + 50.0 * project.sheets[sheet].entities.len() as f64;
        let mut add = |value| {
            let e = entity(value);
            project.sheets[sheet].entities.insert(e.id(), e);
        };
        add(json!({ "kind": "symbol", "id": Uuid::new_v4(), "symbol_id": symbol, "at": {"x": at, "y": 0.0},
            "rotation": 0, "mirror": false, "reference": reference, "value": value, "attrs": {"current_a": "0.04"} }));
        for (pin, net) in def.pins.iter().zip(nets) {
            add(json!({ "kind": "net_label", "id": Uuid::new_v4(), "at": {"x": at + pin.at.x, "y": pin.at.y},
                "name": net, "rotation": 0 }));
        }
    };
    place(0, "battery", "BT1".into(), "DC24V", ["P".into(), "N".into()]);
    for i in 0..12 {
        let node = if i == 0 { "P".to_string() } else { format!("A{i}") };
        if i > 0 {
            place(i * 3, "relay_contact_no", format!("K{}", i - 1), "", ["P".into(), node.clone()]);
        }
        place(i * 4, "relay_coil", format!("K{i}"), "DC24V", [node, "N".into()]);
    }
    // 長さのある電線でつながる負荷と、電源につながらない負荷 (電圧降下と計算していない部品の量を測る)
    for (s, sheet) in project.sheets.iter_mut().enumerate() {
        for i in 0..20 {
            let (x, y) = (3000.0 + 30.0 * i as f64, 100.0);
            let mut add = |value| {
                let e = entity(value);
                sheet.entities.insert(e.id(), e);
            };
            add(json!({ "kind": "symbol", "id": Uuid::new_v4(), "symbol_id": "lamp", "at": {"x": x, "y": y},
                "rotation": 0, "mirror": false, "reference": format!("PL{s}_{i}"), "value": "", "attrs": {"current_a": "0.01"} }));
            if i % 2 == 0 {
                let def = madake_core::symbol::builtin_symbols().into_iter().find(|d| d.id == "lamp").unwrap();
                for (pin, net) in def.pins.iter().zip(["P", "N"]) {
                    let at = json!({"x": x + pin.at.x, "y": y + pin.at.y});
                    add(json!({ "kind": "net_label", "id": Uuid::new_v4(), "at": at, "name": net, "rotation": 0 }));
                }
            }
        }
    }
    let doc = SharedDoc::new(Engine::new(project));
    let sheet = doc.snapshot().project.sheets[0].id;
    println!("| 処理 | ms |\n|---|---|");
    let all = timed("simulate (プロジェクト全体)", || doc.simulate(None, None, Default::default()).unwrap().1);
    assert_eq!(all.auto_operated.len(), 12);
    println!("結果のJSON: {} bytes", serde_json::to_vec(&*all).unwrap().len());
    println!("計算していない部品: {} 件", all.not_calculated.len());
    let drops = timed("voltage_drops (プロジェクト全体)", || doc.voltage_drops(None, None, None).unwrap().1);
    println!("電圧降下のJSON: {} bytes ({} 件)", serde_json::to_vec(&*drops).unwrap().len(), drops.loads.len());
    timed("simulate (1シートの結果)", || doc.simulate(Some(sheet), None, Default::default()).unwrap());
    timed("simulate (2回目)", || doc.simulate(Some(sheet), None, Default::default()).unwrap());
}

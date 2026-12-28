//! 整えメトリクスの公開口 (MCPツール `get_tidy_metrics` と Link API `/api/v1/tidy-metrics`)。

use std::path::{Path, PathBuf};
use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use madake_core::{Engine, Entity, Point, Project, Wire};
use madake_mcp::{tool_descriptions, SharedDoc};
use serde_json::Value;
use tower::ServiceExt;

fn fake_claude() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../madake-agent/tests/fixtures")
        .join("fake_claude.sh")
}

fn unique_parts_db(tag: &str) -> PathBuf {
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let seq = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "madake-parts-{tag}-{}-{seq}.sqlite",
        std::process::id()
    ))
}

fn wire(points: &[(f64, f64)]) -> Entity {
    Entity::Wire(Wire {
        id: uuid::Uuid::new_v4(),
        points: points.iter().map(|&(x, y)| Point::new(x, y)).collect(),
        color: "black".into(),
        sq: 0.75,
        length_m: None,
        length_source: Default::default(),
        part_no: None,
        net: None,
        dashed: false, weight_mm: None,
        net_fixed: false,
        number: None,
        net_name: None,
    })
}

/// The tidy metrics tool tells the agent it is the target to aim at while tidying, and names the three things it counts.
/// 整えメトリクスのツール説明には「整えループの目標値として使う」ことと、数える3つの対象が書かれている。
#[test]
fn the_tidy_metrics_tool_is_advertised_as_the_tidy_loop_target() {
    let description = tool_descriptions()
        .into_iter()
        .find(|(tool, _)| tool == "get_tidy_metrics")
        .expect("MCPツール「get_tidy_metrics」が公開されていない")
        .1;
    for needle in [
        "整えループの目標値として使う",
        "交差",
        "重なり",
        "グリッド",
        "details",
    ] {
        assert!(
            description.contains(needle),
            "get_tidy_metricsの説明に「{needle}」が無い: {description}"
        );
    }
}

/// GET /api/v1/tidy-metrics returns the sheet's crossing, label overlap, symbol overlap and off-grid counts as JSON.
/// GET /api/v1/tidy-metrics はシートの交差数・ラベル重なり数・シンボル重なり数・グリッド外数をJSONで返す。
#[tokio::test]
async fn tidy_metrics_endpoint_returns_the_four_counts() {
    let mut project = Project::new("整えAPI");
    let sheet_id = project.sheets[0].id;
    // X字に交差する2本 + グリッドから外れた頂点1つ
    for e in [
        wire(&[(50.0, 50.0), (100.0, 50.0)]),
        wire(&[(75.0, 25.0), (75.0, 75.1)]),
    ] {
        project.sheets[0].entities.insert(e.id(), e);
    }
    let doc = SharedDoc::new(Engine::new(project));
    let agent = madake_mcp::agent::manager(&doc, 9310);
    agent.set_executable(Some(fake_claude()));
    let parts = madake_mcp::open_parts(&unique_parts_db("tidy")).expect("parts db");
    let router = madake_mcp::link_api::router(doc, Arc::clone(&agent), parts);

    let request = Request::builder()
        .method("GET")
        .uri(format!("/api/v1/tidy-metrics?sheet_id={sheet_id}"))
        .body(Body::empty())
        .unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let body: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    assert_eq!(status, StatusCode::OK, "{body:?}");
    assert_eq!(body["crossings"], 1);
    assert_eq!(body["label_overlaps"], 0);
    assert_eq!(body["symbol_overlaps"], 0);
    assert_eq!(body["off_grid"], 1);

    // sheet_id省略でも先頭シートを測る
    let request = Request::builder()
        .method("GET")
        .uri("/api/v1/tidy-metrics")
        .body(Body::empty())
        .unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let same: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    assert_eq!(same, body);

    // 存在しないシートは400
    let request = Request::builder()
        .method("GET")
        .uri(format!(
            "/api/v1/tidy-metrics?sheet_id={}",
            uuid::Uuid::new_v4()
        ))
        .body(Body::empty())
        .unwrap();
    let response = router.oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
}

/// The tidy metrics also list each counted problem (kind, entities, text, place), so the agent can find what to fix; the list is capped and says how many were left out.
/// 整えメトリクスは数えた問題を1件ずつ (種類・エンティティ・文字・場所) 並べるので、エージェントは直す場所を見つけられる。一覧には上限があり、省いた件数も返す。
#[tokio::test]
async fn tidy_metrics_list_each_problem_with_its_place() {
    let mut project = Project::new("整え詳細");
    let a = wire(&[(50.0, 50.0), (100.0, 50.0)]);
    let b = wire(&[(75.0, 25.0), (75.0, 75.1)]);
    let ids = (a.id(), b.id());
    for e in [a, b] {
        project.sheets[0].entities.insert(e.id(), e);
    }
    // グリッド外の点を上限より多く作る
    for i in 0..60 {
        let w = wire(&[
            (10.1 + i as f64 * 3.0, 200.0),
            (10.1 + i as f64 * 3.0, 210.0),
        ]);
        project.sheets[0].entities.insert(w.id(), w);
    }
    let doc = SharedDoc::new(Engine::new(project));
    let agent = madake_mcp::agent::manager(&doc, 9310);
    let parts = madake_mcp::open_parts(&unique_parts_db("tidy-details")).expect("parts db");
    let router = madake_mcp::link_api::router(doc, Arc::clone(&agent), parts);
    let request = Request::builder()
        .method("GET")
        .uri("/api/v1/tidy-metrics")
        .body(Body::empty())
        .unwrap();
    let response = router.oneshot(request).await.unwrap();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(body["crossings"], 1);
    let details = body["details"].as_array().expect("details");
    assert_eq!(details.len(), madake_core::tidy::TIDY_DETAILS_LIMIT);
    let crossing = &details[0];
    assert_eq!(crossing["kind"], "crossing");
    assert_eq!(crossing["at"]["x"], 75.0);
    let wires: Vec<String> = crossing["entity_ids"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect();
    assert!(wires.contains(&ids.0.to_string()) && wires.contains(&ids.1.to_string()));
    let total = body["crossings"].as_u64().unwrap() + body["off_grid"].as_u64().unwrap();
    assert_eq!(
        body["details_omitted"].as_u64().unwrap(),
        total - madake_core::tidy::TIDY_DETAILS_LIMIT as u64
    );
}

/// A wire number shown from another sheet is measured like any printed text: a text that leaves it no free place counts as an overlap, in the metrics and before and after a reroute.
/// ほかのシートから表示している線番も、印字する文字として測る。よける場所がないほど大きい文字が重なっていれば、整えメトリクスと引き直しの前後の数値の両方で重なりに数える。
#[test]
fn a_number_shown_from_another_sheet_counts_as_an_overlapping_text() {
    let mut project = Project::new("借りる線番");
    let mut second = project.sheets[0].clone();
    second.id = uuid::Uuid::new_v4();
    second.name = "S2".into();
    project.sheets.push(second);
    let label = || -> Entity {
        serde_json::from_value(serde_json::json!({"kind": "net_label", "id": uuid::Uuid::new_v4(), "at": {"x": 50.0, "y": 50.0}, "name": "X"})).unwrap()
    };
    let mut lender = wire(&[(50.0, 50.0), (100.0, 50.0)]);
    if let Entity::Wire(w) = &mut lender {
        w.net = Some("42".into());
    }
    let sheet_id = project.sheets[1].id;
    let borrower = wire(&[(50.0, 50.0), (100.0, 50.0)]);
    for (sheet, entities) in [(0, vec![lender, label()]), (1, vec![borrower, label()])] {
        for e in entities {
            project.sheets[sheet].entities.insert(e.id(), e);
        }
    }
    madake_core::io::migrate(&mut project).unwrap();
    let printed = madake_core::number_table::printed_sheet(&project, &project.sheets[1]).into_owned();
    let boxes = madake_core::tidy::text_boxes(&printed, &madake_core::symbol::sheet_symbol_defs(&printed));
    assert!(boxes.iter().any(|b| b.text == "42"));
    // 小さい注記なら線番がよけるので、配線の上下を全て覆う大きさにする (ネットラベル X には重ねない)
    let note: Entity = serde_json::from_value(serde_json::json!({"kind": "text", "id": uuid::Uuid::new_v4(),
        "at": {"x": 52.0, "y": 80.0}, "text": "NOTE", "height": 60.0})).unwrap();
    project.sheets[1].entities.insert(note.id(), note);
    let doc = SharedDoc::new(Engine::new(project));
    assert_eq!(doc.tidy_report(sheet_id).unwrap().metrics.label_overlaps, 1);
    let reply = doc.reroute_wires(sheet_id, &Default::default(), madake_core::EditOrigin::User).unwrap();
    assert_eq!(reply["before"]["label_overlaps"], 1, "{reply}");
}

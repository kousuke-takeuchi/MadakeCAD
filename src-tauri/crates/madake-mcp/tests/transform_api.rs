//! 移動・回転・反転 (`transform_entities`) と反転つきマクロ挿入を、Link APIとMCPツールから使うテスト。

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use madake_core::{Engine, Entity, Point, Project};
use madake_agent::tools::ToolBridge;
use madake_mcp::tool_bridge::McpToolBridge;
use madake_mcp::SharedDoc;
use serde_json::{json, Value};
use tower::ServiceExt;
use uuid::Uuid;

fn setup() -> (SharedDoc, Router, Uuid) {
    let doc = SharedDoc::new(Engine::new(Project::new("テストプロジェクト")));
    let agent = madake_mcp::agent::manager(&doc, 9310);
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let seq = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let parts = madake_mcp::open_parts(&std::env::temp_dir().join(format!(
        "madake-parts-transform-{}-{}.sqlite",
        std::process::id(),
        seq
    )))
    .expect("parts db");
    let router = madake_mcp::link_api::router(doc.clone(), Arc::clone(&agent), parts);
    let sheet = doc.engine.lock().unwrap().project().sheets[0].id;
    (doc, router, sheet)
}

async fn post(router: &Router, uri: &str, body: Value) -> (StatusCode, Value) {
    let request = Request::builder()
        .method("POST")
        .uri(uri)
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

/// 抵抗器 (ピンは中心から±7.5mm) と、右のピンから出る配線を置く。
async fn part_with_wire(router: &Router, sheet: Uuid) -> (Uuid, Uuid) {
    let (part, wire) = (Uuid::new_v4(), Uuid::new_v4());
    let commands = json!([
        { "type": "add_entity", "sheet_id": sheet, "entity": {
            "kind": "symbol", "id": part, "symbol_id": "resistor",
            "at": { "x": 100.0, "y": 100.0 }, "reference": "R1" } },
        { "type": "add_entity", "sheet_id": sheet, "entity": {
            "kind": "wire", "id": wire, "points": [{ "x": 107.5, "y": 100.0 }, { "x": 150.0, "y": 100.0 }] } }
    ]);
    let (status, body) = post(router, "/api/v1/commands", commands).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    (part, wire)
}

fn first_point(doc: &SharedDoc, wire: Uuid) -> Point {
    match &doc.engine.lock().unwrap().project().sheets[0].entities[&wire] {
        Entity::Wire(w) => w.points[0],
        other => panic!("{other:?}"),
    }
}

/// A part moved through the Link API keeps its wire attached, and one undo puts both back.
/// Link APIから部品を移動しても配線は付いたままになり、元に戻す1回で両方が戻る。
#[tokio::test]
async fn a_part_moved_through_the_link_api_keeps_its_wire() {
    let (doc, router, sheet) = setup();
    let (part, wire) = part_with_wire(&router, sheet).await;
    let command = json!([{ "type": "transform_entities", "sheet_id": sheet, "ids": [part],
        "transform": { "kind": "translate", "dx": 0.0, "dy": 20.0 } }]);
    let (status, body) = post(&router, "/api/v1/commands", command).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(first_point(&doc, wire), Point::new(107.5, 120.0));
    let (status, _) = post(&router, "/api/v1/undo", json!({})).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(first_point(&doc, wire), Point::new(107.5, 100.0));
}

/// The AI tool moves and turns parts with their wires, and can be told to leave the wires.
/// AIのツールで部品を配線ごと移動・回転でき、配線を残す指定もできる。
#[tokio::test]
async fn the_transform_tool_drags_wires_by_default() {
    let (doc, router, sheet) = setup();
    let (part, wire) = part_with_wire(&router, sheet).await;
    let parts = madake_mcp::open_parts(&std::env::temp_dir().join(format!("madake-parts-transform-tool-{}.sqlite", std::process::id())))
        .expect("parts db");
    let bridge = McpToolBridge::new(doc.clone(), parts);
    let turned = bridge.call("transform_entities", json!({ "ids": [part], "transform": { "kind": "rotate" } })).await;
    assert!(!turned.is_error, "{}", turned.content);
    assert_eq!(first_point(&doc, wire), Point::new(100.0, 107.5));
    let moved = bridge
        .call(
            "transform_entities",
            json!({ "ids": [part], "transform": { "kind": "translate", "dx": 10.0, "dy": 0.0 }, "follow_wires": false }),
        )
        .await;
    assert!(!moved.is_error, "{}", moved.content);
    assert_eq!(first_point(&doc, wire), Point::new(100.0, 107.5));
}

/// A circuit macro can be inserted mirrored through the Link API; without the option it is not mirrored.
/// Link APIから回路マクロを反転して挿入でき、指定しなければ反転しない。
#[tokio::test]
async fn a_macro_can_be_inserted_mirrored_through_the_link_api() {
    let (doc, router, sheet) = setup();
    let macro_def = json!({ "id": "m", "name": "m", "commands": [
        { "type": "add_entity", "sheet_id": Uuid::nil(), "entity": {
            "kind": "wire", "id": Uuid::new_v4(), "points": [{ "x": 0.0, "y": 0.0 }, { "x": 10.0, "y": -5.0 }] } }
    ] });
    for (mirror, want) in [(json!({}), (110.0, 95.0)), (json!({ "mirror_x": true }), (90.0, 95.0)), (json!({ "mirror_y": true }), (110.0, 105.0))] {
        let mut body = json!({ "macro": macro_def, "sheet_id": sheet, "at": { "x": 100.0, "y": 100.0 } });
        body.as_object_mut().unwrap().extend(mirror.as_object().unwrap().clone());
        let (status, reply) = post(&router, "/api/v1/macros/apply-inline", body).await;
        assert_eq!(status, StatusCode::OK, "{reply}");
        let points = reply["ops"][0]["entity"]["points"].clone();
        assert_eq!(points[1], json!({ "x": want.0, "y": want.1 }), "{mirror}");
        post(&router, "/api/v1/undo", json!({})).await;
    }
    assert!(doc.engine.lock().unwrap().project().sheets[0].entities.is_empty());
}

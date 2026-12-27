//! 接続の一覧と接続のデータを、Link APIから読み書きする。

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use madake_core::{Engine, Project};
use madake_agent::tools::ToolBridge;
use madake_mcp::tool_bridge::McpToolBridge;
use madake_mcp::{SharedDoc, SharedParts};
use serde_json::{json, Value};
use tower::ServiceExt;

fn document() -> (SharedDoc, SharedParts) {
    let project: Project =
        serde_json::from_str(include_str!("../../madake-base/tests/fixtures/before-connection-data.mdkproj")).unwrap();
    let parts = madake_mcp::open_parts(&std::env::temp_dir().join(format!("madake-parts-conn-{}.sqlite", uuid::Uuid::new_v4())))
        .expect("parts db");
    (SharedDoc::new(Engine::new(project)), parts)
}

/// エージェントが使うツールの窓口。
fn agent_tools() -> (SharedDoc, McpToolBridge) {
    let (doc, parts) = document();
    let bridge = McpToolBridge::new(doc.clone(), parts);
    (doc, bridge)
}

async fn read_connections(bridge: &McpToolBridge, filter: Value) -> Value {
    let read = bridge.call("get_connections", filter).await;
    assert!(!read.is_error, "{}", read.content);
    serde_json::from_str(&read.content).unwrap()
}

fn setup() -> Router {
    let (doc, parts) = document();
    let agent = madake_mcp::agent::manager(&doc, 9310);
    madake_mcp::link_api::router(doc, Arc::clone(&agent), parts)
}

async fn send(router: &Router, method: &str, uri: &str, body: Value) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

/// GET /api/v1/connections lists the connections, and a length written by its key is read back.
/// GET /api/v1/connections は接続の一覧を返し、接続の鍵を指定して書き込んだ長さを読み出せる。
#[tokio::test]
async fn a_length_written_by_key_is_read_back() {
    let router = setup();
    let (status, body) = send(&router, "GET", "/api/v1/connections", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    let connection = &body["connections"][0];
    assert_eq!((&connection["from"], &connection["to"]), (&json!("TB1:1"), &json!("TB2:1")));
    assert_eq!(body["orphans"], json!([]));

    let command = json!([{"type": "set_connection_lengths",
        "lengths": [{"key": connection["key"], "length_m": 1.5, "source": "freecad"}]}]);
    let (status, _) = send(&router, "POST", "/api/v1/commands", command).await;
    assert_eq!(status, StatusCode::OK);
    let (_, body) = send(&router, "GET", "/api/v1/connections", Value::Null).await;
    assert_eq!(body["connections"][0]["length_m"], json!(1.5));
    assert_eq!(body["connections"][0]["length_source"], json!("freecad"));
}

/// GET /api/v1/connections narrows the list by device, cable and net.
/// GET /api/v1/connections は機器・ケーブル・ネットで一覧を絞り込む。
#[tokio::test]
async fn the_list_is_narrowed_by_device_cable_and_net() {
    let router = setup();
    let count = |body: &Value| body["connections"].as_array().unwrap().len();
    let number = json!([{"type": "set_wire_numbers", "sheet_id": "00000000-0000-0000-0000-000000000001",
        "numbers": [{"wire_id": "00000000-0000-0000-0000-000000000013", "number": "101"}]}]);
    assert_eq!(send(&router, "POST", "/api/v1/commands", number).await.0, StatusCode::OK);
    for (query, expected) in [("device=TB2", 1), ("device=TB9", 0), ("strip=TB1", 1), ("cable=W1", 0), ("net=101", 1), ("net=none", 0)] {
        let (status, body) = send(&router, "GET", &format!("/api/v1/connections?{query}"), Value::Null).await;
        assert_eq!((status, count(&body)), (StatusCode::OK, expected), "{query}");
    }
}

/// An agent reads the connections, records a length and an end treatment by key, and one undo takes both back.
/// エージェントは接続の一覧を読み、鍵を指定して長さと端末処理を記録でき、元に戻す1回で両方が戻る。
#[tokio::test]
async fn the_agent_tools_read_and_record_connection_data() {
    let (doc, bridge) = agent_tools();
    let connection = read_connections(&bridge, json!({"device": "TB2"})).await["connections"][0].clone();
    assert_eq!((&connection["from"], &connection["to"]), (&json!("TB1:1"), &json!("TB2:1")));
    let before = connection["length_m"].clone();

    let data = json!({"length_m": 1.5, "a_end": {"kind": "ferrule", "part_no": "SAMPLE-F075", "strip_mm": 8}});
    let entries = json!({"entries": [{"key": connection["key"], "data": data}]});
    let written = bridge.call("set_connection_data", entries).await;
    assert!(!written.is_error, "{}", written.content);
    let recorded = read_connections(&bridge, json!({})).await["connections"][0].clone();
    assert_eq!(recorded["length_m"], json!(1.5));
    assert_eq!(recorded["from_end"]["treatment"]["part_no"], json!("SAMPLE-F075"));
    assert_eq!(recorded["from_end"]["source"], json!("stored"));

    doc.engine.lock().unwrap().undo().unwrap();
    let undone = read_connections(&bridge, json!({})).await["connections"][0].clone();
    assert_eq!((&undone["length_m"], &undone["from_end"]), (&before, &Value::Null));
}

/// An agent that names two terminals without a connection gets an error, and the drawing does not change.
/// 接続のない2つの端子を指定したエージェントにはエラーを返し、図面は変わらない。
#[tokio::test]
async fn the_agent_tool_refuses_terminals_without_a_connection() {
    let (doc, bridge) = agent_tools();
    let mut key = read_connections(&bridge, json!({})).await["connections"][0]["key"].clone();
    key["b"]["pin"] = json!("3");
    let entries = json!({"entries": [{"key": key, "data": {"length_m": 1.0}}]});
    let written = bridge.call("set_connection_data", entries).await;
    assert!(written.is_error);
    assert!(written.content.contains("接続されていません"), "{}", written.content);
    let engine = doc.engine.lock().unwrap();
    assert!(engine.project().connection_data.is_empty() && !engine.can_undo());
}

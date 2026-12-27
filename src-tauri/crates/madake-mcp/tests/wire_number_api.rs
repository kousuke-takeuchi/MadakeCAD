//! 線番の問い合わせ (Link API `/wire-numbers/info`・`/counts`・`/preview`) と、確定した線番の保護のテスト。

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use madake_agent::tools::ToolBridge;
use madake_core::{Engine, Project};
use madake_mcp::tool_bridge::McpToolBridge;
use madake_mcp::SharedDoc;
use serde_json::{json, Value};
use tower::ServiceExt;
use uuid::Uuid;

fn id(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

/// 線番 102 (確定) の配線1と、番号の無い配線2。
fn fixture() -> (SharedDoc, McpToolBridge, Router) {
    let mut engine = Engine::new(Project::new("線番"));
    let sheet = engine.project().sheets[0].id;
    for (n, y) in [(1, 20.0), (2, 40.0)] {
        let wire = json!({"kind": "wire", "id": id(n), "color": "red", "sq": 0.75,
            "points": [{"x": 20.0, "y": y}, {"x": 60.0, "y": y}]});
        engine
            .execute(serde_json::from_value(json!({"type": "add_entity", "sheet_id": sheet, "entity": wire})).unwrap())
            .unwrap();
    }
    let issued = json!({"type": "set_wire_number", "anchors": [id(1)], "text": "102", "state": "issued"});
    engine.execute(serde_json::from_value(issued).unwrap()).unwrap();
    let doc = SharedDoc::new(engine);
    let file = std::env::temp_dir().join(format!("madake-wire-number-{}.sqlite", Uuid::new_v4()));
    let parts = madake_mcp::open_parts(&file).expect("部品DB");
    let bridge = McpToolBridge::new(doc.clone(), parts.clone());
    let agent = madake_mcp::agent::manager(&doc, 9310);
    let router = madake_mcp::link_api::router(doc.clone(), Arc::clone(&agent), parts);
    (doc, bridge, router)
}

async fn send(router: &Router, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json")
        .body(body.map_or_else(Body::empty, |b| Body::from(b.to_string())))
        .unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

/// The Link API answers the state of one wire's number, the counts of a target and format examples, and refuses wire ids that are not ids.
/// Link APIは、配線1本の線番の状況、対象の件数、書式の例を返し、idでない配線の指定は断ります。
#[tokio::test]
async fn the_link_api_answers_the_questions_of_the_screens() {
    let (_, _, router) = fixture();
    let (status, info) = send(&router, "GET", &format!("/api/v1/wire-numbers/info?wire_id={}&text=102", id(2)), None).await;
    assert_eq!((status, &info["duplicate"], &info["numbers"]), (StatusCode::OK, &json!(true), &json!([])));
    let (_, info) = send(&router, "GET", &format!("/api/v1/wire-numbers/info?wire_id={}", id(1)), None).await;
    assert_eq!((&info["numbers"][0]["text"], &info["numbers"][0]["state"]), (&json!("102"), &json!("issued")));
    let (_, counts) = send(&router, "GET", "/api/v1/wire-numbers/counts", None).await;
    assert_eq!(counts, json!({"unnumbered": 1, "auto": 0, "manual": 0, "issued": 1, "changes": true}));
    let (_, counts) = send(&router, "GET", &format!("/api/v1/wire-numbers/counts?wires={}", id(1)), None).await;
    assert_eq!((&counts["issued"], &counts["changes"]), (&json!(1), &json!(false)));
    let (status, _) = send(&router, "GET", "/api/v1/wire-numbers/counts?wires=x", None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (_, rows) = send(&router, "POST", "/api/v1/wire-numbers/preview", Some(json!({"start": 7}))).await;
    assert_eq!(rows.as_array().unwrap().iter().map(|r| r["number"].clone()).collect::<Vec<_>>(), ["7", "8"]);
}

/// The Link API and the MCP tool refuse to change an issued number until the command says so, and the drawing stays as it was.
/// Link APIとMCPのツールは、確定した線番の変更を、コマンドで認めるまで断ります。断ったときの図面は変わりません。
#[tokio::test]
async fn the_link_api_and_the_mcp_tool_protect_an_issued_number() {
    let (doc, bridge, router) = fixture();
    let number = || match &doc.snapshot().project.sheets[0].entities[&id(1)] {
        madake_core::Entity::Wire(w) => w.net.clone(),
        _ => None,
    };
    let command = json!({"type": "set_wire_number", "anchors": [id(1)], "text": "110"});
    let (status, _) = send(&router, "POST", "/api/v1/commands", Some(json!([command]))).await;
    assert!(status.is_client_error(), "{status}");
    let outcome = bridge.call("execute_commands", json!({"commands": [command]})).await;
    assert!(outcome.is_error && outcome.content.contains("change_issued"), "{}", outcome.content);
    assert_eq!(number().as_deref(), Some("102"));
    let mut allowed = command;
    allowed["change_issued"] = json!(true);
    let outcome = bridge.call("execute_commands", json!({"commands": [allowed]})).await;
    assert!(!outcome.is_error, "{}", outcome.content);
    assert_eq!(number().as_deref(), Some("110"));
}

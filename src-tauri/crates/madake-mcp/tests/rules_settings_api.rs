//! REST calls behind the terminal capacity dialog and the electrical settings dialog.

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use madake_core::{Engine, Project};
use madake_mcp::SharedDoc;
use serde_json::{json, Value};
use tower::ServiceExt;

/// Over REST the terminal capacity of a registered part is saved, impossible values are refused, and the reference values of the electrical settings are read.
/// RESTで登録済みの部品の端子の容量を保存できます。誤った値は拒否し、電気の設定の表と初期値を読めます。
#[tokio::test]
async fn terminal_capacity_and_electrical_reference_over_rest() {
    let doc = SharedDoc::new(Engine::new(Project::new("ルール")));
    let agent = madake_mcp::agent::manager(&doc, 9310);
    let db_path = std::env::temp_dir().join(format!("madake-capacity-{}.db", uuid::Uuid::new_v4()));
    let parts = madake_mcp::open_parts(&db_path).expect("parts db");
    let router = madake_mcp::link_api::router(doc, agent, parts);
    let call = |method: &'static str, uri: &'static str, body: Value| {
        let router = router.clone();
        async move {
            let req = Request::builder()
                .method(method)
                .uri(uri)
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .unwrap();
            let res = router.oneshot(req).await.unwrap();
            let status = res.status();
            let bytes = res.into_body().collect().await.unwrap().to_bytes();
            (status, serde_json::from_slice::<Value>(&bytes).unwrap_or(Value::Null))
        }
    };

    let (status, _) = call("POST", "/api/v1/parts", json!({ "part_no": "SAMPLE-TB25", "name": "端子台" })).await;
    assert_eq!(status, StatusCode::OK);
    let uri = "/api/v1/parts/SAMPLE-TB25/terminal-capacity";
    let (status, _) = call("PUT", uri, json!({ "max_wires": 2, "max_sq": 2.5 })).await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = call("PUT", uri, json!({ "max_wires": 0 })).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (_, part) = call("GET", "/api/v1/parts/SAMPLE-TB25", Value::Null).await;
    assert_eq!((&part["terminal_max_wires"], &part["terminal_max_sq"]), (&json!(2), &json!(2.5)));
    let (status, _) = call("PUT", "/api/v1/parts/SAMPLE-TB99/terminal-capacity", json!({ "max_wires": 1 })).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, reference) = call("GET", "/api/v1/electrical/reference", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(reference, serde_json::to_value(madake_core::electrical::reference()).unwrap());
    std::fs::remove_file(&db_path).ok();
}

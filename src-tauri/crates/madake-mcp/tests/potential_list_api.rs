//! 画面の「電位の一覧」が使う内容を、Link APIから読む。

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use madake_core::{Engine, Project};
use madake_mcp::{SharedDoc, SharedParts};
use serde_json::Value;
use tower::ServiceExt;

/// GET /api/v1/potentials/list gives every net with its sheets, wires and the target to select on the drawing.
/// GET /api/v1/potentials/list は、ネットごとのシート、配線、図面で選択する対象を返します。
#[tokio::test]
async fn the_potential_list_gives_what_the_screen_selects() {
    let project: Project =
        serde_json::from_str(include_str!("../../madake-base/tests/fixtures/before-connection-data.mdkproj")).unwrap();
    let parts: SharedParts =
        madake_mcp::open_parts(&std::env::temp_dir().join(format!("madake-parts-pot-{}.sqlite", uuid::Uuid::new_v4())))
            .expect("parts db");
    let doc = SharedDoc::new(Engine::new(project));
    let agent = madake_mcp::agent::manager(&doc, 9310);
    let router = madake_mcp::link_api::router(doc, Arc::clone(&agent), parts);
    let request = Request::builder().uri("/api/v1/potentials/list").body(Body::empty()).unwrap();
    let response = router.oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body: Value = serde_json::from_slice(&response.into_body().collect().await.unwrap().to_bytes()).unwrap();
    let nets = body["nets"].as_array().expect("nets");
    assert!(!nets.is_empty());
    for net in nets {
        assert!(!net["sheet_ids"].as_array().unwrap().is_empty(), "{net}");
        assert!(!net["targets"].as_array().unwrap().is_empty(), "{net}");
        assert!(net["kind"].is_string() && net["wires"].is_object() && net["unnamed"].is_boolean(), "{net}");
    }
}

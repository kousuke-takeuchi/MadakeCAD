//! `/mcp` の入口で断るリクエストのテスト: 前の起動から残ったエージェントCLI (インスタンスidヘッダ) と、
//! ほかのサイトのWebページ (Originヘッダ)。

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::Router;
use madake_core::{Engine, Project};
use madake_mcp::SharedDoc;
use tower::ServiceExt;

fn setup() -> (std::sync::Arc<madake_agent::AgentManager>, Router) {
    let doc = SharedDoc::new(Engine::new(Project::new("インスタンス試験")));
    let agent = madake_mcp::agent::manager(&doc, 9310);
    let parts = madake_mcp::open_parts(&std::env::temp_dir().join(format!(
        "madake-parts-instance-{}.sqlite",
        uuid::Uuid::new_v4()
    )))
    .expect("parts db");
    let router = madake_mcp::router(doc, agent.clone(), parts);
    (agent, router)
}

async fn post_mcp(router: Router, instance: Option<&str>) -> (StatusCode, String) {
    post_mcp_from(router, instance, None).await
}

async fn post_mcp_from(
    router: Router,
    instance: Option<&str>,
    origin: Option<&str>,
) -> (StatusCode, String) {
    let mut req = Request::post("/mcp")
        .header("host", "127.0.0.1:9310")
        .header("content-type", "application/json")
        .header("accept", "application/json, text/event-stream");
    if let Some(id) = instance {
        req = req.header(madake_agent::INSTANCE_HEADER, id);
    }
    if let Some(origin) = origin {
        req = req.header("origin", origin);
    }
    let body = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"t","version":"1"}}}"#;
    let res = router
        .oneshot(req.body(Body::from(body)).unwrap())
        .await
        .unwrap();
    let status = res.status();
    let bytes = http_body_util::BodyExt::collect(res.into_body())
        .await
        .unwrap()
        .to_bytes();
    (status, String::from_utf8_lossy(&bytes).into_owned())
}

/// A request carrying another app run's instance id is refused before it reaches the drawing, so an agent CLI left over from a crashed or restarted app cannot edit the new session.
/// 別の起動のインスタンスidを持つリクエストは図面に届く前に断られるので、落ちた・再起動したアプリから残ったエージェントCLIは新しいセッションを編集できない。
#[tokio::test]
async fn a_request_from_an_earlier_app_run_is_refused() {
    let (_agent, router) = setup();
    let (status, body) = post_mcp(router, Some("stale-run")).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert!(body.contains("起動"), "{body}");
}

/// The agent's own requests (this run's id) and external clients without the header are served as before.
/// この起動のidを持つエージェント自身のリクエストと、ヘッダの無い外部クライアントは今までどおり通る。
#[tokio::test]
async fn this_run_and_external_clients_are_served() {
    let (agent, router) = setup();
    let id = agent.instance_id().to_string();
    let (status, body) = post_mcp(router.clone(), Some(&id)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (status, body) = post_mcp(router, None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
}

/// Every app run gets its own instance id.
/// アプリを起動するたびに別のインスタンスidになる。
#[test]
fn each_app_run_gets_its_own_instance_id() {
    let (a, _) = setup();
    let (b, _) = setup();
    assert!(!a.instance_id().is_empty());
    assert_ne!(a.instance_id(), b.instance_id());
}

/// A web page from another site cannot reach the drawing through /mcp: the request is refused.
/// ほかのサイトのWebページは /mcp から図面に触れない。リクエストは断られる。
#[tokio::test]
async fn mcp_refuses_a_web_page_from_another_origin() {
    for origin in ["https://example.com", "http://localhost.example.com", "null"] {
        let (_agent, router) = setup();
        let (status, body) = post_mcp_from(router, None, Some(origin)).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{origin}: {body}");
    }
}

/// A page served from this computer can use /mcp, the same as the Link API.
/// このパソコンから開いたページは、Link APIと同じように /mcp を使える。
#[tokio::test]
async fn mcp_serves_a_page_from_this_computer() {
    for origin in ["http://localhost:1420", "http://127.0.0.1:6274", "tauri://localhost"] {
        let (_agent, router) = setup();
        let (status, body) = post_mcp_from(router, None, Some(origin)).await;
        assert_eq!(status, StatusCode::OK, "{origin}: {body}");
    }
}

async fn get_status_over_http(instance: Option<&str>) -> serde_json::Value {
    let (agent, router) = setup();
    let post = |body: serde_json::Value, session: Option<String>| {
        let mut req = Request::post("/mcp")
            .header("host", "127.0.0.1:9310")
            .header("content-type", "application/json")
            .header("accept", "application/json, text/event-stream");
        if instance.is_some() {
            req = req.header(madake_agent::INSTANCE_HEADER, agent.instance_id());
        }
        if let Some(session) = session {
            req = req.header("mcp-session-id", session);
        }
        router.clone().oneshot(req.body(Body::from(body.to_string())).unwrap())
    };
    let res = post(
        serde_json::json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"t","version":"1"}}}),
        None,
    )
    .await
    .unwrap();
    let session = res.headers()["mcp-session-id"].to_str().unwrap().to_string();
    post(serde_json::json!({"jsonrpc":"2.0","method":"notifications/initialized"}), Some(session.clone())).await.unwrap();
    let res = post(
        serde_json::json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"get_status","arguments":{}}}),
        Some(session),
    )
    .await
    .unwrap();
    let bytes = http_body_util::BodyExt::collect(res.into_body()).await.unwrap().to_bytes();
    let text = String::from_utf8_lossy(&bytes);
    let reply = text
        .lines()
        .filter_map(|l| l.strip_prefix("data:"))
        .filter_map(|d| serde_json::from_str::<serde_json::Value>(d.trim()).ok())
        .find(|v| v["id"] == 2)
        .unwrap_or_else(|| panic!("{text}"));
    serde_json::from_str(reply["result"]["content"][0]["text"].as_str().unwrap()).unwrap()
}

/// The assistant's own command-line tool connects over /mcp too, and is told only whether a file exists, because its replies go to an AI service. Outside clients get the path.
/// アプリ内アシスタントの CLI も /mcp につなぐが、内容が AI サービスへ送られるため、保存先の有無だけを返す。外部のクライアントにはパスを返す。
#[tokio::test]
async fn the_assistants_command_line_tool_does_not_get_the_path() {
    let status = get_status_over_http(Some("this run")).await;
    assert!(status.get("path").is_none(), "{status}");
    assert_eq!(status["has_path"], false);
    let status = get_status_over_http(None).await;
    assert!(status.as_object().unwrap().contains_key("path"), "{status}");
}

async fn get_with_host(uri: &str, host: Option<&str>) -> StatusCode {
    let (_agent, router) = setup();
    let mut req = Request::get(uri);
    if let Some(host) = host {
        req = req.header("host", host);
    }
    router.oneshot(req.body(Body::empty()).unwrap()).await.unwrap().status()
}

/// A page that points its own domain name at this computer (DNS rebinding) is refused by the Link API and /mcp, although the browser sends no Origin.
/// 自分のドメイン名をこのパソコンへ向けたWebページ (DNSリバインディング) は、Originが付かなくても Link API と /mcp で断られる。
#[tokio::test]
async fn a_request_for_another_host_name_is_refused() {
    for host in ["evil.example", "evil.example:9310", "127.0.0.1.evil.example:9310", "localhost.evil.example", "192.168.0.5:9310", "[::2]:9310", "localhost:9310@evil.example", "127.0.0.1:x", ""] {
        for uri in ["/api/v1", "/api/v1/project", "/mcp"] {
            assert_eq!(get_with_host(uri, Some(host)).await, StatusCode::FORBIDDEN, "{uri} {host}");
        }
    }
    assert_eq!(get_with_host("http://evil.example:9310/api/v1", None).await, StatusCode::FORBIDDEN);
}

/// Requests addressed to this computer are served whatever the port, and so is a simple client that sends no Host.
/// このパソコン宛てのリクエストは、ポート番号によらず通る。Hostを付けない単純なクライアントも通る。
#[tokio::test]
async fn a_request_for_this_computer_is_served() {
    for host in ["127.0.0.1:9310", "localhost:9310", "LOCALHOST:9310", "[::1]:9310", "127.0.0.1", "localhost", "[::1]", "127.0.0.1:19310"] {
        assert_eq!(get_with_host("/api/v1", Some(host)).await, StatusCode::OK, "{host}");
    }
    assert_eq!(get_with_host("/api/v1", None).await, StatusCode::OK);
}

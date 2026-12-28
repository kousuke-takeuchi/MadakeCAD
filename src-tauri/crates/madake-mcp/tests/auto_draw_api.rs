//! アプリの画面が使う自動の作図の読み取り (元の図の一覧、1枚の照合) と、引き直しの返事の項目のテスト。

use std::path::PathBuf;
use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use madake_core::{Engine, Project};
use madake_mcp::SharedDoc;
use serde_json::{json, Value};
use tower::ServiceExt;
use uuid::Uuid;

fn source_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../madake-layout/tests/fixtures/draft-source.mdkproj")
}

fn fixture() -> (SharedDoc, Router) {
    let mut project = Project::new("自動作図試験");
    project.sheets.clear();
    let doc = SharedDoc::new(Engine::new(project));
    let parts = madake_mcp::open_parts(&std::env::temp_dir().join(format!("madake-auto-{}.sqlite", Uuid::new_v4())))
        .expect("部品DB");
    let agent = madake_mcp::agent::manager(&doc, 9310);
    let router = madake_mcp::link_api::router(doc.clone(), Arc::clone(&agent), parts);
    (doc, router)
}

async fn post(router: &Router, uri: &str, body: Value) -> (StatusCode, Value) {
    let request = Request::builder()
        .method("POST")
        .uri(uri)
        .header("content-type", "application/json")
        .body(Body::from(serde_json::to_vec(&body).unwrap()))
        .unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    // エラーの本文はJSONではなく文なので、文字列として返す
    let text = || Value::String(String::from_utf8_lossy(&bytes).into_owned());
    (status, serde_json::from_slice(&bytes).unwrap_or_else(|_| text()))
}

async fn draft(router: &Router) -> Value {
    let body = json!({
        "source_path": source_path(), "name": "Sheet A",
        "columns": [["U1", "M1"], ["U2"]], "power_nets": ["P24X"],
    });
    let (status, reply) = post(router, "/api/v1/draft/function-sheet", body).await;
    assert_eq!(status, StatusCode::OK, "{reply}");
    reply
}

/// Reading a source file returns its devices and nets and says whether it is the open file.
/// 元の図を読むと、機器とネットの一覧と、開いている図面かどうかを返す。
#[tokio::test]
async fn the_source_endpoint_lists_devices_and_nets() {
    let (_, router) = fixture();
    let (status, reply) = post(&router, "/api/v1/draft/source", json!({"source_path": source_path()})).await;
    assert_eq!(status, StatusCode::OK, "{reply}");
    assert_eq!(reply["devices"].as_array().map(Vec::len), Some(5), "{reply}");
    assert_eq!(reply["is_open_file"], json!(false));
    assert!(reply["nets"].as_array().unwrap().iter().any(|n| n == "P24X"));
}

/// A source file that is the file of the open drawing is reported as such.
/// 開いている図面のファイルを元の図に指定すると、そのことが分かる。
#[tokio::test]
async fn the_source_endpoint_recognises_the_open_file() {
    let (doc, router) = fixture();
    let path = std::env::temp_dir().join(format!("madake-open-{}.mdkproj", Uuid::new_v4()));
    doc.save_file(&path, None).expect("保存できる");
    let (_, reply) = post(&router, "/api/v1/draft/source", json!({"source_path": path})).await;
    assert_eq!(reply["is_open_file"], json!(true), "{reply}");
    let _ = std::fs::remove_file(path);
}

/// A missing or broken source file is refused with status 400.
/// 無いファイルや壊れたファイルは、400で断る。
#[tokio::test]
async fn the_source_endpoint_refuses_a_missing_or_broken_file() {
    let (_, router) = fixture();
    let (status, _) = post(&router, "/api/v1/draft/source", json!({"source_path": "/no/such/file.mdkproj"})).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let broken = std::env::temp_dir().join(format!("madake-broken-{}.mdkproj", Uuid::new_v4()));
    std::fs::write(&broken, "{ not json").unwrap();
    let (status, _) = post(&router, "/api/v1/draft/source", json!({"source_path": broken})).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let _ = std::fs::remove_file(broken);
}

/// Checking the drafted sheet alone succeeds although the source has more devices, and changes nothing.
/// 作ったシートだけの照合は、元の図にほかの機器があっても一致し、何も変えない。
#[tokio::test]
async fn the_sheet_check_passes_for_a_partial_draft() {
    let (doc, router) = fixture();
    let reply = draft(&router).await;
    assert!(reply["revision"].is_number(), "{reply}");
    let depth = doc.engine.lock().unwrap().undo_depth();
    let body = json!({"source_path": source_path(), "sheet_id": reply["sheet_id"]});
    let (status, check) = post(&router, "/api/v1/draft/check-sheet", body).await;
    assert_eq!(status, StatusCode::OK, "{check}");
    assert_eq!(check["check"]["ok"], json!(true), "{check}");
    assert_eq!(check["units"], json!(3));
    assert_eq!(doc.engine.lock().unwrap().undo_depth(), depth);
}

/// Rerouting with a list of wires reports how many wires were in scope and how many changed.
/// 配線を指定した引き直しは、対象の本数と変えた本数を返す。
#[tokio::test]
async fn rerouting_selected_wires_reports_the_counts() {
    let (doc, router) = fixture();
    let reply = draft(&router).await;
    let sheet_id = reply["sheet_id"].clone();
    let wire = {
        let engine = doc.engine.lock().unwrap();
        *engine.project().sheets[0]
            .entities
            .iter()
            .find(|(_, e)| matches!(e, madake_core::Entity::Wire(_)))
            .expect("下書きには配線がある")
            .0
    };
    let (status, reply) = post(&router, "/api/v1/route/reroute", json!({"sheet_id": sheet_id, "wires": [wire]})).await;
    assert_eq!(status, StatusCode::OK, "{reply}");
    assert!(reply["wires"]["target"].as_u64().unwrap() >= 1, "{reply}");
    assert!(reply["wires"]["changed"].as_u64().unwrap() <= reply["wires"]["target"].as_u64().unwrap());
}

/// A source path that starts with ~/ means the home folder in every entry point: the list, the draft and the check.
/// 元の図の場所の先頭の ~/ は、一覧、下書き、照合のどの入口でもホームフォルダとして読む。
#[tokio::test]
async fn a_tilde_in_the_source_path_means_the_home_folder() {
    let (_, router) = fixture();
    let missing = format!("~/madake-missing-{}.mdkproj", Uuid::new_v4());
    let expanded = missing.replacen('~', &dirs::home_dir().unwrap().to_string_lossy(), 1);
    for (uri, body) in [
        ("/api/v1/draft/source", json!({"source_path": missing})),
        ("/api/v1/draft/check", json!({"source_path": missing})),
        ("/api/v1/draft/check-sheet", json!({"source_path": missing, "sheet_id": Uuid::new_v4()})),
        ("/api/v1/draft/function-sheet", json!({"source_path": missing, "name": "A", "columns": [["U1"]]})),
    ] {
        let (status, reply) = post(&router, uri, body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{uri}");
        assert!(reply.to_string().contains(&expanded), "{uri}: {reply}");
    }
}

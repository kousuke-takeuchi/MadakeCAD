//! 重い読み取り (検証・シミュレーション・ネットリスト・帳票・書き出し) の途中でも編集できることのテスト。
//!
//! 計算に入ったところで止め ([`SharedDoc::set_derived_hook`])、その間に編集が終わることを確かめる。
//! 画面のIPCは、Link APIやMCPと同じ [`SharedDoc`] のメソッドを呼ぶ。

use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use madake_agent::tools::ToolBridge;
use madake_core::{Command, Engine, Project};
use madake_mcp::derived::{Key, Phase};
use madake_mcp::tool_bridge::McpToolBridge;
use madake_mcp::{SharedDoc, SharedParts};
use serde_json::{json, Value};
use uuid::Uuid;

/// 相手の操作が終わらないときに試験を止めるまでの時間 (待つためのsleepではない)。
const GIVE_UP: Duration = Duration::from_secs(20);

fn setup() -> (SharedDoc, SharedParts, Router) {
    crate::isolate_user_folders();
    let doc = SharedDoc::new(Engine::new(Project::new("計算中の編集")));
    let agent = madake_mcp::agent::manager(&doc, 9310);
    let parts = madake_mcp::open_parts(&temp("sqlite")).expect("部品DB");
    let router = madake_mcp::link_api::router(doc.clone(), agent, parts.clone());
    (doc, parts, router)
}

fn temp(extension: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("madake-derived-{}.{extension}", Uuid::new_v4()))
}

async fn call(router: Router, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json")
        .body(body.map_or_else(Body::empty, |v| Body::from(v.to_string())))
        .unwrap();
    let response = router.oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

use tower::ServiceExt;

/// `work`が計算に入ったところで止めて編集し、編集が終わってから計算を進めて`work`の結果を返す。
async fn edit_while_computing<T: Send + 'static>(
    doc: &SharedDoc,
    work: impl std::future::Future<Output = T> + Send + 'static,
) -> T {
    let (started_tx, mut started) = tokio::sync::mpsc::unbounded_channel();
    let (release_tx, release_rx) = std::sync::mpsc::channel::<()>();
    let release_rx = Mutex::new(Some(release_rx));
    doc.set_derived_hook(move |phase, _: &Key| {
        if phase == Phase::Computing {
            // 止めるのは最初の1回だけ
            if let Some(release) = release_rx.lock().unwrap().take() {
                started_tx.send(()).unwrap();
                let _ = release.recv();
            }
        }
    });
    let running = tokio::spawn(work);
    tokio::time::timeout(GIVE_UP, started.recv()).await.expect("計算が始まらない");
    let editing = doc.clone();
    let edit = tokio::task::spawn_blocking(move || {
        let sheet_id = editing.engine.lock().unwrap().project().sheets[0].id;
        editing.execute_user(Command::RenameSheet { sheet_id, name: Uuid::new_v4().to_string() }).unwrap();
    });
    tokio::time::timeout(GIVE_UP, edit).await.expect("計算中の編集が終わらない").unwrap();
    release_tx.send(()).unwrap();
    running.await.unwrap()
}

/// While the Link API is verifying, simulating, listing nets or writing reports and drawings, the drawing can still be edited.
/// Link APIで検証・シミュレーション・ネットリスト・帳票や図面の書き出しをしている間も、図面を編集できます。
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn link_api_reads_do_not_block_editing() {
    let requests: [(&str, &str, Option<Value>); 11] = [
        ("GET", "/api/v1/verify", None),
        ("GET", "/api/v1/verify/report", None),
        ("GET", "/api/v1/netlist", None),
        ("GET", "/api/v1/wire-numbers", None),
        ("GET", "/api/v1/terminals", None),
        ("POST", "/api/v1/export/wire-list", Some(json!({ "path": temp("csv") }))),
        ("POST", "/api/v1/export/report", Some(json!({ "path": temp("csv"), "kind": "xref", "format": "csv" }))),
        ("POST", "/api/v1/export/bom", Some(json!({ "path": temp("csv") }))),
        ("POST", "/api/v1/export/pdf-book", Some(json!({ "path": temp("pdf") }))),
        ("POST", "/api/v1/export/svg", Some(json!({ "path": temp("svg") }))),
        ("POST", "/api/v1/export/pdf", Some(json!({ "path": temp("pdf") }))),
    ];
    for (method, uri, body) in requests {
        let (doc, _, router) = setup();
        let (status, reply) = edit_while_computing(&doc, call(router, method, uri, body)).await;
        assert_eq!(status, StatusCode::OK, "{uri}: {reply}");
    }
}

/// A verification that was running while the drawing changed is reported with the revision it was computed from.
/// 検証の途中で図面が変わった場合、結果には計算した図面の版番号が付きます。
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_report_carries_the_revision_it_was_computed_from() {
    let (doc, _, router) = setup();
    let (_, before) = edit_while_computing(&doc, call(router.clone(), "GET", "/api/v1/verify/report", None)).await;
    assert_eq!(before["revision"], 0);
    let (_, after) = call(router, "GET", "/api/v1/verify/report", None).await;
    assert_eq!(after["revision"], 1);
}

/// While an agent's tool is verifying, listing nets or writing a report, the drawing can still be edited.
/// エージェントのツールが検証・ネットリスト・帳票の書き出しをしている間も、図面を編集できます。
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn mcp_tool_reads_do_not_block_editing() {
    let calls = [
        ("run_verification", json!({})),
        ("get_netlist", json!({})),
        ("get_project", json!({})),
        ("list_terminal_blocks", json!({})),
        ("export_wire_list", json!({ "path": temp("csv") })),
        ("export_report", json!({ "path": temp("csv"), "kind": "wire-list", "format": "csv" })),
        ("export_svg", json!({ "path": temp("svg") })),
    ];
    for (name, input) in calls {
        let (doc, parts, _) = setup();
        let bridge = Arc::new(McpToolBridge::new(doc.clone(), parts));
        // get_projectは写しを取るだけなので、計算の場面を通らない
        if name == "get_project" {
            assert!(!bridge.call(name, input).await.is_error);
            continue;
        }
        let outcome = edit_while_computing(&doc, async move { bridge.call(name, input).await }).await;
        assert!(!outcome.is_error, "{name}: {}", outcome.content);
    }
}

/// The wire numbers of a sheet asked over the Link API include a number borrowed from another sheet, and follow an edit made on that other sheet.
/// Link APIで問い合わせたシートの線番には別のシートから借りる番号が入り、そのシートを編集すると答えも変わります。
#[tokio::test]
async fn borrowed_wire_numbers_follow_edits_on_the_other_sheet() {
    let (doc, _, router) = setup();
    let run = |value: Value| doc.execute_user(serde_json::from_value(value).unwrap()).unwrap();
    run(json!({"type": "add_sheet", "name": "S2", "size": "A3", "orientation": "Landscape"}));
    let sheets: Vec<Uuid> = doc.snapshot().project.sheets.iter().map(|s| s.id).collect();
    let wires = [Uuid::new_v4(), Uuid::new_v4()];
    let labels = [Uuid::new_v4(), Uuid::new_v4()];
    for (sheet_id, wire) in sheets.iter().zip(wires) {
        run(json!({"type": "add_entity", "sheet_id": sheet_id, "entity": {"kind": "wire", "id": wire, "color": "red",
            "sq": 0.75, "points": [{"x": 20.0, "y": 20.0}, {"x": 60.0, "y": 20.0}]}}));
    }
    run(json!({"type": "set_wire_number", "anchors": [wires[0]], "text": "5", "state": "manual"}));
    let uri = format!("/api/v1/wire-numbers?sheet_id={}", sheets[1]);
    let ask = || async { call(router.clone(), "GET", &uri, None).await };
    assert_eq!(ask().await, (StatusCode::OK, json!([])));
    for (sheet_id, label) in sheets.iter().zip(labels) {
        run(json!({"type": "add_entity", "sheet_id": sheet_id, "entity": {"kind": "net_label", "id": label,
            "at": {"x": 20.0, "y": 20.0}, "name": "X", "rotation": 0}}));
    }
    let borrowed = json!([{"number": "5", "wire_ids": [wires[1]], "borrowing_wire_ids": [wires[1]]}]);
    assert_eq!(ask().await, (StatusCode::OK, borrowed));
    run(json!({"type": "delete_entities", "sheet_id": sheets[0], "ids": [labels[0]]}));
    assert_eq!(ask().await, (StatusCode::OK, json!([])));
}

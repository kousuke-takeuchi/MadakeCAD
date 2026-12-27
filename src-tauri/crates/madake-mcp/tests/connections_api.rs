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

fn id(n: u32) -> String {
    format!("00000000-0000-0000-0000-{n:012}")
}

/// 抵抗R1からR3のピン1を順につないだ1つのネットを描くコマンド (配線は101と102)。
fn chain_commands(sheet: &str) -> Value {
    let x = |n: u32| 50.0 * f64::from(n);
    let mut out: Vec<Value> = (1..=3)
        .map(|n| {
            json!({"type": "add_entity", "sheet_id": sheet, "entity": {"kind": "symbol", "id": id(500 + n),
                "symbol_id": "resistor", "at": {"x": x(n), "y": 200.0}, "reference": format!("R{n}")}})
        })
        .collect();
    for n in 1..=2 {
        let (a, b, y) = (x(n) - 7.5, x(n + 1) - 7.5, 210.0 + 5.0 * f64::from(n));
        out.push(json!({"type": "add_entity", "sheet_id": sheet, "entity": {"kind": "wire", "id": id(100 + n),
            "color": "red", "sq": 0.75, "points": [{"x": a, "y": 200.0}, {"x": a, "y": y}, {"x": b, "y": y}, {"x": b, "y": 200.0}]}}));
    }
    json!(out)
}

fn texts(view: &Value) -> Vec<&str> {
    view["terminals"].as_array().unwrap().iter().map(|t| t["text"].as_str().unwrap()).collect()
}

fn ends_in(view: &Value, order: [usize; 3]) -> Value {
    json!(order.map(|i| view["terminals"][i]["end"].clone()))
}

/// POST /api/v1/net-order lists the terminals of the net, previews an order without editing, and shows the order once it is set.
/// POST /api/v1/net-order はネットの端子を返し、図面を変えずに順を確かめ、指定した後はその順を返す。
#[tokio::test]
async fn the_order_route_reads_and_previews_an_order() {
    let router = setup();
    let sheet = id(1);
    assert_eq!(send(&router, "POST", "/api/v1/commands", chain_commands(&sheet)).await.0, StatusCode::OK);
    let ask = |extra: Value| {
        let mut body = json!({"sheet_id": sheet, "wire_id": id(101)});
        body.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        send(&router, "POST", "/api/v1/net-order", body)
    };
    let (status, drawn) = ask(json!({})).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!((texts(&drawn), &drawn["custom"]), (vec!["R1:1", "R2:1", "R3:1"], &json!(false)));

    let order = ends_in(&drawn, [0, 2, 1]);
    let (_, preview) = ask(json!({"order": order})).await;
    assert_eq!((texts(&preview), &preview["changed"], &preview["error"]), (vec!["R1:1", "R3:1", "R2:1"], &json!(1), &Value::Null));
    assert_eq!(ask(json!({})).await.1, drawn);

    let command = json!([{"type": "set_net_sequence", "ends": order}]);
    assert_eq!(send(&router, "POST", "/api/v1/commands", command).await.0, StatusCode::OK);
    let (_, set) = ask(json!({})).await;
    assert_eq!((texts(&set), &set["custom"]), (vec!["R1:1", "R3:1", "R2:1"], &json!(true)));
    assert_eq!(texts(&ask(json!({"reset": true})).await.1), ["R1:1", "R2:1", "R3:1"]);

    let (status, none) = send(&router, "POST", "/api/v1/net-order", json!({"sheet_id": sheet, "wire_id": id(999)})).await;
    assert_eq!((status, none), (StatusCode::OK, Value::Null));
}

/// An agent reads the order of a net, sets a new one, and gets the reason when an order leaves out a terminal.
/// エージェントはネットの接続順を読んで指定でき、端子の足りない順には理由が返る。
#[tokio::test]
async fn the_agent_tools_read_and_set_an_order() {
    let (doc, bridge) = agent_tools();
    let sheet = id(1);
    let drawn = bridge.call("execute_commands", json!({"commands": chain_commands(&sheet)})).await;
    assert!(!drawn.is_error, "{}", drawn.content);
    let request = json!({"sheet_id": sheet, "wire_id": id(102)});
    let read = bridge.call("get_net_order", request.clone()).await;
    assert!(!read.is_error, "{}", read.content);
    let view: Value = serde_json::from_str(&read.content).unwrap();

    let short = json!({"commands": [{"type": "set_net_sequence", "ends": [view["terminals"][0]["end"], view["terminals"][1]["end"]]}]});
    let refused = bridge.call("execute_commands", short).await;
    assert!(refused.is_error && refused.content.contains("すべて"), "{}", refused.content);
    let set = json!({"commands": [{"type": "set_net_sequence", "ends": ends_in(&view, [1, 0, 2])}]});
    let set = bridge.call("execute_commands", set).await;
    assert!(!set.is_error, "{}", set.content);
    let read: Value = serde_json::from_str(&bridge.call("get_net_order", request).await.content).unwrap();
    assert_eq!((texts(&read), &read["custom"]), (vec!["R2:1", "R1:1", "R3:1"], &json!(true)));
    doc.engine.lock().unwrap().undo().unwrap();
    assert!(doc.engine.lock().unwrap().project().net_sequences.is_empty());
}

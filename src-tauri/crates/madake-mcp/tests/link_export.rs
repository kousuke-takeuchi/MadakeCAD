//! Link APIのエクスポートエンドポイントのテスト(サーバーは立てずRouterへ直接流す)。

use std::path::{Path, PathBuf};
use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use madake_core::{Engine, Project};
use madake_mcp::SharedDoc;
use serde_json::{json, Value};
use tower::ServiceExt;

fn fake_claude() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../madake-agent/tests/fixtures")
        .join("fake_claude.sh")
}

/// テストごとに一意の部品DBパスを返す。並列テストがファイルを共有すると
/// スキーマ初期化(版チェック→INSERT)が非アトミックなためUNIQUE制約で落ちる。
fn unique_parts_db(tag: &str) -> std::path::PathBuf {
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let seq = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "madake-parts-{tag}-{}-{seq}.sqlite",
        std::process::id()
    ))
}

/// The REST parts endpoints support searching (sample data included), upserting, category filtering, deleting, and listing wire parts; a part with an unreadable rating is refused.
/// RESTの部品エンドポイントは検索(サンプル含む)・登録更新・カテゴリ絞り込み・削除・電線品番一覧に対応し、読み取れない定格を持つ部品の登録は断る。
#[tokio::test]
async fn parts_endpoints_search_upsert_delete() {
    let doc = SharedDoc::new(Engine::new(Project::new("部品テスト")));
    let agent = madake_mcp::agent::manager(&doc, 9310);
    agent.set_executable(Some(fake_claude()));
    let db_path = unique_parts_db("api");
    std::fs::remove_file(&db_path).ok();
    let parts = madake_mcp::open_parts(&db_path).expect("parts db");
    let router = madake_mcp::link_api::router(doc, Arc::clone(&agent), parts);

    let call = |method: &'static str, uri: String, body: Option<Value>| {
        let router = router.clone();
        async move {
            let mut b = Request::builder().method(method).uri(uri);
            if body.is_some() {
                b = b.header("content-type", "application/json");
            }
            let req = b
                .body(match body {
                    Some(v) => Body::from(v.to_string()),
                    None => Body::empty(),
                })
                .unwrap();
            let res = router.oneshot(req).await.unwrap();
            let status = res.status();
            let bytes = res.into_body().collect().await.unwrap().to_bytes();
            // エラーの本文は素の文字
            let text = || Value::String(String::from_utf8_lossy(&bytes).into_owned());
            (status, serde_json::from_slice::<Value>(&bytes).unwrap_or_else(|_| text()))
        }
    };

    // サンプルが検索できる
    let (status, body) = call("GET", "/api/v1/parts?query=MDK-FUSE".into(), None).await;
    assert_eq!(status, StatusCode::OK, "{body:?}");
    assert_eq!(body.as_array().unwrap().len(), 1);
    assert_eq!(body[0]["symbol_id"], "fuse");

    // 読み取れない定格を持つ部品は断り、登録しない
    let bad = json!({"part_no": "TEST-BAD-01", "symbol_id": "fuse", "ratings": {"rated_a": "3P 20A"}});
    let (status, body) = call("POST", "/api/v1/parts".into(), Some(bad)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body:?}");
    assert!(body.to_string().contains("rated_a"), "{body:?}");
    let (_, body) = call("GET", "/api/v1/parts?query=TEST-BAD-01".into(), None).await;
    assert_eq!(body.as_array().unwrap().len(), 0);

    // upsert → 検索でヒット
    let (status, _) = call(
        "POST",
        "/api/v1/parts".into(),
        Some(json!({
            "part_no": "TEST-PB-01", "name": "押しボタン", "category": "switch",
            "symbol_id": "pushbutton_no", "rated_current_a": 3.0
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, body) = call("GET", "/api/v1/parts?query=TEST-PB".into(), None).await;
    assert_eq!(body[0]["name"], "押しボタン");

    // カテゴリ絞り込み
    let (_, body) = call("GET", "/api/v1/parts?category=switch".into(), None).await;
    assert!(body.as_array().unwrap().iter().all(|p| p["category"] == "switch"));

    // 削除
    let (status, body) = call("DELETE", "/api/v1/parts/TEST-PB-01".into(), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["deleted"], true);
    let (_, body) = call("GET", "/api/v1/parts?query=TEST-PB".into(), None).await;
    assert!(body.as_array().unwrap().is_empty());

    // 電線品番マスタ
    let (status, body) = call("GET", "/api/v1/wire-parts".into(), None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(!body.as_array().unwrap().is_empty(), "電線サンプル");

    std::fs::remove_file(&db_path).ok();
}

/// GET /api/v1/verify returns the drawing's diagnostics as JSON (e.g. empty reference and unconnected pins).
/// GET /api/v1/verify は図面の診断(空参照・未接続ピンなど)をJSONで返す。
#[tokio::test]
async fn verify_returns_diagnostics() {
    let mut project = Project::new("検証テスト");
    // 参照記号なしの抵抗を1個置く → erc.empty_reference と erc.unconnected_pin が出る
    let sheet_id = project.sheets[0].id;
    let entity = madake_core::Entity::Symbol(madake_core::SymbolInstance {
        device: None,
        function: None,
        id: uuid::Uuid::new_v4(),
        symbol_id: "resistor".into(),
        at: madake_core::Point::new(100.0, 50.0),
        rotation: 0,
        mirror: false,
        reference: String::new(),
        value: String::new(),
        attrs: Default::default(),
    });
    project.sheets[0].entities.insert(entity.id(), entity);
    let doc = SharedDoc::new(Engine::new(project));
    let agent = madake_mcp::agent::manager(&doc, 9310);
    agent.set_executable(Some(fake_claude()));
    let parts = madake_mcp::open_parts(
        &unique_parts_db("export"),
    )
    .expect("parts db");
    let router = madake_mcp::link_api::router(doc, Arc::clone(&agent), parts);

    let request = Request::builder()
        .method("GET")
        .uri(format!("/api/v1/verify?sheet_id={sheet_id}"))
        .body(Body::empty())
        .unwrap();
    let response = router.oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let body: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    assert_eq!(status, StatusCode::OK, "{body:?}");
    let diags = body.as_array().expect("diagnostics array");
    let codes: Vec<&str> = diags.iter().filter_map(|d| d["code"].as_str()).collect();
    assert!(codes.contains(&"erc.empty_reference"), "{codes:?}");
    assert!(codes.contains(&"erc.unconnected_pin"), "{codes:?}");
}

/// GET /api/v1/verify/report returns the diagnostics together with the calculation state, its assumptions and the revision of the drawing it was calculated from.
/// GET /api/v1/verify/report は指摘と一緒に、回路計算の状態、計算の前提、計算したときの図面のrevisionを返す。
#[tokio::test]
async fn verify_report_returns_the_state_and_assumptions() {
    let mut project = Project::new("検証テスト");
    // 参照記号なしの抵抗を1個置く → erc.empty_reference と erc.unconnected_pin が出る
    let sheet_id = project.sheets[0].id;
    let entity = madake_core::Entity::Symbol(madake_core::SymbolInstance {
        device: None,
        function: None,
        id: uuid::Uuid::new_v4(),
        symbol_id: "resistor".into(),
        at: madake_core::Point::new(100.0, 50.0),
        rotation: 0,
        mirror: false,
        reference: String::new(),
        value: String::new(),
        attrs: Default::default(),
    });
    project.sheets[0].entities.insert(entity.id(), entity);
    let doc = SharedDoc::new(Engine::new(project));
    // 1回編集して、revisionを0から進めておく
    let revision = {
        let mut engine = doc.engine.lock().unwrap();
        engine
            .execute(madake_core::Command::RenameSheet { sheet_id, name: "検証".into() })
            .expect("rename");
        engine.revision()
    };
    assert!(revision > 0);
    let agent = madake_mcp::agent::manager(&doc, 9310);
    agent.set_executable(Some(fake_claude()));
    let parts = madake_mcp::open_parts(
        &unique_parts_db("export"),
    )
    .expect("parts db");
    let router = madake_mcp::link_api::router(doc, Arc::clone(&agent), parts);

    let request = Request::builder()
        .method("GET")
        .uri(format!("/api/v1/verify/report?sheet_id={sheet_id}"))
        .body(Body::empty())
        .unwrap();
    let response = router.oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let body: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    assert_eq!(status, StatusCode::OK, "{body:?}");
    // 電源のない図面なので、回路計算は実行せず、前提もない
    assert_eq!(body["solve"]["state"], "not_run", "{body:?}");
    assert_eq!(body["solve"]["cause"], "no_source", "{body:?}");
    assert_eq!(body["revision"], serde_json::json!(revision), "{body:?}");
    assert_eq!(body["assumptions"], serde_json::json!([]));
    let diags = body["diagnostics"].as_array().expect("diagnostics array");
    let codes: Vec<&str> = diags.iter().filter_map(|d| d["code"].as_str()).collect();
    assert!(codes.contains(&"erc.empty_reference"), "{codes:?}");
    assert!(codes.contains(&"erc.unconnected_pin"), "{codes:?}");
}

/// POST /api/v1/import/kicad replaces the open project with the converted schematic and returns a patch plus an import report.
/// POST /api/v1/import/kicad は開いているプロジェクトを変換結果で置き換え、patchとインポートレポートを返す。
#[tokio::test]
async fn import_kicad_replaces_project_and_reports() {
    let doc = SharedDoc::new(Engine::new(Project::new("元プロジェクト")));
    let agent = madake_mcp::agent::manager(&doc, 9310);
    agent.set_executable(Some(fake_claude()));
    let parts = madake_mcp::open_parts(
        &unique_parts_db("kicad"),
    )
    .expect("parts db");
    let router = madake_mcp::link_api::router(doc.clone(), Arc::clone(&agent), parts);

    let sch = std::env::temp_dir().join(format!("madake-import-{}.kicad_sch", std::process::id()));
    std::fs::write(
        &sch,
        r#"(kicad_sch (version 20250114) (paper "A4")
  (title_block (title "KiCadから"))
  (wire (pts (xy 10 10) (xy 50 10)))
  (symbol (lib_id "Device:R") (at 60 10 0)
    (property "Reference" "R9") (property "Value" "1k")))"#,
    )
    .unwrap();

    let request = Request::builder()
        .method("POST")
        .uri("/api/v1/import/kicad")
        .header("content-type", "application/json")
        .body(Body::from(
            json!({ "path": sch.to_string_lossy() }).to_string(),
        ))
        .unwrap();
    let response = router.oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let body: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    assert_eq!(status, StatusCode::OK, "{body:?}");
    assert_eq!(body["report"]["symbols"], 1);
    assert_eq!(body["report"]["wires"], 1);
    assert!(body["patch"]["revision"].is_number());

    let engine = doc.engine.lock().unwrap();
    assert_eq!(engine.project().sheets[0].title_block.title, "KiCadから");
    std::fs::remove_file(&sch).ok();
}

/// POST /api/v1/simulate/op solves the DC operating point and returns net voltages, component currents and rating findings; attribute overrides and shorts in the body change only that run, and a saved study case can be named by case_id (an unknown id is refused) (requires ngspice; skipped otherwise).
/// POST /api/v1/simulate/op はDC動作点を解き、ネット電圧・部品電流・定格超過を返す。本文の属性の置き換えと短絡はその1回だけに効き、保存した計算ケースは case_id で指定できる (無い id は断る)(ngspice必須。未導入時はスキップ)。
#[tokio::test]
async fn simulate_op_returns_result() {
    if madake_core::ngspice::find_ngspice().is_none() {
        eprintln!("ngspice未検出のためスキップ");
        return;
    }
    let mut project = Project::new("simテスト");
    let sheet_id = project.sheets[0].id;
    // battery + lamp(2A) を直結した最小回路
    let bt = madake_core::Entity::Symbol(madake_core::SymbolInstance {
        device: None,
        function: None,
        id: uuid::Uuid::new_v4(),
        symbol_id: "battery".into(),
        at: madake_core::Point::new(60.0, 100.0),
        rotation: 0,
        mirror: false,
        reference: "BT1".into(),
        value: "DC24V".into(),
        attrs: Default::default(),
    });
    let mut attrs = std::collections::BTreeMap::new();
    attrs.insert("current_a".to_string(), "2".to_string());
    let lamp = madake_core::Entity::Symbol(madake_core::SymbolInstance {
        device: None,
        function: None,
        id: uuid::Uuid::new_v4(),
        symbol_id: "lamp".into(),
        at: madake_core::Point::new(110.0, 100.0),
        rotation: 0,
        mirror: false,
        reference: "L1".into(),
        value: String::new(),
        attrs,
    });
    let w1 = madake_core::Entity::Wire(madake_core::Wire {
        dashed: false,
        weight_mm: None,
        id: uuid::Uuid::new_v4(),
        points: vec![madake_core::Point::new(67.5, 100.0), madake_core::Point::new(102.5, 100.0)],
        color: "red".into(),
        sq: 0.75,
        length_m: None,
        length_source: Default::default(),
        part_no: None,
        net: None,
        net_fixed: false,
        number: None,
        net_name: None,
    });
    let w2 = madake_core::Entity::Wire(madake_core::Wire {
        dashed: false,
        weight_mm: None,
        id: uuid::Uuid::new_v4(),
        points: vec![
            madake_core::Point::new(117.5, 100.0),
            madake_core::Point::new(130.0, 100.0),
            madake_core::Point::new(130.0, 130.0),
            madake_core::Point::new(52.5, 130.0),
            madake_core::Point::new(52.5, 100.0),
        ],
        color: "black".into(),
        sq: 0.75,
        length_m: None,
        length_source: Default::default(),
        part_no: None,
        net: None,
        net_fixed: false,
        number: None,
        net_name: None,
    });
    for e in [bt, lamp, w1, w2] {
        project.sheets[0].entities.insert(e.id(), e);
    }
    let _ = sheet_id;
    let doc = SharedDoc::new(Engine::new(project));
    let agent = madake_mcp::agent::manager(&doc, 9310);
    agent.set_executable(Some(fake_claude()));
    let parts = madake_mcp::open_parts(
        &unique_parts_db("sim"),
    )
    .expect("parts db");
    let router = madake_mcp::link_api::router(doc, Arc::clone(&agent), parts);

    let request = Request::builder()
        .method("POST")
        .uri("/api/v1/simulate/op")
        .header("content-type", "application/json")
        .body(Body::from(json!({ "open_switches": [] }).to_string()))
        .unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let body: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    assert_eq!(status, StatusCode::OK, "{body:?}");
    assert_eq!(body["voltage"], 24.0);
    // 計算したときの図面のrevisionが付く (画面が結果の古さを判定するのに使う)
    assert!(body["revision"].is_u64(), "{body:?}");
    let l1_amps = |body: &Value| {
        body["components"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["reference"] == "L1")
            .expect("L1")["amps"]
            .as_f64()
            .unwrap()
    };
    let amps = l1_amps(&body);
    assert!((amps - 2.0).abs() < 0.05, "{amps}");
    assert!(body["findings"].as_array().is_some(), "{body:?}");

    // 条件付き: L1 の電流を 4A に置き換え、図面に無いネットの短絡は注意になる
    let request = Request::builder()
        .method("POST")
        .uri("/api/v1/simulate/op")
        .header("content-type", "application/json")
        .body(Body::from(
            json!({ "overrides": { "L1": { "current_a": "4" } }, "shorts": ["NOPE"] }).to_string(),
        ))
        .unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let body: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    let amps = l1_amps(&body);
    assert!((amps - 4.0).abs() < 0.1, "{amps}");
    let warnings = body["warnings"].to_string();
    assert!(warnings.contains("NOPE"), "{warnings}");

    // 計算ケース: /commands で保存し、case_id で計算する。無い id は 400
    let case_id = uuid::Uuid::new_v4();
    let post = |uri: &'static str, v: Value| {
        let router = router.clone();
        async move {
            let req = Request::builder()
                .method("POST")
                .uri(uri)
                .header("content-type", "application/json")
                .body(Body::from(v.to_string()))
                .unwrap();
            let res = router.oneshot(req).await.unwrap();
            let status = res.status();
            let bytes = res.into_body().collect().await.unwrap().to_bytes();
            (status, serde_json::from_slice::<Value>(&bytes).unwrap_or(Value::Null))
        }
    };
    let (status, _) = post(
        "/api/v1/commands",
        json!([{ "type": "set_sim_case", "case": { "id": case_id, "name": "Lamp 4A", "overrides": { "L1": { "current_a": "4" } } } }]),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, body) = post("/api/v1/simulate/op", json!({ "case_id": case_id })).await;
    assert_eq!(status, StatusCode::OK, "{body:?}");
    let amps = l1_amps(&body);
    assert!((amps - 4.0).abs() < 0.1, "{amps}");
    let (status, _) = post("/api/v1/simulate/op", json!({ "case_id": uuid::Uuid::new_v4() })).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

/// POST /api/v1/export/pdf writes a valid PDF file to the requested path.
/// POST /api/v1/export/pdf は指定パスへ正しいPDFファイルを書き出す。
#[tokio::test]
async fn export_pdf_writes_pdf_file() {
    let doc = SharedDoc::new(Engine::new(Project::new("PDFテスト")));
    let agent = madake_mcp::agent::manager(&doc, 9310);
    agent.set_executable(Some(fake_claude()));
    let parts = madake_mcp::open_parts(
        &unique_parts_db("export"),
    )
    .expect("parts db");
    let router = madake_mcp::link_api::router(doc, Arc::clone(&agent), parts);

    let dir = std::env::temp_dir().join(format!("madake-pdf-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("out.pdf");

    let request = Request::builder()
        .method("POST")
        .uri("/api/v1/export/pdf")
        .header("content-type", "application/json")
        .body(Body::from(
            json!({ "path": out.to_string_lossy() }).to_string(),
        ))
        .unwrap();
    let response = router.oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let body: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    assert_eq!(status, StatusCode::OK, "{body:?}");
    assert_eq!(body["written"], json!(out.to_string_lossy()));

    let pdf = std::fs::read(&out).unwrap();
    assert!(pdf.starts_with(b"%PDF-"));
    std::fs::remove_dir_all(&dir).ok();
}

/// POST /api/v1/export/dxf and /export/kicad write the sheet as DXF and .kicad_sch, and POST /api/v1/import/dxf reads the DXF back into a project with an import report.
/// POST /api/v1/export/dxf と /export/kicad はシートをDXFと.kicad_schへ書き出し、POST /api/v1/import/dxf はそのDXFをインポートレポート付きでプロジェクトへ読み戻す。
#[tokio::test]
async fn export_dxf_kicad_and_import_dxf_round_trip() {
    let project = Project::new("DXFテスト");
    let sheet_id = project.sheets[0].id;
    let doc = SharedDoc::new(Engine::new(project));
    doc.engine
        .lock()
        .unwrap()
        .execute(madake_core::Command::AddEntity {
            sheet_id,
            entity: madake_core::Entity::Symbol(madake_core::SymbolInstance {
                device: None,
                function: None,
                id: uuid::Uuid::new_v4(),
                symbol_id: "resistor".into(),
                at: madake_core::Point::new(100.0, 100.0),
                rotation: 0,
                mirror: false,
                reference: "R1".into(),
                value: "1k".into(),
                attrs: Default::default(),
            }),
        })
        .unwrap();
    let agent = madake_mcp::agent::manager(&doc, 9310);
    agent.set_executable(Some(fake_claude()));
    let parts = madake_mcp::open_parts(&unique_parts_db("dxf")).expect("parts db");
    let router = madake_mcp::link_api::router(doc.clone(), Arc::clone(&agent), parts);

    let dir = std::env::temp_dir().join(format!("madake-dxf-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let call = |uri: &'static str, body: Value| {
        let router = router.clone();
        async move {
            let req = Request::builder()
                .method("POST")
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

    let dxf_path = dir.join("sheet.dxf");
    let (status, body) = call("/api/v1/export/dxf", json!({ "path": dxf_path.to_string_lossy() })).await;
    assert_eq!(status, StatusCode::OK, "{body:?}");
    let dxf = std::fs::read_to_string(&dxf_path).unwrap();
    assert!(dxf.contains("AC1015") && dxf.contains("MDK_resistor"), "{dxf}");

    let sch_path = dir.join("sheet.kicad_sch");
    let (status, body) = call(
        "/api/v1/export/kicad",
        json!({ "sheet_id": sheet_id, "path": sch_path.to_string_lossy() }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body:?}");
    let sch = std::fs::read_to_string(&sch_path).unwrap();
    assert!(sch.starts_with("(kicad_sch") && sch.contains("MadakeCAD:resistor"), "{sch}");

    let (status, body) = call("/api/v1/import/dxf", json!({ "path": dxf_path.to_string_lossy() })).await;
    assert_eq!(status, StatusCode::OK, "{body:?}");
    assert_eq!(body["report"]["symbols"], 1);
    assert!(body["patch"]["revision"].is_number());
    {
        let engine = doc.engine.lock().unwrap();
        let refs: Vec<String> = engine.project().sheets[0]
            .entities
            .values()
            .filter_map(|e| match e {
                madake_core::Entity::Symbol(s) => Some(s.reference.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(refs, vec!["R1"]);
    }

    let (status, body) = call("/api/v1/export/kicad", json!({ "sheet_id": uuid::Uuid::nil(), "path": sch_path.to_string_lossy() })).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body:?}");
    std::fs::remove_dir_all(&dir).ok();
}

/// POST /api/v1/variants/start copies the sheet once per variant (one undo step) and returns each copy's id map; /variants/finish with a chosen sheet writes it back under the original ids and removes the copies, with null it only removes them; a count outside 1..=4 is rejected.
/// POST /api/v1/variants/start はシートを案の数だけ複製し(undo1回)、案ごとのid対応表を返す。/variants/finish は選んだ案を元idのまま元シートへ写し戻して複製を消し、nullなら複製を消すだけ。1〜4以外の数は拒否される。
#[tokio::test]
async fn variants_start_and_finish_round_trip() {
    let mut project = Project::new("案テスト");
    let sheet_id = project.sheets[0].id;
    let symbol_id = uuid::Uuid::new_v4();
    project.sheets[0].entities.insert(
        symbol_id,
        madake_core::Entity::Symbol(madake_core::SymbolInstance {
            device: None,
            function: None,
            id: symbol_id,
            symbol_id: "resistor".into(),
            at: madake_core::Point::new(100.0, 100.0),
            rotation: 0,
            mirror: false,
            reference: "R1".into(),
            value: "1k".into(),
            attrs: Default::default(),
        }),
    );
    let doc = SharedDoc::new(Engine::new(project));
    let agent = madake_mcp::agent::manager(&doc, 9310);
    agent.set_executable(Some(fake_claude()));
    let parts = madake_mcp::open_parts(&unique_parts_db("variants")).expect("parts db");
    let router = madake_mcp::link_api::router(doc.clone(), Arc::clone(&agent), parts);
    let call = |uri: &'static str, body: Value| {
        let router = router.clone();
        async move {
            let req = Request::builder()
                .method("POST")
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

    let (status, body) = call("/api/v1/variants/start", json!({ "sheet_id": sheet_id, "count": 5 })).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body:?}");

    let (status, body) = call("/api/v1/variants/start", json!({ "sheet_id": sheet_id, "count": 2 })).await;
    assert_eq!(status, StatusCode::OK, "{body:?}");
    let run = body["run"].clone();
    assert_eq!(run["variants"].as_array().unwrap().len(), 2);
    assert_eq!(run["variants"][0]["label"], "案A");
    let variant_sheet: uuid::Uuid = serde_json::from_value(run["variants"][0]["sheet_id"].clone()).unwrap();
    let copy_symbol: uuid::Uuid =
        serde_json::from_value(run["variants"][0]["id_map"][symbol_id.to_string()].clone()).unwrap();
    assert_eq!(doc.engine.lock().unwrap().project().sheets.len(), 3);

    // 案Aでシンボルを動かす
    let mut moved = doc.engine.lock().unwrap().project().sheet(variant_sheet).unwrap().entities[&copy_symbol].clone();
    if let madake_core::Entity::Symbol(s) = &mut moved {
        s.at = madake_core::Point::new(150.0, 100.0);
    }
    let (status, _) = call(
        "/api/v1/commands",
        json!([{ "type": "update_entity", "sheet_id": variant_sheet, "entity": moved }]),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let mut finish = run.clone();
    finish["chosen_sheet_id"] = json!(variant_sheet);
    let (status, body) = call("/api/v1/variants/finish", finish).await;
    assert_eq!(status, StatusCode::OK, "{body:?}");
    {
        let engine = doc.engine.lock().unwrap();
        assert_eq!(engine.project().sheets.len(), 1);
        let madake_core::Entity::Symbol(s) = &engine.project().sheets[0].entities[&symbol_id] else { panic!() };
        assert_eq!(s.at.x, 150.0, "元idのまま案の位置になる");
    }
    doc.undo().unwrap();
    assert_eq!(doc.engine.lock().unwrap().project().sheets.len(), 3, "採用はundo1回");

    let mut discard = run.clone();
    discard["chosen_sheet_id"] = Value::Null;
    let (status, body) = call("/api/v1/variants/finish", discard).await;
    assert_eq!(status, StatusCode::OK, "{body:?}");
    assert_eq!(doc.engine.lock().unwrap().project().sheets.len(), 1);
}

/// POST /api/v1/variants/finish refuses a run whose copies no longer exist, a chosen sheet that is not one of the copies, and adopting after the original sheet was edited by hand during the comparison; discarding still works, and a count of 0 is rejected at start.
/// POST /api/v1/variants/finish は、複製がもう無い実行・案に含まれない採用先・比較中に元シートを手編集した後の採用を断る。破棄はそれでも通り、開始の案の数0も拒否される。
#[tokio::test]
async fn variants_finish_refuses_a_run_that_no_longer_matches_the_drawing() {
    let mut project = Project::new("案の検証テスト");
    let sheet_id = project.sheets[0].id;
    let symbol_id = uuid::Uuid::new_v4();
    project.sheets[0].entities.insert(
        symbol_id,
        madake_core::Entity::Symbol(madake_core::SymbolInstance {
            device: None,
            function: None,
            id: symbol_id,
            symbol_id: "resistor".into(),
            at: madake_core::Point::new(100.0, 100.0),
            rotation: 0,
            mirror: false,
            reference: "R1".into(),
            value: "1k".into(),
            attrs: Default::default(),
        }),
    );
    let doc = SharedDoc::new(Engine::new(project));
    let agent = madake_mcp::agent::manager(&doc, 9310);
    agent.set_executable(Some(fake_claude()));
    let parts = madake_mcp::open_parts(&unique_parts_db("variants_validate")).expect("parts db");
    let router = madake_mcp::link_api::router(doc.clone(), Arc::clone(&agent), parts);
    let call = |uri: &'static str, body: Value| {
        let router = router.clone();
        async move {
            let req = Request::builder()
                .method("POST")
                .uri(uri)
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .unwrap();
            let res = router.oneshot(req).await.unwrap();
            let status = res.status();
            let bytes = res.into_body().collect().await.unwrap().to_bytes();
            (
                status,
                serde_json::from_slice::<Value>(&bytes).unwrap_or(Value::Null),
            )
        }
    };

    let (status, body) =
        call("/api/v1/variants/start", json!({ "sheet_id": sheet_id, "count": 0 })).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body:?}");

    let (status, body) =
        call("/api/v1/variants/start", json!({ "sheet_id": sheet_id, "count": 2 })).await;
    assert_eq!(status, StatusCode::OK, "{body:?}");
    let run = body["run"].clone();
    assert!(
        run["original_digest"].as_str().is_some_and(|s| !s.is_empty()),
        "元シートの指紋が返る: {run:?}"
    );
    let variant_sheet: uuid::Uuid =
        serde_json::from_value(run["variants"][0]["sheet_id"].clone()).unwrap();

    // 案シートが実在しない実行
    let mut gone = run.clone();
    gone["variants"][1]["sheet_id"] = json!(uuid::Uuid::new_v4());
    gone["chosen_sheet_id"] = Value::Null;
    let (status, body) = call("/api/v1/variants/finish", gone).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body:?}");
    assert_eq!(
        doc.engine.lock().unwrap().project().sheets.len(),
        3,
        "断ったので図面は動かない"
    );

    // 採用先が案に含まれない
    let mut wrong = run.clone();
    wrong["chosen_sheet_id"] = json!(sheet_id);
    let (status, body) = call("/api/v1/variants/finish", wrong).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body:?}");

    // 比較中に元シートを手編集 → 採用は断られる
    let mut moved = doc.engine.lock().unwrap().project().sheet(sheet_id).unwrap().entities
        [&symbol_id]
        .clone();
    if let madake_core::Entity::Symbol(s) = &mut moved {
        s.at = madake_core::Point::new(300.0, 200.0);
    }
    let (status, _) = call(
        "/api/v1/commands",
        json!([{ "type": "update_entity", "sheet_id": sheet_id, "entity": moved }]),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let mut adopt = run.clone();
    adopt["chosen_sheet_id"] = json!(variant_sheet);
    let (status, body) = call("/api/v1/variants/finish", adopt).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body:?}");
    {
        let engine = doc.engine.lock().unwrap();
        let madake_core::Entity::Symbol(s) = &engine.project().sheet(sheet_id).unwrap().entities
            [&symbol_id]
        else {
            panic!()
        };
        assert_eq!(s.at.x, 300.0, "手編集が残る");
    }

    // 破棄は手編集後でも通る
    let mut discard = run.clone();
    discard["chosen_sheet_id"] = Value::Null;
    let (status, body) = call("/api/v1/variants/finish", discard).await;
    assert_eq!(status, StatusCode::OK, "{body:?}");
    assert_eq!(doc.engine.lock().unwrap().project().sheets.len(), 1);
}

/// POST /api/v1/export/pdf-book writes one PDF holding the cover, every sheet and the requested reports.
/// POST /api/v1/export/pdf-book は表紙・全シート・指定した帳票を1つのPDFにまとめて書き出す。
#[tokio::test]
async fn export_pdf_book_writes_cover_sheets_and_reports() {
    let doc = SharedDoc::new(Engine::new(Project::new("PDF一括テスト")));
    let agent = madake_mcp::agent::manager(&doc, 9310);
    agent.set_executable(Some(fake_claude()));
    let parts = madake_mcp::open_parts(
        &unique_parts_db("book"),
    )
    .expect("parts db");
    let router = madake_mcp::link_api::router(doc, Arc::clone(&agent), parts);

    let dir = std::env::temp_dir().join(format!("madake-pdf-book-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("book.pdf");

    let request = Request::builder()
        .method("POST")
        .uri("/api/v1/export/pdf-book")
        .header("content-type", "application/json")
        .body(Body::from(
            json!({
                "path": out.to_string_lossy(),
                "include_reports": ["wire-list", "bom"],
            })
            .to_string(),
        ))
        .unwrap();
    let response = router.oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let body: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    assert_eq!(status, StatusCode::OK, "{body:?}");
    assert_eq!(body["written"], json!(out.to_string_lossy()));
    // 新規プロジェクト = 表紙 + シート1枚 + 帳票2ページ
    assert_eq!(body["pages"], json!(4));

    let pdf = std::fs::read(&out).unwrap();
    assert!(pdf.starts_with(b"%PDF-"));
    std::fs::remove_dir_all(&dir).ok();
}

/// The terminal endpoints list the terminal blocks of the drawing and return one block's chart and check result.
/// 端子台エンドポイントは図面の端子台を一覧し、1台のチャートとチェック結果を返す。
#[tokio::test]
async fn terminal_endpoints_list_chart_and_check() {
    let mut project = Project::new("端子台API");
    let tb_id = uuid::Uuid::new_v4();
    let mut attrs = std::collections::BTreeMap::new();
    attrs.insert("jumpers".to_string(), "1-2".to_string());
    project.sheets[0].entities.insert(
        tb_id,
        madake_core::Entity::Symbol(madake_core::SymbolInstance {
            device: None,
            function: None,
            id: tb_id,
            symbol_id: "terminal_block_4p".into(),
            at: madake_core::Point::new(100.0, 100.0),
            rotation: 0,
            mirror: false,
            reference: "TB1".into(),
            value: String::new(),
            attrs,
        }),
    );
    let doc = SharedDoc::new(Engine::new(project));
    let agent = madake_mcp::agent::manager(&doc, 9310);
    agent.set_executable(Some(fake_claude()));
    let parts = madake_mcp::open_parts(
        &unique_parts_db("tb"),
    )
    .expect("parts db");
    let router = madake_mcp::link_api::router(doc, Arc::clone(&agent), parts);

    let get = |uri: String| {
        let router = router.clone();
        async move {
            let req = Request::builder().method("GET").uri(uri).body(Body::empty()).unwrap();
            let res = router.oneshot(req).await.unwrap();
            let status = res.status();
            let bytes = res.into_body().collect().await.unwrap().to_bytes();
            (status, serde_json::from_slice::<Value>(&bytes).unwrap_or(Value::Null))
        }
    };

    // 一覧: 参照記号・極数・ジャンパ指定が出る
    let (status, body) = get("/api/v1/terminals".into()).await;
    assert_eq!(status, StatusCode::OK, "{body:?}");
    assert_eq!(body.as_array().unwrap().len(), 1);
    assert_eq!(body[0]["reference"], "TB1");
    assert_eq!(body[0]["terminal_count"], 4);
    assert_eq!(body[0]["jumpers"], "1-2");
    assert_eq!(body[0]["entity_id"], json!(tb_id.to_string()));

    // チャート: 端子4行
    let (status, chart) = get(format!("/api/v1/terminals/chart?entity_id={tb_id}")).await;
    assert_eq!(status, StatusCode::OK, "{chart:?}");
    assert_eq!(chart["rows"].as_array().unwrap().len(), 4);

    // チェック: 未結線なので予備端子の情報が出る
    let (status, diags) = get(format!("/api/v1/terminals/check?entity_id={tb_id}")).await;
    assert_eq!(status, StatusCode::OK, "{diags:?}");
    assert!(!diags.as_array().unwrap().is_empty(), "{diags:?}");

    // 端子台でないidは400
    let (status, _) = get(format!("/api/v1/terminals/chart?entity_id={}", uuid::Uuid::new_v4())).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

/// POST /api/v1/export/report writes one report as CSV or as framed PDF pages, and refuses CSV for the graphical terminal diagram.
/// POST /api/v1/export/report は帳票1種をCSVまたは図枠付きPDFで書き出し、図面である端子接続図のCSVは拒否する。
#[tokio::test]
async fn export_report_writes_csv_and_pdf_per_report() {
    let doc = SharedDoc::new(Engine::new(Project::new("帳票API")));
    let agent = madake_mcp::agent::manager(&doc, 9310);
    agent.set_executable(Some(fake_claude()));
    let parts = madake_mcp::open_parts(
        &unique_parts_db("report"),
    )
    .expect("parts db");
    let router = madake_mcp::link_api::router(doc, Arc::clone(&agent), parts);

    let dir = std::env::temp_dir().join(format!("madake-report-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();

    let post = |body: Value| {
        let router = router.clone();
        async move {
            let req = Request::builder()
                .method("POST")
                .uri("/api/v1/export/report")
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .unwrap();
            let res = router.oneshot(req).await.unwrap();
            let status = res.status();
            let bytes = res.into_body().collect().await.unwrap().to_bytes();
            (status, serde_json::from_slice::<Value>(&bytes).unwrap_or(Value::Null))
        }
    };

    // From-To電線リストのCSV
    let csv_path = dir.join("wire-list.csv");
    let (status, body) = post(json!({
        "path": csv_path.to_string_lossy(), "kind": "wire-list", "format": "csv"
    }))
    .await;
    assert_eq!(status, StatusCode::OK, "{body:?}");
    let csv = std::fs::read_to_string(&csv_path).unwrap();
    assert!(csv.starts_with("\u{feff}シート,From,To,"), "{csv}");

    // クロスリファレンス表の図面シートPDF
    let pdf_path = dir.join("xref.pdf");
    let (status, body) = post(json!({
        "path": pdf_path.to_string_lossy(), "kind": "xref", "format": "pdf"
    }))
    .await;
    assert_eq!(status, StatusCode::OK, "{body:?}");
    assert_eq!(body["count"], json!(1));
    assert!(std::fs::read(&pdf_path).unwrap().starts_with(b"%PDF-"));

    // 端子接続図はグラフィカルなのでCSV不可
    let (status, _) = post(json!({
        "path": dir.join("tb.csv").to_string_lossy(), "kind": "terminal-diagram", "format": "csv"
    }))
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    std::fs::remove_dir_all(&dir).ok();
}

/// POST /api/v1/export/report fills the BOM's maker, name, price, amount and purchase columns from the parts database, and leaves them empty for a part number the database does not know.
/// POST /api/v1/export/report の部品表は、部品DBからメーカ・品名・単価・金額・購入先の欄を埋め、部品DBに無い型番ではそれらを空欄にする。
#[tokio::test]
async fn export_report_bom_looks_part_numbers_up_in_the_parts_database() {
    use madake_core::geometry::Point;
    use madake_core::model::{Entity, SymbolInstance};
    let mut engine = Engine::new(Project::new("BOM引き当て"));
    let sheet_id = engine.project().sheets[0].id;
    for (reference, value) in [("K1", "TEST-BOM-01"), ("K2", "TEST-BOM-01"), ("K3", "TEST-BOM-99")] {
        let entity = Entity::Symbol(SymbolInstance {
            device: None,
            function: None,
            id: uuid::Uuid::new_v4(),
            symbol_id: "relay_coil".into(),
            at: Point::new(50.0, 50.0),
            rotation: 0,
            mirror: false,
            reference: reference.into(),
            value: value.into(),
            attrs: Default::default(),
        });
        engine.execute(madake_core::Command::AddEntity { sheet_id, entity }).unwrap();
    }
    let doc = SharedDoc::new(engine);
    let agent = madake_mcp::agent::manager(&doc, 9310);
    agent.set_executable(Some(fake_claude()));
    let parts = madake_mcp::open_parts(&unique_parts_db("bom")).expect("parts db");
    parts
        .lock()
        .unwrap()
        .upsert_part(&madake_core::parts::Part {
            part_no: "TEST-BOM-01".into(),
            maker: "MakerR".into(),
            name: "Relay".into(),
            price: Some(1500.0),
            currency: "JPY".into(),
            purchase_url: "https://example.com/relay".into(),
            ..Default::default()
        })
        .unwrap();
    let router = madake_mcp::link_api::router(doc, Arc::clone(&agent), parts);

    let dir = std::env::temp_dir().join(format!("madake-bom-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let csv_path = dir.join("bom.csv");
    let req = Request::builder()
        .method("POST")
        .uri("/api/v1/export/report")
        .header("content-type", "application/json")
        .body(Body::from(
            json!({ "path": csv_path.to_string_lossy(), "kind": "bom", "format": "csv" }).to_string(),
        ))
        .unwrap();
    let res = router.oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let csv = std::fs::read_to_string(&csv_path).unwrap();
    assert!(
        csv.contains(",\"K1, K2\",TEST-BOM-01,リレーコイル,2,MakerR,Relay,1500,JPY,3000,https://example.com/relay\n"),
        "{csv}"
    );
    assert!(csv.contains(",K3,TEST-BOM-99,リレーコイル,1,,,,,,\n"), "{csv}");
    assert!(csv.contains(",,合計,,,,単価未登録 1 行を除く,,JPY,3000,\n"), "{csv}");
    std::fs::remove_dir_all(&dir).ok();
}

/// Without include_reports the PDF book holds every report, and an empty list leaves them all out.
/// include_reports を省くと一括PDFに全部の帳票が付き、空の配列にすると帳票は付かない。
#[tokio::test]
async fn export_pdf_book_attaches_every_report_unless_told_otherwise() {
    let doc = SharedDoc::new(Engine::new(Project::new("PDF一括の既定")));
    let agent = madake_mcp::agent::manager(&doc, 9310);
    let parts = madake_mcp::open_parts(&unique_parts_db("book-default")).expect("parts db");
    let router = madake_mcp::link_api::router(doc.clone(), agent, parts);
    let dir = std::env::temp_dir().join(format!("madake-pdf-book-default-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("book.pdf");
    let all = {
        let engine = doc.engine.lock().unwrap();
        let options = madake_core::pdf::PdfBookOptions {
            include_reports: madake_core::report_sheet::ReportKind::ALL.to_vec(),
            cover: true,
        };
        madake_core::pdf::project_pdf_pages(engine.project(), &options).len()
    };
    for (extra, pages) in [(json!({}), all), (json!({ "include_reports": [] }), 2)] {
        let mut body = extra;
        body["path"] = json!(out.to_string_lossy());
        let request = Request::builder()
            .method("POST")
            .uri("/api/v1/export/pdf-book")
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        let response = router.clone().oneshot(request).await.unwrap();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let answer: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(answer["pages"], json!(pages), "{answer}");
    }
    assert!(all > 2);
}

/// POST /api/v1/simulate/op takes the devices to operate from the body and lists them in the result (requires ngspice; skipped otherwise).
/// POST /api/v1/simulate/op は本文の操作する機器を受け取り、結果に並べます (ngspice必須。未導入時はスキップ)。
#[tokio::test]
async fn simulate_op_takes_operated_devices() {
    if madake_core::ngspice::find_ngspice().is_none() {
        eprintln!("ngspice未検出のためスキップ");
        return;
    }
    let mut project = Project::new("simテスト");
    for (symbol_id, reference, value, y) in [("battery", "BT1", "DC24V", 100.0), ("switch_spst", "SW1", "", 150.0)] {
        let part = madake_core::Entity::Symbol(madake_core::SymbolInstance {
            device: None,
            function: None,
            id: uuid::Uuid::new_v4(),
            symbol_id: symbol_id.into(),
            at: madake_core::Point::new(60.0, y),
            rotation: 0,
            mirror: false,
            reference: reference.into(),
            value: value.into(),
            attrs: Default::default(),
        });
        project.sheets[0].entities.insert(part.id(), part);
    }
    let doc = SharedDoc::new(Engine::new(project));
    let agent = madake_mcp::agent::manager(&doc, 9310);
    agent.set_executable(Some(fake_claude()));
    let parts = madake_mcp::open_parts(&unique_parts_db("sim-operated")).expect("parts db");
    let router = madake_mcp::link_api::router(doc, Arc::clone(&agent), parts);

    let request = Request::builder()
        .method("POST")
        .uri("/api/v1/simulate/op")
        .header("content-type", "application/json")
        .body(Body::from(json!({ "operated": ["SW1"] }).to_string()))
        .unwrap();
    let response = router.oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let body: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    assert_eq!(status, StatusCode::OK, "{body:?}");
    assert_eq!(body["operated"], json!(["SW1"]));
}

/// POST /api/v1/simulate/voltage-drops returns the limit and one row per load with its supply voltage and drop (requires ngspice; skipped otherwise).
/// POST /api/v1/simulate/voltage-drops は限度と、負荷ごとの電源電圧と電圧降下を返します (ngspice必須。未導入時はスキップ)。
#[tokio::test]
async fn voltage_drops_returns_the_limit_and_the_loads() {
    if madake_core::ngspice::find_ngspice().is_none() {
        eprintln!("ngspice未検出のためスキップ");
        return;
    }
    let mut project = Project::new("vd");
    let part = |symbol_id: &str, reference: &str, value: &str, x: f64, attrs: &[(&str, &str)]| {
        madake_core::Entity::Symbol(madake_core::SymbolInstance {
            device: None,
            function: None,
            id: uuid::Uuid::new_v4(),
            symbol_id: symbol_id.into(),
            at: madake_core::Point::new(x, 100.0),
            rotation: 0,
            mirror: false,
            reference: reference.into(),
            value: value.into(),
            attrs: attrs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
        })
    };
    let wire = |points: &[(f64, f64)]| {
        madake_core::Entity::Wire(madake_core::Wire {
            id: uuid::Uuid::new_v4(),
            points: points.iter().map(|&(x, y)| madake_core::Point::new(x, y)).collect(),
            color: "red".into(),
            sq: 0.75,
            length_m: Some(2.0),
            length_source: Default::default(),
            part_no: None,
            net: None,
            dashed: false,
            weight_mm: None,
            net_fixed: false,
            number: None,
            net_name: None,
        })
    };
    for e in [
        part("battery", "BT1", "DC24V", 60.0, &[]),
        part("lamp", "L1", "", 110.0, &[("current_a", "1")]),
        wire(&[(67.5, 100.0), (102.5, 100.0)]),
        wire(&[(117.5, 100.0), (130.0, 100.0), (130.0, 130.0), (52.5, 130.0), (52.5, 100.0)]),
    ] {
        project.sheets[0].entities.insert(e.id(), e);
    }
    let doc = SharedDoc::new(Engine::new(project));
    let agent = madake_mcp::agent::manager(&doc, 9310);
    agent.set_executable(Some(fake_claude()));
    let parts = madake_mcp::open_parts(&unique_parts_db("voltage-drops")).expect("parts db");
    let router = madake_mcp::link_api::router(doc, Arc::clone(&agent), parts);
    let request = Request::builder()
        .method("POST")
        .uri("/api/v1/simulate/voltage-drops")
        .header("content-type", "application/json")
        .body(Body::from(json!({}).to_string()))
        .unwrap();
    let response = router.oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let body: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    assert_eq!(status, StatusCode::OK, "{body:?}");
    assert_eq!(body["limit_percent"], json!(3.0));
    assert_eq!(body["loads"][0]["reference"], json!("L1"));
    assert!(body["loads"][0]["drop"].as_f64().unwrap() > 0.0, "{body:?}");
}

/// POST /api/v1/import/dxf reads a Shift_JIS DXF file and keeps its Japanese text.
/// POST /api/v1/import/dxf はShift_JISのDXFファイルを読み込み、日本語の文字をそのまま保つ。
#[tokio::test]
async fn import_dxf_reads_a_shift_jis_file() {
    let doc = SharedDoc::new(Engine::new(Project::new("SJIS")));
    let agent = madake_mcp::agent::manager(&doc, 9310);
    agent.set_executable(Some(fake_claude()));
    let parts = madake_mcp::open_parts(&unique_parts_db("sjis")).expect("parts db");
    let router = madake_mcp::link_api::router(doc.clone(), Arc::clone(&agent), parts);

    let path = std::env::temp_dir().join(format!("madake-sjis-{}.dxf", std::process::id()));
    let mut bytes = b"0\nSECTION\n2\nENTITIES\n0\nTEXT\n8\nMISC\n10\n10\n20\n10\n40\n2.5\n1\n".to_vec();
    // 「制御」のShift_JIS
    bytes.extend_from_slice(&[0x90, 0xa7, 0x8c, 0xe4]);
    bytes.extend_from_slice(b"\n0\nENDSEC\n0\nEOF\n");
    std::fs::write(&path, bytes).unwrap();

    let req = Request::builder()
        .method("POST")
        .uri("/api/v1/import/dxf")
        .header("content-type", "application/json")
        .body(Body::from(json!({ "path": path.to_string_lossy() }).to_string()))
        .unwrap();
    let res = router.oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    std::fs::remove_file(&path).ok();
    let engine = doc.engine.lock().unwrap();
    assert!(engine.project().sheets[0]
        .entities
        .values()
        .any(|e| matches!(e, madake_core::Entity::Text(t) if t.text == "制御")));
}

/// Over REST one part can be read by its part number and only its 3D model path changed; an unregistered part number is refused.
/// RESTでは型番を指定して部品を1件読み、3Dモデルのパスだけを変更できます。登録のない型番は拒否します。
#[tokio::test]
async fn one_part_is_read_and_its_3d_model_is_set() {
    let doc = SharedDoc::new(Engine::new(Project::new("部品テスト")));
    let agent = madake_mcp::agent::manager(&doc, 9310);
    agent.set_executable(Some(fake_claude()));
    let db_path = unique_parts_db("model3d");
    std::fs::remove_file(&db_path).ok();
    let parts = madake_mcp::open_parts(&db_path).expect("parts db");
    let router = madake_mcp::link_api::router(doc, Arc::clone(&agent), parts);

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

    // スラッシュを含む型番は %2F で指定する
    let (status, _) = call("POST", "/api/v1/parts", json!({ "part_no": "TEST/RLY", "name": "リレー" })).await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = call("PUT", "/api/v1/parts/TEST%2FRLY/model-3d", json!({ "model_3d": "/models/r.step" })).await;
    assert_eq!(status, StatusCode::OK);
    let (_, body) = call("GET", "/api/v1/parts/TEST%2FRLY", Value::Null).await;
    assert_eq!(body["model_3d"], "/models/r.step");
    assert_eq!(body["name"], "リレー");

    let (status, body) = call("GET", "/api/v1/parts/SAMPLE0001", Value::Null).await;
    assert_eq!((status, body), (StatusCode::OK, Value::Null));
    let (status, _) = call("PUT", "/api/v1/parts/SAMPLE0001/model-3d", json!({ "model_3d": "/a.step" })).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

/// POST /api/v1/simulate/op without sheet_id returns every sheet's parts; with sheet_id it returns that sheet's parts, calculated with the source on another sheet (requires ngspice; skipped otherwise).
/// sheet_id の無い POST /api/v1/simulate/op は全シートの部品を返し、sheet_id を指定すると、別のシートの電源で計算したそのシートの部品を返します (ngspice必須。未導入時はスキップ)。
#[tokio::test]
async fn simulate_op_filters_the_project_result_by_sheet() {
    if madake_core::ngspice::find_ngspice().is_none() {
        eprintln!("ngspice未検出のためスキップ");
        return;
    }
    let mut project = Project::new("simテスト");
    project.sheets.push(madake_core::Sheet::new("2", madake_core::PaperSize::A3, madake_core::Orientation::Landscape));
    let second = project.sheets[1].id;
    for (index, symbol_id, reference, value, pins) in
        [(0, "battery", "BT1", "DC24V", ["1", "2"]), (1, "lamp", "L1", "24V 24W", ["1", "2"])]
    {
        let part = madake_core::SymbolInstance {
            device: None,
            function: None,
            id: uuid::Uuid::new_v4(),
            symbol_id: symbol_id.into(),
            at: madake_core::Point::new(60.0, 100.0),
            rotation: 0,
            mirror: false,
            reference: reference.into(),
            value: value.into(),
            attrs: Default::default(),
        };
        project.sheets[index].entities.insert(part.id, madake_core::Entity::Symbol(part.clone()));
        let defs = madake_core::sheet_symbol_defs(&project.sheets[index]);
        let def = defs.iter().find(|d| d.id == symbol_id).unwrap();
        for ((_, at), (no, net)) in madake_core::netlist::pin_positions(&part, def).into_iter().zip(pins.iter().zip(["P", "N"])) {
            let label = madake_core::NetLabel { id: uuid::Uuid::new_v4(), at, name: net.into(), rotation: 0, attrs: Default::default() };
            assert!(!no.is_empty());
            project.sheets[index].entities.insert(label.id, madake_core::Entity::NetLabel(label));
        }
    }
    let doc = SharedDoc::new(Engine::new(project));
    let agent = madake_mcp::agent::manager(&doc, 9310);
    agent.set_executable(Some(fake_claude()));
    let parts = madake_mcp::open_parts(&unique_parts_db("sim-project")).expect("parts db");
    let router = madake_mcp::link_api::router(doc, Arc::clone(&agent), parts);

    for (body, expected) in [(json!({}), vec!["BT1", "L1"]), (json!({ "sheet_id": second }), vec!["L1"])] {
        let request = Request::builder()
            .method("POST")
            .uri("/api/v1/simulate/op")
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        let response = router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let body: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        assert_eq!(status, StatusCode::OK, "{body:?}");
        let devices: Vec<&str> = body["devices"].as_array().unwrap().iter().filter_map(|d| d["reference"].as_str()).collect();
        assert_eq!(devices, expected, "{body:?}");
    }
}

/// POST /api/v1/export/report writes the harness table, the mark tube data and the wire cut list, and counts the data rows without the notes.
/// POST /api/v1/export/report はハーネス表、マークチューブデータ、電線切断リストを書き出し、件数は注記を除いた行数になる。
#[tokio::test]
async fn export_report_writes_the_manufacturing_outputs() {
    let dir = std::env::temp_dir().join(format!("madake-manufacturing-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let doc = SharedDoc::new(Engine::new(madake_core::Project::new("製造")));
    let sheet_id = doc.snapshot().project.sheets[0].id;
    let wire = madake_core::model::Entity::Wire(serde_json::from_value(json!({
        "id": uuid::Uuid::new_v4(),
        "points": [{"x": 10.0, "y": 10.0}, {"x": 30.0, "y": 10.0}],
        "color": "red", "sq": 0.75
    }))
    .unwrap());
    doc.execute(madake_core::Command::AddEntity { sheet_id, entity: wire }).unwrap();
    let agent = madake_mcp::agent::manager(&doc, 9310);
    agent.set_executable(Some(fake_claude()));
    let parts = madake_mcp::open_parts(&unique_parts_db("manufacturing")).expect("parts db");
    let router = madake_mcp::link_api::router(doc, agent, parts);
    for (kind, header) in [
        ("harness", "ハーネス,シート,From,To,"),
        ("mark-tubes", "線番,端子,行き先,"),
        ("wire-cut", "線番,From,To,"),
    ] {
        for format in ["csv", "pdf"] {
            let path = dir.join(format!("{kind}.{format}"));
            let body = json!({"path": path.to_string_lossy(), "kind": kind, "format": format});
            let req = Request::builder()
                .method("POST")
                .uri("/api/v1/export/report")
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .unwrap();
            let res = router.clone().oneshot(req).await.unwrap();
            assert_eq!(res.status(), StatusCode::OK, "{kind} {format}");
            let reply: Value = serde_json::from_slice(&res.into_body().collect().await.unwrap().to_bytes()).unwrap();
            let bytes = std::fs::read(&path).unwrap();
            if format == "csv" {
                assert_eq!(reply["count"], json!(0), "{kind}");
                assert!(String::from_utf8(bytes).unwrap().starts_with(&format!("\u{feff}{header}")), "{kind}");
            } else {
                assert!(bytes.starts_with(b"%PDF-"), "{kind}");
            }
        }
    }
    std::fs::remove_dir_all(&dir).ok();
}

/// GET /api/v1/verify with lang=en returns the messages in English, and without lang in Japanese, with the same codes.
/// GET /api/v1/verify は lang=en を指定すると指摘の文章を英語で返し、指定がなければ日本語で返します。コードは同じです。
#[tokio::test]
async fn verify_returns_english_messages_when_asked() {
    let mut project = Project::new("検証テスト");
    let entity = madake_core::Entity::Symbol(madake_core::SymbolInstance {
        device: None,
        function: None,
        id: uuid::Uuid::new_v4(),
        symbol_id: "resistor".into(),
        at: madake_core::Point::new(100.0, 50.0),
        rotation: 0,
        mirror: false,
        reference: "R1".into(),
        value: String::new(),
        attrs: Default::default(),
    });
    project.sheets[0].entities.insert(entity.id(), entity);
    let doc = SharedDoc::new(Engine::new(project));
    let agent = madake_mcp::agent::manager(&doc, 9310);
    agent.set_executable(Some(fake_claude()));
    let parts = madake_mcp::open_parts(&unique_parts_db("verify-lang")).expect("parts db");
    let router = madake_mcp::link_api::router(doc, Arc::clone(&agent), parts);

    let mut answers = Vec::new();
    for uri in ["/api/v1/verify", "/api/v1/verify?lang=en"] {
        let request = Request::builder().method("GET").uri(uri).body(Body::empty()).unwrap();
        let response = router.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let body: Value = serde_json::from_slice(&bytes).unwrap();
        let found = body.as_array().unwrap().iter().find(|d| d["code"] == "erc.unconnected_pin").expect("finding").clone();
        answers.push(found["message"].as_str().unwrap().to_string());
    }
    assert_eq!(answers[0], "R1: 未接続のピン: 1, 2");
    assert_eq!(answers[1], "R1: unconnected pins: 1, 2");
}

/// POST /api/v1/export/report with lang=en writes the CSV headings in English, and without lang in Japanese, also after the Japanese one was cached.
/// POST /api/v1/export/report は lang=en を指定するとCSVの見出しを英語で書き出し、指定がなければ日本語で書き出します。先に日本語で書き出した後でも英語になります。
#[tokio::test]
async fn export_report_writes_english_headings_when_asked() {
    let doc = SharedDoc::new(Engine::new(Project::new("帳票")));
    let agent = madake_mcp::agent::manager(&doc, 9310);
    agent.set_executable(Some(fake_claude()));
    let parts = madake_mcp::open_parts(&unique_parts_db("report-lang")).expect("parts db");
    let router = madake_mcp::link_api::router(doc, Arc::clone(&agent), parts);
    let path = std::env::temp_dir().join(format!("madake-report-lang-{}.csv", std::process::id()));

    let mut headings = Vec::new();
    for lang in [None, Some("en"), None] {
        let mut body = json!({ "kind": "cable-list", "format": "csv", "path": path });
        if let Some(lang) = lang {
            body["lang"] = json!(lang);
        }
        let request = Request::builder()
            .method("POST")
            .uri("/api/v1/export/report")
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        let response = router.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let csv = std::fs::read_to_string(&path).unwrap();
        headings.push(csv.trim_start_matches('\u{feff}').lines().next().unwrap().to_string());
    }
    std::fs::remove_file(&path).ok();
    assert!(headings[0].starts_with("ケーブル,型番"), "{headings:?}");
    assert!(headings[1].starts_with("Cable,Part number"), "{headings:?}");
    assert_eq!(headings[2], headings[0]);
}

/// POST /api/v1/export/kicad and /export/dxf with lang=en name what they left out in English, and without lang in Japanese.
/// POST /api/v1/export/kicad と /export/dxf は、書き出さなかったものの説明を、lang=en を指定すると英語で、指定がなければ日本語で返します。
#[tokio::test]
async fn export_kicad_and_dxf_explain_skipped_items_in_the_language() {
    let mut project = Project::new("Sample");
    let symbol: madake_core::Entity = serde_json::from_value(json!({
        "kind": "symbol", "id": uuid::Uuid::new_v4(), "symbol_id": "no_such_symbol", "at": { "x": 50.0, "y": 50.0 }, "reference": "X1"
    }))
    .unwrap();
    project.sheets[0].entities.insert(symbol.id(), symbol);
    let doc = SharedDoc::new(Engine::new(project));
    let agent = madake_mcp::agent::manager(&doc, 9310);
    agent.set_executable(Some(fake_claude()));
    let parts = madake_mcp::open_parts(&unique_parts_db("kicad-lang")).expect("parts db");
    let router = madake_mcp::link_api::router(doc, Arc::clone(&agent), parts);
    let path = std::env::temp_dir().join(format!("madake-kicad-lang-{}", std::process::id()));
    for kind in ["kicad", "dxf"] {
        for (lang, expected) in [(None, "シンボル定義 no_such_symbol が見つからない"), (Some("en"), "symbol definition no_such_symbol is not found")] {
            let request = Request::builder()
                .method("POST")
                .uri(format!("/api/v1/export/{kind}"))
                .header("content-type", "application/json")
                .body(Body::from(json!({ "path": path, "lang": lang }).to_string()))
                .unwrap();
            let response = router.clone().oneshot(request).await.unwrap();
            assert_eq!(response.status(), StatusCode::OK);
            let body = String::from_utf8(response.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap();
            assert!(body.contains(expected), "{kind} {lang:?}: {body}");
        }
    }
    std::fs::remove_file(&path).ok();
}

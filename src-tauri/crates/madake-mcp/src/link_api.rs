//! Link API (/api/v1): 素のJSON REST + SSEパッチストリーム。
//!
//! 用途:
//! 1. FreeCADアドオン等の外部ツール連携 (spec §7)
//! 2. ブラウザでのフロントエンド開発・E2E検証 (Tauri外からvite UIを実バックエンドに接続)
//!
//! 書き込みは全て既存のCommandエンジン(SharedDoc::execute)を通るため、
//! undo/redo・patch配信・UI/AI編集と完全に整合する。

use madake_core::{localized, Lang, Localize};
use std::convert::Infallible;
use std::path::Path;
use std::sync::Arc;

use axum::extract::{Query, State};
use axum::response::sse::{Event, Sse};
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{http::StatusCode, Json, Router};
use futures::stream::Stream;
use madake_agent::{AgentManager, AppSettings, Conversation, DetectResult};
use madake_core::{Command, Patch};
use serde::Deserialize;
use tower_http::cors::{AllowHeaders, AllowMethods, AllowOrigin, CorsLayer};
use uuid::Uuid;

use crate::derived::Caller;
use crate::{SharedDoc, SharedParts};

type ApiError = (StatusCode, String);

fn bad_request(msg: impl std::fmt::Display) -> ApiError {
    (StatusCode::BAD_REQUEST, msg.to_string())
}

/// 時間のかかる読み取りを、非同期ランタイムを止めないスレッドで行う ([`SharedDoc::calculate`])。
async fn off_runtime<T: Send + 'static>(
    doc: SharedDoc,
    work: impl FnOnce(SharedDoc) -> Result<T, String> + Send + 'static,
) -> Result<T, ApiError> {
    doc.calculate(Caller::Api, work).await.and_then(|done| done).map_err(bad_request)
}

async fn get_project(State(doc): State<SharedDoc>) -> Result<Json<serde_json::Value>, ApiError> {
    off_runtime(doc, |doc| {
        // 画面が編集後に持っている「元に戻す」の可否と同じ時点の値にするため、写しと一緒に取る
        let (project, revision, can_undo, can_redo) = {
            let engine = doc.engine.lock().unwrap();
            (engine.snapshot(), engine.revision(), engine.can_undo(), engine.can_redo())
        };
        Ok(Json(serde_json::json!({
            "revision": revision,
            "project": &*project,
            "can_undo": can_undo,
            "can_redo": can_redo,
        })))
    })
    .await
}

/// 部品挿入に並ぶ全シンボル = 同梱 + ユーザーの`~/MadakeCAD/symbols`(ユーザーが後ろ)。
async fn get_symbols() -> Json<serde_json::Value> {
    Json(serde_json::json!(madake_core::symbol_library::all()))
}

/// ユーザーシンボルだけの一覧(置き場のパス・読めなかったファイルの理由つき)。
async fn get_user_symbols() -> Json<madake_core::symbol_library::SymbolLibrary> {
    Json(madake_core::symbol_library::list())
}

/// 保存できなかった理由の一覧 (400)。`{ "errors": [{ "code", "message" }] }`。
type SymbolErrors = (StatusCode, Json<serde_json::Value>);

fn symbol_errors(errors: Vec<madake_core::symbol_library::SymbolError>) -> SymbolErrors {
    (
        StatusCode::BAD_REQUEST,
        Json(serde_json::json!({ "errors": errors })),
    )
}

/// ユーザーシンボルを保存する。検証に落ちたら**何も書かず**理由を全部返す。
/// ライブラリはCommandエンジンの外なので、この保存はundo履歴に乗らない。
async fn post_save_user_symbol(
    Json(def): Json<madake_core::SymbolDef>,
) -> Result<Json<serde_json::Value>, SymbolErrors> {
    let (saved, path) = madake_core::symbol_library::save(&def).map_err(symbol_errors)?;
    Ok(Json(
        serde_json::json!({ "symbol": saved, "path": path.display().to_string() }),
    ))
}

#[derive(Deserialize)]
struct DeleteUserSymbolBody {
    id: String,
    /// 図面で使われていても消す。既定はfalse(使用中なら拒否)。
    #[serde(default)]
    force: bool,
}

/// ユーザーシンボルを削除する。使用中は`force`なしでは消さない。**undoでは戻らない**。
async fn post_delete_user_symbol(
    State(doc): State<SharedDoc>,
    Json(body): Json<DeleteUserSymbolBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let (path, in_use) = doc
        .delete_user_symbol(&body.id, body.force)
        .map_err(bad_request)?;
    Ok(Json(serde_json::json!({ "path": path, "in_use": in_use })))
}

#[derive(Deserialize)]
struct DuplicateSymbolBody {
    /// 複製元のシンボルid(同梱・ピン数可変・ユーザーのどれでもよい)。
    source_id: String,
}

/// 既存シンボルを複製した**下書き**を返す(ファイルにはまだ書かない)。
async fn post_duplicate_symbol(
    Json(body): Json<DuplicateSymbolBody>,
) -> Result<Json<madake_core::SymbolDef>, ApiError> {
    madake_core::symbol_library::duplicate_from(&body.source_id)
        .map(Json)
        .map_err(bad_request)
}

#[derive(Deserialize)]
struct WireInfoQuery {
    wire_id: Uuid,
    #[serde(default)]
    text: String,
}

/// 配線1本の線番の状況。配線でなければ null。
async fn get_wire_number_info(
    State(doc): State<SharedDoc>,
    Query(q): Query<WireInfoQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    off_runtime(doc, move |doc| {
        let snapshot = doc.snapshot();
        let info = doc.compute(&snapshot, |p| madake_core::number_query::wire_number_info(p, q.wire_id, &q.text));
        Ok(Json(serde_json::json!(info)))
    })
    .await
}

#[derive(Deserialize)]
struct CountsQuery {
    sheet_id: Option<Uuid>,
    /// 配線のidをカンマで区切ったもの (省略・空は対象のシート全体)。
    #[serde(default)]
    wires: String,
}

/// 採番の対象の、状態ごとの件数。
async fn get_wire_number_counts(
    State(doc): State<SharedDoc>,
    Query(q): Query<CountsQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let wires = q
        .wires
        .split(',')
        .filter(|s| !s.is_empty())
        .map(Uuid::parse_str)
        .collect::<Result<Vec<_>, _>>()
        .map_err(bad_request)?;
    off_runtime(doc, move |doc| {
        let snapshot = doc.snapshot();
        let counts = doc.compute(&snapshot, |p| madake_core::number_query::number_counts(p, q.sheet_id, &wires));
        Ok(Json(serde_json::json!(counts)))
    })
    .await
}

/// 線番の書式のプレビュー (本文は NumberingRule)。図面は変えない。
async fn post_wire_number_preview(
    State(doc): State<SharedDoc>,
    Json(rule): Json<madake_core::numbering_rule::NumberingRule>,
) -> Result<Json<serde_json::Value>, ApiError> {
    off_runtime(doc, move |doc| {
        let snapshot = doc.snapshot();
        let rows = doc.compute(&snapshot, |p| madake_core::number_query::preview_numbering(p, &rule));
        Ok(Json(serde_json::json!(rows)))
    })
    .await
}

#[derive(Deserialize)]
struct NetlistQuery {
    sheet_id: Option<Uuid>,
}

async fn get_netlist(
    State(doc): State<SharedDoc>,
    Query(q): Query<NetlistQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    off_runtime(doc, move |doc| Ok(Json(serde_json::json!(*doc.netlist(q.sheet_id)?)))).await
}

/// 接続の一覧と、接続がないデータ。
async fn get_connections(
    State(doc): State<SharedDoc>,
    Query(filter): Query<madake_core::connection_data::ConnectionFilter>,
) -> Result<Json<serde_json::Value>, ApiError> {
    off_runtime(doc, move |doc| {
        let snapshot = doc.snapshot();
        let out = doc.compute(&snapshot, |p| madake_core::connection_data::filtered(p, &filter));
        Ok(Json(serde_json::json!(out)))
    })
    .await
}

/// 配線1本のネットの接続順。`order` / `reset` を指定すると、その順の接続を図面を変えずに返す。
async fn post_net_order(
    State(doc): State<SharedDoc>,
    Json(request): Json<madake_core::net_sequence::NetOrderRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    off_runtime(doc, move |doc| {
        let snapshot = doc.snapshot();
        let out = doc.compute(&snapshot, |p| madake_core::net_sequence::view(p, &request));
        Ok(Json(serde_json::json!(out)))
    })
    .await
}

/// ネットの電位と、電位の食い違い。
async fn get_potentials(State(doc): State<SharedDoc>) -> Result<Json<serde_json::Value>, ApiError> {
    off_runtime(doc, |doc| {
        let project = doc.snapshot().view();
        Ok(Json(serde_json::json!(madake_core::potential::project_potentials(&project))))
    })
    .await
}

/// 画面の「電位の一覧」とプロパティの「電位」が使う内容。
async fn get_potential_list(State(doc): State<SharedDoc>) -> Result<Json<serde_json::Value>, ApiError> {
    off_runtime(doc, |doc| {
        let snapshot = doc.snapshot();
        let out = doc.compute(&snapshot, madake_core::potential::potential_list);
        Ok(Json(serde_json::json!(out)))
    })
    .await
}

/// シートに描く線番 (印刷と同じまとまり)。画面の描画用。
async fn get_wire_numbers(
    State(doc): State<SharedDoc>,
    Query(q): Query<NetlistQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    off_runtime(doc, move |doc| Ok(Json(serde_json::json!(*doc.wire_number_labels(q.sheet_id)?)))).await
}

#[derive(Deserialize)]
struct CommandsQuery {
    /// `?batch=true`: 配列全体を**1回の編集**として実行する (undo一発)。
    #[serde(default)]
    batch: bool,
}

/// 外部クライアント(madake CLI・FreeCADアドオン・ブラウザ検証)からの編集。
/// 由来は`mcp`として履歴に残る(UI操作=`user`・エージェント=`agent`と区別する)。
///
/// 既定では1コマンド=1履歴で順に実行し、patchをコマンドごとに返す。
/// `?batch=true`なら配列全体が**1回の編集**になり(undo一発)、返るpatchは1件。
///
/// **失敗したコマンドは黙って捨てない** (G17): 拒否されたら 400 と
/// `{ "error": 理由, "failed_command_index": 何番目か, "applied": 適用済みの件数 }`
/// を返す。個々のコマンドは全か無か(適用前に検査する)なので、既定モードなら
/// `undo`を`applied`回呼べば投入前の図面へ戻る。`batch=true`なら失敗時に
/// 何も適用されない(`applied`は常に0)。
async fn post_commands(
    State(doc): State<SharedDoc>,
    Query(q): Query<CommandsQuery>,
    Json(commands): Json<Vec<Command>>,
) -> Result<Json<Vec<Patch>>, CommandError> {
    if q.batch {
        let count = commands.len();
        return match doc.execute_batch_as(commands, madake_core::EditOrigin::Mcp) {
            Ok(patch) => Ok(Json(vec![patch])),
            Err(e) => Err((
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({
                    "error": e.to_string(),
                    "failed_command_index": serde_json::Value::Null,
                    "applied": 0,
                    "batch": count,
                })),
            )),
        };
    }
    let mut patches = Vec::new();
    for (i, cmd) in commands.into_iter().enumerate() {
        match doc.execute_external(cmd) {
            Ok(patch) => patches.push(patch),
            Err(e) => {
                return Err((
                    StatusCode::BAD_REQUEST,
                    Json(serde_json::json!({
                        "error": e.to_string(),
                        "failed_command_index": i,
                        "applied": patches.len(),
                    })),
                ))
            }
        }
    }
    Ok(Json(patches))
}

/// コマンド実行の失敗 (400 + 理由・何番目で落ちたか)。
type CommandError = (StatusCode, Json<serde_json::Value>);

#[derive(Deserialize)]
struct WirePartsCsvBody {
    csv: String,
}

/// プロジェクトの電線品番表 (線色+線径→品番)。CSVでも返すのでそのまま編集して投げ戻せる。
async fn get_project_wire_parts(State(doc): State<SharedDoc>) -> Json<serde_json::Value> {
    let engine = doc.engine.lock().unwrap();
    Json(serde_json::json!({
        "wire_parts": engine.project().wire_parts,
        "csv": madake_core::wire_parts::wire_parts_csv(engine.project()),
    }))
}

/// 電線品番表のCSV取り込み (表全体を置き換え)。**Commandを通す**のでundo一発で戻る。
/// 列は 線色・線径sq・電線品番 (+備考)。読めないCSVは400で、表は変わらない。
async fn post_project_wire_parts_csv(
    State(doc): State<SharedDoc>,
    Json(body): Json<WirePartsCsvBody>,
) -> Result<Json<Patch>, ApiError> {
    doc.import_wire_parts_csv(&body.csv, madake_core::EditOrigin::Mcp)
        .map(Json)
        .map_err(bad_request)
}

/// 電線品番表のCSVを読むだけ (適用しない)。画面の表の下書きに読み込むのに使う。
async fn post_project_wire_parts_parse(
    Json(body): Json<WirePartsCsvBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let wire_parts = madake_core::wire_parts::parse_wire_parts_csv(&body.csv).map_err(bad_request)?;
    Ok(Json(serde_json::json!({ "wire_parts": wire_parts })))
}

#[derive(Deserialize)]
struct WirePartsExportBody {
    path: String,
    wire_parts: Vec<madake_core::WirePart>,
}

/// 渡された行を電線品番表のCSVに書き出す (保存していない表も書き出せる。図面は変えない)。
async fn post_export_wire_parts(
    Json(body): Json<WirePartsExportBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let csv = madake_core::wire_parts::wire_parts_csv_of(&body.wire_parts);
    std::fs::write(&body.path, madake_core::reports::csv_file_bytes(&csv)).map_err(bad_request)?;
    Ok(Json(serde_json::json!({ "written": body.path })))
}

/// 使える開始テンプレートの一覧(同梱+ユーザーの`~/MadakeCAD/templates`)。
async fn get_templates() -> Json<madake_core::templates::TemplateList> {
    Json(madake_core::templates::list())
}

/// 使える図枠テンプレートの一覧(同梱+ユーザーの`~/MadakeCAD/templates/frames`)。
/// 差し替えは`set_frame_template`コマンド (`POST /api/v1/commands`)。
async fn get_frame_templates() -> Json<madake_core::frame_template::FrameTemplateList> {
    Json(madake_core::frame_template::list())
}

/// 同梱ストロークフォントの字形 (文字 → 線)。キャンバスがプロジェクトの書体で文字を描くのに使う。
/// 同梱していないidは404。
async fn get_stroke_font(
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<madake_core::stroke_font::StrokeFontData>, ApiError> {
    madake_core::stroke_font::font(&id)
        .map(|f| Json(f.data()))
        .ok_or((StatusCode::NOT_FOUND, format!("同梱していない書体です: {id}")))
}

/// 図枠エディタの保存: ユーザー図枠を`~/MadakeCAD/templates/frames/{id}.json`へ書く。
/// 検証に落ちたもの・同梱の図枠とidがぶつかるものは**何も書かず**400で理由を返す。
/// 図枠はファイルのドメインなので、この保存は図面のundo履歴に乗らない。
async fn post_save_frame_template(
    Json(template): Json<madake_core::frame_template::FrameTemplate>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let (saved, path) = madake_core::frame_template::save(&template).map_err(bad_request)?;
    Ok(Json(
        serde_json::json!({ "template": saved, "path": path.display().to_string() }),
    ))
}

#[derive(Deserialize)]
struct ApplyTemplateBody {
    template_id: String,
    #[serde(default)]
    sheet_id: Option<Uuid>,
}

/// 開始テンプレートをシートへ適用する。**1回の編集**として履歴に乗る(undo一発)。
async fn post_apply_template(
    State(doc): State<SharedDoc>,
    Json(body): Json<ApplyTemplateBody>,
) -> Result<Json<Patch>, ApiError> {
    let sheet_id = match body.sheet_id {
        Some(id) => id,
        None => doc
            .engine
            .lock()
            .unwrap()
            .project()
            .sheets
            .first()
            .map(|s| s.id)
            .ok_or_else(|| bad_request("project has no sheets"))?,
    };
    doc.apply_template(&body.template_id, sheet_id, doc.mcp_origin())
        .map(Json)
        .map_err(bad_request)
}

/// 使える回路マクロの一覧(ユーザーの`~/MadakeCAD/macros`)。
async fn get_macros() -> Json<madake_core::macros::MacroList> {
    Json(madake_core::macros::list())
}

#[derive(Deserialize)]
struct SaveMacroBody {
    #[serde(default)]
    sheet_id: Option<Uuid>,
    /// マクロにするエンティティ(選択範囲)。
    entity_ids: Vec<Uuid>,
    #[serde(flatten)]
    meta: madake_core::macros::MacroMeta,
}

/// 選択したエンティティから回路マクロを**組み立てるだけ**返す(ファイルには書かない)。
/// 保存ダイアログのプレビューと、⌘Cの無名マクロが使う。
async fn post_build_macro(
    State(doc): State<SharedDoc>,
    Json(body): Json<SaveMacroBody>,
) -> Result<Json<madake_core::macros::Macro>, ApiError> {
    let sheet_id = resolve_sheet(&doc, body.sheet_id)?;
    doc.build_macro(sheet_id, &body.entity_ids, &body.meta)
        .map(Json)
        .map_err(bad_request)
}

/// 選択したエンティティを回路マクロとして保存する(座標は基準点からの相対、線番は除去)。
async fn post_save_macro(
    State(doc): State<SharedDoc>,
    Json(body): Json<SaveMacroBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let sheet_id = resolve_sheet(&doc, body.sheet_id)?;
    let (m, path) = doc
        .save_macro(sheet_id, &body.entity_ids, &body.meta)
        .map_err(bad_request)?;
    Ok(Json(serde_json::json!({ "macro": m, "path": path })))
}

#[derive(Deserialize)]
struct ApplyMacroBody {
    /// マクロのid (`GET /macros`で得る)。
    id: String,
    /// バリアントキー ("A"=既定)。省略時は既定。
    #[serde(default)]
    variant: Option<String>,
    /// 値セットid。指定すると定格・型番が一括設定される。省略時は保存時の値のまま。
    #[serde(default)]
    value_set: Option<String>,
    #[serde(default)]
    sheet_id: Option<Uuid>,
    /// 基準点が来る位置 (カーソル位置)。
    at: madake_core::Point,
    /// 0/90/180/270。省略時は0。
    #[serde(default)]
    rotation: u16,
    /// 左右反転・上下反転して挿入する (回転の前に反転)。省略時はfalse。
    #[serde(default)]
    mirror_x: bool,
    #[serde(default)]
    mirror_y: bool,
}

/// 回路マクロをシートへ挿入する。**1回の編集**として履歴に乗る(undo一発)。
async fn post_apply_macro(
    State(doc): State<SharedDoc>,
    Json(body): Json<ApplyMacroBody>,
) -> Result<Json<Patch>, ApiError> {
    let sheet_id = resolve_sheet(&doc, body.sheet_id)?;
    doc.apply_macro_mirrored(
        &body.id,
        body.variant.as_deref(),
        body.value_set.as_deref(),
        sheet_id,
        body.at,
        body.rotation,
        madake_core::macros::Mirror { x: body.mirror_x, y: body.mirror_y },
        doc.mcp_origin(),
    )
    .map(Json)
    .map_err(bad_request)
}

#[derive(Deserialize)]
struct ApplyMacroInlineBody {
    /// 挿入するマクロそのもの (ライブラリに無い無名マクロ = ⌘C/Vのクリップボード)。
    #[serde(rename = "macro")]
    macro_def: madake_core::macros::Macro,
    #[serde(default)]
    variant: Option<String>,
    /// 値セットid (`POST /macros/apply`と同じ)。
    #[serde(default)]
    value_set: Option<String>,
    #[serde(default)]
    sheet_id: Option<Uuid>,
    at: madake_core::Point,
    #[serde(default)]
    rotation: u16,
    #[serde(default)]
    mirror_x: bool,
    #[serde(default)]
    mirror_y: bool,
}

/// マクロ**そのもの**をシートへ挿入する(idを引かない)。`POST /macros/apply`と同じく
/// **1回の編集**として履歴に乗る(undo一発)。
async fn post_apply_macro_inline(
    State(doc): State<SharedDoc>,
    Json(body): Json<ApplyMacroInlineBody>,
) -> Result<Json<Patch>, ApiError> {
    let sheet_id = resolve_sheet(&doc, body.sheet_id)?;
    doc.insert_macro_mirrored(
        &body.macro_def,
        body.variant.as_deref(),
        body.value_set.as_deref(),
        sheet_id,
        body.at,
        body.rotation,
        madake_core::macros::Mirror { x: body.mirror_x, y: body.mirror_y },
        doc.mcp_origin(),
    )
    .map(Json)
    .map_err(bad_request)
}

#[derive(Deserialize)]
struct PlcModuleQuery {
    /// PLCモジュールの参照記号 (例 "PLC1")。省略で全モジュール。
    #[serde(default)]
    module_ref: Option<String>,
}

/// 図面に置かれているPLC I/Oモジュールの一覧 (参照記号・点数・入出力の種別)。
async fn get_plc_modules(State(doc): State<SharedDoc>) -> Result<Json<serde_json::Value>, ApiError> {
    off_runtime(doc, move |doc| {
        let project = doc.snapshot().view();
        Ok(Json(serde_json::json!({ "modules": madake_core::plc::plc_modules(&project) })))
    })
    .await
}

/// PLC I/O割付表 (接続先・線番は図面から読んだ値)。`module_ref`で1モジュールに絞れる。
async fn get_plc_assignments(
    State(doc): State<SharedDoc>,
    Query(q): Query<PlcModuleQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    off_runtime(doc, move |doc| {
        doc.compute(&doc.snapshot(), |project| {
            let refs = match q.module_ref {
                Some(r) => vec![r],
                None => madake_core::plc::assigned_module_refs(project),
            };
            let modules: Vec<serde_json::Value> = refs
                .iter()
                .zip(madake_core::plc::plc_points_of(project, &refs))
                .map(|(module_ref, points)| {
                    serde_json::json!({
                        "module_ref": module_ref,
                        "points": points,
                    })
                })
                .collect();
            Ok(Json(serde_json::json!({
                "assignments": project.plc_assignments,
                "modules": modules,
            })))
        })
    })
    .await
}

#[derive(Deserialize)]
struct PlcAssignmentsBody {
    /// 置き換え後の割付表 (プロジェクト全体)。
    assignments: Vec<madake_core::PlcAssignment>,
}

/// PLC I/O割付表を丸ごと置き換える。**1回の編集**として履歴に乗る(undo一発)。
async fn put_plc_assignments(
    State(doc): State<SharedDoc>,
    Json(body): Json<PlcAssignmentsBody>,
) -> Result<Json<Patch>, ApiError> {
    doc.set_plc_assignments(body.assignments, doc.mcp_origin())
        .map(Json)
        .map_err(bad_request)
}

#[derive(Deserialize)]
struct PlcImportBody {
    /// 取り込み先モジュールの参照記号。
    module_ref: String,
    /// CSV本文 (アドレス,信号名,コメント。見出し行はあってもなくてもよい)。
    csv: String,
}

/// 割付表のCSVを取り込む (対象モジュールの行だけ置き換え)。undo一発で元に戻る。
async fn post_plc_import(
    State(doc): State<SharedDoc>,
    Json(body): Json<PlcImportBody>,
) -> Result<Json<Patch>, ApiError> {
    doc.import_plc_assignments_csv(&body.module_ref, &body.csv, doc.mcp_origin())
        .map(Json)
        .map_err(bad_request)
}

#[derive(Deserialize)]
struct PlcGenerateBody {
    /// モジュールの参照記号 (例 "PLC1")。
    module_ref: String,
    /// モジュール定義 (点数・入出力・アドレス体系)。部品DBの`plc_module`列と同じ形。
    module: madake_core::plc::PlcModuleSpec,
    /// 生成設定 (ラダー形式・ラング間隔・先頭スキップ・配置方針)。省略時は既定。
    #[serde(default)]
    options: madake_core::plc::PlcSheetOptions,
}

/// PLC I/O図面 (ラダーページ) を生成する。**1回の編集**として履歴に乗る(undo一発)。
async fn post_plc_generate(
    State(doc): State<SharedDoc>,
    Json(body): Json<PlcGenerateBody>,
) -> Result<Json<Patch>, ApiError> {
    doc.generate_plc_sheet(
        &body.module_ref,
        &body.module,
        &body.options,
        doc.mcp_origin(),
    )
    .map(Json)
    .map_err(bad_request)
}

/// シートidの解決 (省略時は先頭シート)。
fn resolve_sheet(doc: &SharedDoc, sheet_id: Option<Uuid>) -> Result<Uuid, ApiError> {
    match sheet_id {
        Some(id) => Ok(id),
        None => doc
            .engine
            .lock()
            .unwrap()
            .project()
            .sheets
            .first()
            .map(|s| s.id)
            .ok_or_else(|| bad_request("project has no sheets")),
    }
}

async fn post_undo(State(doc): State<SharedDoc>) -> Result<Json<Option<Patch>>, ApiError> {
    doc.undo().map(Json).map_err(bad_request)
}

async fn post_redo(State(doc): State<SharedDoc>) -> Result<Json<Option<Patch>>, ApiError> {
    doc.redo().map(Json).map_err(bad_request)
}

#[derive(Deserialize)]
struct PathBody {
    /// 表示の言語。`en` なら帳票と図面の見出し・線色の名前を英語で出力する。省略時は日本語。
    #[serde(default)]
    lang: Option<String>,
    path: String,
}

#[derive(Deserialize)]
struct SaveBody {
    path: String,
    /// 保存する図面のid (`GET /api/v1`の`file.recovery_id`)。その図面が置き換わっていれば何も書かない。
    #[serde(default)]
    document: Option<Uuid>,
}

/// 図面とチャット履歴をまとめて保存する(Tauriの`save_project`と同じ処理)。
async fn post_save(
    State(state): State<AgentApi>,
    Json(body): Json<SaveBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let path = body.path.clone();
    on_files(state, move |state| {
        crate::agent::save_drawing_with_chat(&state.doc, &state.agent, Path::new(&path), body.document)
    })
    .await?;
    Ok(Json(serde_json::json!({ "written": body.path })))
}

/// ファイルを読み書きする処理を、非同期ランタイムを止めないスレッドで行う。
async fn on_files<T: Send + 'static>(
    state: AgentApi,
    work: impl FnOnce(&AgentApi) -> Result<T, String> + Send + 'static,
) -> Result<T, ApiError> {
    crate::blocking(move || work(&state)).await.and_then(|done| done).map_err(bad_request)
}

#[derive(Deserialize)]
struct LoadBody {
    path: String,
    /// 返す文章の言語。`ja` は日本語、ほかの値は英語。省略は日本語。
    #[serde(default)]
    lang: Option<String>,
}

/// 図面とチャット履歴をまとめて読み込む(Tauriの`load_project`と同じ処理)。
///
/// 実行中のターンは中断される。
async fn post_load(
    State(state): State<AgentApi>,
    Json(body): Json<LoadBody>,
) -> Result<Json<Patch>, ApiError> {
    on_files(state, move |state| {
        let mut patch = crate::agent::load_project_with_chat(&state.doc, &state.agent, Path::new(&body.path))?;
        patch.notes.localize(Lang::from_opt(body.lang.as_deref()));
        Ok(patch)
    })
    .await
    .map(Json)
}

/// KiCad回路図を読み込みプロジェクトを置き換える。
async fn post_import_kicad(
    State(state): State<AgentApi>,
    Json(body): Json<PathBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let (patch, report) = on_files(state, move |state| {
        crate::agent::import_kicad_with_chat(&state.doc, &state.agent, Path::new(&body.path))
    })
    .await?;
    Ok(Json(serde_json::json!({ "patch": patch, "report": report })))
}

#[derive(Deserialize)]
struct ImportDxfBody {
    path: String,
    /// 配線とみなすレイヤ名 (省略時は名前に WIRE を含むレイヤ)。
    #[serde(default)]
    wire_layers: Vec<String>,
}

/// DXF (AutoCAD Electrical / EPLAN の中間形式) を読み込みプロジェクトを置き換える。
async fn post_import_dxf(
    State(state): State<AgentApi>,
    Json(body): Json<ImportDxfBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let options = madake_core::dxf::DxfImportOptions { wire_layers: body.wire_layers };
    let (patch, report) = on_files(state, move |state| {
        crate::agent::import_dxf_with_chat(&state.doc, &state.agent, Path::new(&body.path), &options)
    })
    .await?;
    Ok(Json(
        serde_json::json!({ "patch": patch, "report": report }),
    ))
}

#[derive(Deserialize)]
struct VariantsStartBody {
    sheet_id: Uuid,
    count: usize,
    /// 案のシートの名前の言語。`ja` は日本語、ほかの値は英語。省略は日本語。
    #[serde(default)]
    lang: Option<String>,
}

/// 整えバリアントの開始: シートを`count`枚複製する (1回の編集)。案の情報を返す。
async fn post_variants_start(
    State(doc): State<SharedDoc>,
    Json(body): Json<VariantsStartBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let (patch, run) = doc
        .start_variants(body.sheet_id, body.count, doc.mcp_origin(), Lang::from_opt(body.lang.as_deref()))
        .map_err(bad_request)?;
    Ok(Json(serde_json::json!({ "patch": patch, "run": run })))
}

#[derive(Deserialize)]
struct VariantsFinishBody {
    #[serde(flatten)]
    run: madake_core::variants::VariantRun,
    /// 採用する案の複製シートid。省略(null)なら全案を破棄。
    #[serde(default)]
    chosen_sheet_id: Option<Uuid>,
}

/// 整えバリアントの終了: 採用 (chosen_sheet_id) または破棄 (null)。1回の編集。
async fn post_variants_finish(
    State(doc): State<SharedDoc>,
    Json(body): Json<VariantsFinishBody>,
) -> Result<Json<Patch>, ApiError> {
    doc.finish_variants(&body.run, body.chosen_sheet_id, doc.mcp_origin())
        .map(Json)
        .map_err(bad_request)
}

#[derive(Deserialize)]
struct ExportSvgBody {
    /// 表示の言語。`en` なら帳票と図面の見出し・線色の名前を英語で出力する。省略時は日本語。
    #[serde(default)]
    lang: Option<String>,
    sheet_id: Option<Uuid>,
    path: String,
}

/// シートをDXF (AutoCAD 2000形式、ACADE/EPLANが読める) で書き出す。
async fn post_export_dxf(
    State(doc): State<SharedDoc>,
    Json(body): Json<ExportSvgBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    off_runtime(doc, move |doc| {
        let _order = doc.lock_exports();
        let (dxf, report) = doc.sheet_dxf(body.sheet_id, Lang::from_opt(body.lang.as_deref())).map_err(|_| "sheet not found".to_string())?;
        std::fs::write(&body.path, dxf).map_err(|e| e.to_string())?;
        Ok(Json(serde_json::json!({ "written": body.path, "report": report })))
    })
    .await
}

/// シートをKiCad回路図 (.kicad_sch) で書き出す。
async fn post_export_kicad(
    State(doc): State<SharedDoc>,
    Json(body): Json<ExportSvgBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    off_runtime(doc, move |doc| {
        let _order = doc.lock_exports();
        let (sch, report) = doc.sheet_kicad(body.sheet_id, Lang::from_opt(body.lang.as_deref())).map_err(|_| "sheet not found".to_string())?;
        std::fs::write(&body.path, sch).map_err(|e| e.to_string())?;
        Ok(Json(serde_json::json!({ "written": body.path, "report": report })))
    })
    .await
}

async fn post_export_svg(
    State(doc): State<SharedDoc>,
    Json(body): Json<ExportSvgBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    off_runtime(doc, move |doc| {
        let _order = doc.lock_exports();
        let svg = doc.sheet_svg(body.sheet_id, Lang::from_opt(body.lang.as_deref())).map_err(|_| "sheet not found".to_string())?;
        std::fs::write(&body.path, svg).map_err(|e| e.to_string())?;
        Ok(Json(serde_json::json!({ "written": body.path })))
    })
    .await
}

#[derive(Deserialize)]
struct SimulateBody {
    sheet_id: Option<Uuid>,
    /// 計算ケースの id。そのケースの条件を足して計算する。
    #[serde(default)]
    case_id: Option<Uuid>,
    /// 条件 (開路・属性の置き換え・地絡)。全項目省略可。
    #[serde(flatten)]
    options: madake_core::sim::SimOptions,
    /// 返す文章の言語。`ja` は日本語、ほかの値は英語。省略は日本語。
    #[serde(default)]
    lang: Option<String>,
}

async fn post_simulate_op(
    State(doc): State<SharedDoc>,
    Json(body): Json<SimulateBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    off_runtime(doc, move |doc| {
        let lang = Lang::from_opt(body.lang.as_deref());
        let (revision, result) = doc.simulate(body.sheet_id, body.case_id, body.options).map_err(|mut reason| {
            reason.localize(lang);
            String::from(reason)
        })?;
        Ok(Json(serde_json::json!(AtRevision { revision, result: localized(result, lang) })))
    })
    .await
}

#[derive(Deserialize)]
struct VoltageDropBody {
    sheet_id: Option<Uuid>,
    #[serde(default)]
    case_id: Option<Uuid>,
    /// 区間の内訳を返す負荷。
    #[serde(default)]
    detail: Option<Uuid>,
}

async fn post_voltage_drops(
    State(doc): State<SharedDoc>,
    Json(body): Json<VoltageDropBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    off_runtime(doc, move |doc| {
        let (revision, result) = doc.voltage_drops(body.sheet_id, body.case_id, body.detail)?;
        Ok(Json(serde_json::json!(AtRevision { revision, result })))
    })
    .await
}

#[derive(Deserialize)]
struct RerouteBody {
    sheet_id: Option<Uuid>,
    #[serde(default)]
    nets: Vec<String>,
    /// 引き直す配線 (空なら全て)。
    #[serde(default)]
    wires: Vec<Uuid>,
    options: Option<madake_core::route::RouteOptions>,
}

/// 配線の自動の引き直し (MCPツール `reroute_wires` と同じ本体・同じ返り値)。1回の編集でundo一発。
async fn post_route_reroute(
    State(doc): State<SharedDoc>,
    Json(body): Json<RerouteBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    // 設定はロックを取る前に確かめる (使えない値は400)
    let mut options = madake_core::route::RerouteOptions::default();
    options.nets = body.nets;
    options.wires = body.wires;
    if let Some(route) = body.options {
        options.route = route;
    }
    options.route.validate().map_err(bad_request)?;
    off_runtime(doc, move |doc| {
        let sheet_id = match body.sheet_id {
            Some(id) => id,
            None => crate::sheet_of(&doc.snapshot().project, None)?.id,
        };
        doc.reroute_wires(sheet_id, &options, madake_core::EditOrigin::Mcp).map(Json)
    })
    .await
}

#[derive(Deserialize)]
struct ArrangeBody {
    sheet_id: Option<Uuid>,
    options: Option<madake_core::arrange::ArrangeOptions>,
}

/// 部品の並べ直し (MCPツール `arrange_sheet` と同じ本体・同じ返り値)。1回の編集でundo一発。
async fn post_route_arrange(
    State(doc): State<SharedDoc>,
    Json(body): Json<ArrangeBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    // 設定はロックを取る前に確かめる (使えない値は400)
    let options = body.options.unwrap_or_default();
    options.validate().map_err(bad_request)?;
    off_runtime(doc, move |doc| {
        let sheet_id = match body.sheet_id {
            Some(id) => id,
            None => crate::sheet_of(&doc.snapshot().project, None)?.id,
        };
        doc.arrange_sheet(sheet_id, &options, madake_core::EditOrigin::Mcp).map(Json)
    })
    .await
}

/// 機能シートの下書き (MCPツール `draft_function_sheet` と同じ本体・同じ返り値)。1回の編集でundo一発。
/// 本文は `source_path` + 下書きの依頼の項目。読めない本文・知らない項目・断られた依頼は400で何も変えない。
async fn post_draft_function_sheet(
    State(doc): State<SharedDoc>,
    Json(body): Json<serde_json::Value>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let params: crate::DraftFunctionSheetParams =
        serde_json::from_value(body).map_err(|e| bad_request(format!("invalid draft request: {e}")))?;
    off_runtime(doc, move |doc| {
        doc.draft_function_sheet(&params.source_path, &params.request, madake_core::EditOrigin::Mcp).map(Json)
    })
    .await
}

/// 下書きの検算 (MCPツール `check_function_sheets` と同じ本体・同じ返り値)。何も変えない。
async fn post_draft_check(
    State(doc): State<SharedDoc>,
    Json(body): Json<serde_json::Value>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let params: crate::CheckFunctionSheetsParams =
        serde_json::from_value(body).map_err(|e| bad_request(format!("invalid check request: {e}")))?;
    off_runtime(doc, move |doc| {
        let check = doc.check_function_sheets(&params.source_path, &params.ignore_references)?;
        Ok(Json(serde_json::json!(check)))
    })
    .await
}

#[derive(Deserialize)]
struct DraftSourceBody {
    source_path: String,
}

/// 下書きの画面に出す元の図の一覧。何も変えない。
async fn post_draft_source(
    State(doc): State<SharedDoc>,
    Json(body): Json<DraftSourceBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    off_runtime(doc, move |doc| Ok(Json(serde_json::json!(doc.draft_source(&body.source_path)?)))).await
}

#[derive(Deserialize)]
struct DraftCheckSheetBody {
    source_path: String,
    sheet_id: Uuid,
}

/// 作った1枚のシートだけの照合。何も変えない。
async fn post_draft_check_sheet(
    State(doc): State<SharedDoc>,
    Json(body): Json<DraftCheckSheetBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    off_runtime(doc, move |doc| Ok(Json(serde_json::json!(doc.check_draft_sheet(&body.source_path, body.sheet_id)?)))).await
}

#[derive(Deserialize)]
struct VerifyQuery {
    sheet_id: Option<Uuid>,
    /// 返す文章の言語。`ja` は日本語、ほかの値は英語。省略は日本語。
    #[serde(default)]
    lang: Option<String>,
}

async fn get_verify(
    State(doc): State<SharedDoc>,
    Query(q): Query<VerifyQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    // シート指定なし=プロジェクト全体。ネットラベル関連はシートを跨いだ統合ネットで評価する
    off_runtime(doc, move |doc| {
        let (_, report) = doc.verify_report(q.sheet_id).map_err(|_| "sheet not found".to_string())?;
        let report = localized(report, Lang::from_opt(q.lang.as_deref()));
        Ok(Json(serde_json::json!(report.diagnostics)))
    })
    .await
}

/// 検証やシミュレーションの結果に、計算したときの図面のrevisionを添えたもの。画面はこの番号と手元の図面の
/// 番号を比べて、結果が古いかを判定する (画面への変更の通知は遅れて届くことがあるので、画面側の番号は使えない)。
#[derive(Debug, Clone, serde::Serialize)]
pub struct AtRevision<T> {
    pub revision: u64,
    #[serde(flatten)]
    pub result: T,
}

/// `/verify` の指摘に、回路計算の状態と計算の前提、計算したときの図面のrevisionを添えて返す。
async fn get_verify_report(
    State(doc): State<SharedDoc>,
    Query(q): Query<VerifyQuery>,
) -> Result<Json<AtRevision<Arc<madake_core::verify::VerifyReport>>>, ApiError> {
    off_runtime(doc, move |doc| {
        let (revision, result) = doc.verify_report(q.sheet_id).map_err(|_| "sheet not found".to_string())?;
        let result = localized(result, Lang::from_opt(q.lang.as_deref()));
        Ok(Json(AtRevision { revision, result }))
    })
    .await
}

/// 図面の整い具合 (配線交差数・ラベル/シンボルの重なり数・グリッド外の点数) と、
/// 数えた問題の一覧 (`details`)。整えループが編集の前後で比べる目標値。`sheet_id`省略で先頭シート。
async fn get_tidy_metrics(
    State(doc): State<SharedDoc>,
    Query(q): Query<NetlistQuery>,
) -> Result<Json<madake_core::tidy::TidyReport>, ApiError> {
    off_runtime(doc, move |doc| {
        let project = doc.snapshot().view();
        let sheet = crate::sheet_of(&project, q.sheet_id).map_err(|_| "sheet not found".to_string())?;
        Ok(Json(doc.tidy_report(sheet.id)?))
    })
    .await
}

async fn post_export_pdf(
    State(doc): State<SharedDoc>,
    Json(body): Json<ExportSvgBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    off_runtime(doc, move |doc| {
        let _order = doc.lock_exports();
        let pdf = doc.sheet_pdf(body.sheet_id, Lang::from_opt(body.lang.as_deref()))?;
        std::fs::write(&body.path, pdf).map_err(|e| e.to_string())?;
        Ok(Json(serde_json::json!({ "written": body.path })))
    })
    .await
}

#[derive(Deserialize)]
struct ExportPdfBookBody {
    /// 表示の言語。`en` なら帳票と図面の見出し・線色の名前を英語で出力する。省略時は日本語。
    #[serde(default)]
    lang: Option<String>,
    path: String,
    /// 回路図の後ろに付ける帳票 (`wire-list` / `terminal-chart` / `terminal-diagram` / `bom` / `cable-list` / `xref` / `plc-io` / `panel-placement` / `panel-wiring` / `load-table` / `protection-table` / `harness` / `mark-tubes` / `wire-cut`)。
    /// 省略時は `load-table` 以降の5種を除く9種 (この順)、空の配列は帳票なし。
    #[serde(default)]
    include_reports: Option<Vec<madake_core::report_sheet::ReportKind>>,
    /// 表紙を付けるか (既定: 付ける)。
    #[serde(default = "default_true")]
    cover: bool,
}

fn default_true() -> bool {
    true
}

/// 表紙+回路図全シート+選択帳票を1つのPDFにまとめて書き出す。
async fn post_export_pdf_book(
    State(api): State<DocPartsApi>,
    Json(body): Json<ExportPdfBookBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    off_runtime(api.doc, move |doc| {
        let _order = doc.lock_exports();
        let options = madake_core::pdf::PdfBookOptions {
            include_reports: body
                .include_reports
                .unwrap_or_else(|| madake_core::report_sheet::ReportKind::ALL.to_vec()),
            cover: body.cover,
        };
        let (pdf, pages) = doc.pdf_book(&api.parts, &options, Lang::from_opt(body.lang.as_deref()))?;
        std::fs::write(&body.path, pdf).map_err(|e| e.to_string())?;
        Ok(Json(serde_json::json!({ "written": body.path, "pages": pages })))
    })
    .await
}

/// 端子台エディタ・帳票の対象選択に出す端子台の一覧。`sheet_id`でシートを絞れる。
async fn get_terminals(
    State(doc): State<SharedDoc>,
    Query(q): Query<NetlistQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    off_runtime(doc, move |doc| {
        doc.compute(&doc.snapshot(), |project| {
            Ok(Json(serde_json::json!(madake_core::terminal_chart::terminal_block_infos(project, q.sheet_id))))
        })
    })
    .await
}

#[derive(Deserialize)]
struct TerminalQuery {
    entity_id: Uuid,
    /// 返す文章の言語。`ja` は日本語、ほかの値は英語。省略は日本語。
    #[serde(default)]
    lang: Option<String>,
}

#[derive(Deserialize)]
struct SearchQuery {
    /// 検索語 (部分一致・大文字小文字を区別しない)。空なら結果は0件。
    #[serde(default)]
    q: String,
    /// 対象種別をカンマ区切りで絞る (`reference,value,net,wire_no,text`)。省略で全種別。
    #[serde(default)]
    kinds: Option<String>,
}

/// プロジェクト内検索 (⌘F)。参照記号・型番・ネット名・線番・テキストを横断する。
/// 結果は図面の読み順 (シート→ゾーン→id) で、各ヒットはジャンプ先の所在を持つ。
async fn get_search(
    State(doc): State<SharedDoc>,
    Query(q): Query<SearchQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let kinds = match q.kinds.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        None => Vec::new(),
        Some(raw) => raw
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|name| {
                madake_core::search::SearchKind::parse(name)
                    .ok_or_else(|| bad_request(format!("unknown search kind: {name}")))
            })
            .collect::<Result<Vec<_>, _>>()?,
    };
    off_runtime(doc, move |doc| {
        let project = doc.snapshot().view();
        let hits = madake_core::search::search_project(&project, &q.q, &kinds);
        Ok(Json(serde_json::json!({ "count": hits.len(), "hits": hits })))
    })
    .await
}

/// デバイスナビゲータのツリー (参照記号 → 機能: コイル/接点/端子/本体)。
async fn get_devices(State(doc): State<SharedDoc>) -> Result<Json<serde_json::Value>, ApiError> {
    off_runtime(doc, move |doc| {
        let project = doc.snapshot().view();
        Ok(Json(serde_json::json!({ "devices": madake_core::search::device_tree(&project) })))
    })
    .await
}

#[derive(serde::Deserialize)]
struct ElectricalViewBody {
    sheet_id: uuid::Uuid,
    entity_ids: Vec<uuid::Uuid>,
    #[serde(default)]
    drafts: std::collections::BTreeMap<madake_core::electrical::Field, String>,
}

/// 選択したシンボルの電気特性 (項目ごとの値と出所)。役割のない部品は`view`がnull。
async fn post_electrical_view(
    State(doc): State<SharedDoc>,
    Json(body): Json<ElectricalViewBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    off_runtime(doc, move |doc| {
        let project = doc.snapshot().view();
        let view = madake_core::electrical::view(&project, body.sheet_id, &body.entity_ids, &body.drafts);
        Ok(Json(serde_json::json!({ "view": view })))
    })
    .await
}

/// 参照記号の振り直しの一覧 (現在と変更後)。図面は変えない (実行は`renumber_devices`コマンド)。
async fn post_renumber_preview(
    State(doc): State<SharedDoc>,
    Json(request): Json<madake_core::device_edit::RenumberRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    off_runtime(doc, move |doc| {
        let project = doc.snapshot().view();
        let rows = madake_core::device_edit::renumber_plan(&project, &request.scope, request.start, &request.overrides);
        Ok(Json(serde_json::json!({ "rows": rows })))
    })
    .await
}

/// 端子台1つのチャート (端子ごとの行・ジャンパ)。端子台でなければ400。
async fn get_terminal_chart(
    State(doc): State<SharedDoc>,
    Query(q): Query<TerminalQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    off_runtime(doc, move |doc| {
        doc.compute(&doc.snapshot(), |project| {
            let mut chart = madake_core::terminal_chart::terminal_chart_in_project(project, q.entity_id)
                .ok_or_else(|| "terminal block not found".to_string())?;
            chart.localize(Lang::from_opt(q.lang.as_deref()));
            Ok(Json(serde_json::json!(chart)))
        })
    })
    .await
}

/// 端子台チェック (未結線の端子・不正なジャンパ)。
async fn get_terminal_check(
    State(doc): State<SharedDoc>,
    Query(q): Query<TerminalQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    off_runtime(doc, move |doc| {
        doc.compute(&doc.snapshot(), |project| {
            let mut diagnostics = madake_core::terminal_chart::check_terminal_block_in_project(project, q.entity_id);
            diagnostics.iter_mut().for_each(|d| d.localize(Lang::from_opt(q.lang.as_deref())));
            Ok(Json(serde_json::json!(diagnostics)))
        })
    })
    .await
}

#[derive(Deserialize)]
struct ExportReportBody {
    /// 表示の言語。`en` なら帳票と図面の見出し・線色の名前を英語で出力する。省略時は日本語。
    #[serde(default)]
    lang: Option<String>,
    path: String,
    /// 帳票の種類 (`wire-list` / `terminal-chart` / `terminal-diagram` / `bom` / `xref` / `plc-io` / `panel-placement` / `cable-list` / `panel-wiring` / `load-table` / `protection-table` / `plc-assignments` / `harness` / `mark-tubes` / `wire-cut`)。
    kind: madake_core::report_sheet::ReportKind,
    /// 出力形式 (`csv` / `pdf`)。
    format: madake_core::report_sheet::ReportFormat,
    /// 端子台チャート・端子接続図の対象を1つの端子台に絞る場合のentity id。
    /// `plc-assignments`ではPLCモジュールのシンボルのentity id (モジュールが1つなら省略できる)。
    #[serde(default)]
    entity_id: Option<Uuid>,
}

/// 帳票1種を1ファイルへ書き出す。`count`はCSVなら行数、PDFならページ数。
async fn post_export_report(
    State(api): State<DocPartsApi>,
    Json(body): Json<ExportReportBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    off_runtime(api.doc, move |doc| {
        let _order = doc.lock_exports();
        let (bytes, count) = doc.report_bytes(&api.parts, body.kind, body.format, body.entity_id, Lang::from_opt(body.lang.as_deref()))?;
        std::fs::write(&body.path, bytes).map_err(|e| e.to_string())?;
        Ok(Json(serde_json::json!({ "written": body.path, "count": count })))
    })
    .await
}

async fn post_export_bom(
    State(api): State<DocPartsApi>,
    Json(body): Json<PathBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    off_runtime(api.doc, move |doc| {
        let _order = doc.lock_exports();
        std::fs::write(&body.path, doc.bom_file(&api.parts, Lang::from_opt(body.lang.as_deref()))).map_err(|e| e.to_string())?;
        Ok(Json(serde_json::json!({ "written": body.path })))
    })
    .await
}

async fn post_export_wire_list(
    State(doc): State<SharedDoc>,
    Json(body): Json<PathBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    off_runtime(doc, move |doc| {
        let _order = doc.lock_exports();
        std::fs::write(&body.path, &*doc.wire_list_file(Lang::from_opt(body.lang.as_deref()))?).map_err(|e| e.to_string())?;
        Ok(Json(serde_json::json!({ "written": body.path })))
    })
    .await
}

/// パッチのSSEストリーム。接続時点以降の全patchをJSONで流す。
async fn get_events(
    State(doc): State<SharedDoc>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let rx = doc.patches.subscribe();
    let stream = futures::stream::unfold(rx, |mut rx| async move {
        loop {
            match rx.recv().await {
                Ok(patch) => {
                    let event = Event::default()
                        .event("patch")
                        .data(serde_json::to_string(&patch).unwrap_or_default());
                    return Some((Ok(event), rx));
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                Err(tokio::sync::broadcast::error::RecvError::Closed) => return None,
            }
        }
    });
    Sse::new(stream).keep_alive(axum::response::sse::KeepAlive::default())
}

/// エージェントAPIの状態(ドキュメント + マネージャ)。
#[derive(Clone)]
struct AgentApi {
    doc: SharedDoc,
    agent: Arc<AgentManager>,
}

#[derive(Deserialize)]
struct AgentSendBody {
    /// 継続する会話。省略時は新規会話を作る。
    conversation_id: Option<Uuid>,
    prompt: String,
    model: Option<String>,
    /// 添付 (画像・PDF)。ファイルのパスかbase64の中身。省略時は添付なし。
    #[serde(default)]
    attachments: Vec<madake_agent::AttachmentInput>,
    /// 画面に表示しているシート。省略時は先頭シート。
    #[serde(default)]
    sheet_id: Option<Uuid>,
}

async fn post_agent_send(
    State(state): State<AgentApi>,
    Json(body): Json<AgentSendBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let sheet_id = body.sheet_id;
    let context =
        off_runtime(state.doc.clone(), move |doc| Ok(crate::agent::drawing_context_for(&doc, sheet_id))).await?;
    let attachments =
        madake_agent::attachments::resolve_all(&body.attachments).map_err(bad_request)?;
    let id = state
        .agent
        .send_with_attachments(
            body.conversation_id,
            &body.prompt,
            attachments,
            body.model,
            Some(context),
        )
        .await
        .map_err(bad_request)?;
    Ok(Json(serde_json::json!({ "conversation_id": id })))
}

#[derive(Deserialize)]
struct ConversationRefBody {
    conversation_id: Uuid,
}

async fn post_agent_cancel(
    State(state): State<AgentApi>,
    Json(body): Json<ConversationRefBody>,
) -> Json<serde_json::Value> {
    let cancelled = state.agent.cancel(body.conversation_id);
    Json(serde_json::json!({ "cancelled": cancelled }))
}

async fn get_agent_conversations(State(state): State<AgentApi>) -> Json<Vec<Conversation>> {
    Json(state.agent.conversations())
}

/// 図面に編集が残っているターンと、その数。画面が図面の変更のたびに読む。
async fn get_agent_live_turns(State(state): State<AgentApi>) -> Json<std::collections::HashMap<Uuid, u64>> {
    Json(state.agent.live_turns())
}

/// 会話を1件削除する (履歴ファイルにもすぐ反映する)。
async fn delete_agent_conversation(
    State(state): State<AgentApi>,
    axum::extract::Path(id): axum::extract::Path<Uuid>,
) -> Result<Json<serde_json::Value>, ApiError> {
    state.agent.delete_conversation(id).map_err(bad_request)?;
    Ok(Json(serde_json::json!({ "deleted": [id] })))
}

/// 応答中でない会話をすべて削除する。
async fn delete_agent_conversations(
    State(state): State<AgentApi>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let deleted = state.agent.delete_all_conversations().map_err(bad_request)?;
    Ok(Json(serde_json::json!({ "deleted": deleted })))
}

#[derive(Deserialize)]
struct UndoTurnBody {
    conversation_id: Uuid,
    /// 巻き戻す対象のターンID(`conversations`の`messages[].turn_id`)。
    turn_id: Uuid,
}

async fn post_agent_undo_turn(
    State(state): State<AgentApi>,
    Json(body): Json<UndoTurnBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let revision = state
        .agent
        .undo_turn(body.conversation_id, body.turn_id)
        .map_err(bad_request)?;
    Ok(Json(serde_json::json!({ "revision": revision })))
}

async fn get_agent_detect(State(state): State<AgentApi>) -> Result<Json<DetectResult>, ApiError> {
    state.agent.detect().await.map(Json).map_err(bad_request)
}

/// 現在のアプリ設定(`~/.madakecad/settings.json`の内容)。
async fn get_settings(State(state): State<AgentApi>) -> Json<AppSettings> {
    Json(state.agent.settings())
}

/// プロバイダの状態(**APIキーそのものは返さない**。保存済みかどうかだけ)。
///
/// キーチェーンの読み出しはOSの許可ダイアログで止まることがあるため、非同期ランタイムの
/// スレッドを塞がないようブロッキング用スレッドで行う(他のAPIは待たされない)。
async fn get_agent_provider(State(state): State<AgentApi>) -> Json<serde_json::Value> {
    Json(provider_status_blocking(&state.agent).await)
}

async fn provider_status_blocking(agent: &Arc<AgentManager>) -> serde_json::Value {
    crate::agent::provider_status_async(agent).await
}

/// APIキーの保存リクエスト。
#[derive(serde::Deserialize)]
struct ApiKeyBody {
    key: String,
    /// どのプロバイダのキーか(`anthropic_api` / `openai_compat` / `gemini`)。省略時はAnthropic。
    #[serde(default)]
    provider: Option<String>,
}

/// 削除するキーのプロバイダ指定(`?provider=gemini`など)。省略時はAnthropic。
#[derive(serde::Deserialize)]
struct ApiKeyQuery {
    #[serde(default)]
    provider: Option<String>,
}

/// APIキーをOSキーチェーンへ保存する。**設定ファイルには書かない。**
async fn put_agent_api_key(
    State(state): State<AgentApi>,
    Json(body): Json<ApiKeyBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let key = body.key;
    let account = crate::agent::key_account_for(body.provider.as_deref());
    tokio::task::spawn_blocking(move || madake_agent::secrets::set_api_key(account, &key))
        .await
        .map_err(|e| bad_request(e.to_string()))?
        .map_err(|e| bad_request(e.to_string()))?;
    Ok(Json(provider_status_blocking(&state.agent).await))
}

/// 保存済みのAPIキーを消す。
async fn delete_agent_api_key(
    State(state): State<AgentApi>,
    Query(query): Query<ApiKeyQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let account = crate::agent::key_account_for(query.provider.as_deref());
    tokio::task::spawn_blocking(move || madake_agent::secrets::clear_api_key(account))
        .await
        .map_err(|e| bad_request(e.to_string()))?
        .map_err(|e| bad_request(e.to_string()))?;
    Ok(Json(provider_status_blocking(&state.agent).await))
}

/// いま選んでいるプロバイダへ小さなリクエストを投げて設定が使えるか確かめる。
///
/// 失敗しても200で`{"ok": false, "error": "..."}`を返す(UIがそのまま表示する)。
async fn post_agent_test_connection(State(state): State<AgentApi>) -> Json<serde_json::Value> {
    Json(match state.agent.test_connection().await {
        Ok(model) => serde_json::json!({ "ok": true, "model": model }),
        // kind=UIが翻訳するための区分、error=翻訳が無いときにそのまま出せる説明
        Err(e) => serde_json::json!({ "ok": false, "error_kind": e.kind, "error": e.message }),
    })
}

/// アプリ設定を保存し、エージェントへ反映する。戻り値は正規化後の設定。
async fn put_settings(
    State(state): State<AgentApi>,
    Json(body): Json<AppSettings>,
) -> Result<Json<AppSettings>, ApiError> {
    crate::agent::update_settings(&state.agent, body)
        .map(Json)
        .map_err(bad_request)
}

/// エージェントイベントのSSEストリーム。
///
/// イベント名は`agent`、データはTauriの`agent:event`と同一のJSON
/// (`{"conversation_id": "...", "event": {"type": ...}}`)。
async fn get_agent_events(
    State(state): State<AgentApi>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let rx = state.agent.subscribe();
    let stream = futures::stream::unfold(rx, |mut rx| async move {
        loop {
            match rx.recv().await {
                Ok(event) => {
                    let event = Event::default()
                        .event("agent")
                        .data(serde_json::to_string(&event).unwrap_or_default());
                    return Some((Ok(event), rx));
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                Err(tokio::sync::broadcast::error::RecvError::Closed) => return None,
            }
        }
    });
    Sse::new(stream).keep_alive(axum::response::sse::KeepAlive::default())
}

/// エージェントマネージャを必要とするRouter(ブラウザ検証用。Tauri IPCと同じ
/// マネージャを共有)。`/save`・`/load`もチャット履歴を伴うためここに置く。
/// `/settings`はマネージャへ反映するため同様。
fn agent_router(state: AgentApi) -> Router {
    Router::new()
        .route("/api/v1/save", post(post_save))
        .route("/api/v1/load", post(post_load))
        .route("/api/v1/import/kicad", post(post_import_kicad))
        .route("/api/v1/import/dxf", post(post_import_dxf))
        .route("/api/v1/agent/send", post(post_agent_send))
        .route("/api/v1/agent/cancel", post(post_agent_cancel))
        .route(
            "/api/v1/agent/conversations",
            get(get_agent_conversations).delete(delete_agent_conversations),
        )
        .route(
            "/api/v1/agent/conversations/{id}",
            axum::routing::delete(delete_agent_conversation),
        )
        .route("/api/v1/agent/live-turns", get(get_agent_live_turns))
        .route("/api/v1/agent/undo-turn", post(post_agent_undo_turn))
        .route("/api/v1/agent/detect", get(get_agent_detect))
        .route("/api/v1/agent/provider", get(get_agent_provider))
        .route(
            "/api/v1/agent/api-key",
            axum::routing::put(put_agent_api_key).delete(delete_agent_api_key),
        )
        .route(
            "/api/v1/agent/test-connection",
            post(post_agent_test_connection),
        )
        .route("/api/v1/agent/events", get(get_agent_events))
        .route("/api/v1/settings", get(get_settings).put(put_settings))
        .with_state(state)
}

/// ローカル由来のOriginか。
///
/// 判定対象は`localhost` / `127.0.0.1` / `::1` / `*.localhost`(Tauri WindowsのWebView2は
/// `http://tauri.localhost`、macOS/Linuxは`tauri://localhost`を送る)。
/// ポート番号は任意(viteは1420、他ツールは任意ポートを使う)。
pub fn is_local_origin(origin: &str) -> bool {
    let Some(rest) = ["http://", "https://", "tauri://"]
        .iter()
        .find_map(|scheme| origin.strip_prefix(scheme))
    else {
        return false;
    };
    if rest.is_empty() || rest.contains('/') || rest.contains('@') {
        return false;
    }
    // `host:port` / `[::1]:port` からホスト部を取り出す
    let host = match rest.rsplit_once(':') {
        Some((host, port)) if !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) => host,
        _ => rest,
    };
    let host = host.trim_start_matches('[').trim_end_matches(']');
    matches!(host, "localhost" | "127.0.0.1" | "::1") || host.ends_with(".localhost")
}

/// このパソコン宛てのHostか (`127.0.0.1` / `localhost` / `[::1]`。ポート番号は任意)。
///
/// DNSリバインディング (自分のドメイン名をこのパソコンへ向ける) をしたWebページのリクエストは、
/// 同じオリジンのGETなのでOriginが付かないが、Hostはそのドメイン名になる。
fn is_local_host(host: &str) -> bool {
    let name = match host.rsplit_once(':') {
        // 角かっこの中の`:`はIPv6アドレスの一部
        Some((name, port)) if !port.ends_with(']') => {
            if port.is_empty() || !port.bytes().all(|b| b.is_ascii_digit()) {
                return false;
            }
            name
        }
        _ => host,
    };
    matches!(name.to_ascii_lowercase().as_str(), "localhost" | "127.0.0.1" | "[::1]")
}

fn is_local_request(request: &axum::extract::Request) -> bool {
    let local = |name, allowed: fn(&str) -> bool| {
        request.headers().get_all(name).iter().all(|v| v.to_str().is_ok_and(allowed))
    };
    local(axum::http::header::ORIGIN, is_local_origin)
        && local(axum::http::header::HOST, is_local_host)
        && request.uri().authority().is_none_or(|a| is_local_host(a.as_str()))
}

/// 外部WebページからのCSRF的な呼び出しとDNSリバインディングを弾む。
///
/// このサーバーは127.0.0.1バインドだが、任意のWebページのJSからは
/// `http://127.0.0.1:9310/api/v1/agent/send`を叩けてしまう(それだけでAIに図面を
/// 編集させられる)。Originが付かないリクエスト(curl・CLI・Tauri webview)は許可し、
/// ローカル以外のOriginが付いていれば403で拒否する。Hostがこのパソコン以外でも
/// 拒否する ([`is_local_host`])。ブラウザは必ずHostを付けるので、無いものは通す。
pub(crate) async fn guard_local(
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    if is_local_request(&request) {
        return next.run(request).await;
    }
    (StatusCode::FORBIDDEN, "MadakeCADのサーバーはローカルからのみ利用できます").into_response()
}

#[derive(Deserialize)]
struct PartsQuery {
    query: Option<String>,
    category: Option<String>,
}

async fn get_parts(
    State(parts): State<SharedParts>,
    Query(q): Query<PartsQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let db = parts.lock().unwrap();
    let hits = db
        .search_parts(q.query.as_deref().unwrap_or(""), q.category.as_deref())
        .map_err(bad_request)?;
    Ok(Json(serde_json::json!(hits)))
}

async fn post_part(
    State(parts): State<SharedParts>,
    Json(part): Json<madake_core::parts::Part>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let db = parts.lock().unwrap();
    db.upsert_part(&part).map_err(bad_request)?;
    Ok(Json(
        serde_json::json!({ "ok": true, "part_no": part.part_no }),
    ))
}

async fn get_part(
    State(parts): State<SharedParts>,
    axum::extract::Path(part_no): axum::extract::Path<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let db = parts.lock().unwrap();
    let part = db.get_part(&part_no).map_err(bad_request)?;
    Ok(Json(serde_json::json!(part)))
}

#[derive(Deserialize)]
struct Model3dBody {
    model_3d: String,
}

async fn put_part_model_3d(
    State(parts): State<SharedParts>,
    axum::extract::Path(part_no): axum::extract::Path<String>,
    Json(body): Json<Model3dBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let db = parts.lock().unwrap();
    db.set_model_3d(&part_no, &body.model_3d).map_err(bad_request)?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

#[derive(Deserialize)]
struct TerminalCapacityBody {
    #[serde(default)]
    max_wires: Option<u32>,
    #[serde(default)]
    max_sq: Option<f64>,
}

async fn put_part_terminal_capacity(
    State(parts): State<SharedParts>,
    axum::extract::Path(part_no): axum::extract::Path<String>,
    Json(body): Json<TerminalCapacityBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let db = parts.lock().unwrap();
    db.set_terminal_capacity(&part_no, body.max_wires, body.max_sq).map_err(bad_request)?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

async fn get_electrical_reference() -> Json<madake_core::electrical::ElectricalReference> {
    Json(madake_core::electrical::reference())
}

async fn delete_part(
    State(parts): State<SharedParts>,
    axum::extract::Path(part_no): axum::extract::Path<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let db = parts.lock().unwrap();
    let deleted = db.delete_part(&part_no).map_err(bad_request)?;
    Ok(Json(serde_json::json!({ "deleted": deleted })))
}

async fn get_wire_parts(
    State(parts): State<SharedParts>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let db = parts.lock().unwrap();
    Ok(Json(serde_json::json!(db
        .list_wire_parts()
        .map_err(bad_request)?)))
}

async fn post_wire_part(
    State(parts): State<SharedParts>,
    Json(row): Json<madake_core::parts::WirePartRow>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let db = parts.lock().unwrap();
    db.upsert_wire_part(&row).map_err(bad_request)?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

/// ドキュメントと部品DBの両方を読むルートの状態。盤レイアウト (未配置部品の外形寸法) と
/// 帳票出力 (部品表の引き当て) が部品DBを引く。
#[derive(Clone)]
struct DocPartsApi {
    doc: SharedDoc,
    parts: SharedParts,
}

/// 未配置部品 = 回路図にあって、どの盤レイアウトシートにもフットプリントが無い部品
/// (M4仕様 §8)。外形寸法は部品DBの`footprint_w`/`footprint_h`、登録の無い型番は既定の矩形。
async fn get_unplaced_components(
    State(api): State<DocPartsApi>,
) -> Result<Json<serde_json::Value>, ApiError> {
    off_runtime(api.doc, move |doc| {
        let sizes = {
            let db = api.parts.lock().unwrap();
            db.footprint_sizes().map_err(|e| e.to_string())?
        };
        let project = doc.snapshot().view();
        Ok(Json(serde_json::json!({
            "unplaced": madake_core::panel::unplaced_components(&project, &sizes)
        })))
    })
    .await
}

async fn health(State(doc): State<SharedDoc>) -> Result<Json<serde_json::Value>, ApiError> {
    let file = crate::blocking(move || doc.file_state()).await.map_err(bad_request)?;
    Ok(Json(serde_json::json!({ "name": "MadakeCAD Link API", "version": 1, "file": file })))
}

/// /api/v1 のRouterを構築する。
///
/// アクセスはローカルオリジンに限定する(サーバーは127.0.0.1バインドだが、
/// 外部Webページのブラウザからは到達できてしまうため)。ブラウザ以外
/// (curl・madake CLI・FreeCADアドオン)はOriginを付けず、Hostは127.0.0.1なので影響を受けない。
pub fn router(doc: SharedDoc, agent: Arc<AgentManager>, parts: SharedParts) -> Router {
    let agent_routes = agent_router(AgentApi {
        doc: doc.clone(),
        agent,
    });
    // 部品DBも引く入口 (未配置部品の外形・帳票のBOM引き当て)
    let panel_routes = Router::new()
        .route("/api/v1/panel/unplaced", get(get_unplaced_components))
        .route("/api/v1/export/pdf-book", post(post_export_pdf_book))
        .route("/api/v1/export/report", post(post_export_report))
        .route("/api/v1/export/bom", post(post_export_bom))
        .with_state(DocPartsApi {
            doc: doc.clone(),
            parts: parts.clone(),
        });
    let parts_routes = Router::new()
        .route("/api/v1/parts", get(get_parts).post(post_part))
        .route(
            "/api/v1/parts/{part_no}",
            get(get_part).delete(delete_part),
        )
        .route(
            "/api/v1/parts/{part_no}/model-3d",
            axum::routing::put(put_part_model_3d),
        )
        .route(
            "/api/v1/parts/{part_no}/terminal-capacity",
            axum::routing::put(put_part_terminal_capacity),
        )
        .route(
            "/api/v1/wire-parts",
            get(get_wire_parts).post(post_wire_part),
        )
        .with_state(parts);
    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::predicate(|origin, _| {
            origin.to_str().map(is_local_origin).unwrap_or(false)
        }))
        .allow_methods(AllowMethods::mirror_request())
        .allow_headers(AllowHeaders::mirror_request());
    Router::new()
        .route("/api/v1", get(health))
        .route("/api/v1/project", get(get_project))
        .route("/api/v1/symbols", get(get_symbols))
        .route("/api/v1/symbols/user", get(get_user_symbols))
        .route("/api/v1/symbols/user/save", post(post_save_user_symbol))
        .route("/api/v1/symbols/user/delete", post(post_delete_user_symbol))
        .route("/api/v1/symbols/duplicate", post(post_duplicate_symbol))
        .route("/api/v1/netlist", get(get_netlist))
        .route("/api/v1/connections", get(get_connections))
        .route("/api/v1/net-order", post(post_net_order))
        .route("/api/v1/potentials", get(get_potentials))
        .route("/api/v1/potentials/list", get(get_potential_list))
        .route("/api/v1/wire-numbers", get(get_wire_numbers))
        .route("/api/v1/wire-numbers/info", get(get_wire_number_info))
        .route("/api/v1/wire-numbers/counts", get(get_wire_number_counts))
        .route("/api/v1/wire-numbers/preview", post(post_wire_number_preview))
        .route("/api/v1/verify", get(get_verify))
        .route("/api/v1/verify/report", get(get_verify_report))
        .route("/api/v1/tidy-metrics", get(get_tidy_metrics))
        .route("/api/v1/variants/start", post(post_variants_start))
        .route("/api/v1/variants/finish", post(post_variants_finish))
        .route("/api/v1/search", get(get_search))
        .route("/api/v1/devices", get(get_devices))
        .route("/api/v1/electrical/view", post(post_electrical_view))
        .route("/api/v1/electrical/reference", get(get_electrical_reference))
        .route("/api/v1/devices/renumber-preview", post(post_renumber_preview))
        .route("/api/v1/terminals", get(get_terminals))
        .route("/api/v1/terminals/chart", get(get_terminal_chart))
        .route("/api/v1/terminals/check", get(get_terminal_check))
        .route("/api/v1/plc/modules", get(get_plc_modules))
        .route(
            "/api/v1/plc/assignments",
            get(get_plc_assignments).put(put_plc_assignments),
        )
        .route("/api/v1/plc/assignments/import", post(post_plc_import))
        .route("/api/v1/plc/generate", post(post_plc_generate))
        .route("/api/v1/simulate/op", post(post_simulate_op))
        .route("/api/v1/simulate/voltage-drops", post(post_voltage_drops))
        .route("/api/v1/route/reroute", post(post_route_reroute))
        .route("/api/v1/route/arrange", post(post_route_arrange))
        .route("/api/v1/draft/function-sheet", post(post_draft_function_sheet))
        .route("/api/v1/draft/check", post(post_draft_check))
        .route("/api/v1/draft/source", post(post_draft_source))
        .route("/api/v1/draft/check-sheet", post(post_draft_check_sheet))
        .route("/api/v1/templates", get(get_templates))
        .route("/api/v1/templates/apply", post(post_apply_template))
        .route("/api/v1/frame-templates", get(get_frame_templates))
        .route("/api/v1/stroke-fonts/{id}", get(get_stroke_font))
        .route("/api/v1/frame-templates/save", post(post_save_frame_template))
        .route("/api/v1/macros", get(get_macros))
        .route("/api/v1/macros/build", post(post_build_macro))
        .route("/api/v1/macros/save", post(post_save_macro))
        .route("/api/v1/macros/apply", post(post_apply_macro))
        .route("/api/v1/macros/apply-inline", post(post_apply_macro_inline))
        .route("/api/v1/commands", post(post_commands))
        .route("/api/v1/project/wire-parts", get(get_project_wire_parts))
        .route(
            "/api/v1/project/wire-parts/csv",
            post(post_project_wire_parts_csv),
        )
        .route(
            "/api/v1/project/wire-parts/parse",
            post(post_project_wire_parts_parse),
        )
        .route("/api/v1/export/wire-parts", post(post_export_wire_parts))
        .route("/api/v1/undo", post(post_undo))
        .route("/api/v1/redo", post(post_redo))
        .route("/api/v1/export/svg", post(post_export_svg))
        .route("/api/v1/export/pdf", post(post_export_pdf))
        .route("/api/v1/export/dxf", post(post_export_dxf))
        .route("/api/v1/export/kicad", post(post_export_kicad))
        .route("/api/v1/export/wire-list", post(post_export_wire_list))
        .route("/api/v1/events", get(get_events))
        .with_state(doc)
        .merge(parts_routes)
        .merge(panel_routes)
        .merge(agent_routes)
        .layer(cors)
        // CORSより外側。プリフライトもここを通す(外部オリジンはここで403)
        .layer(axum::middleware::from_fn(guard_local))
}

use std::path::PathBuf;
mod auto_draw;
mod quit;
mod recovery;
mod updates;

use madake_core::{localized, Lang, Localize};
use std::sync::Arc;

use madake_agent::{AgentManager, AppSettings, Conversation, DetectResult};
use madake_core::{Command, Engine, Patch, Project, SymbolDef};
use madake_mcp::SharedDoc;
use tauri::{Emitter, State};
use uuid::Uuid;

/// MCPサーバーの待受ポート。環境変数MADAKE_MCP_PORTで上書き可能。
const DEFAULT_MCP_PORT: u16 = 9310;

/// 編集がこの時間止まったら、保存した内容と同じかを調べて画面へ知らせる。
const FILE_STATE_QUIET: std::time::Duration = std::time::Duration::from_millis(500);

struct AppState {
    doc: SharedDoc,
    agent: Arc<AgentManager>,
    parts: madake_mcp::SharedParts,
}

#[derive(serde::Serialize)]
struct ProjectSnapshot {
    revision: u64,
    project: std::sync::Arc<Project>,
    can_undo: bool,
    can_redo: bool,
}

/// 時間のかかる読み取りを、画面の処理と非同期ランタイムを止めないスレッドで行う。
async fn off_main<T: Send + 'static>(
    doc: &SharedDoc,
    work: impl FnOnce(SharedDoc) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    doc.calculate(madake_mcp::derived::Caller::Window, work).await?
}

#[tauri::command]
fn get_project(state: State<AppState>) -> ProjectSnapshot {
    let engine = state.doc.engine.lock().unwrap();
    ProjectSnapshot {
        revision: engine.revision(),
        project: engine.snapshot(),
        can_undo: engine.can_undo(),
        can_redo: engine.can_redo(),
    }
}

/// 部品挿入に並ぶ全シンボル = 同梱 + ユーザーの`~/MadakeCAD/symbols`(ユーザーが後ろ)。
#[tauri::command]
fn list_symbols() -> Vec<SymbolDef> {
    madake_core::symbol_library::all()
}

/// ユーザーシンボルだけの一覧(置き場のパス・読めなかったファイルの理由つき)。
#[tauri::command]
fn list_user_symbols() -> madake_core::symbol_library::SymbolLibrary {
    madake_core::symbol_library::list()
}

/// ユーザーシンボルを`~/MadakeCAD/symbols`へ保存する。
///
/// 検証に落ちたら**何も書かず**理由を全部返す(半分だけ直った定義を残さない)。
/// シンボルライブラリはファイルのドメインで、**undo履歴には乗らない**。
#[tauri::command]
fn save_user_symbol(
    symbol: SymbolDef,
) -> Result<serde_json::Value, Vec<madake_core::symbol_library::SymbolError>> {
    let (saved, path) = madake_core::symbol_library::save(&symbol)?;
    Ok(serde_json::json!({ "symbol": saved, "path": path.display().to_string() }))
}

/// ユーザーシンボルを削除する。使用中は`force`なしでは消さない。**undoでは戻らない**。
#[tauri::command]
fn delete_user_symbol(
    state: State<AppState>,
    id: String,
    force: bool,
) -> Result<serde_json::Value, String> {
    let (path, in_use) = state
        .doc
        .delete_user_symbol(&id, force)
        .map_err(|e| e.to_string())?;
    Ok(serde_json::json!({ "path": path, "in_use": in_use }))
}

/// 既存シンボルを複製した**下書き**を返す(ファイルにはまだ書かない)。
#[tauri::command]
fn duplicate_symbol(source_id: String) -> Result<SymbolDef, String> {
    madake_core::symbol_library::duplicate_from(&source_id).map_err(|e| e.to_string())
}

/// ユーザーシンボルの置き場(`~/MadakeCAD/symbols`)をOSのファイラで開く。
/// 無ければ作ってから開く。
#[tauri::command]
fn open_symbols_folder(app: tauri::AppHandle) -> Result<String, String> {
    use tauri_plugin_opener::OpenerExt;

    let dir = madake_core::symbol_library::user_dir().ok_or("home directory not found")?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.display().to_string();
    app.opener()
        .open_path(path.clone(), None::<&str>)
        .map_err(|e| e.to_string())?;
    Ok(path)
}

/// UI操作の編集。由来は`user`として履歴に残り、AIのターン巻き戻しに巻き込まれない。
#[tauri::command]
fn execute_command(state: State<AppState>, command: Command) -> Result<Patch, String> {
    state.doc.execute_user(command).map_err(|e| e.to_string())
}

/// UI操作の編集を**まとめて1回の編集**として実行する(undo一発)。部品の移動に配線を追従させる・
/// 配線と接続点を同時に置く、のように1操作が複数のコマンドになる編集が使う。由来は`user`。
/// 途中のコマンドが失敗したら何も適用されない。
#[tauri::command]
fn execute_commands(state: State<AppState>, commands: Vec<Command>) -> Result<Patch, String> {
    run_user_batch(&state.doc, commands)
}

fn run_user_batch(doc: &SharedDoc, commands: Vec<Command>) -> Result<Patch, String> {
    doc.execute_batch_as(commands, madake_core::EditOrigin::User)
        .map_err(|e| e.to_string())
}

/// 履歴の状態 (版番号と、元に戻す・やり直しができるか)。図面そのものは返さないので軽い。
/// AIやMCPの編集がpatchで届いたあと、UIが「元に戻す」の可否を合わせるのに使う。
#[derive(serde::Serialize)]
struct HistoryState {
    revision: u64,
    can_undo: bool,
    can_redo: bool,
}

#[tauri::command]
fn history_state(state: State<AppState>) -> HistoryState {
    history_of(&state.doc)
}

fn history_of(doc: &SharedDoc) -> HistoryState {
    let engine = doc.engine.lock().unwrap();
    HistoryState {
        revision: engine.revision(),
        can_undo: engine.can_undo(),
        can_redo: engine.can_redo(),
    }
}

/// 未配置部品(回路図にあって、どの盤レイアウトシートにもフットプリントが無い部品)。
/// 外形寸法は部品DBから引き、登録の無い型番は既定の矩形になる (M4仕様 §8)。
#[tauri::command]
fn unplaced_components(
    state: State<AppState>,
) -> Result<Vec<madake_core::panel::UnplacedComponent>, String> {
    let sizes = {
        let db = state.parts.lock().unwrap();
        db.footprint_sizes().map_err(|e| e.to_string())?
    };
    Ok(madake_core::panel::unplaced_components(&state.doc.snapshot().view(), &sizes))
}

/// 使える開始テンプレートの一覧(同梱+ユーザーの`~/MadakeCAD/templates`)。
#[tauri::command]
fn list_templates() -> madake_core::templates::TemplateList {
    madake_core::templates::list()
}

/// 使える図枠テンプレートの一覧(同梱+ユーザーの`~/MadakeCAD/templates/frames`)。
/// 差し替えは`set_frame_template`コマンド(`execute_command`)。
#[tauri::command]
fn list_frame_templates() -> madake_core::frame_template::FrameTemplateList {
    madake_core::frame_template::list()
}

/// 同梱ストロークフォントの字形 (Link API `GET /stroke-fonts/{id}` と同じもの)。
#[tauri::command]
fn get_stroke_font(id: String) -> Result<madake_core::stroke_font::StrokeFontData, String> {
    madake_core::stroke_font::font(&id).map(|f| f.data()).ok_or_else(|| format!("同梱していない書体です: {id}"))
}

/// 図枠エディタの保存: ユーザー図枠を`~/MadakeCAD/templates/frames/{id}.json`へ書く。
/// 検証に落ちたもの・同梱の図枠とidがぶつかるものは何も書かずに理由を返す。
/// 図枠はファイルのドメインなので**undo履歴には乗らない**。
#[tauri::command]
fn save_frame_template(
    template: madake_core::frame_template::FrameTemplate,
) -> Result<serde_json::Value, String> {
    let (saved, path) = madake_core::frame_template::save(&template)?;
    Ok(serde_json::json!({ "template": saved, "path": path.display().to_string() }))
}

/// ユーザー図枠の置き場(`~/MadakeCAD/templates/frames`)をOSのファイラで開く。
/// 無ければ作ってから開く。
#[tauri::command]
fn open_frame_templates_folder(app: tauri::AppHandle) -> Result<String, String> {
    use tauri_plugin_opener::OpenerExt;

    let dir = madake_core::frame_template::user_dir().ok_or("home directory not found")?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.display().to_string();
    app.opener()
        .open_path(path.clone(), None::<&str>)
        .map_err(|e| e.to_string())?;
    Ok(path)
}

/// ユーザーテンプレートの置き場(`~/MadakeCAD/templates`)をOSのファイラで開く。
/// 無ければ作ってから開く(「ここへJSONを置けば一覧に並ぶ」を実物で示す)。
#[tauri::command]
fn open_templates_folder(app: tauri::AppHandle) -> Result<String, String> {
    use tauri_plugin_opener::OpenerExt;

    let dir = madake_core::templates::user_dir().ok_or("home directory not found")?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.display().to_string();
    app.opener()
        .open_path(path.clone(), None::<&str>)
        .map_err(|e| e.to_string())?;
    Ok(path)
}

/// 開始テンプレートをシートへ適用する。UI操作なので由来は`user`、
/// **1回の編集**として履歴に乗るのでundo一発で全体が戻る。
#[tauri::command]
fn apply_template(
    state: State<AppState>,
    template_id: String,
    sheet_id: madake_core::SheetId,
) -> Result<Patch, String> {
    state
        .doc
        .apply_template(&template_id, sheet_id, madake_core::EditOrigin::User)
        .map_err(|e| e.to_string())
}

/// 整えバリアントの開始: シートを`count`枚複製する (UI操作=由来user、1回の編集)。
#[tauri::command]
fn start_variants(
    state: State<AppState>,
    sheet_id: madake_core::SheetId,
    count: usize,
    lang: Option<String>,
) -> Result<serde_json::Value, String> {
    let (patch, run) = state
        .doc
        .start_variants(sheet_id, count, madake_core::EditOrigin::User, Lang::from_opt(lang.as_deref()))?;
    Ok(serde_json::json!({ "patch": patch, "run": run }))
}

/// 整えバリアントの終了: 採用 (chosen_sheet_id) または破棄 (None)。1回の編集。
#[tauri::command]
fn finish_variants(
    state: State<AppState>,
    run: madake_core::variants::VariantRun,
    chosen_sheet_id: Option<madake_core::SheetId>,
) -> Result<Patch, String> {
    state
        .doc
        .finish_variants(&run, chosen_sheet_id, madake_core::EditOrigin::User)
}

/// シートの整え指標 (交差・重なり・グリッド外)。比較パネルが案ごとに出す。
#[tauri::command]
fn get_tidy_metrics(
    state: State<AppState>,
    sheet_id: madake_core::SheetId,
) -> Result<madake_core::tidy::TidyMetrics, String> {
    Ok(state.doc.tidy_report(sheet_id)?.metrics)
}

/// 使える回路マクロの一覧(ユーザーの`~/MadakeCAD/macros`)。
#[tauri::command]
fn list_macros() -> madake_core::macros::MacroList {
    madake_core::macros::list()
}

/// ユーザーマクロの置き場(`~/MadakeCAD/macros`)をOSのファイラで開く。
#[tauri::command]
fn open_macros_folder(app: tauri::AppHandle) -> Result<String, String> {
    use tauri_plugin_opener::OpenerExt;

    let dir = madake_core::macros::user_dir().ok_or("home directory not found")?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.display().to_string();
    app.opener()
        .open_path(path.clone(), None::<&str>)
        .map_err(|e| e.to_string())?;
    Ok(path)
}

/// 選択したエンティティから回路マクロを**組み立てるだけ**返す(ファイルには書かない)。
/// 保存ダイアログのプレビューと、⌘Cの無名マクロ(メモリ上のクリップボード)が使う。
#[tauri::command]
fn build_macro(
    state: State<AppState>,
    sheet_id: madake_core::SheetId,
    entity_ids: Vec<madake_core::EntityId>,
    meta: madake_core::macros::MacroMeta,
) -> Result<madake_core::macros::Macro, String> {
    state
        .doc
        .build_macro(sheet_id, &entity_ids, &meta)
        .map_err(|e| e.to_string())
}

/// 選択したエンティティを回路マクロとして保存する(図面は変更しない)。
/// 保存したマクロと書き出し先パスを返す。
#[tauri::command]
fn save_macro(
    state: State<AppState>,
    sheet_id: madake_core::SheetId,
    entity_ids: Vec<madake_core::EntityId>,
    meta: madake_core::macros::MacroMeta,
) -> Result<serde_json::Value, String> {
    let (m, path) = state
        .doc
        .save_macro(sheet_id, &entity_ids, &meta)
        .map_err(|e| e.to_string())?;
    Ok(serde_json::json!({ "macro": m, "path": path }))
}

/// 回路マクロをシートへ挿入する。UI操作なので由来は`user`、
/// **1回の編集**として履歴に乗るのでundo一発で全体が戻る。
/// 値セット(`value_set`)を指定すると、プレースホルダの行き先へ定格・型番が一括で入る。
#[tauri::command]
fn apply_macro(
    state: State<AppState>,
    macro_id: String,
    variant: Option<String>,
    value_set: Option<String>,
    sheet_id: madake_core::SheetId,
    at: madake_core::Point,
    rotation: Option<u16>,
    mirror_x: Option<bool>,
    mirror_y: Option<bool>,
) -> Result<Patch, String> {
    state
        .doc
        .apply_macro_mirrored(
            &macro_id,
            variant.as_deref(),
            value_set.as_deref(),
            sheet_id,
            at,
            rotation.unwrap_or(0),
            madake_core::macros::Mirror { x: mirror_x.unwrap_or(false), y: mirror_y.unwrap_or(false) },
            madake_core::EditOrigin::User,
        )
        .map_err(|e| e.to_string())
}

/// マクロ**そのもの**をシートへ挿入する(ライブラリのidを引かない)。
/// ⌘C/Vの無名マクロ用。`apply_macro`と同じく1回の編集なのでundo一発で戻る。
#[tauri::command]
fn apply_macro_inline(
    state: State<AppState>,
    r#macro: madake_core::macros::Macro,
    variant: Option<String>,
    value_set: Option<String>,
    sheet_id: madake_core::SheetId,
    at: madake_core::Point,
    rotation: Option<u16>,
    mirror_x: Option<bool>,
    mirror_y: Option<bool>,
) -> Result<Patch, String> {
    state
        .doc
        .insert_macro_mirrored(
            &r#macro,
            variant.as_deref(),
            value_set.as_deref(),
            sheet_id,
            at,
            rotation.unwrap_or(0),
            madake_core::macros::Mirror { x: mirror_x.unwrap_or(false), y: mirror_y.unwrap_or(false) },
            madake_core::EditOrigin::User,
        )
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn undo(state: State<AppState>) -> Result<Option<Patch>, String> {
    state.doc.undo().map_err(|e| e.to_string())
}

#[tauri::command]
fn redo(state: State<AppState>) -> Result<Option<Patch>, String> {
    state.doc.redo().map_err(|e| e.to_string())
}

/// `document`は画面が保存しようとしている図面のid。置き換わっていれば何も書かない。
///
/// ファイルを読み書きするコマンドは、ほかの入口の保存を待つことがあるので画面のスレッドで動かさない。
#[tauri::command(async)]
fn save_project(state: State<AppState>, path: String, document: Option<Uuid>) -> Result<(), String> {
    // 実処理はmadake-mcp側の共通関数(Link APIの/api/v1/saveと同一)
    madake_mcp::agent::save_drawing_with_chat(&state.doc, &state.agent, &PathBuf::from(path), document)
}

/// いまの保存先と未保存の有無 (変わったときは`doc:file`でも知らせる)。
#[tauri::command(async)]
fn file_state(state: State<AppState>) -> madake_mcp::FileState {
    state.doc.file_state()
}

#[tauri::command(async)]
fn load_project(state: State<AppState>, path: String, lang: Option<String>) -> Result<Patch, String> {
    let mut patch = madake_mcp::agent::load_project_with_chat(&state.doc, &state.agent, &PathBuf::from(path))?;
    patch.notes.localize(Lang::from_opt(lang.as_deref()));
    Ok(patch)
}

#[tauri::command(async)]
fn new_project(state: State<AppState>, name: String) -> Result<Patch, String> {
    Ok(madake_mcp::agent::new_project_with_chat(&state.doc, &state.agent, &name))
}

/// シートに描く線番 (印刷と同じまとまり)。大きい図面でも編集を待たせないよう、図面の写しに対して調べる。
#[tauri::command]
async fn get_wire_number_labels(
    state: State<'_, AppState>,
    sheet_id: madake_core::SheetId,
) -> Result<Vec<madake_core::number_table::WireNumberLabel>, String> {
    off_main(&state.doc, move |doc| Ok(doc.wire_number_labels(Some(sheet_id))?.to_vec())).await
}

/// 配線1本の線番の状況 (プロパティパネル用)。`text` は入力中の番号。
#[tauri::command]
async fn get_wire_number_info(
    state: State<'_, AppState>,
    wire_id: madake_core::EntityId,
    text: String,
) -> Result<Option<madake_core::number_query::WireNumberInfo>, String> {
    off_main(&state.doc, move |doc| {
        let snapshot = doc.snapshot();
        Ok(doc.compute(&snapshot, |p| madake_core::number_query::wire_number_info(p, wire_id, &text)))
    })
    .await
}

/// 採番の対象の、状態ごとの件数 (採番ダイアログ用)。
#[tauri::command]
async fn get_wire_number_counts(
    state: State<'_, AppState>,
    sheet_id: Option<madake_core::SheetId>,
    wires: Vec<madake_core::EntityId>,
) -> Result<madake_core::number_query::NumberCounts, String> {
    off_main(&state.doc, move |doc| {
        let snapshot = doc.snapshot();
        Ok(doc.compute(&snapshot, |p| madake_core::number_query::number_counts(p, sheet_id, &wires)))
    })
    .await
}

/// 線番の書式のプレビュー (書式ダイアログ用)。
#[tauri::command]
async fn preview_wire_numbering(
    state: State<'_, AppState>,
    rule: madake_core::numbering_rule::NumberingRule,
) -> Result<Vec<madake_core::number_query::PreviewRow>, String> {
    off_main(&state.doc, move |doc| {
        let snapshot = doc.snapshot();
        Ok(doc.compute(&snapshot, |p| madake_core::number_query::preview_numbering(p, &rule)))
    })
    .await
}

#[tauri::command]
async fn get_connections(state: State<'_, AppState>) -> Result<madake_core::connection_data::ConnectionListing, String> {
    connection_listing(&state.doc).await
}

/// [`get_connections`]の中身。
async fn connection_listing(doc: &SharedDoc) -> Result<madake_core::connection_data::ConnectionListing, String> {
    off_main(doc, move |doc| {
        let snapshot = doc.snapshot();
        Ok(doc.compute(&snapshot, madake_core::connection_data::listing))
    })
    .await
}

/// 接続順の画面の内容 (順を指定した場合の確認を含む。図面は変えない)。
#[tauri::command]
async fn get_net_order(
    state: State<'_, AppState>,
    request: madake_core::net_sequence::NetOrderRequest,
) -> Result<Option<madake_core::net_sequence::NetOrderView>, String> {
    net_order(&state.doc, request).await
}

/// [`get_net_order`]の中身。
async fn net_order(
    doc: &SharedDoc,
    request: madake_core::net_sequence::NetOrderRequest,
) -> Result<Option<madake_core::net_sequence::NetOrderView>, String> {
    off_main(doc, move |doc| {
        let snapshot = doc.snapshot();
        Ok(doc.compute(&snapshot, |p| madake_core::net_sequence::view(p, &request)))
    })
    .await
}

#[tauri::command]
async fn get_netlist(
    state: State<'_, AppState>,
    sheet_id: madake_core::SheetId,
) -> Result<Vec<madake_core::netlist::Net>, String> {
    off_main(&state.doc, move |doc| Ok(doc.netlist(Some(sheet_id))?.to_vec())).await
}

#[tauri::command]
async fn export_svg(
    state: State<'_, AppState>,
    sheet_id: madake_core::SheetId,
    path: String,
    lang: Option<String>,
) -> Result<(), String> {
    let lang = Lang::from_opt(lang.as_deref());
    off_main(&state.doc, move |doc| {
        let _order = doc.lock_exports();
        std::fs::write(&path, doc.sheet_svg(Some(sheet_id), lang)?).map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command(async)]
fn import_kicad(state: State<AppState>, path: String) -> Result<serde_json::Value, String> {
    let (patch, report) = madake_mcp::agent::import_kicad_with_chat(
        &state.doc,
        &state.agent,
        std::path::Path::new(&path),
    )?;
    Ok(serde_json::json!({ "patch": patch, "report": report }))
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn simulate_op(
    state: State<'_, AppState>,
    sheet_id: Option<madake_core::SheetId>,
    open_switches: Vec<String>,
    overrides: Option<std::collections::BTreeMap<String, std::collections::BTreeMap<String, String>>>,
    shorts: Option<Vec<String>>,
    case_id: Option<madake_core::EntityId>,
    operated: Option<Vec<String>>,
    list_without_source: Option<bool>,
    lang: Option<String>,
) -> Result<madake_mcp::link_api::AtRevision<std::sync::Arc<madake_core::sim::SimOpResult>>, String> {
    let lang = Lang::from_opt(lang.as_deref());
    let options = madake_core::sim::SimOptions {
        open_switches,
        overrides: overrides.unwrap_or_default(),
        shorts: shorts.unwrap_or_default(),
        faults: Vec::new(),
        operated: operated.unwrap_or_default(),
        list_without_source: list_without_source.unwrap_or_default(),
        ..Default::default()
    };
    off_main(&state.doc, move |doc| {
        let (revision, result) = doc.simulate(sheet_id, case_id, options).map_err(|mut reason| {
            reason.localize(lang);
            String::from(reason)
        })?;
        Ok(madake_mcp::link_api::AtRevision { revision, result: localized(result, lang) })
    })
    .await
}

#[tauri::command]
async fn voltage_drops(
    state: State<'_, AppState>,
    sheet_id: Option<madake_core::SheetId>,
    case_id: Option<madake_core::EntityId>,
    detail: Option<madake_core::EntityId>,
) -> Result<madake_mcp::link_api::AtRevision<std::sync::Arc<madake_core::voltage_drop::VoltageDrops>>, String> {
    off_main(&state.doc, move |doc| {
        let (revision, result) = doc.voltage_drops(sheet_id, case_id, detail)?;
        Ok(madake_mcp::link_api::AtRevision { revision, result })
    })
    .await
}

#[tauri::command]
fn search_parts(
    state: State<AppState>,
    query: Option<String>,
    category: Option<String>,
) -> Result<Vec<madake_core::parts::Part>, String> {
    let db = state.parts.lock().unwrap();
    db.search_parts(query.as_deref().unwrap_or(""), category.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_part(state: State<AppState>, part_no: String) -> Result<Option<madake_core::parts::Part>, String> {
    let db = state.parts.lock().unwrap();
    db.get_part(&part_no).map_err(|e| e.to_string())
}

#[tauri::command]
fn set_part_model_3d(state: State<AppState>, part_no: String, model_3d: String) -> Result<(), String> {
    let db = state.parts.lock().unwrap();
    db.set_model_3d(&part_no, &model_3d).map_err(|e| e.to_string())
}

/// 端子1つに接続できる本数と線径を部品DBに保存する (図面は変えない)。
#[tauri::command]
fn set_part_terminal_capacity(
    state: State<AppState>,
    part_no: String,
    max_wires: Option<u32>,
    max_sq: Option<f64>,
) -> Result<(), String> {
    let db = state.parts.lock().unwrap();
    db.set_terminal_capacity(&part_no, max_wires, max_sq).map_err(|e| e.to_string())
}

/// 許容電流の表と、電気の設定の初期値。
#[tauri::command]
fn electrical_reference() -> madake_core::electrical::ElectricalReference {
    madake_core::electrical::reference()
}

/// 部品の3Dモデルのファイルがこのコンピュータにあるか。デスクトップアプリだけが確認する
/// (Link APIには、任意のパスを調べられる入口を作らない)。
#[tauri::command]
fn part_model_exists(path: String) -> bool {
    std::path::Path::new(&path).is_file()
}

#[tauri::command]
async fn run_verification(
    state: State<'_, AppState>,
    sheet_id: Option<madake_core::SheetId>,
    lang: Option<String>,
) -> Result<Vec<madake_core::verify::Diagnostic>, String> {
    let lang = Lang::from_opt(lang.as_deref());
    // シート指定なし=プロジェクト全体。ネットラベル関連はシートを跨いだ統合ネットで評価する
    off_main(&state.doc, move |doc| {
        let mut diagnostics = doc.verify_report(sheet_id)?.1.diagnostics.clone();
        diagnostics.iter_mut().for_each(|d| d.localize(lang));
        Ok(diagnostics)
    })
    .await
}

/// `run_verification` の指摘に、回路計算の状態と計算の前提、計算したときの図面のrevisionを添えて返す。
#[tauri::command]
async fn run_verification_report(
    state: State<'_, AppState>,
    sheet_id: Option<madake_core::SheetId>,
    lang: Option<String>,
) -> Result<madake_mcp::link_api::AtRevision<std::sync::Arc<madake_core::verify::VerifyReport>>, String> {
    let lang = Lang::from_opt(lang.as_deref());
    off_main(&state.doc, move |doc| {
        let (revision, result) = doc.verify_report(sheet_id)?;
        Ok(madake_mcp::link_api::AtRevision { revision, result: localized(result, lang) })
    })
    .await
}

#[tauri::command(async)]
fn import_dxf(
    state: State<AppState>,
    path: String,
    wire_layers: Option<Vec<String>>,
) -> Result<serde_json::Value, String> {
    let options = madake_core::dxf::DxfImportOptions {
        wire_layers: wire_layers.unwrap_or_default(),
    };
    let (patch, report) = madake_mcp::agent::import_dxf_with_chat(
        &state.doc,
        &state.agent,
        std::path::Path::new(&path),
        &options,
    )?;
    Ok(serde_json::json!({ "patch": patch, "report": report }))
}

#[tauri::command]
async fn export_dxf(
    state: State<'_, AppState>,
    sheet_id: madake_core::SheetId,
    path: String,
    lang: Option<String>,
) -> Result<madake_core::ExportReport, String> {
    let lang = Lang::from_opt(lang.as_deref());
    off_main(&state.doc, move |doc| {
        let _order = doc.lock_exports();
        let (dxf, report) = doc.sheet_dxf(Some(sheet_id), lang)?;
        std::fs::write(&path, dxf).map_err(|e| e.to_string())?;
        Ok(report)
    })
    .await
}

#[tauri::command]
async fn export_kicad(
    state: State<'_, AppState>,
    sheet_id: madake_core::SheetId,
    path: String,
    lang: Option<String>,
) -> Result<madake_core::ExportReport, String> {
    let lang = Lang::from_opt(lang.as_deref());
    off_main(&state.doc, move |doc| {
        let _order = doc.lock_exports();
        let (sch, report) = doc.sheet_kicad(Some(sheet_id), lang)?;
        std::fs::write(&path, sch).map_err(|e| e.to_string())?;
        Ok(report)
    })
    .await
}

#[tauri::command]
async fn export_pdf(
    state: State<'_, AppState>,
    sheet_id: madake_core::SheetId,
    path: String,
    lang: Option<String>,
) -> Result<(), String> {
    let lang = Lang::from_opt(lang.as_deref());
    off_main(&state.doc, move |doc| {
        let _order = doc.lock_exports();
        std::fs::write(&path, doc.sheet_pdf(Some(sheet_id), lang)?).map_err(|e| e.to_string())
    })
    .await
}

/// 図面一式を1つのPDFへ (表紙+回路図全シート+選択帳票)。書き出したページ数を返す。
#[tauri::command]
async fn export_pdf_book(
    state: State<'_, AppState>,
    path: String,
    include_reports: Vec<madake_core::report_sheet::ReportKind>,
    cover: Option<bool>,
    lang: Option<String>,
) -> Result<usize, String> {
    let parts = state.parts.clone();
    let options = madake_core::pdf::PdfBookOptions { include_reports, cover: cover.unwrap_or(true) };
    let lang = Lang::from_opt(lang.as_deref());
    off_main(&state.doc, move |doc| {
        let _order = doc.lock_exports();
        let (pdf, pages) = doc.pdf_book(&parts, &options, lang)?;
        std::fs::write(&path, pdf).map_err(|e| e.to_string())?;
        Ok(pages)
    })
    .await
}

/// プロジェクト内検索 (⌘F)。参照記号・型番・ネット名・線番・テキストを横断する。
/// `kinds`が空なら全種別。結果は図面の読み順で、各ヒットはジャンプ先の所在を持つ。
#[tauri::command]
async fn search_project(
    state: State<'_, AppState>,
    query: String,
    kinds: Option<Vec<madake_core::search::SearchKind>>,
) -> Result<Vec<madake_core::search::SearchHit>, String> {
    off_main(&state.doc, move |doc| {
        Ok(madake_core::search::search_project(&doc.snapshot().view(), &query, &kinds.unwrap_or_default()))
    })
    .await
}

/// 「電位の一覧」とプロパティの「電位」の内容。
#[tauri::command]
async fn potential_list(state: State<'_, AppState>) -> Result<madake_core::potential::PotentialList, String> {
    off_main(&state.doc, |doc| {
        let snapshot = doc.snapshot();
        Ok(doc.compute(&snapshot, madake_core::potential::potential_list))
    })
    .await
}

/// 選択したシンボルの電気特性 (役割のない部品は null)。
#[tauri::command]
async fn electrical_view(
    state: State<'_, AppState>,
    sheet_id: uuid::Uuid,
    entity_ids: Vec<uuid::Uuid>,
    drafts: std::collections::BTreeMap<madake_core::electrical::Field, String>,
) -> Result<Option<madake_core::electrical::ElectricalView>, String> {
    off_main(&state.doc, move |doc| {
        Ok(madake_core::electrical::view(&doc.snapshot().view(), sheet_id, &entity_ids, &drafts))
    })
    .await
}

/// デバイスナビゲータのツリー (参照記号 → 機能: コイル/接点/端子/本体)。
#[tauri::command]
async fn get_device_tree(state: State<'_, AppState>) -> Result<Vec<madake_core::search::DeviceNode>, String> {
    off_main(&state.doc, |doc| Ok(madake_core::search::device_tree(&doc.snapshot().view()))).await
}

/// 参照記号の振り直しの一覧 (現在と変更後)。図面は変えない。
#[tauri::command]
async fn renumber_preview(
    state: State<'_, AppState>,
    request: madake_core::device_edit::RenumberRequest,
) -> Result<Vec<madake_core::device_edit::RenumberRow>, String> {
    off_main(&state.doc, move |doc| {
        let project = doc.snapshot().view();
        Ok(madake_core::device_edit::renumber_plan(&project, &request.scope, request.start, &request.overrides))
    })
    .await
}

/// 端子台エディタ・帳票の対象選択に出す端子台の一覧 (sheet_id省略でプロジェクト全体)。
#[tauri::command]
fn list_terminal_blocks(
    state: State<AppState>,
    sheet_id: Option<madake_core::SheetId>,
) -> Vec<madake_core::terminal_chart::TerminalBlockInfo> {
    madake_core::terminal_chart::terminal_block_infos(&state.doc.snapshot().view(), sheet_id)
}

/// 端子台1つのチャート (端子ごとの行・ジャンパ)。端子台でなければNone。
#[tauri::command]
async fn get_terminal_chart(
    state: State<'_, AppState>,
    entity_id: madake_core::EntityId,
    lang: Option<String>,
) -> Result<Option<madake_core::terminal_chart::TerminalChart>, String> {
    let lang = Lang::from_opt(lang.as_deref());
    off_main(&state.doc, move |doc| {
        let mut chart = doc.compute(&doc.snapshot(), |project| {
            madake_core::terminal_chart::terminal_chart_in_project(project, entity_id)
        });
        chart.localize(lang);
        Ok(chart)
    })
    .await
}

/// 端子台チェック (未結線の端子・不正なジャンパ)。
#[tauri::command]
async fn check_terminal_block(
    state: State<'_, AppState>,
    entity_id: madake_core::EntityId,
    lang: Option<String>,
) -> Result<Vec<madake_core::verify::Diagnostic>, String> {
    let lang = Lang::from_opt(lang.as_deref());
    off_main(&state.doc, move |doc| {
        let mut diagnostics = doc.compute(&doc.snapshot(), |project| {
            madake_core::terminal_chart::check_terminal_block_in_project(project, entity_id)
        });
        diagnostics.iter_mut().for_each(|d| d.localize(lang));
        Ok(diagnostics)
    })
    .await
}

/// 図面に置かれているPLC I/Oモジュールの一覧 (割付表エディタの選択肢)。
#[tauri::command]
fn list_plc_modules(state: State<AppState>) -> Vec<madake_core::plc::PlcModuleInfo> {
    madake_core::plc::plc_modules(&state.doc.snapshot().view())
}

/// 部品DBのPLCモジュールライブラリ (メーカ別のアドレス体系つき機種一覧)。
#[tauri::command]
fn list_plc_module_parts(state: State<AppState>) -> Result<Vec<madake_core::parts::Part>, String> {
    let db = state.parts.lock().unwrap();
    db.list_plc_modules().map_err(|e| e.to_string())
}

/// 1つのモジュールのI/O割付表 (接続先・線番は図面から読んだ値)。
#[tauri::command]
async fn get_plc_assignments(
    state: State<'_, AppState>,
    module_ref: String,
) -> Result<Vec<madake_core::plc::PlcPoint>, String> {
    off_main(&state.doc, move |doc| {
        Ok(doc.compute(&doc.snapshot(), |project| madake_core::plc::plc_points(project, &module_ref)))
    })
    .await
}

/// I/O割付表を丸ごと置き換える。UI操作なので由来は`user`、undo一発で元の表に戻る。
#[tauri::command]
fn set_plc_assignments(
    state: State<AppState>,
    assignments: Vec<madake_core::PlcAssignment>,
) -> Result<Patch, String> {
    state
        .doc
        .set_plc_assignments(assignments, madake_core::EditOrigin::User)
        .map_err(|e| e.to_string())
}

/// 割付表のCSVを取り込む (対象モジュールの行だけ置き換え)。undo一発で戻る。
#[tauri::command]
fn import_plc_assignments_csv(
    state: State<AppState>,
    module_ref: String,
    csv: String,
) -> Result<Patch, String> {
    state
        .doc
        .import_plc_assignments_csv(&module_ref, &csv, madake_core::EditOrigin::User)
        .map_err(|e| e.to_string())
}

/// 電線品番表 (線色+線径→品番) のCSVを取り込む。表全体を置き換え、undo一発で戻る。
/// 列は 線色・線径sq・電線品番 (+備考)。読めないCSVは理由を返し、表は変わらない。
#[tauri::command]
fn import_wire_parts_csv(state: State<AppState>, csv: String) -> Result<Patch, String> {
    state
        .doc
        .import_wire_parts_csv(&csv, madake_core::EditOrigin::User)
        .map_err(|e| e.to_string())
}

/// 電線品番表のCSVを読むだけ (適用しない)。ダイアログの下書きに読み込むのに使う。
#[tauri::command]
fn parse_wire_parts_csv(csv: String) -> Result<Vec<madake_core::WirePart>, String> {
    madake_core::wire_parts::parse_wire_parts_csv(&csv).map_err(|e| e.to_string())
}

/// 渡された行を電線品番表のCSVに書き出す (図面は変えない)。
#[tauri::command]
fn export_wire_parts_csv(wire_parts: Vec<madake_core::WirePart>, path: String) -> Result<(), String> {
    let csv = madake_core::wire_parts::wire_parts_csv_of(&wire_parts);
    std::fs::write(path, madake_core::reports::csv_file_bytes(&csv)).map_err(|e| e.to_string())
}

/// PLC I/O図面 (ラダーページ) を生成する。**1回の編集**なのでundo一発でページごと消える。
#[tauri::command]
fn generate_plc_sheet(
    state: State<AppState>,
    module_ref: String,
    module: madake_core::plc::PlcModuleSpec,
    options: Option<madake_core::plc::PlcSheetOptions>,
) -> Result<Patch, String> {
    state
        .doc
        .generate_plc_sheet(
            &module_ref,
            &module,
            &options.unwrap_or_default(),
            madake_core::EditOrigin::User,
        )
        .map_err(|e| e.to_string())
}

/// 帳票1種を1ファイルへ書き出す。戻り値はCSVなら行数、PDFならページ数。
#[tauri::command]
async fn export_report(
    state: State<'_, AppState>,
    kind: madake_core::report_sheet::ReportKind,
    format: madake_core::report_sheet::ReportFormat,
    entity_id: Option<madake_core::EntityId>,
    path: String,
    lang: Option<String>,
) -> Result<usize, String> {
    let parts = state.parts.clone();
    let lang = Lang::from_opt(lang.as_deref());
    off_main(&state.doc, move |doc| {
        let _order = doc.lock_exports();
        let (bytes, count) = doc.report_bytes(&parts, kind, format, entity_id, lang)?;
        std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
        Ok(count)
    })
    .await
}

#[tauri::command]
async fn export_bom(state: State<'_, AppState>, path: String, lang: Option<String>) -> Result<(), String> {
    let parts = state.parts.clone();
    let lang = Lang::from_opt(lang.as_deref());
    off_main(&state.doc, move |doc| {
        let _order = doc.lock_exports();
        std::fs::write(&path, doc.bom_file(&parts, lang)).map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
async fn export_wire_list(state: State<'_, AppState>, path: String, lang: Option<String>) -> Result<(), String> {
    let lang = Lang::from_opt(lang.as_deref());
    off_main(&state.doc, move |doc| {
        let _order = doc.lock_exports();
        std::fs::write(&path, &*doc.wire_list_file(lang)?).map_err(|e| e.to_string())
    })
    .await
}

/// エージェントへ1ターン送る。`conversation_id`省略で新規会話を作り、そのIDを返す。
///
/// 図面コンテキスト(アクティブシート・シート一覧・ネット数・座標系)は毎回付与する。
#[tauri::command]
async fn agent_send(
    state: State<'_, AppState>,
    conversation_id: Option<Uuid>,
    prompt: String,
    model: Option<String>,
    attachments: Option<Vec<madake_agent::AttachmentInput>>,
    // 画面に表示しているシート (省略時は先頭シート)
    sheet_id: Option<Uuid>,
) -> Result<Uuid, String> {
    let context = off_main(&state.doc, move |doc| Ok(madake_mcp::agent::drawing_context_for(&doc, sheet_id))).await?;
    // 添付 (画像・PDF) はファイルのパスかbase64で届く。読めないものがあれば何も送らない
    let attachments = madake_agent::attachments::resolve_all(&attachments.unwrap_or_default())
        .map_err(|e| e.to_string())?;
    state
        .agent
        .send_with_attachments(conversation_id, &prompt, attachments, model, Some(context))
        .await
        .map_err(|e| e.to_string())
}

/// 添付するファイルを下見する (名前・種類・大きさ・添付できない理由)。中身は読まない。
#[tauri::command]
fn agent_inspect_attachments(paths: Vec<String>) -> Vec<madake_agent::attachments::AttachmentInfo> {
    paths
        .iter()
        .map(|p| madake_agent::attachments::inspect_path(std::path::Path::new(p)))
        .collect()
}

/// 実行中のターンを中断する(中断した場合のみtrue)。
#[tauri::command]
fn agent_cancel(state: State<AppState>, conversation_id: Uuid) -> bool {
    state.agent.cancel(conversation_id)
}

// 図面のロックを待つことがあるので、画面のスレッドでは行わない
#[tauri::command(async)]
fn agent_list_conversations(state: State<AppState>) -> Vec<Conversation> {
    state.agent.conversations()
}

/// 図面に編集が残っているターンと、その数。
#[tauri::command(async)]
fn agent_live_turns(state: State<AppState>) -> std::collections::HashMap<Uuid, u64> {
    state.agent.live_turns()
}

/// 会話を1件削除する (応答中は断る)。保存したプロジェクトでは履歴ファイルにも反映する。
#[tauri::command]
fn agent_delete_conversation(state: State<AppState>, conversation_id: Uuid) -> Result<(), String> {
    state
        .agent
        .delete_conversation(conversation_id)
        .map_err(|e| e.to_string())
}

/// 応答中でない会話をすべて削除し、削除した会話のidを返す。
#[tauri::command]
fn agent_delete_all_conversations(state: State<AppState>) -> Result<Vec<Uuid>, String> {
    state
        .agent
        .delete_all_conversations()
        .map_err(|e| e.to_string())
}

/// 指定ターン(ターン安定ID)の編集を巻き戻す。戻り値は巻き戻し後のrevision。
#[tauri::command]
fn agent_undo_turn(
    state: State<AppState>,
    conversation_id: Uuid,
    turn_id: Uuid,
) -> Result<u64, String> {
    state
        .agent
        .undo_turn(conversation_id, turn_id)
        .map_err(|e| e.to_string())
}

/// claude CLIを検出する(パス・バージョン)。
#[tauri::command]
async fn agent_detect(state: State<'_, AppState>) -> Result<DetectResult, String> {
    state.agent.detect().await.map_err(|e| e.to_string())
}

/// プロバイダの状態(選択中のプロバイダ・モデル・APIキーが保存済みか)。
///
/// **APIキーそのものは返さない**(保存済みかどうかだけ)。
#[tauri::command]
async fn agent_provider_status(state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    Ok(madake_mcp::agent::provider_status_async(&state.agent).await)
}

/// APIキーをOSキーチェーンへ保存する。**設定ファイルには書かない。**
///
/// `provider`はどのプロバイダのキーかの指定(`anthropic_api` / `openai_compat` / `gemini`)。
/// 省略時はAnthropic(以前からの動作)。
#[tauri::command]
async fn agent_set_api_key(
    state: State<'_, AppState>,
    key: String,
    provider: Option<String>,
) -> Result<serde_json::Value, String> {
    let account = madake_mcp::agent::key_account_for(provider.as_deref());
    madake_agent::secrets::set_api_key(account, &key).map_err(|e| e.to_string())?;
    Ok(madake_mcp::agent::provider_status_async(&state.agent).await)
}

/// 保存済みのAPIキーを消す(`provider`省略時はAnthropic)。
#[tauri::command]
async fn agent_clear_api_key(
    state: State<'_, AppState>,
    provider: Option<String>,
) -> Result<serde_json::Value, String> {
    let account = madake_mcp::agent::key_account_for(provider.as_deref());
    madake_agent::secrets::clear_api_key(account).map_err(|e| e.to_string())?;
    Ok(madake_mcp::agent::provider_status_async(&state.agent).await)
}

/// いま選んでいるプロバイダへの疎通を試す(設定画面の「接続テスト」)。
///
/// 失敗しても`{"ok": false, "error": "..."}`を返す(理由をそのまま表示する)。
#[tauri::command]
async fn agent_test_connection(state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    Ok(match state.agent.test_connection().await {
        Ok(model) => serde_json::json!({ "ok": true, "model": model }),
        // kind=UIが翻訳するための区分、error=翻訳が無いときにそのまま出せる説明
        Err(e) => serde_json::json!({ "ok": false, "error_kind": e.kind, "error": e.message }),
    })
}

/// アプリ設定(`~/.madakecad/settings.json`)を取得する。
#[tauri::command]
fn get_settings(state: State<AppState>) -> AppSettings {
    state.agent.settings()
}

/// アプリ設定を保存し、エージェントへ反映する(次の送信から有効)。
///
/// 戻り値は正規化後の設定(空パスは未指定に畳まれる)。
#[tauri::command]
fn set_settings(state: State<AppState>, settings: AppSettings) -> Result<AppSettings, String> {
    madake_mcp::agent::update_settings(&state.agent, settings)
}

/// 同梱の規格ノート(`resources/knowledge/standards.md`)の実体パスを
/// エージェントへ渡す(`MADAKE_STANDARDS_PATH`)。
///
/// 配布時はアプリバンドル内のリソース、開発時(`tauri dev`)はリポジトリの
/// `src-tauri/resources/`を見る。どちらも見つからなければ何もしない
/// (madake-agentがビルド時に埋め込んだ同内容へフォールバックする)。
fn resolve_standards_resource(app: &tauri::AppHandle) {
    use tauri::path::BaseDirectory;
    use tauri::Manager;

    const RELATIVE: &str = "resources/knowledge/standards.md";
    let candidates = [
        app.path().resolve(RELATIVE, BaseDirectory::Resource).ok(),
        Some(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(RELATIVE)),
    ];
    for path in candidates.into_iter().flatten() {
        if path.is_file() {
            std::env::set_var(madake_agent::knowledge::STANDARDS_PATH_ENV, &path);
            return;
        }
    }
    eprintln!("規格ノート({RELATIVE})が見つかりません。埋め込みの内容で続行します");
}

/// 同梱の開始テンプレート(`resources/templates/*.json`)のディレクトリを
/// madake-coreへ渡す(`MADAKE_TEMPLATES_PATH`)。
///
/// 配布時はアプリバンドル内のリソース、開発時(`tauri dev`)はリポジトリの
/// `src-tauri/resources/`。どちらも見つからなければ何もしない
/// (madake-coreがビルド時に埋め込んだ同内容へフォールバックする)。
fn resolve_templates_resource(app: &tauri::AppHandle) {
    use tauri::path::BaseDirectory;
    use tauri::Manager;

    const RELATIVE: &str = "resources/templates";
    let candidates = [
        app.path().resolve(RELATIVE, BaseDirectory::Resource).ok(),
        Some(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(RELATIVE)),
    ];
    for path in candidates.into_iter().flatten() {
        if path.is_dir() {
            std::env::set_var(madake_core::templates::TEMPLATES_PATH_ENV, &path);
            return;
        }
    }
    eprintln!("開始テンプレート({RELATIVE})が見つかりません。埋め込みの内容で続行します");
}

/// 同梱の図枠テンプレート(`resources/frame_templates/*.json`)のディレクトリを
/// madake-coreへ渡す(`MADAKE_FRAME_TEMPLATES_PATH`)。解決の考え方は
/// [`resolve_templates_resource`]と同じ。
fn resolve_frame_templates_resource(app: &tauri::AppHandle) {
    use tauri::path::BaseDirectory;
    use tauri::Manager;

    const RELATIVE: &str = "resources/frame_templates";
    let candidates = [
        app.path().resolve(RELATIVE, BaseDirectory::Resource).ok(),
        Some(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(RELATIVE)),
    ];
    for path in candidates.into_iter().flatten() {
        if path.is_dir() {
            std::env::set_var(madake_core::frame_template::FRAME_TEMPLATES_PATH_ENV, &path);
            return;
        }
    }
    eprintln!("図枠テンプレート({RELATIVE})が見つかりません。埋め込みの内容で続行します");
}

/// 同梱ドキュメント(`docs/`の公開マニュアル01〜13)の場所をエージェントへ渡す
/// (`MADAKE_DOCS_PATH`)。
///
/// 配布時はアプリバンドル内のリソース(`../docs/*.md`は`_up_/docs`へ入る)、
/// 開発時(`tauri dev`)はリポジトリの`docs/`。見つからなければ何もしない
/// (madake-agentがドキュメント案内をプロンプトから省き、読めないファイルを出典にさせない)。
fn resolve_docs_resource(app: &tauri::AppHandle) {
    use tauri::path::BaseDirectory;
    use tauri::Manager;

    let candidates = [
        app.path()
            .resolve("_up_/docs", BaseDirectory::Resource)
            .ok(),
        app.path().resolve("docs", BaseDirectory::Resource).ok(),
        Some(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../docs")),
    ];
    for path in candidates.into_iter().flatten() {
        if path.join("01-overview.md").is_file() {
            std::env::set_var(madake_agent::knowledge::DOCS_PATH_ENV, &path);
            return;
        }
    }
    eprintln!("ドキュメント(docs/)が見つかりません。ドキュメント案内なしで続行します");
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let doc = SharedDoc::new(Engine::new(Project::new("無題プロジェクト")));
    let parts =
        madake_mcp::open_parts(&madake_core::parts::default_db_path()).unwrap_or_else(|e| {
            eprintln!("部品DBを開けませんでした ({e})。一時DBで継続します");
            let tmp = std::env::temp_dir().join("madake-parts-fallback.sqlite");
            madake_mcp::open_parts(&tmp).expect("一時部品DB")
        });
    // MCPサーバーの待受ポート。エージェントのCLIもこのポートの/mcpへ自己接続する
    let mcp_port = std::env::var("MADAKE_MCP_PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(DEFAULT_MCP_PORT);
    let agent = madake_mcp::agent::manager_with_tools(&doc, &parts, mcp_port);
    // 保存済みのアプリ設定(claude実行パス・図面の自動読み取り)を反映してから起動する
    madake_mcp::agent::load_and_apply_settings(&agent);

    let builder = tauri::Builder::default();
    // macOSの「終了」(⌘Q) を、未保存の確認が出る経路 (ウィンドウの閉じる要求) へ通す
    #[cfg(target_os = "macos")]
    let builder = builder.menu(quit::app_menu);
    builder
        .on_menu_event(|app, event| {
            if quit::is_quit_menu(event.id().as_ref()) {
                quit::request_quit(app);
            }
        })
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .manage(AppState {
            parts: parts.clone(),
            doc: doc.clone(),
            agent: Arc::clone(&agent),
        })
        .setup(move |app| {
            // 同梱の規格ノート(編集可能なMarkdown)の実体をエージェントへ教える。
            // 見つからなくてもビルドへ埋め込んだ同内容で動くので、失敗は警告だけ
            resolve_standards_resource(app.handle());
            // 同梱ドキュメント(操作方法・規格の出典)の場所も教える
            resolve_docs_resource(app.handle());
            // 同梱の開始テンプレート(編集可能なCommand列JSON)の場所も教える
            resolve_templates_resource(app.handle());
            resolve_frame_templates_resource(app.handle());

            // MCPサーバー起動 (127.0.0.1:port/mcp)。Link API(/api/v1)も同じポート
            let mcp_doc = doc.clone();
            let mcp_agent = Arc::clone(&agent);
            let mcp_parts = parts.clone();
            tauri::async_runtime::spawn(async move {
                if let Err(e) = madake_mcp::serve(mcp_doc, mcp_agent, mcp_parts, mcp_port).await {
                    eprintln!("MCP server error: {e}");
                }
            });

            // エージェントイベントをwebviewへ転送 (payload: {conversation_id, event})
            let agent_app = app.handle().clone();
            let mut agent_rx = agent.subscribe();
            tauri::async_runtime::spawn(async move {
                loop {
                    match agent_rx.recv().await {
                        Ok(event) => {
                            let _ = agent_app.emit("agent:event", &event);
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                    }
                }
            });

            // ファイル状態 (保存先・未保存) をwebviewへ知らせる。編集はひと区切りしてから調べる
            let file_app = app.handle().clone();
            tauri::async_runtime::spawn(doc.watch_file_state(FILE_STATE_QUIET, move |state| {
                let _ = file_app.emit("doc:file", &state);
            }));

            // patchブロードキャストをwebviewイベントへ転送
            let app_handle = app.handle().clone();
            let mut rx = doc.patches.subscribe();
            tauri::async_runtime::spawn(async move {
                loop {
                    match rx.recv().await {
                        Ok(patch) => {
                            let _ = app_handle.emit("doc:patch", &patch);
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                    }
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            updates::update_support_info,
            agent_inspect_attachments,
            get_project,
            list_symbols,
            list_user_symbols,
            save_user_symbol,
            delete_user_symbol,
            duplicate_symbol,
            open_symbols_folder,
            execute_command,
            execute_commands,
            history_state,
            list_templates,
            apply_template,
            open_templates_folder,
            list_frame_templates,
            get_stroke_font,
            save_frame_template,
            unplaced_components,
            open_frame_templates_folder,
            start_variants,
            finish_variants,
            get_tidy_metrics,
            list_macros,
            build_macro,
            save_macro,
            apply_macro,
            apply_macro_inline,
            open_macros_folder,
            undo,
            redo,
            save_project,
            load_project,
            new_project,
            file_state,
            get_netlist,
            get_connections,
            get_net_order,
            get_wire_number_labels,
            get_wire_number_info,
            get_wire_number_counts,
            preview_wire_numbering,
            run_verification,
            run_verification_report,
            search_parts,
            get_part,
            set_part_model_3d,
            set_part_terminal_capacity,
            electrical_reference,
            part_model_exists,
            simulate_op,
            voltage_drops,
            import_kicad,
            import_dxf,
            export_svg,
            export_pdf,
            export_dxf,
            export_kicad,
            export_pdf_book,
            export_report,
            search_project,
            get_device_tree,
            electrical_view,
            potential_list,
            renumber_preview,
            list_terminal_blocks,
            get_terminal_chart,
            check_terminal_block,
            list_plc_modules,
            list_plc_module_parts,
            get_plc_assignments,
            set_plc_assignments,
            import_plc_assignments_csv,
            import_wire_parts_csv,
            parse_wire_parts_csv,
            export_wire_parts_csv,
            generate_plc_sheet,
            auto_draw::reroute_wires,
            auto_draw::arrange_sheet,
            auto_draw::draft_source,
            auto_draw::draft_function_sheet,
            auto_draw::check_draft_sheet,
            export_bom,
            export_wire_list,
            agent_send,
            agent_cancel,
            agent_list_conversations,
            agent_live_turns,
            agent_delete_conversation,
            agent_delete_all_conversations,
            agent_undo_turn,
            agent_detect,
            agent_provider_status,
            agent_set_api_key,
            agent_clear_api_key,
            agent_test_connection,
            get_settings,
            set_settings,
            recovery::write_autosave,
            recovery::list_autosaves,
            recovery::discard_autosave,
            recovery::list_backups,
            recovery::stage_autosave,
            recovery::stage_backup,
            recovery::restore_staged
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc() -> SharedDoc {
        SharedDoc::new(madake_core::Engine::new(madake_core::Project::new("test")))
    }

    fn add_sheet(name: &str) -> Command {
        serde_json::from_value(serde_json::json!({
            "type": "add_sheet", "name": name, "size": "A3", "orientation": "Landscape"
        }))
        .unwrap()
    }

    fn remove_missing_sheet() -> Command {
        serde_json::from_value(serde_json::json!({
            "type": "remove_sheet", "sheet_id": "00000000-0000-4000-8000-0000000000ff"
        }))
        .unwrap()
    }

    /// Several edits sent together from the screen count as one edit: a single undo takes all of them back.
    /// 画面からまとめて送った複数の編集は1回の編集として扱われ、「元に戻す」1回で全部戻る。
    #[test]
    fn a_batch_from_the_screen_is_one_undo_step() {
        let doc = doc();
        let before = doc.engine.lock().unwrap().project().sheets.len();
        run_user_batch(&doc, vec![add_sheet("A"), add_sheet("B")]).unwrap();
        assert_eq!(doc.engine.lock().unwrap().project().sheets.len(), before + 2);
        doc.engine.lock().unwrap().undo().unwrap();
        let engine = doc.engine.lock().unwrap();
        assert_eq!(engine.project().sheets.len(), before);
        assert!(!engine.can_undo());
    }

    /// The window gets every connection of the drawing with its recorded length, and the data whose connection is gone.
    /// 画面は、図面の接続を記録した長さとともに受け取り、接続がなくなったデータも受け取る。
    #[test]
    fn the_window_gets_the_connections_and_the_data_without_one() {
        let project: madake_core::Project =
            serde_json::from_str(include_str!("../crates/madake-base/tests/fixtures/before-connection-data.mdkproj")).unwrap();
        let sheet_id = project.sheets[0].id;
        let doc = SharedDoc::new(madake_core::Engine::new(project));
        let read = || tauri::async_runtime::block_on(connection_listing(&doc)).unwrap();
        let connection = read().connections.remove(0);
        assert_eq!((connection.from.as_str(), connection.to.as_str()), ("TB1:1", "TB2:1"));
        let edit = |command: serde_json::Value| run_user_batch(&doc, vec![serde_json::from_value(command).unwrap()]).unwrap();
        edit(serde_json::json!({"type": "set_connection_lengths",
            "lengths": [{"key": connection.key, "length_m": 1.5, "source": "manual"}]}));
        assert_eq!(read().connections[0].length_m, Some(1.5));
        edit(serde_json::json!({"type": "delete_entities", "sheet_id": sheet_id, "ids": [connection.wires[0].1]}));
        let after = read();
        assert_eq!((after.connections.len(), after.orphans.len()), (0, 1));
    }

    /// The window gets the terminals and connections of the net of a wire, and nothing for a wire that is not in the drawing.
    /// 画面は、配線のネットの端子と接続を受け取り、図面にない配線では何も受け取らない。
    #[test]
    fn the_window_gets_the_order_of_a_net() {
        let project: madake_core::Project =
            serde_json::from_str(include_str!("../crates/madake-base/tests/fixtures/before-connection-data.mdkproj")).unwrap();
        let sheet_id = project.sheets[0].id;
        let doc = SharedDoc::new(madake_core::Engine::new(project));
        let wire = tauri::async_runtime::block_on(connection_listing(&doc)).unwrap().connections[0].wires[0].1;
        let ask = |wire: serde_json::Value| {
            let request = serde_json::from_value(serde_json::json!({"sheet_id": sheet_id, "wire_id": wire})).unwrap();
            tauri::async_runtime::block_on(net_order(&doc, request)).unwrap()
        };
        let view = ask(serde_json::json!(wire)).unwrap();
        assert_eq!(view.terminals.iter().map(|t| t.text.as_str()).collect::<Vec<_>>(), ["TB1:1", "TB2:1"]);
        assert_eq!((view.connections.len(), view.custom, view.stored), (1, false, false));
        assert!(ask(serde_json::json!("00000000-0000-4000-8000-0000000000ff")).is_none());
    }

    /// When one edit in a batch fails, none of the edits in that batch is applied.
    /// まとめて送った編集のうち1つでも失敗したら、そのまとまりの編集は1つも適用されない。
    #[test]
    fn a_failing_batch_changes_nothing() {
        let doc = doc();
        let before = history_of(&doc).revision;
        let sheets = doc.engine.lock().unwrap().project().sheets.len();
        assert!(run_user_batch(&doc, vec![add_sheet("A"), remove_missing_sheet()]).is_err());
        assert_eq!(doc.engine.lock().unwrap().project().sheets.len(), sheets);
        assert_eq!(history_of(&doc).revision, before);
        assert!(!history_of(&doc).can_undo);
    }

    /// The history state says whether undo and redo are possible, and follows each edit, undo and redo.
    /// 履歴の状態は「元に戻す」「やり直し」ができるかを返し、編集・元に戻す・やり直しのたびに変わる。
    #[test]
    fn history_state_follows_edits_undo_and_redo() {
        let doc = doc();
        let start = history_of(&doc);
        assert!(!start.can_undo && !start.can_redo);
        run_user_batch(&doc, vec![add_sheet("A")]).unwrap();
        let edited = history_of(&doc);
        assert!(edited.can_undo && !edited.can_redo);
        assert_eq!(edited.revision, start.revision + 1);
        doc.engine.lock().unwrap().undo().unwrap();
        let undone = history_of(&doc);
        assert!(!undone.can_undo && undone.can_redo);
    }
}

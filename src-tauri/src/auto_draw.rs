//! 自動の作図 (配線の引き直し、部品の並べ直し、機能シートの下書き) のTauriコマンド。
//! 計画と適用は madake-mcp の `SharedDoc` (MCP、Link APIと同じ本体) が行う。画面を止めないように、
//! 別のスレッドで実行する。計算中に図面が変わったときは `SharedDoc` が計画を作り直す。

use madake_core::arrange::ArrangeOptions;
use madake_core::draft::DraftRequest;
use madake_core::draft_check::SheetCheck;
use madake_core::route::RerouteOptions;
use madake_core::{EditOrigin, SheetId};
use madake_mcp::DraftSourceInfo;
use serde_json::Value;
use tauri::State;

use crate::{off_main, AppState};

#[tauri::command]
pub(crate) async fn reroute_wires(
    state: State<'_, AppState>,
    sheet_id: SheetId,
    nets: Vec<String>,
    wires: Vec<uuid::Uuid>,
) -> Result<Value, String> {
    let options = RerouteOptions { nets, wires, ..Default::default() };
    off_main(&state.doc, move |doc| doc.reroute_wires(sheet_id, &options, EditOrigin::User)).await
}

/// `channel_mm`が既定の最大の空き (20 mm) より広いときは、空きの上限も同じ幅にする。
#[tauri::command]
pub(crate) async fn arrange_sheet(state: State<'_, AppState>, sheet_id: SheetId, channel_mm: f64) -> Result<Value, String> {
    let mut options = ArrangeOptions { channel_mm, ..Default::default() };
    options.max_gap_mm = options.max_gap_mm.max(channel_mm);
    off_main(&state.doc, move |doc| doc.arrange_sheet(sheet_id, &options, EditOrigin::User)).await
}

#[tauri::command]
pub(crate) async fn draft_source(state: State<'_, AppState>, source_path: String) -> Result<DraftSourceInfo, String> {
    off_main(&state.doc, move |doc| doc.draft_source(&source_path)).await
}

#[tauri::command]
pub(crate) async fn draft_function_sheet(
    state: State<'_, AppState>,
    source_path: String,
    request: DraftRequest,
) -> Result<Value, String> {
    off_main(&state.doc, move |doc| doc.draft_function_sheet(&source_path, &request, EditOrigin::User)).await
}

#[tauri::command]
pub(crate) async fn check_draft_sheet(
    state: State<'_, AppState>,
    source_path: String,
    sheet_id: SheetId,
) -> Result<SheetCheck, String> {
    off_main(&state.doc, move |doc| doc.check_draft_sheet(&source_path, sheet_id)).await
}

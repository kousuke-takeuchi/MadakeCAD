//! 自動保存と復元のTauriコマンド。ファイルの処理は[`madake_core::autosave`]にある。
//!
//! 復元は2段階に分ける: まず内容を読んで預かり (`stage_*`)、画面が未保存の確認を済ませてから
//! 図面を入れ替える (`restore_staged`)。確認で「保存」を選ぶと`.bak`と自動保存が書き換わるため、
//! 確認の後で読むと選んだものと違う内容になる。

use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use madake_core::autosave::{
    self, AutosaveEntry, AutosaveMeta, BackupCandidate, BackupKind, SessionLock,
};
use madake_core::{Patch, Project};
use tauri::{Manager, State};

use crate::AppState;

/// 復元を待っている内容と、その保存先。
static STAGED: Mutex<Option<(Project, Option<PathBuf>)>> = Mutex::new(None);

/// このアプリが起動中であることの印。最初に自動保存するときに取り、終了まで持つ。
static LOCK: Mutex<Option<SessionLock>> = Mutex::new(None);

/// 自動保存をほかの起動のものと区別する、起動ごとの鍵。
fn session_key() -> &'static str {
    static KEY: OnceLock<String> = OnceLock::new();
    KEY.get_or_init(|| uuid::Uuid::new_v4().simple().to_string())
}

fn autosave_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join("autosave"))
}

/// 起動中の印を付ける。付けられなくても自動保存は続ける (ほかに起動したアプリの一覧に出るだけ)。
fn hold_lock(dir: &Path) {
    let mut lock = LOCK.lock().unwrap();
    if lock.is_none() {
        *lock = autosave::lock_session(dir, session_key()).ok();
    }
}

fn stage(project: Project, original: Option<PathBuf>) {
    *STAGED.lock().unwrap() = Some((project, original));
}

/// 開いている図面を復元用のフォルダへ書く。`original_path`は画面が持っている保存先、`revision`は
/// 画面が見ている版。図面が画面より先に進んでいれば、何も書かずNoneを返す。
#[tauri::command(async)]
pub(crate) fn write_autosave(
    app: tauri::AppHandle,
    state: State<AppState>,
    original_path: Option<String>,
    revision: u64,
) -> Result<Option<AutosaveMeta>, String> {
    // ロックは写しを取る間だけ持つ (ディスクへの書き込み中も編集できる)
    let snapshot = autosave::snapshot(&state.doc.engine.lock().unwrap(), revision);
    let Some((drawing, project)) = snapshot else {
        return Ok(None);
    };
    let dir = autosave_dir(&app)?;
    hold_lock(&dir);
    autosave::write_autosave(
        &dir,
        original_path.as_deref().map(Path::new),
        session_key(),
        drawing,
        &project,
    )
    .map(Some)
    .map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub(crate) fn list_autosaves(app: tauri::AppHandle) -> Result<Vec<AutosaveEntry>, String> {
    Ok(autosave::list_autosaves(
        &autosave_dir(&app)?,
        session_key(),
    ))
}

#[tauri::command]
pub(crate) fn discard_autosave(app: tauri::AppHandle, id: String) -> Result<(), String> {
    autosave::discard_autosave(&autosave_dir(&app)?, &id).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub(crate) fn list_backups(
    app: tauri::AppHandle,
    path: String,
) -> Result<Vec<BackupCandidate>, String> {
    Ok(autosave::backup_candidates(
        Path::new(&path),
        &autosave_dir(&app)?,
        session_key(),
    ))
}

#[tauri::command(async)]
pub(crate) fn stage_autosave(app: tauri::AppHandle, id: String) -> Result<(), String> {
    let (project, original) =
        autosave::load_autosave(&autosave_dir(&app)?, &id).map_err(|e| e.to_string())?;
    stage(project, original);
    Ok(())
}

#[tauri::command(async)]
pub(crate) fn stage_backup(path: String, kind: BackupKind) -> Result<(), String> {
    let path = PathBuf::from(path);
    let project = autosave::load_backup(&path, kind).map_err(|e| e.to_string())?;
    stage(project, Some(path));
    Ok(())
}

#[derive(serde::Serialize)]
pub(crate) struct Restored {
    patch: Patch,
    original_path: Option<String>,
}

/// 預かった内容で図面を入れ替える (「開く」と同じ扱い)。ファイルには書かない。
#[tauri::command]
pub(crate) fn restore_staged(state: State<AppState>) -> Result<Restored, String> {
    let (project, original) = STAGED.lock().unwrap().take().ok_or("nothing to restore")?;
    state.agent.cancel_all();
    let patch = state.doc.engine.lock().unwrap().replace_project(project);
    let _ = state.doc.patches.send(patch.clone());
    state.agent.set_conversations(
        original
            .as_deref()
            .map(madake_mcp::agent::load_chat_beside)
            .unwrap_or_default(),
    );
    Ok(Restored {
        patch,
        original_path: original.map(|p| p.to_string_lossy().into_owned()),
    })
}

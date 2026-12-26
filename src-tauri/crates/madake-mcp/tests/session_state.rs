//! 図面のファイル状態 (保存先と未保存の有無) が、すべての入口で同じになることのテスト。

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::body::Body;
use axum::http::Request;
use axum::Router;
use http_body_util::BodyExt;
use madake_agent::{AgentManager, ToolBridge};
use madake_core::{Command, Engine, Project};
use madake_mcp::agent::{self, manager, open_project_tool, save_project_tool, ImportFormat};
use madake_mcp::tool_bridge::McpToolBridge;
use madake_mcp::{DocumentSource, FileState, SharedDoc, SharedParts};
use serde_json::{json, Value};
use tower::ServiceExt;
use uuid::Uuid;

struct Fixture {
    dir: PathBuf,
    doc: SharedDoc,
    agent: Arc<AgentManager>,
    bridge: McpToolBridge,
    router: Router,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.dir).ok();
    }
}

fn fixture() -> Fixture {
    let dir = std::env::temp_dir().join(format!("madake_session_{}", Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let doc = SharedDoc::new(Engine::new(Project::new("図面")));
    let parts: SharedParts = madake_mcp::open_parts(&dir.join("parts.sqlite")).unwrap();
    let bridge = McpToolBridge::new(doc.clone(), parts.clone());
    let agent = manager(&doc, 9310);
    let router = madake_mcp::link_api::router(doc.clone(), Arc::clone(&agent), parts);
    Fixture { dir, doc, agent, bridge, router }
}

impl Fixture {
    fn path(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    /// A project file with its own name, written without touching the open document.
    fn other_file(&self, name: &str) -> PathBuf {
        let path = self.path(name);
        madake_core::io::save_project(&path, &Project::new(name)).unwrap();
        path
    }

    fn kicad(&self) -> PathBuf {
        let path = self.path("in.kicad_sch");
        std::fs::write(&path, "(kicad_sch (version 20230121))").unwrap();
        path
    }

    fn dxf(&self) -> PathBuf {
        let project = Project::new("dxf");
        let id = project.sheets[0].id;
        let (dxf, _) = madake_core::dxf::project_sheet_to_dxf(&project, id, &[]).unwrap();
        let path = self.path("in.dxf");
        std::fs::write(&path, dxf).unwrap();
        path
    }

    fn state(&self) -> FileState {
        self.doc.file_state()
    }

    /// The open document has `path` and no unsaved changes, or the given flag.
    fn assert_state(&self, path: Option<&Path>, unsaved: bool) {
        let state = self.state();
        assert_eq!(state.path.as_deref(), path.and_then(Path::to_str), "path");
        assert_eq!(state.unsaved, unsaved, "unsaved");
    }

    fn edit(&self) {
        let sheet_id = self.doc.engine.lock().unwrap().project().sheets[0].id;
        let name = Uuid::new_v4().to_string();
        self.doc.execute_user(Command::RenameSheet { sheet_id, name }).unwrap();
    }

    async fn request(&self, method: &str, uri: &str, body: Value) -> Value {
        let request = Request::builder()
            .method(method)
            .uri(uri)
            .header("content-type", "application/json")
            .body(Body::from(serde_json::to_vec(&body).unwrap()))
            .unwrap();
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        assert!(status.is_success(), "{uri}: {status} {}", String::from_utf8_lossy(&bytes));
        serde_json::from_slice(&bytes).unwrap_or(Value::Null)
    }

    async fn tool(&self, name: &str, input: Value) -> Value {
        let outcome = self.bridge.call(name, input).await;
        assert!(!outcome.is_error, "{name}: {}", outcome.content);
        serde_json::from_str(&outcome.content).expect("JSON")
    }
}

/// The drawing open at startup has no save location and nothing unsaved.
/// 起動時の図面は保存先が無く、未保存の変更もない。
#[test]
fn the_drawing_at_startup_has_no_path_and_nothing_unsaved() {
    fixture().assert_state(None, false);
}

/// An edit makes the drawing unsaved, and undoing back to the saved content clears it again.
/// 編集すると未保存になり、元に戻して保存時と同じ内容になると未保存ではなくなる。
#[test]
fn undoing_back_to_the_saved_content_clears_unsaved() {
    let f = fixture();
    let path = f.path("a.mdkproj");
    f.doc.save_file(&path, None).unwrap();
    f.assert_state(Some(&path), false);
    f.edit();
    f.assert_state(Some(&path), true);
    f.doc.undo().unwrap();
    f.assert_state(Some(&path), false);
    f.doc.redo().unwrap();
    f.assert_state(Some(&path), true);
}

/// Adding something and undoing it also returns to "nothing unsaved".
/// 追加してから元に戻した場合も、未保存の変更なしに戻る。
#[test]
fn undoing_an_addition_clears_unsaved() {
    let f = fixture();
    let add: Command = serde_json::from_value(json!({
        "type": "add_sheet", "name": "2", "size": "A3", "orientation": "Landscape"
    }))
    .unwrap();
    f.doc.execute_user(add).unwrap();
    f.assert_state(None, true);
    f.doc.undo().unwrap();
    f.assert_state(None, false);
}

/// Opening through the window or the Link API (madake open) gives the drawing that file's path.
/// 画面の「開く」でも Link API (madake open) でも、開いたファイルが保存先になる。
#[tokio::test]
async fn opening_sets_the_path_of_the_opened_file() {
    let f = fixture();
    let a = f.other_file("a.mdkproj");
    agent::load_project_with_chat(&f.doc, &f.agent, &a).unwrap();
    f.assert_state(Some(&a), false);
    let b = f.other_file("b.mdkproj");
    f.request("POST", "/api/v1/load", json!({ "path": b })).await;
    f.assert_state(Some(&b), false);
}

/// Opening with the MCP tool gives the drawing that file's path.
/// MCP の open_project で開くと、そのファイルが保存先になる。
#[test]
fn opening_with_the_mcp_tool_sets_the_path() {
    let f = fixture();
    let a = f.other_file("a.mdkproj");
    open_project_tool(&f.doc, Some(&f.agent), &a).unwrap();
    f.assert_state(Some(&a), false);
}

/// Importing a KiCad or DXF file from the window leaves the drawing without a path and unsaved.
/// 画面で KiCad や DXF を読み込むと、保存先は無く、未保存になる。
#[test]
fn importing_from_the_window_leaves_no_path() {
    let f = fixture();
    let a = f.other_file("a.mdkproj");
    agent::load_project_with_chat(&f.doc, &f.agent, &a).unwrap();
    agent::import_kicad_with_chat(&f.doc, &f.agent, &f.kicad()).unwrap();
    f.assert_state(None, true);
    agent::load_project_with_chat(&f.doc, &f.agent, &a).unwrap();
    agent::import_dxf_with_chat(&f.doc, &f.agent, &f.dxf(), &Default::default()).unwrap();
    f.assert_state(None, true);
}

/// Importing through the Link API (madake open of a KiCad or DXF file) leaves no path.
/// Link API (madake open で KiCad や DXF を指定) で読み込んでも、保存先は残らない。
#[tokio::test]
async fn importing_through_the_link_api_leaves_no_path() {
    let f = fixture();
    let a = f.other_file("a.mdkproj");
    for (uri, file) in [("/api/v1/import/kicad", f.kicad()), ("/api/v1/import/dxf", f.dxf())] {
        agent::load_project_with_chat(&f.doc, &f.agent, &a).unwrap();
        f.request("POST", uri, json!({ "path": file })).await;
        f.assert_state(None, true);
    }
}

/// An agent or MCP client that replaces the drawing with an import leaves no path, so the previous file cannot be overwritten.
/// エージェントや MCP クライアントが読み込みで図面を置き換えると保存先は無くなり、前のファイルは上書きされない。
#[tokio::test]
async fn importing_with_the_mcp_tools_leaves_no_path() {
    let f = fixture();
    let a = f.other_file("a.mdkproj");
    for (tool, file) in [("import_kicad", f.kicad()), ("import_dxf", f.dxf())] {
        agent::load_project_with_chat(&f.doc, &f.agent, &a).unwrap();
        f.tool(tool, json!({ "path": file })).await;
        f.assert_state(None, true);
    }
}

/// A new project has no path and nothing unsaved.
/// 新規作成した図面は保存先が無く、未保存の変更もない。
#[test]
fn a_new_project_has_no_path() {
    let f = fixture();
    let a = f.other_file("a.mdkproj");
    agent::load_project_with_chat(&f.doc, &f.agent, &a).unwrap();
    f.edit();
    agent::new_project_with_chat(&f.doc, &f.agent, "新規");
    f.assert_state(None, false);
}

/// Saving from the window, the Link API or MCP sets the written file as the path and clears unsaved.
/// 画面・Link API・MCP のどれで保存しても、書いたファイルが保存先になり、未保存ではなくなる。
#[tokio::test]
async fn every_way_of_saving_sets_the_path() {
    let f = fixture();
    let window = f.path("window.mdkproj");
    f.edit();
    agent::save_project_with_chat(&f.doc, &f.agent, &window).unwrap();
    f.assert_state(Some(&window), false);

    let link = f.path("link.mdkproj");
    f.edit();
    f.request("POST", "/api/v1/save", json!({ "path": link })).await;
    f.assert_state(Some(&link), false);

    let mcp = f.path("mcp.mdkproj");
    f.edit();
    save_project_tool(&f.doc, Some(&f.agent), &mcp).unwrap();
    f.assert_state(Some(&mcp), false);

    let in_app = f.path("in-app.mdkproj");
    f.edit();
    f.tool("save_project", json!({ "path": in_app })).await;
    f.assert_state(Some(&in_app), false);
}

/// A save that fails keeps the previous path and the unsaved flag.
/// 保存に失敗したときは、保存先と未保存の状態が保存前のまま残る。
#[test]
fn a_failed_save_keeps_the_state() {
    let f = fixture();
    let a = f.path("a.mdkproj");
    f.doc.save_file(&a, None).unwrap();
    f.edit();
    assert!(f.doc.save_file(&f.path("no-such-folder/b.mdkproj"), None).is_err());
    f.assert_state(Some(&a), true);
}

/// A save that names a drawing which has since been replaced writes nothing.
/// 保存の対象にした図面がすでに別の図面に置き換わっていたら、何も書かない。
#[test]
fn saving_a_replaced_drawing_to_its_old_path_is_refused() {
    let f = fixture();
    let a = f.path("a.mdkproj");
    f.doc.save_file(&a, None).unwrap();
    let old = f.state().recovery_id;
    let before = std::fs::read(&a).unwrap();
    agent::import_kicad_with_chat(&f.doc, &f.agent, &f.kicad()).unwrap();
    assert!(f.doc.save_file(&a, Some(old)).is_err());
    assert_eq!(std::fs::read(&a).unwrap(), before);
    f.doc.save_file(&a, Some(f.state().recovery_id)).unwrap();
}

/// Replacing the engine's drawing without telling the session never keeps the previous path.
/// 保存先を更新しない経路で図面が置き換わっても、前の保存先は引き継がない。
#[test]
fn a_replacement_that_skips_the_session_has_no_path() {
    let f = fixture();
    f.doc.save_file(&f.path("a.mdkproj"), None).unwrap();
    f.doc.engine.lock().unwrap().replace_project(Project::new("別の図面"));
    f.assert_state(None, true);
}

/// Each open document gets its own id, and edits and saves keep it.
/// 開いた図面ごとに別の id が付き、編集と保存では変わらない。
#[test]
fn each_document_has_its_own_recovery_id() {
    let f = fixture();
    let first = f.state().recovery_id;
    f.edit();
    f.doc.save_file(&f.path("a.mdkproj"), None).unwrap();
    assert_eq!(f.state().recovery_id, first);
    agent::new_project_with_chat(&f.doc, &f.agent, "新規");
    assert_ne!(f.state().recovery_id, first);
}

/// A restored autosave keeps its original path, counts as unsaved and does not write that file.
/// 自動保存から復元した図面は元の保存先を持ち、未保存の扱いで、そのファイルには書き込まない。
#[test]
fn restoring_keeps_the_original_path_and_leaves_the_file_alone() {
    let f = fixture();
    let a = f.other_file("a.mdkproj");
    let before = std::fs::read(&a).unwrap();
    agent::restore_project_with_chat(&f.doc, &f.agent, Project::new("復元"), Some(&a));
    f.assert_state(Some(&a), true);
    assert_eq!(std::fs::read(&a).unwrap(), before);
    agent::restore_project_with_chat(&f.doc, &f.agent, Project::new("未保存"), None);
    f.assert_state(None, true);
}

/// A relative path is kept as an absolute one, so a later save goes to the same file.
/// 相対パスで保存しても絶対パスとして覚えるので、次の保存は同じファイルへ行く。
#[test]
fn a_relative_path_is_remembered_as_absolute() {
    let f = fixture();
    let a = f.other_file("a.mdkproj");
    let mut relative = PathBuf::new();
    for _ in std::env::current_dir().unwrap().components().skip(1) {
        relative.push("..");
    }
    let relative = relative.join(a.strip_prefix("/").unwrap_or(&a));
    agent::load_project_with_chat(&f.doc, &f.agent, &relative).unwrap();
    assert!(Path::new(&f.state().path.unwrap()).is_absolute());
}

/// The Link API status route and the MCP status tool report the path and the unsaved flag.
/// Link API の状態の入口と MCP の get_status は、保存先と未保存の有無を返す。
#[tokio::test]
async fn status_reports_path_and_unsaved() {
    let f = fixture();
    let a = f.other_file("a.mdkproj");
    f.request("POST", "/api/v1/load", json!({ "path": a })).await;
    f.edit();
    let health = f.request("GET", "/api/v1", Value::Null).await;
    assert_eq!(health["file"]["path"], json!(a));
    assert_eq!(health["file"]["unsaved"], json!(true));
    // アプリ内エージェントの窓口には、パスそのものは渡さない (外部の AI サービスへ送られるため)
    let status = f.tool("get_status", json!({})).await;
    assert_eq!(status["unsaved"], json!(true));
    assert_eq!(status["has_path"], json!(true));
    assert!(status.get("path").is_none(), "{status}");
    assert_eq!(agent::status_report(&f.doc, true)["path"], json!(a));
}

/// An autosave is filed under the path of the drawing being saved, never one the window remembers from before.
/// 自動保存には、いま開いている図面の保存先が使われる (画面が覚えている前の保存先は使わない)。
#[test]
fn an_autosave_snapshot_carries_the_path_of_the_open_drawing() {
    let f = fixture();
    let a = f.path("a.mdkproj");
    f.doc.save_file(&a, None).unwrap();
    f.edit();
    let revision = f.state().revision;
    assert_eq!(f.doc.autosave_snapshot(revision).unwrap().2.as_deref(), Some(a.as_path()));
    assert!(f.doc.autosave_snapshot(revision - 1).is_none());
    agent::import_kicad_with_chat(&f.doc, &f.agent, &f.kicad()).unwrap();
    assert_eq!(f.doc.autosave_snapshot(f.state().revision).unwrap().2, None);
}

/// The state is announced after a save, a replacement and a pause in editing.
/// ファイルの状態は、保存・置き換えの後と、編集がひと区切りしたときに通知される。
#[tokio::test]
async fn state_changes_are_announced() {
    let f = fixture();
    let seen: Arc<Mutex<Vec<FileState>>> = Arc::default();
    let sink = Arc::clone(&seen);
    let watcher = f.doc.watch_file_state(Duration::from_millis(50), move |s| sink.lock().unwrap().push(s));
    let watching = tokio::spawn(watcher);
    let last = || async {
        tokio::time::sleep(Duration::from_millis(250)).await;
        seen.lock().unwrap().last().cloned().expect("通知がある")
    };

    let a = f.path("a.mdkproj");
    f.doc.save_file(&a, None).unwrap();
    assert_eq!(last().await.path.as_deref(), a.to_str());
    f.edit();
    assert!(last().await.unsaved);
    f.doc.undo().unwrap();
    assert!(!last().await.unsaved);
    f.doc.replace_document(Project::new("読み込み"), DocumentSource::Imported);
    let state = last().await;
    assert_eq!((state.path, state.unsaved), (None, true));
    watching.abort();
}

/// Saving over a KiCad or DXF file name is refused, so importing a file and saving to the same name cannot destroy it.
/// KiCad や DXF の拡張子では保存できないので、読み込み元のファイルをプロジェクトの内容で上書きしない。
#[tokio::test]
async fn saving_to_a_kicad_or_dxf_name_is_refused() {
    let f = fixture();
    for path in [f.kicad(), f.dxf(), f.path("NEW.DXF")] {
        let before = std::fs::read(&path).ok();
        let err = f.doc.save_file(&path, None).unwrap_err();
        assert!(err.contains(".mdkproj"), "{err}");
        assert_eq!(std::fs::read(&path).ok(), before);
    }
    f.assert_state(None, false);
}

/// A file that cannot be opened leaves the path, the unsaved flag and the drawing's id as they were.
/// 開けないファイルを開こうとしても、保存先・未保存の状態・図面の id は変わらない。
#[test]
fn a_failed_open_keeps_the_state() {
    let f = fixture();
    let a = f.other_file("a.mdkproj");
    agent::load_project_with_chat(&f.doc, &f.agent, &a).unwrap();
    f.edit();
    let before = f.state();
    let broken = f.path("broken.mdkproj");
    std::fs::write(&broken, "{").unwrap();
    for path in [broken, f.path("missing.mdkproj"), f.kicad()] {
        assert!(agent::load_project_with_chat(&f.doc, &f.agent, &path).is_err());
    }
    assert!(agent::import_kicad_with_chat(&f.doc, &f.agent, &a).is_err());
    assert_eq!(f.state(), before);
}

/// A drawing that was replaced without telling the session can still be saved under a name the user chooses.
/// 保存先を更新しない経路で置き換わった図面も、名前を付けて保存できる。
#[test]
fn a_replacement_that_skips_the_session_can_be_saved() {
    let f = fixture();
    f.doc.engine.lock().unwrap().replace_project(Project::new("別の図面"));
    let id = f.state().recovery_id;
    assert_eq!(f.state().recovery_id, id);
    let path = f.path("b.mdkproj");
    f.doc.save_file(&path, Some(id)).unwrap();
    f.assert_state(Some(&path), false);
}

/// A save request to the Link API can name the drawing it means; if another drawing has replaced it, nothing is written.
/// Link API の保存では対象の図面の id を指定でき、別の図面に置き換わっていれば何も書かない。
#[tokio::test]
async fn a_link_api_save_can_name_the_drawing() {
    let f = fixture();
    let old = f.state().recovery_id;
    agent::new_project_with_chat(&f.doc, &f.agent, "新規");
    let path = f.path("a.mdkproj");
    let request = |document: Uuid| {
        Request::post("/api/v1/save")
            .header("content-type", "application/json")
            .body(Body::from(json!({ "path": path, "document": document }).to_string()))
            .unwrap()
    };
    let refused = f.router.clone().oneshot(request(old)).await.unwrap();
    assert_eq!(refused.status(), 400);
    assert!(!path.exists());
    let saved = f.router.clone().oneshot(request(f.state().recovery_id)).await.unwrap();
    assert_eq!(saved.status(), 200);
    assert!(path.exists());
}

/// Saves and replacements are announced at once even while edits keep arriving.
/// 編集が続いている間も、保存と図面の置き換えはすぐに通知される。
#[tokio::test]
async fn a_save_is_announced_while_edits_keep_arriving() {
    let f = fixture();
    let (sender, mut states) = tokio::sync::mpsc::unbounded_channel();
    let watching = tokio::spawn(f.doc.watch_file_state(Duration::from_secs(60), move |s| {
        let _ = sender.send(s);
    }));
    f.edit();
    // 監視が編集を受け取り、ひと区切りを待ち始めるまで進める
    tokio::time::sleep(Duration::from_millis(100)).await;
    let a = f.path("a.mdkproj");
    f.doc.save_file(&a, None).unwrap();
    let state = tokio::time::timeout(Duration::from_secs(10), states.recv())
        .await
        .expect("すぐに通知される")
        .unwrap();
    assert_eq!((state.path.as_deref(), state.unsaved), (a.to_str(), false));
    watching.abort();
}

/// Starts a turn that stays running until it is cancelled, and returns its conversation.
#[cfg(unix)]
async fn running_turn(f: &Fixture) -> Uuid {
    f.agent.set_executable(Some(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../madake-agent/tests/fixtures/fake_claude_rendezvous.sh"),
    ));
    let wait = f.path("rv");
    std::fs::create_dir_all(&wait).unwrap();
    let id = f.agent.send(None, &format!("rendezvous:{} 待つ", wait.display()), None, None).await.unwrap();
    assert!(f.agent.is_sending(id));
    id
}

/// A conversation that already ended, as one saved with the open drawing.
fn ended_conversation(f: &Fixture) -> madake_agent::Conversation {
    let conversation = madake_agent::Conversation::new();
    let mut all = f.agent.conversations();
    all.push(conversation.clone());
    f.agent.set_conversations(all);
    conversation
}

/// When an MCP client imports a file, the chat of the previous drawing is closed and its history file is no longer touched.
/// MCP クライアントが読み込みで図面を置き換えると、前の図面の会話は閉じ、その履歴ファイルにはもう書き込まない。
#[tokio::test]
async fn an_import_over_mcp_leaves_the_previous_chat_history_alone() {
    let f = fixture();
    let a = f.path("a.mdkproj");
    let options = Default::default();
    for (file, format) in [(f.kicad(), ImportFormat::Kicad), (f.dxf(), ImportFormat::Dxf(&options))] {
        ended_conversation(&f);
        agent::save_project_with_chat(&f.doc, &f.agent, &a).unwrap();
        let chat = madake_agent::chat_path_for(&a);
        let before = std::fs::read(&chat).unwrap();
        agent::import_with_tool(&f.doc, Some(&f.agent), false, &file, format).unwrap();
        f.assert_state(None, true);
        assert!(f.agent.conversations().is_empty());
        f.agent.delete_all_conversations().unwrap();
        let b = f.path("b.mdkproj");
        agent::save_project_with_chat(&f.doc, &f.agent, &b).unwrap();
        assert!(!madake_agent::chat_path_for(&b).exists());
        assert_eq!(std::fs::read(&chat).unwrap(), before);
    }
}

#[cfg(unix)]
/// While the assistant is answering, an outside MCP client cannot import over its drawing; the turn keeps running.
/// アシスタントの応答中は、外部の MCP クライアントの読み込みを断り、応答はそのまま続く。
#[tokio::test]
async fn an_outside_import_is_refused_while_a_turn_is_running() {
    let f = fixture();
    let id = running_turn(&f).await;
    let before = f.state();
    let err = agent::import_with_tool(&f.doc, Some(&f.agent), false, &f.kicad(), ImportFormat::Kicad).unwrap_err();
    assert!(err.contains("応答中"), "{err}");
    assert!(f.agent.is_sending(id));
    assert_eq!(f.state(), before);
    f.agent.cancel_all();
}

#[cfg(unix)]
/// When the assistant itself imports a file, its own answer goes on with the new drawing, and the previous drawing's history file is left as it was.
/// アシスタント自身が読み込んだときは、その応答を続けて新しい図面へ引き継ぎ、前の図面の履歴ファイルはそのまま残る。
#[tokio::test]
async fn an_import_by_the_assistant_keeps_its_own_turn_only() {
    let f = fixture();
    let a = f.path("a.mdkproj");
    ended_conversation(&f);
    agent::save_project_with_chat(&f.doc, &f.agent, &a).unwrap();
    let chat = madake_agent::chat_path_for(&a);
    let before = std::fs::read(&chat).unwrap();
    let id = running_turn(&f).await;
    agent::import_with_tool(&f.doc, Some(&f.agent), true, &f.kicad(), ImportFormat::Kicad).unwrap();
    assert!(f.agent.is_sending(id));
    assert_eq!(f.agent.conversations().iter().map(|c| c.id).collect::<Vec<_>>(), [id]);
    f.agent.cancel_all();
    f.agent.delete_all_conversations().unwrap();
    assert_eq!(std::fs::read(&chat).unwrap(), before);
}

/// The in-app assistant's import tool also closes the previous drawing's chat, so deleting a conversation later does not rewrite the previous history file.
/// アプリ内アシスタントの読み込みツールも前の図面の会話を閉じるので、あとで会話を削除しても前の履歴ファイルは書き換わらない。
#[tokio::test]
async fn the_in_app_import_tool_closes_the_previous_chat() {
    let f = fixture();
    let parts: SharedParts = madake_mcp::open_parts(&f.path("tool-parts.sqlite")).unwrap();
    let bridge = McpToolBridge::shared(&f.doc, &parts, &f.agent);
    let a = f.path("a.mdkproj");
    ended_conversation(&f);
    agent::save_project_with_chat(&f.doc, &f.agent, &a).unwrap();
    let chat = madake_agent::chat_path_for(&a);
    let before = std::fs::read(&chat).unwrap();
    let outcome = bridge.call("import_kicad", json!({ "path": f.kicad() })).await;
    assert!(!outcome.is_error, "{}", outcome.content);
    assert!(f.agent.conversations().is_empty());
    f.agent.delete_all_conversations().unwrap();
    assert_eq!(std::fs::read(&chat).unwrap(), before);
}

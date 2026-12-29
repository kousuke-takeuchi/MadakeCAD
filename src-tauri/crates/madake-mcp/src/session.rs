//! 開いている図面のファイル状態: 保存先、保存した内容との違い (未保存)、図面のid。
//!
//! 図面の置き換え ([`SharedDoc::replace_document`]) と保存 ([`SharedDoc::save_file`]) は、画面・Link API・
//! MCPのどの入口からもここを通る。文書の内容ではないので`Command`ではなく、元に戻す対象でもない。
//!
//! 保存先は、覚えたときの図面 ([`Engine::drawing_revision`]) に結び付けて持つ。ここを通らずに図面が
//! 置き換わった場合は「保存先なし・未保存」になり、前の保存先を引き継がない。
//! パスは利用者の情報なので、ログへ出さない。

use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::{Arc, MutexGuard};
use std::time::Duration;

use madake_core::{Engine, Patch, Project};
use tokio::sync::broadcast::error::RecvError;
use uuid::Uuid;

use crate::SharedDoc;

/// 置き換える図面がどこから来たか。保存先と未保存の扱いが決まる。
#[derive(Debug, Clone, Copy)]
pub enum DocumentSource<'a> {
    /// 新規作成: 保存先なし・未保存なし。
    New,
    /// プロジェクトファイルを開いた: そのパス・未保存なし。
    Opened(&'a Path),
    /// KiCad / DXF の読み込み: 保存先なし・未保存。
    Imported,
    /// 自動保存・バックアップからの復元: 元の保存先・未保存 (ファイルには書かない)。
    Restored(Option<&'a Path>),
}

/// 画面・`madake status`・MCPへ知らせるファイル状態。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct FileState {
    /// 開いている図面のid。図面を置き換えるたびに変わる。
    pub recovery_id: Uuid,
    /// 保存・置き換えのたびに増える番号 (古い知らせを見分ける)。
    pub serial: u64,
    /// `unsaved`を調べた版番号。
    pub revision: u64,
    pub path: Option<String>,
    pub unsaved: bool,
}

/// 件数。違えば内容を比べるまでもなく未保存。
type Shape = (usize, usize);

fn shape_of(project: &Project) -> Shape {
    (project.sheets.len(), project.sheets.iter().map(|s| s.entities.len()).sum())
}

#[derive(Debug, Clone, Copy)]
struct Saved {
    revision: u64,
    hash: u64,
    shape: Shape,
}

impl Saved {
    /// 内容が読めない (シリアライズできない) ときはNone: 未保存として扱う。
    fn of(project: &Project, revision: u64) -> Option<Self> {
        let hash = madake_core::io::content_hash(project).ok()?;
        Some(Self { revision, hash, shape: shape_of(project) })
    }
}

pub(crate) struct Session {
    path: Option<PathBuf>,
    saved: Option<Saved>,
    recovery_id: Uuid,
    /// この状態が属する図面 ([`Engine::drawing_revision`])。
    drawing: u64,
    serial: u64,
    /// 直前に内容を比べた版番号と結果。
    checked: Option<(u64, bool)>,
}

impl Session {
    /// 起動時の図面: 保存先なし・未保存なし。
    pub(crate) fn new(engine: &Engine) -> Self {
        Self {
            path: None,
            saved: Saved::of(engine.project(), engine.revision()),
            recovery_id: Uuid::new_v4(),
            drawing: engine.drawing_revision(),
            serial: 0,
            checked: None,
        }
    }

    /// ここを通らずに図面が置き換わっていたら、新しいidの「保存先なし・未保存」にする。
    fn follow(&mut self, engine: &Engine) {
        if self.drawing != engine.drawing_revision() {
            self.replaced(engine, None, None);
        }
    }

    fn replaced(&mut self, engine: &Engine, path: Option<PathBuf>, saved: Option<Saved>) {
        self.path = path;
        self.saved = saved;
        self.recovery_id = Uuid::new_v4();
        self.drawing = engine.drawing_revision();
        self.serial += 1;
        self.checked = None;
    }
}

/// ファイルを読む・書く・図面を置き換える操作を1つずつにする印 ([`SharedDoc::lock_files`])。
pub(crate) struct FilesGuard<'a> {
    _guard: MutexGuard<'a, ()>,
}

/// 図面を読み込む形式の拡張子なら、保存を断る理由を返す。プロジェクトの内容で上書きすると、
/// 読み込み元のKiCad / DXFのファイルが失われるため。
fn refuse_imported_format(path: &Path) -> Result<(), String> {
    let extension = path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    if matches!(extension.as_str(), "kicad_sch" | "dxf") {
        return Err(format!(
            "拡張子 .{extension} のファイルには保存できません。拡張子を .mdkproj にしてください (この形式で出力する場合は書き出しを使います)"
        ));
    }
    Ok(())
}

/// [`SharedDoc::file_state`]が、編集に追いつくまでに内容を比べ直す回数。
const FILE_STATE_ATTEMPTS: usize = 3;

/// あとで同じファイルへ保存できるように、相対パスは絶対パスにする。
fn absolute(path: &Path) -> PathBuf {
    std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())
}

impl SharedDoc {
    /// ファイルの読み書きと図面の置き換えを1つずつにする。「ファイルを読む→図面と会話を置き換える」と
    /// 「図面を書く→会話を隣に書く」の途中にほかの操作が入ると、保存する前の内容を開いて「保存済み」と
    /// 示したり、別の図面の会話を隣に書いたりするため、組の最後まで持つ。
    ///
    /// ロックの順はこれ→会話の履歴→エンジン→ファイル状態。編集と画面の読み取りは待たせない。
    pub(crate) fn lock_files(&self) -> FilesGuard<'_> {
        // 守っている値は無いので、前の持ち主がパニックしていても続けてよい
        FilesGuard { _guard: self.files.lock().unwrap_or_else(|e| e.into_inner()) }
    }

    /// 図面を丸ごと置き換え、ファイル状態を更新して知らせる。
    pub fn replace_document(&self, project: Project, source: DocumentSource) -> Patch {
        self.replace_document_locked(&self.lock_files(), project, source)
    }

    pub(crate) fn replace_document_locked(
        &self,
        _files: &FilesGuard,
        project: Project,
        source: DocumentSource,
    ) -> Patch {
        // ハッシュはロックの外で取る (版番号は置き換えた後に決まる)
        let mut saved = match source {
            DocumentSource::New | DocumentSource::Opened(_) => Saved::of(&project, 0),
            DocumentSource::Imported | DocumentSource::Restored(_) => None,
        };
        let path = match source {
            DocumentSource::Opened(path) => Some(absolute(path)),
            DocumentSource::Restored(path) => path.map(absolute),
            DocumentSource::New | DocumentSource::Imported => None,
        };
        let patch = {
            let mut engine = self.engine.lock().unwrap();
            let patch = engine.replace_project(project);
            let mut session = self.session.lock().unwrap();
            if let Some(saved) = saved.as_mut() {
                saved.revision = patch.revision;
            }
            session.replaced(&engine, path, saved);
            // ロックの中で送る。続く編集の知らせに追い越されると、画面が置き換えに気付けない
            let _ = self.patches.send(patch.clone());
            self.derived_cache.retire(patch.revision);
            patch
        };
        let _ = self.file_changes.send(());
        patch
    }

    /// 開いている図面を`path`へ保存する。エンジンのロックは**図面の写しを取る間だけ**持ち、
    /// 文字列の作成とディスクへの書き込み (ディスクへ流す・バックアップを写す) はロックを放してから行う。
    /// 遅いディスクへ保存している間も、編集や画面の読み取りを待たせないため。
    ///
    /// 保存どうしは[`Self::lock_files`]で1つずつ行う。エンジンのロックより先に取り、状態を更新し終わるまで
    /// 持つので、あとから始めた保存の新しい内容を、先に始めた保存の古い内容で上書きすることがない。
    ///
    /// `expected`は保存したい図面のid。その図面がもう開いていなければ何も書かない (画面が覚えている
    /// 保存先へ、置き換わった別の図面を上書きしないため)。
    ///
    /// 戻り値は、書き終わったときも同じ図面が開いているか。違えばファイル状態は変えない。
    pub fn save_file(&self, path: &Path, expected: Option<Uuid>) -> Result<bool, String> {
        self.save_file_locked(&self.lock_files(), path, expected)
    }

    pub(crate) fn save_file_locked(
        &self,
        files: &FilesGuard,
        path: &Path,
        expected: Option<Uuid>,
    ) -> Result<bool, String> {
        self.save_file_with(files, path, expected, || {})
    }

    /// `between`は図面の写しを取ってロックを放した後に呼ぶ (試験で、その間の編集を作るため)。
    fn save_file_with(
        &self,
        _files: &FilesGuard,
        path: &Path,
        expected: Option<Uuid>,
        between: impl FnOnce(),
    ) -> Result<bool, String> {
        refuse_imported_format(path)?;
        // 版番号・図面の区別・写しは同じロックの中で取り、文字列はロックを放してから作る
        let (project, revision, drawing) = {
            let engine = self.engine.lock().unwrap();
            if let Some(expected) = expected {
                let mut session = self.session.lock().unwrap();
                session.follow(&engine);
                if session.recovery_id != expected {
                    return Err("図面が別のものに置き換わったため、保存しませんでした。もう一度保存してください".into());
                }
            }
            (engine.snapshot(), engine.revision(), engine.drawing_revision())
        };
        between();
        let text = madake_core::io::project_text(&project).map_err(|e| e.to_string())?;
        let shape = shape_of(&project);
        drop(project);
        madake_core::io::save_project_text(path, &text).map_err(|e| e.to_string())?;
        let saved = Saved { revision, hash: madake_core::io::text_hash(&text), shape };
        let current = {
            let engine = self.engine.lock().unwrap();
            let current = engine.drawing_revision() == drawing;
            if current {
                let mut session = self.session.lock().unwrap();
                session.follow(&engine);
                session.path = Some(absolute(path));
                session.saved = Some(saved);
                session.serial += 1;
                session.checked = None;
            }
            current
        };
        let _ = self.file_changes.send(());
        Ok(current)
    }

    /// 自動保存する図面の写しと区別の番号 ([`madake_core::autosave::snapshot`]) に、同じ時点の保存先を
    /// 添えて返す。画面が見ている`revision`とエンジンが違えばNone。
    pub fn autosave_snapshot(&self, revision: u64) -> Option<(u64, Arc<Project>, Option<PathBuf>)> {
        let engine = self.engine.lock().unwrap();
        let (drawing, project) = madake_core::autosave::snapshot(&engine, revision)?;
        let mut session = self.session.lock().unwrap();
        session.follow(&engine);
        Some((drawing, project, session.path.clone()))
    }

    /// いまのファイル状態。未保存かどうかは、聞かれたときにだけ調べる: 版番号が保存時と同じなら
    /// 変更なし、件数が違えば変更あり。どちらでもなければ図面の写しを取り、ロックの外で内容を比べて、
    /// 結果を版番号ごとに覚える。編集の処理は何も増えない。
    ///
    /// 返すのは、返す時点の版の答え。比べている間に編集が続いて追いつけないときは「未保存」とする。
    pub fn file_state(&self) -> FileState {
        self.file_state_with(|project, saved| madake_core::io::content_hash(project).ok() == Some(saved))
    }

    /// `same`は、図面の写しが保存した内容 (ハッシュ) と同じか。
    fn file_state_with(&self, same: impl Fn(&Project, u64) -> bool) -> FileState {
        for _ in 0..FILE_STATE_ATTEMPTS {
            let (state, compare) = self.known_file_state();
            let Some((saved, project)) = compare else { return state };
            let unsaved = !same(&project, saved);
            let mut session = self.session.lock().unwrap();
            // 比べている間に保存や置き換えがあれば、この結果は使えない。編集だけなら結果は
            // その版のものとして覚え、次の回で版が進んでいないかを見る
            if session.serial == state.serial {
                session.checked = Some((state.revision, unsaved));
            }
        }
        self.known_file_state().0
    }

    /// 内容を比べずに分かるファイル状態。比べないと分からなければ「未保存」とし、保存した内容の
    /// ハッシュと図面の写しを添える。
    fn known_file_state(&self) -> (FileState, Option<(u64, Arc<Project>)>) {
        let engine = self.engine.lock().unwrap();
        let mut session = self.session.lock().unwrap();
        session.follow(&engine);
        let revision = engine.revision();
        let mut state = FileState {
            recovery_id: session.recovery_id,
            serial: session.serial,
            revision,
            path: session.path.as_ref().map(|p| p.to_string_lossy().into_owned()),
            unsaved: true,
        };
        let Some(saved) = session.saved else { return (state, None) };
        if saved.revision == revision {
            state.unsaved = false;
        } else if saved.shape != shape_of(engine.project()) {
            // 件数が違うので、内容も違う
        } else if let Some((_, unsaved)) = session.checked.filter(|(r, _)| *r == revision) {
            state.unsaved = unsaved;
        } else {
            return (state, Some((saved.hash, engine.snapshot())));
        }
        (state, None)
    }

    /// ファイル状態が変わりうるたびに`emit`へ渡し続ける。保存と置き換えはすぐに、編集は`quiet`の間
    /// 次の編集が無くなってから調べる。購読はこの関数を呼んだ時点で始まる。
    pub fn watch_file_state(
        &self,
        quiet: Duration,
        emit: impl Fn(FileState) + Send + 'static,
    ) -> impl Future<Output = ()> + Send + 'static {
        let doc = self.clone();
        let mut patches = self.patches.subscribe();
        let mut changes = self.file_changes.subscribe();
        async move {
            // 編集がひと区切りしたとみなす時刻。待っている編集が無ければNone
            let mut settled: Option<tokio::time::Instant> = None;
            loop {
                tokio::select! {
                    changed = changes.recv() => {
                        if matches!(changed, Err(RecvError::Closed)) {
                            break;
                        }
                    }
                    patch = patches.recv() => {
                        if matches!(patch, Err(RecvError::Closed)) {
                            break;
                        }
                        settled = Some(tokio::time::Instant::now() + quiet);
                        continue;
                    }
                    () = tokio::time::sleep_until(settled.unwrap_or_else(tokio::time::Instant::now)),
                        if settled.is_some() => settled = None,
                }
                let asked = doc.clone();
                if let Ok(state) = tokio::task::spawn_blocking(move || asked.file_state()).await {
                    emit(state);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent;
    use madake_core::Command;

    fn temp_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("madake_session_unit_{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn rename(doc: &SharedDoc, name: &str) {
        let sheet_id = doc.engine.lock().unwrap().project().sheets[0].id;
        doc.execute_user(Command::RenameSheet { sheet_id, name: name.into() }).unwrap();
    }

    fn name(doc: &SharedDoc) -> String {
        doc.engine.lock().unwrap().project().name.clone()
    }

    /// An edit made while the content is being compared is not missed: the answer is for the drawing as it is when the answer is given.
    /// 内容を比べている間に編集しても見落とさず、答えた時点の図面について未保存かどうかを返す。
    #[test]
    fn an_edit_during_the_comparison_is_not_missed() {
        let doc = SharedDoc::new(Engine::new(Project::new("a")));
        rename(&doc, "2");
        doc.undo().unwrap();
        let calls = std::cell::Cell::new(0);
        let state = doc.file_state_with(|project, saved| {
            calls.set(calls.get() + 1);
            if calls.get() == 1 {
                rename(&doc, "3");
            }
            madake_core::io::content_hash(project).unwrap() == saved
        });
        assert!(state.unsaved);
        assert_eq!(state.revision, doc.engine.lock().unwrap().revision());
    }

    /// While edits keep arriving faster than they can be compared, the drawing is reported as unsaved, never as saved.
    /// 比べ終わるより早く編集が続く間は「未保存」と答え、「保存済み」とは答えない。
    #[test]
    fn endless_edits_are_reported_as_unsaved() {
        let doc = SharedDoc::new(Engine::new(Project::new("a")));
        rename(&doc, "0");
        let state = doc.file_state_with(|_, _| {
            rename(&doc, &Uuid::new_v4().to_string());
            true
        });
        assert!(state.unsaved);
    }

    /// An edit made while the file text is being built completes, stays out of that file and leaves the drawing unsaved.
    /// 保存する文字列を作っている間の編集は終わり、そのファイルには入らず、図面は未保存のままになる。
    #[test]
    fn an_edit_during_a_save_leaves_the_drawing_unsaved() {
        let dir = temp_dir();
        let path = dir.join("a.mdkproj");
        let doc = SharedDoc::new(Engine::new(Project::new("a")));
        rename(&doc, "saved name");
        let written = doc.save_file_with(&doc.lock_files(), &path, None, || rename(&doc, "edited later"));
        assert_eq!(written, Ok(true));
        assert_eq!(madake_core::io::load_project(&path).unwrap().sheets[0].name, "saved name");
        let state = doc.file_state();
        assert!(state.unsaved);
        assert!(state.path.is_some());
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Opening a file waits for a save that is still running, so it never shows the content from before that save as saved.
    /// 保存の途中でファイルを開くと保存が終わるのを待つので、保存する前の内容を「保存済み」として開かない。
    #[test]
    fn opening_waits_for_a_running_save() {
        let dir = temp_dir();
        let path = dir.join("a.mdkproj");
        madake_core::io::save_project(&path, &Project::new("old")).unwrap();
        let doc = SharedDoc::new(Engine::new(Project::new("open")));
        let manager = agent::manager(&doc, 9310);
        std::thread::scope(|scope| {
            let saving = doc.lock_files();
            let opening = scope.spawn(|| agent::load_project_with_chat(&doc, &manager, &path).unwrap());
            std::thread::sleep(Duration::from_millis(200));
            assert_eq!(name(&doc), "open");
            madake_core::io::save_project(&path, &Project::new("new")).unwrap();
            drop(saving);
            opening.join().unwrap();
        });
        assert_eq!(name(&doc), "new");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Starting tidy variants of a sheet twice gives every copy its own name.
    /// 同じシートの整え案を2回始めても、案のシート名は重複しない。
    #[test]
    fn variants_started_twice_have_different_names() {
        let doc = SharedDoc::new(Engine::new(Project::new("p")));
        let sheet_id = doc.snapshot().project.sheets[0].id;
        for _ in 0..2 {
            doc.start_variants(sheet_id, 1, madake_core::command::EditOrigin::User, madake_core::Lang::Ja).unwrap();
        }
        let names: Vec<String> = doc.snapshot().project.sheets.iter().map(|s| s.name.clone()).collect();
        assert_eq!(names, ["Sheet1", "Sheet1 · 案A", "Sheet1 · 案A (2)"]);
    }

    /// Opening an old file tells that it was converted and gives the name of the copy the first save keeps; a current file says nothing.
    /// 古いファイルを開くと、変換したことと、最初の保存で残す写しの名前が分かる。現行の形式のファイルでは何も知らせない。
    #[test]
    fn opening_an_old_file_reports_the_conversion() {
        let dir = temp_dir();
        let path = dir.join("old.mdkproj");
        std::fs::write(&path, r#"{"format_version":34,"name":"old","sheets":[]}"#).unwrap();
        let doc = SharedDoc::new(Engine::new(Project::new("open")));
        let manager = agent::manager(&doc, 9310);
        let patch = agent::load_project_with_chat(&doc, &manager, &path).unwrap();
        let conversion = patch.conversion.expect("古い形式");
        assert_eq!(conversion.note_kinds.len(), patch.notes.len());
        assert_eq!(conversion.kept_copy.as_deref(), Some("old.v34.mdkproj.bak"));
        madake_core::io::save_project(&path, &Project::new("now")).unwrap();
        assert!(dir.join("old.v34.mdkproj.bak").is_file());
        assert!(agent::load_project_with_chat(&doc, &manager, &path).unwrap().conversion.is_none());
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A drawing cannot be replaced between writing its file and writing its chat, so the chat of another drawing never lands beside it.
    /// 図面を書いてからその会話を書き終わるまで図面は置き換わらないので、別の図面の会話が隣に書かれることはない。
    #[test]
    fn the_drawing_and_its_chat_are_saved_as_one() {
        let dir = temp_dir();
        let path = dir.join("a.mdkproj");
        let doc = SharedDoc::new(Engine::new(Project::new("a")));
        let manager = agent::manager(&doc, 9310);
        let conversation = madake_agent::Conversation::new();
        manager.set_conversations(vec![conversation.clone()]);
        std::thread::scope(|scope| {
            let history = manager.lock_history();
            let saving = scope.spawn(|| agent::save_project_with_chat(&doc, &manager, &path).unwrap());
            // 図面を書き終わり、会話の番を待つところまで進める
            while doc.file_state().path.is_none() {
                std::thread::sleep(Duration::from_millis(5));
            }
            let replacing = scope.spawn(|| doc.replace_document(Project::new("b"), DocumentSource::New));
            std::thread::sleep(Duration::from_millis(200));
            assert_eq!(name(&doc), "a");
            drop(history);
            saving.join().unwrap();
            replacing.join().unwrap();
        });
        let chat = madake_agent::load_chat(&madake_agent::chat_path_for(&path)).unwrap();
        assert_eq!(chat.iter().map(|c| c.id).collect::<Vec<_>>(), [conversation.id]);
        assert_eq!(name(&doc), "b");
        std::fs::remove_dir_all(&dir).ok();
    }
}

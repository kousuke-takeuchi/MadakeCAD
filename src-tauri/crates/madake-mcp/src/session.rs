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
}

/// 図面の保存を1つずつにするロック ([`SharedDoc::save_file`])。
static SAVE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// あとで同じファイルへ保存できるように、相対パスは絶対パスにする。
fn absolute(path: &Path) -> PathBuf {
    std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())
}

impl SharedDoc {
    /// 図面を丸ごと置き換え、ファイル状態を更新して知らせる。
    pub fn replace_document(&self, project: Project, source: DocumentSource) -> Patch {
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
            session.path = path;
            session.saved = saved;
            session.recovery_id = Uuid::new_v4();
            session.drawing = engine.drawing_revision();
            session.serial += 1;
            session.checked = None;
            patch
        };
        let _ = self.patches.send(patch.clone());
        let _ = self.file_changes.send(());
        patch
    }

    /// 開いている図面を`path`へ保存する。エンジンのロックは**ファイルの文字列を作る間だけ**持ち、
    /// ディスクへの書き込み (ディスクへ流す・バックアップを写す) はロックを放してから行う。
    /// 遅いディスクへ保存している間も、編集や画面の読み取りを待たせないため。
    ///
    /// 保存どうしは[`SAVE_LOCK`]で1つずつ行う。エンジンのロックより先に取り、状態を更新し終わるまで
    /// 持つので、あとから始めた保存の新しい内容を、先に始めた保存の古い内容で上書きすることがない。
    ///
    /// `expected`は保存したい図面のid。その図面がもう開いていなければ何も書かない (画面が覚えている
    /// 保存先へ、置き換わった別の図面を上書きしないため)。
    ///
    /// 戻り値は、書き終わったときも同じ図面が開いているか。違えばファイル状態は変えない。
    pub fn save_file(&self, path: &Path, expected: Option<Uuid>) -> Result<bool, String> {
        // 守っている値は無いので、前の保存がパニックしていても続けてよい
        let _saving = SAVE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (text, revision, drawing, shape) = {
            let engine = self.engine.lock().unwrap();
            if let Some(expected) = expected {
                let session = self.session.lock().unwrap();
                if session.recovery_id != expected || session.drawing != engine.drawing_revision() {
                    return Err("図面が別のものに置き換わったため、保存しませんでした。もう一度保存してください".into());
                }
            }
            let text = madake_core::io::project_text(engine.project()).map_err(|e| e.to_string())?;
            (text, engine.revision(), engine.drawing_revision(), shape_of(engine.project()))
        };
        madake_core::io::save_project_text(path, &text).map_err(|e| e.to_string())?;
        let saved = Saved { revision, hash: madake_core::io::text_hash(&text), shape };
        let current = {
            let engine = self.engine.lock().unwrap();
            let current = engine.drawing_revision() == drawing;
            if current {
                let mut session = self.session.lock().unwrap();
                // 置き換えがここを通っていなければ、idはこの保存で新しくする
                if session.drawing != drawing {
                    session.recovery_id = Uuid::new_v4();
                    session.drawing = drawing;
                }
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
    pub fn autosave_snapshot(&self, revision: u64) -> Option<(u64, Project, Option<PathBuf>)> {
        let engine = self.engine.lock().unwrap();
        let (drawing, project) = madake_core::autosave::snapshot(&engine, revision)?;
        let session = self.session.lock().unwrap();
        let path = session.path.clone().filter(|_| session.drawing == engine.drawing_revision());
        Some((drawing, project, path))
    }

    /// いまのファイル状態。未保存かどうかは、聞かれたときにだけ調べる: 版番号が保存時と同じなら
    /// 変更なし、件数が違えば変更あり。どちらでもなければ図面の写しを取り、ロックの外で内容を比べて、
    /// 結果を版番号ごとに覚える。編集の処理は何も増えない。
    pub fn file_state(&self) -> FileState {
        loop {
            let (state, saved_hash, project) = {
                let engine = self.engine.lock().unwrap();
                let session = self.session.lock().unwrap();
                let revision = engine.revision();
                let mut state = FileState {
                    recovery_id: session.recovery_id,
                    serial: session.serial,
                    revision,
                    path: session.path.as_ref().map(|p| p.to_string_lossy().into_owned()),
                    unsaved: true,
                };
                if session.drawing != engine.drawing_revision() {
                    state.recovery_id = Uuid::nil();
                    state.path = None;
                    return state;
                }
                let Some(saved) = session.saved else { return state };
                if saved.revision == revision {
                    state.unsaved = false;
                    return state;
                }
                if saved.shape != shape_of(engine.project()) {
                    return state;
                }
                if let Some((_, unsaved)) = session.checked.filter(|(r, _)| *r == revision) {
                    state.unsaved = unsaved;
                    return state;
                }
                (state, saved.hash, engine.project().clone())
            };
            let unsaved = madake_core::io::content_hash(&project).ok() != Some(saved_hash);
            let mut session = self.session.lock().unwrap();
            // 比べている間に保存や置き換えがあれば、やり直す
            if session.serial == state.serial {
                session.checked = Some((state.revision, unsaved));
                return FileState { unsaved, ..state };
            }
        }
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
                        while let Ok(Ok(_) | Err(RecvError::Lagged(_))) =
                            tokio::time::timeout(quiet, patches.recv()).await
                        {}
                    }
                }
                let asked = doc.clone();
                if let Ok(state) = tokio::task::spawn_blocking(move || asked.file_state()).await {
                    emit(state);
                }
            }
        }
    }
}

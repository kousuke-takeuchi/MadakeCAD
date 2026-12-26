//! 自動保存と復元のファイル処理 (UI非依存)。
//!
//! 復元用のフォルダに、図面ごとの`<id>.mdkproj` (内容) と`<id>.meta.json` (元のパス・日時・内訳) を
//! 置く。**プロジェクトファイル自体には書き込まない**。idは起動 (セッション) と図面 (入れ替えごと) を
//! 含むので、前回の起動で残ったものや、入れ替わる前の図面のものへ上書きすることはない。
//! あるファイルの自動保存は、付帯情報の元のパスで探す。
//!
//! 起動中のアプリは`<セッション>.lock`をロックしたまま持つ。アプリが終わると (異常終了でも) OSが
//! ロックを外すので、ロックされている間は、そのセッションの自動保存を「残ったもの」に数えない。

use std::fs::{File, TryLockError};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::command::Engine;
use crate::model::{Entity, Project};
use crate::{io, CoreError, Result};

/// 図面の内訳 (復元するかを判断する材料)。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectSummary {
    pub sheets: usize,
    /// 配置されたシンボル (ブロックを含む) の数。盤のフットプリントは回路図の部品と二重になるので数えない。
    pub parts: usize,
    /// 配線の数。
    pub wires: usize,
}

impl ProjectSummary {
    pub fn of(project: &Project) -> Self {
        let mut summary = Self {
            sheets: project.sheets.len(),
            ..Self::default()
        };
        for entity in project.sheets.iter().flat_map(|s| s.entities.values()) {
            match entity {
                Entity::Symbol(_) => summary.parts += 1,
                Entity::Wire(_) => summary.wires += 1,
                _ => {}
            }
        }
        summary
    }
}

/// 自動保存1件の付帯情報 (`<id>.meta.json`)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutosaveMeta {
    pub id: String,
    /// 元のプロジェクトファイル。一度も保存していない図面はNone。
    pub original_path: Option<String>,
    pub project_name: String,
    /// 自動保存した時刻 (UNIX秒)。
    pub saved_at: u64,
    pub summary: ProjectSummary,
    /// 書いたアプリの版。古い付帯情報には無い (空)。
    #[serde(default)]
    pub app_version: String,
}

/// 復元の一覧の1行。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AutosaveEntry {
    pub id: String,
    pub original_path: Option<String>,
    pub project_name: String,
    pub saved_at: u64,
    /// 復元用のファイルが読めないときはNone。
    pub summary: Option<ProjectSummary>,
    /// 元のファイルを最後に保存した時刻。元のファイルが無ければNone。
    pub file_time: Option<u64>,
    /// 元のファイルの内訳。無いか読めなければNone。
    pub file_summary: Option<ProjectSummary>,
    pub readable: bool,
}

/// 「バックアップから復元」で選べるものの種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackupKind {
    /// いまディスクにあるファイル。
    Current,
    /// 1つ前の保存 (`.bak`)。
    Bak,
    /// 自動保存。
    Autosave,
}

/// 「バックアップから復元」の1行。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BackupCandidate {
    pub kind: BackupKind,
    /// 自動保存のid ([`load_autosave`]で読む)。自動保存でなければNone。
    pub id: Option<String>,
    pub time: u64,
    pub summary: Option<ProjectSummary>,
    pub readable: bool,
}

/// 自動保存のid。`<保存先の有無>-<パスのハッシュ>-<セッション>-<図面>`で、ハッシュは保存先があるときだけ
/// 付く (版をまたいで変わらないFNV-1a)。セッションからは英数字以外を除く ([`session_of`]が`-`で区切る)。
fn autosave_id(original_path: Option<&Path>, session: &str, drawing: u64) -> String {
    let session: String = session
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect();
    match original_path {
        Some(path) => {
            let hash = path
                .to_string_lossy()
                .bytes()
                .fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
                    (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3)
                });
            format!("p-{hash:016x}-{session}-{drawing}")
        }
        None => format!("u-{session}-{drawing}"),
    }
}

/// idからセッションを取り出す。
fn session_of(id: &str) -> Option<&str> {
    id.rsplit('-').nth(1)
}

/// idがフォルダの外を指せる文字を含まないことを確かめる (idは画面側から届く)。
fn check_id(id: &str) -> Result<()> {
    let ok = !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    ok.then_some(())
        .ok_or_else(|| CoreError::InvalidCommand(format!("invalid autosave id: {id}")))
}

fn data_path(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("{id}.mdkproj"))
}

fn meta_path(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("{id}.meta.json"))
}

/// 一時ファイルへ書いてディスクへ流してから、名前の付け替えで置き換える。
fn write_atomic(path: &Path, contents: &[u8]) -> Result<()> {
    let temp = path.with_extension(format!("{}.tmp", uuid::Uuid::new_v4()));
    let written = (|| -> std::io::Result<()> {
        let mut file = std::fs::File::create(&temp)?;
        file.write_all(contents)?;
        // 流す操作に対応していない保存先でも、自動保存そのものは続ける
        let _ = file.sync_all();
        std::fs::rename(&temp, path)?;
        io::sync_parent(path);
        Ok(())
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    Ok(written?)
}

fn unix_seconds(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn modified(path: &Path) -> Option<u64> {
    std::fs::metadata(path)
        .ok()?
        .modified()
        .ok()
        .map(unix_seconds)
}

fn summary_of_file(path: &Path) -> Option<ProjectSummary> {
    io::load_project(path).ok().map(|p| ProjectSummary::of(&p))
}

/// `.bak`の場所。保存と同じく、リンクは先をたどる。
fn backup_of(path: &Path) -> PathBuf {
    let target = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    io::backup_path(&target)
}

fn read_meta(dir: &Path, id: &str) -> Option<AutosaveMeta> {
    let json = std::fs::read_to_string(meta_path(dir, id)).ok()?;
    serde_json::from_str(&json).ok()
}

fn lock_path(dir: &Path, session: &str) -> PathBuf {
    dir.join(format!("{session}.lock"))
}

/// このセッションが起動中であることの印。持っている間だけ有効。
pub struct SessionLock {
    _file: File,
}

/// 起動中の印を付ける。自動保存を書く前に取り、アプリが終わるまで持つ。
pub fn lock_session(dir: &Path, session: &str) -> Result<SessionLock> {
    std::fs::create_dir_all(dir)?;
    let file = File::create(lock_path(dir, session))?;
    // 競合するのは、ほかのアプリが[`is_running`]で見る一瞬だけ
    file.lock()?;
    Ok(SessionLock { _file: file })
}

/// ほかのアプリが起動中の印を持っているか。印を調べられないときは、起動していないとみなす
/// (一覧に出すだけなら内容は失われない)。
fn is_running(lock: &Path) -> bool {
    File::open(lock)
        .is_ok_and(|file| matches!(file.try_lock_shared(), Err(TryLockError::WouldBlock)))
}

/// 終わったアプリが残した印のファイルを消す。作ってからロックするまでの間に消さないよう、
/// 新しいものは残す。
fn remove_old_locks(dir: &Path) {
    let Ok(files) = std::fs::read_dir(dir) else {
        return;
    };
    for path in files.flatten().map(|f| f.path()) {
        let old = || {
            let time = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
            time.and_then(|t| t.elapsed().ok())
                .is_some_and(|age| age > Duration::from_secs(60))
        };
        if path.extension().is_some_and(|e| e == "lock") && old() && !is_running(&path) {
            let _ = std::fs::remove_file(&path);
        }
    }
}

/// 自動保存する図面の写しと、その図面を区別する番号を取る。画面が見ている`revision`とエンジンが
/// 違うときはNone: 図面が入れ替わっていて、画面の持つ保存先が別の図面のものかもしれない。
pub fn snapshot(engine: &Engine, revision: u64) -> Option<(u64, std::sync::Arc<Project>)> {
    (engine.revision() == revision).then(|| (engine.drawing_revision(), engine.snapshot()))
}

/// 図面を復元用のフォルダへ書く。同じセッションの同じ図面の、古い自動保存だけを置き換える。
pub fn write_autosave(
    dir: &Path,
    original_path: Option<&Path>,
    session: &str,
    drawing: u64,
    project: &Project,
) -> Result<AutosaveMeta> {
    std::fs::create_dir_all(dir)?;
    let meta = AutosaveMeta {
        id: autosave_id(original_path, session, drawing),
        original_path: original_path.map(|p| p.to_string_lossy().into_owned()),
        project_name: project.name.clone(),
        saved_at: unix_seconds(SystemTime::now()),
        summary: ProjectSummary::of(project),
        app_version: env!("CARGO_PKG_VERSION").to_string(),
    };
    write_atomic(
        &data_path(dir, &meta.id),
        io::project_text(project)?.as_bytes(),
    )?;
    write_atomic(
        &meta_path(dir, &meta.id),
        serde_json::to_string_pretty(&meta)?.as_bytes(),
    )?;
    Ok(meta)
}

fn entry_of(dir: &Path, id: &str) -> AutosaveEntry {
    let data = data_path(dir, id);
    let loaded = io::load_project(&data).ok();
    let meta = read_meta(dir, id);
    let original_path = meta.as_ref().and_then(|m| m.original_path.clone());
    let original = original_path.as_ref().map(PathBuf::from);
    AutosaveEntry {
        id: id.to_string(),
        project_name: meta
            .as_ref()
            .map(|m| m.project_name.clone())
            .or_else(|| loaded.as_ref().map(|p| p.name.clone()))
            .unwrap_or_default(),
        saved_at: meta
            .as_ref()
            .map(|m| m.saved_at)
            .or_else(|| modified(&data))
            .unwrap_or(0),
        summary: loaded.as_ref().map(ProjectSummary::of),
        file_time: original.as_deref().and_then(modified),
        file_summary: original.as_deref().and_then(summary_of_file),
        readable: loaded.is_some(),
        original_path,
    }
}

/// 自動保存のid。起動中のほかのアプリが書いているものは除く (`session`は自分のセッション)。
fn available_ids(dir: &Path, session: &str) -> Vec<String> {
    let Ok(files) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    files
        .flatten()
        .filter_map(|f| {
            let name = f.file_name().into_string().ok()?;
            let id = name.strip_suffix(".mdkproj")?;
            check_id(id).ok()?;
            let used =
                session_of(id).is_some_and(|s| s != session && is_running(&lock_path(dir, s)));
            (!used).then(|| id.to_string())
        })
        .collect()
}

/// 残っている自動保存を、新しい順に返す。フォルダが無ければ空。起動中のほかのアプリのものは含めない。
pub fn list_autosaves(dir: &Path, session: &str) -> Vec<AutosaveEntry> {
    remove_old_locks(dir);
    let mut entries: Vec<AutosaveEntry> = available_ids(dir, session)
        .iter()
        .map(|id| entry_of(dir, id))
        .collect();
    entries.sort_by(|a, b| b.saved_at.cmp(&a.saved_at).then_with(|| a.id.cmp(&b.id)));
    entries
}

/// あるファイルの、いちばん新しい自動保存。
fn newest_autosave_of(path: &Path, dir: &Path, session: &str) -> Option<AutosaveEntry> {
    let path = path.to_string_lossy();
    available_ids(dir, session)
        .iter()
        .filter_map(|id| read_meta(dir, id).map(|meta| (id, meta)))
        .filter(|(_, meta)| meta.original_path.as_deref() == Some(&*path))
        .max_by_key(|(_, meta)| meta.saved_at)
        .map(|(id, _)| entry_of(dir, id))
}

/// 自動保存の内容と、元のプロジェクトファイルのパスを読む。
pub fn load_autosave(dir: &Path, id: &str) -> Result<(Project, Option<PathBuf>)> {
    check_id(id)?;
    let project = io::load_project(&data_path(dir, id))?;
    let original = read_meta(dir, id)
        .and_then(|m| m.original_path)
        .map(PathBuf::from);
    Ok((project, original))
}

/// 自動保存を削除する。無ければ何もしない。
pub fn discard_autosave(dir: &Path, id: &str) -> Result<()> {
    check_id(id)?;
    for path in [data_path(dir, id), meta_path(dir, id)] {
        match std::fs::remove_file(path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
            _ => {}
        }
    }
    Ok(())
}

/// あるプロジェクトファイルについて、復元に使えるもの (現在のファイル・`.bak`・いちばん新しい自動保存) を
/// 返す。存在しないものは含めない。
pub fn backup_candidates(path: &Path, dir: &Path, session: &str) -> Vec<BackupCandidate> {
    let mut found = Vec::new();
    for (kind, file) in [
        (BackupKind::Current, path.to_path_buf()),
        (BackupKind::Bak, backup_of(path)),
    ] {
        if let Some(time) = modified(&file) {
            let summary = summary_of_file(&file);
            found.push(BackupCandidate {
                kind,
                id: None,
                time,
                summary,
                readable: summary.is_some(),
            });
        }
    }
    if let Some(entry) = newest_autosave_of(path, dir, session) {
        found.push(BackupCandidate {
            kind: BackupKind::Autosave,
            id: Some(entry.id),
            time: entry.saved_at,
            summary: entry.summary,
            readable: entry.readable,
        });
    }
    found
}

/// [`backup_candidates`]で挙げたファイルを読み込む。自動保存は選んだものを[`load_autosave`]で読む
/// (ここで探し直すと、その間に書かれた別の自動保存になりうる)。
pub fn load_backup(path: &Path, kind: BackupKind) -> Result<Project> {
    match kind {
        BackupKind::Current => io::load_project(path),
        BackupKind::Bak => io::load_project(&backup_of(path)),
        BackupKind::Autosave => Err(CoreError::InvalidCommand(
            "an autosave is loaded by its id".into(),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Point;
    use crate::model::*;
    use uuid::Uuid;

    /// 使い終わると消える作業フォルダ。
    struct Temp(PathBuf);

    impl Temp {
        fn new() -> Self {
            let dir = std::env::temp_dir().join(format!("madake-autosave-{}", Uuid::new_v4()));
            std::fs::create_dir_all(&dir).unwrap();
            Temp(dir)
        }
        fn store(&self) -> PathBuf {
            self.0.join("autosave")
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn project_with(name: &str, parts: usize, wires: usize) -> Project {
        let mut project = Project::new(name);
        let mut add = |value: serde_json::Value| {
            let entity: Entity = serde_json::from_value(value).unwrap();
            project.sheets[0].entities.insert(entity.id(), entity);
        };
        for _ in 0..parts {
            add(serde_json::json!({
                "kind": "symbol", "id": Uuid::new_v4(), "symbol_id": "relay_coil",
                "at": Point::new(10.0, 10.0), "rotation": 0, "mirror": false,
                "reference": "K1", "value": "", "attrs": {}
            }));
        }
        for _ in 0..wires {
            add(serde_json::json!({
                "kind": "wire", "id": Uuid::new_v4(),
                "points": [Point::new(0.0, 0.0), Point::new(10.0, 0.0)],
                "color": "BK", "sq": 0.75, "length_m": null, "part_no": null, "net": null
            }));
        }
        project
    }

    /// The summary counts the sheets, the placed parts and the wires of every sheet.
    /// 内訳は、すべてのシートを合わせたシート数・配置した部品数・配線数になる。
    #[test]
    fn summary_counts_sheets_parts_and_wires() {
        let mut project = project_with("a", 2, 3);
        let mut second = project_with("b", 1, 1).sheets.remove(0);
        second.id = Uuid::new_v4();
        project.sheets.push(second);
        assert_eq!(
            ProjectSummary::of(&project),
            ProjectSummary {
                sheets: 2,
                parts: 3,
                wires: 4
            }
        );
    }

    /// The information written with an autosave records the version of the application that wrote it.
    /// 自動保存の付帯情報には、書いたアプリの版が残る。
    #[test]
    fn the_autosave_information_records_the_application_version() {
        let temp = Temp::new();
        let meta = write_autosave(&temp.store(), None, "run", 0, &project_with("a", 0, 0)).unwrap();
        assert_eq!(meta.app_version, env!("CARGO_PKG_VERSION"));
    }

    /// Autosaving keeps the drawing in the recovery folder and leaves the project file as it was.
    /// 自動保存は図面を復元用のフォルダに残し、プロジェクトファイルは書き換えない。
    #[test]
    fn autosave_does_not_touch_the_project_file() {
        let temp = Temp::new();
        let path = temp.0.join("panel.mdkproj");
        io::save_project(&path, &project_with("panel", 1, 0)).unwrap();
        let before = std::fs::read(&path).unwrap();
        let meta = write_autosave(
            &temp.store(),
            Some(&path),
            "s",
            1,
            &project_with("panel", 3, 2),
        )
        .unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), before);
        assert!(!io::backup_path(&path).exists());
        let entries = list_autosaves(&temp.store(), "s");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].id, meta.id);
        assert!(entries[0].readable);
        assert_eq!(entries[0].summary.unwrap().parts, 3);
        assert_eq!(entries[0].file_summary.unwrap().parts, 1);
        assert!(entries[0].file_time.is_some());
    }

    /// Autosaving the same drawing again during one run replaces the older content instead of adding an entry.
    /// 起動中に同じ図面をもう一度自動保存すると、件数は増えず新しい内容に置き換わる。
    #[test]
    fn a_newer_autosave_replaces_the_older_one() {
        let temp = Temp::new();
        let path = temp.0.join("panel.mdkproj");
        for parts in [1, 5] {
            let project = project_with("panel", parts, 0);
            write_autosave(&temp.store(), Some(&path), "s", 1, &project).unwrap();
        }
        let entries = list_autosaves(&temp.store(), "s");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].summary.unwrap().parts, 5);
        assert_eq!(std::fs::read_dir(temp.store()).unwrap().count(), 2);
    }

    /// An autosave left over from an earlier run stays as it was when the same file is autosaved again.
    /// 前回の起動で残った自動保存は、同じファイルをもう一度自動保存しても、内容が変わらずに残る。
    #[test]
    fn a_leftover_of_an_earlier_run_is_not_overwritten() {
        let temp = Temp::new();
        let path = temp.0.join("panel.mdkproj");
        let old = project_with("panel", 7, 0);
        let left = write_autosave(&temp.store(), Some(&path), "before", 1, &old).unwrap();
        let new = project_with("panel", 1, 0);
        write_autosave(&temp.store(), Some(&path), "now", 1, &new).unwrap();
        assert_eq!(list_autosaves(&temp.store(), "now").len(), 2);
        let (kept, original) = load_autosave(&temp.store(), &left.id).unwrap();
        assert_eq!(ProjectSummary::of(&kept).parts, 7);
        assert_eq!(original, Some(path));
    }

    /// A drawing that was never saved gets a new entry for each run and for each drawing that replaces it, with no last-saved information.
    /// 一度も保存していない図面は、起動ごと、図面の入れ替えごとに別の項目になり、最後に保存した情報は持たない。
    #[test]
    fn an_unsaved_drawing_is_kept_per_run_and_drawing() {
        let temp = Temp::new();
        for (session, drawing) in [("one", 0), ("one", 0), ("one", 4), ("two", 0)] {
            let project = project_with("x", 1, 0);
            write_autosave(&temp.store(), None, session, drawing, &project).unwrap();
        }
        let entries = list_autosaves(&temp.store(), "s");
        assert_eq!(entries.len(), 3);
        assert!(entries.iter().all(|e| e.original_path.is_none()
            && e.file_time.is_none()
            && e.file_summary.is_none()));
    }

    /// Nothing is autosaved while the window has not caught up with the drawing, and a replaced drawing counts as another one.
    /// 画面が図面の変化に追いついていない間は自動保存せず、入れ替わった図面は別の図面として扱う。
    #[test]
    fn a_window_that_is_behind_gets_no_snapshot() {
        let mut engine = Engine::new(project_with("a", 1, 0));
        let (first, project) = snapshot(&engine, 0).unwrap();
        assert_eq!(project.name, "a");
        engine.replace_project(project_with("b", 0, 0));
        assert!(snapshot(&engine, 0).is_none());
        let (second, project) = snapshot(&engine, engine.revision()).unwrap();
        assert_eq!(project.name, "b");
        assert_ne!(first, second);
    }

    /// Autosaves of another MadakeCAD that is still running are not offered; once it has ended, they are.
    /// 起動中のほかのMadakeCADの自動保存は一覧と選択肢に出さず、そのアプリが終わると出す。
    #[test]
    fn autosaves_of_a_running_app_are_hidden_until_it_ends() {
        let temp = Temp::new();
        let path = temp.0.join("panel.mdkproj");
        let running = lock_session(&temp.store(), "other").unwrap();
        let project = project_with("panel", 1, 0);
        write_autosave(&temp.store(), Some(&path), "other", 1, &project).unwrap();
        assert!(list_autosaves(&temp.store(), "s").is_empty());
        assert!(backup_candidates(&path, &temp.store(), "s").is_empty());
        assert_eq!(list_autosaves(&temp.store(), "other").len(), 1);
        drop(running);
        assert_eq!(list_autosaves(&temp.store(), "s").len(), 1);
        assert_eq!(backup_candidates(&path, &temp.store(), "s").len(), 1);
    }

    /// The marker file of an app that ended long ago is cleaned up, while the one of a running app stays.
    /// 以前に終わったアプリの起動中の印は片付け、起動中のアプリの印は残す。
    #[test]
    fn old_markers_are_cleaned_up() {
        let temp = Temp::new();
        let _running = lock_session(&temp.store(), "running").unwrap();
        drop(lock_session(&temp.store(), "ended").unwrap());
        for session in ["running", "ended"] {
            let file = File::options()
                .write(true)
                .open(lock_path(&temp.store(), session))
                .unwrap();
            file.set_modified(SystemTime::now() - Duration::from_secs(3600))
                .unwrap();
        }
        list_autosaves(&temp.store(), "s");
        assert!(lock_path(&temp.store(), "running").exists());
        assert!(!lock_path(&temp.store(), "ended").exists());
    }

    /// An entry whose original file was removed is still listed and can be loaded.
    /// 元のファイルが無くなっていても一覧に残り、内容を読み込める。
    #[test]
    fn a_missing_original_file_does_not_hide_the_entry() {
        let temp = Temp::new();
        let path = temp.0.join("gone.mdkproj");
        let meta = write_autosave(
            &temp.store(),
            Some(&path),
            "s",
            1,
            &project_with("gone", 1, 0),
        )
        .unwrap();
        let entry = &list_autosaves(&temp.store(), "s")[0];
        assert_eq!(entry.file_time, None);
        assert_eq!(entry.file_summary, None);
        let (project, original) = load_autosave(&temp.store(), &meta.id).unwrap();
        assert_eq!(project.name, "gone");
        assert_eq!(original, Some(path));
    }

    /// A broken recovery file is listed as unreadable and loading it is an error.
    /// 壊れた復元用ファイルは「読み込めない」項目として並び、読み込むとエラーになる。
    #[test]
    fn a_broken_recovery_file_is_listed_as_unreadable() {
        let temp = Temp::new();
        let meta = write_autosave(&temp.store(), None, "s", 1, &project_with("x", 1, 0)).unwrap();
        std::fs::write(data_path(&temp.store(), &meta.id), "{ broken").unwrap();
        let entry = &list_autosaves(&temp.store(), "s")[0];
        assert!(!entry.readable);
        assert_eq!(entry.summary, None);
        assert_eq!(entry.project_name, "x");
        assert!(load_autosave(&temp.store(), &meta.id).is_err());
    }

    /// An entry that lost its information file is still listed, as a drawing with no original file.
    /// 付帯情報が無くなった項目も、元のファイルが分からない図面として一覧に残る。
    #[test]
    fn a_missing_information_file_keeps_the_entry() {
        let temp = Temp::new();
        let meta =
            write_autosave(&temp.store(), None, "s", 1, &project_with("kept", 1, 0)).unwrap();
        std::fs::remove_file(meta_path(&temp.store(), &meta.id)).unwrap();
        let entry = &list_autosaves(&temp.store(), "s")[0];
        assert_eq!(entry.project_name, "kept");
        assert_eq!(entry.original_path, None);
        assert!(entry.readable);
        assert!(entry.saved_at > 0);
    }

    /// Discarding removes the entry, and discarding it again is not an error.
    /// 破棄すると一覧から消え、もう一度破棄してもエラーにならない。
    #[test]
    fn discard_removes_the_entry() {
        let temp = Temp::new();
        let meta = write_autosave(&temp.store(), None, "s", 1, &project_with("x", 1, 0)).unwrap();
        discard_autosave(&temp.store(), &meta.id).unwrap();
        assert!(list_autosaves(&temp.store(), "s").is_empty());
        discard_autosave(&temp.store(), &meta.id).unwrap();
    }

    /// An id that points outside the recovery folder is rejected.
    /// 復元用のフォルダの外を指すidは受け付けない。
    #[test]
    fn an_id_outside_the_folder_is_rejected() {
        let temp = Temp::new();
        assert!(discard_autosave(&temp.store(), "../panel").is_err());
        assert!(load_autosave(&temp.store(), "").is_err());
    }

    /// With no recovery folder yet, the list is empty.
    /// 復元用のフォルダがまだ無いときは、一覧は空になる。
    #[test]
    fn no_folder_means_no_entries() {
        let temp = Temp::new();
        assert!(list_autosaves(&temp.store(), "s").is_empty());
    }

    /// The restore choices for a file are the file itself, the previous save and the autosave, each loadable.
    /// ファイルの復元の選択肢は、現在のファイル・1つ前の保存・自動保存で、それぞれ読み込める。
    #[test]
    fn backup_choices_are_current_previous_and_autosave() {
        let temp = Temp::new();
        let path = temp.0.join("panel.mdkproj");
        io::save_project(&path, &project_with("panel", 1, 0)).unwrap();
        io::save_project(&path, &project_with("panel", 2, 0)).unwrap();
        write_autosave(
            &temp.store(),
            Some(&path),
            "s",
            1,
            &project_with("panel", 3, 0),
        )
        .unwrap();
        let found = backup_candidates(&path, &temp.store(), "s");
        let kinds: Vec<_> = found
            .iter()
            .map(|c| (c.kind, c.summary.unwrap().parts))
            .collect();
        assert_eq!(
            kinds,
            [
                (BackupKind::Current, 2),
                (BackupKind::Bak, 1),
                (BackupKind::Autosave, 3)
            ]
        );
        for (candidate, (kind, parts)) in found.iter().zip(kinds) {
            let project = match &candidate.id {
                Some(id) => load_autosave(&temp.store(), id).unwrap().0,
                None => load_backup(&path, kind).unwrap(),
            };
            assert_eq!(ProjectSummary::of(&project).parts, parts);
        }
        assert!(load_backup(&path, BackupKind::Autosave).is_err());
    }

    /// When several autosaves of one file are left, the restore choices show only the newest one.
    /// 1つのファイルの自動保存がいくつも残っているときは、復元の選択肢にいちばん新しいものだけを出す。
    #[test]
    fn the_newest_autosave_of_a_file_is_offered() {
        let temp = Temp::new();
        let path = temp.0.join("panel.mdkproj");
        for (session, saved_at) in [("a", 100), ("b", 300), ("c", 200)] {
            let project = project_with("panel", 1, 0);
            let mut meta =
                write_autosave(&temp.store(), Some(&path), session, 1, &project).unwrap();
            meta.saved_at = saved_at;
            let json = serde_json::to_string(&meta).unwrap();
            std::fs::write(meta_path(&temp.store(), &meta.id), json).unwrap();
        }
        let found = backup_candidates(&path, &temp.store(), "s");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].time, 300);
        assert_eq!(found[0].id, Some(autosave_id(Some(&path), "b", 1)));
    }

    /// A file saved only once offers no previous save and no autosave.
    /// 一度だけ保存したファイルには、1つ前の保存も自動保存も並ばない。
    #[test]
    fn a_file_saved_once_has_only_the_current_choice() {
        let temp = Temp::new();
        let path = temp.0.join("panel.mdkproj");
        io::save_project(&path, &project_with("panel", 1, 0)).unwrap();
        let found = backup_candidates(&path, &temp.store(), "s");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].kind, BackupKind::Current);
        assert!(load_backup(&path, BackupKind::Bak).is_err());
    }

    /// A broken previous save is offered as unreadable.
    /// 壊れた1つ前の保存は「読み込めない」選択肢として並ぶ。
    #[test]
    fn a_broken_previous_save_is_marked_unreadable() {
        let temp = Temp::new();
        let path = temp.0.join("panel.mdkproj");
        io::save_project(&path, &project_with("panel", 1, 0)).unwrap();
        std::fs::write(io::backup_path(&path), "broken").unwrap();
        let bak = backup_candidates(&path, &temp.store(), "s")
            .into_iter()
            .find(|c| c.kind == BackupKind::Bak)
            .unwrap();
        assert!(!bak.readable);
        assert_eq!(bak.summary, None);
    }
}

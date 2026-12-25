//! 自動保存と復元のファイル処理 (UI非依存)。
//!
//! 復元用のフォルダに、図面ごとの`<id>.mdkproj` (内容) と`<id>.meta.json` (元のパス・日時・内訳) を
//! 置く。**プロジェクトファイル自体には書き込まない**。idは保存先のパスごとに1つで、一度も保存して
//! いない図面は起動 (セッション) ごとに1つになる。

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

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
    pub time: u64,
    pub summary: Option<ProjectSummary>,
    pub readable: bool,
}

/// 自動保存のid。保存先があればパスから (版をまたいで変わらないFNV-1a)、無ければセッションから作る。
pub fn autosave_id(original_path: Option<&Path>, session_key: &str) -> String {
    match original_path {
        Some(path) => {
            let hash = path
                .to_string_lossy()
                .bytes()
                .fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
                    (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3)
                });
            format!("p-{hash:016x}")
        }
        None => {
            let key: String = session_key
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
                .collect();
            format!("u-{key}")
        }
    }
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
        std::fs::rename(&temp, path)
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

/// 図面を復元用のフォルダへ書く。同じidの古い自動保存は置き換える。
pub fn write_autosave(
    dir: &Path,
    original_path: Option<&Path>,
    session_key: &str,
    project: &Project,
) -> Result<AutosaveMeta> {
    std::fs::create_dir_all(dir)?;
    let meta = AutosaveMeta {
        id: autosave_id(original_path, session_key),
        original_path: original_path.map(|p| p.to_string_lossy().into_owned()),
        project_name: project.name.clone(),
        saved_at: unix_seconds(SystemTime::now()),
        summary: ProjectSummary::of(project),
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

/// 残っている自動保存を、新しい順に返す。フォルダが無ければ空。
pub fn list_autosaves(dir: &Path) -> Vec<AutosaveEntry> {
    let Ok(files) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut entries: Vec<AutosaveEntry> = files
        .flatten()
        .filter_map(|f| {
            let name = f.file_name().into_string().ok()?;
            let id = name.strip_suffix(".mdkproj")?;
            check_id(id).ok()?;
            Some(entry_of(dir, id))
        })
        .collect();
    entries.sort_by(|a, b| b.saved_at.cmp(&a.saved_at).then_with(|| a.id.cmp(&b.id)));
    entries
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

/// あるプロジェクトファイルについて、復元に使えるもの (現在のファイル・`.bak`・自動保存) を返す。
/// 存在しないものは含めない。
pub fn backup_candidates(path: &Path, dir: &Path) -> Vec<BackupCandidate> {
    let mut found = Vec::new();
    for (kind, file) in [
        (BackupKind::Current, path.to_path_buf()),
        (BackupKind::Bak, backup_of(path)),
    ] {
        if let Some(time) = modified(&file) {
            let summary = summary_of_file(&file);
            found.push(BackupCandidate {
                kind,
                time,
                summary,
                readable: summary.is_some(),
            });
        }
    }
    let id = autosave_id(Some(path), "");
    if data_path(dir, &id).is_file() {
        let entry = entry_of(dir, &id);
        found.push(BackupCandidate {
            kind: BackupKind::Autosave,
            time: entry.saved_at,
            summary: entry.summary,
            readable: entry.readable,
        });
    }
    found
}

/// [`backup_candidates`]で挙げたものを読み込む。
pub fn load_backup(path: &Path, dir: &Path, kind: BackupKind) -> Result<Project> {
    match kind {
        BackupKind::Current => io::load_project(path),
        BackupKind::Bak => io::load_project(&backup_of(path)),
        BackupKind::Autosave => load_autosave(dir, &autosave_id(Some(path), "")).map(|(p, _)| p),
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
            &project_with("panel", 3, 2),
        )
        .unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), before);
        assert!(!io::backup_path(&path).exists());
        let entries = list_autosaves(&temp.store());
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].id, meta.id);
        assert!(entries[0].readable);
        assert_eq!(entries[0].summary.unwrap().parts, 3);
        assert_eq!(entries[0].file_summary.unwrap().parts, 1);
        assert!(entries[0].file_time.is_some());
    }

    /// A newer autosave of the same file replaces the older one instead of adding a second entry.
    /// 同じファイルをもう一度自動保存すると、件数は増えず新しい内容に置き換わる。
    #[test]
    fn a_newer_autosave_replaces_the_older_one() {
        let temp = Temp::new();
        let path = temp.0.join("panel.mdkproj");
        write_autosave(
            &temp.store(),
            Some(&path),
            "s1",
            &project_with("panel", 1, 0),
        )
        .unwrap();
        write_autosave(
            &temp.store(),
            Some(&path),
            "s2",
            &project_with("panel", 5, 0),
        )
        .unwrap();
        let entries = list_autosaves(&temp.store());
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].summary.unwrap().parts, 5);
        assert_eq!(std::fs::read_dir(temp.store()).unwrap().count(), 2);
    }

    /// A drawing that was never saved gets its own entry per session, with no last-saved information.
    /// 一度も保存していない図面は起動ごとに別の項目になり、最後に保存した情報は持たない。
    #[test]
    fn an_unsaved_drawing_is_kept_per_session() {
        let temp = Temp::new();
        write_autosave(&temp.store(), None, "one", &project_with("x", 1, 0)).unwrap();
        write_autosave(&temp.store(), None, "one", &project_with("x", 2, 0)).unwrap();
        write_autosave(&temp.store(), None, "two", &project_with("x", 0, 0)).unwrap();
        let entries = list_autosaves(&temp.store());
        assert_eq!(entries.len(), 2);
        assert!(entries.iter().all(|e| e.original_path.is_none()
            && e.file_time.is_none()
            && e.file_summary.is_none()));
    }

    /// An entry whose original file was removed is still listed and can be loaded.
    /// 元のファイルが無くなっていても一覧に残り、内容を読み込める。
    #[test]
    fn a_missing_original_file_does_not_hide_the_entry() {
        let temp = Temp::new();
        let path = temp.0.join("gone.mdkproj");
        let meta =
            write_autosave(&temp.store(), Some(&path), "s", &project_with("gone", 1, 0)).unwrap();
        let entry = &list_autosaves(&temp.store())[0];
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
        let meta = write_autosave(&temp.store(), None, "s", &project_with("x", 1, 0)).unwrap();
        std::fs::write(data_path(&temp.store(), &meta.id), "{ broken").unwrap();
        let entry = &list_autosaves(&temp.store())[0];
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
        let meta = write_autosave(&temp.store(), None, "s", &project_with("kept", 1, 0)).unwrap();
        std::fs::remove_file(meta_path(&temp.store(), &meta.id)).unwrap();
        let entry = &list_autosaves(&temp.store())[0];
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
        let meta = write_autosave(&temp.store(), None, "s", &project_with("x", 1, 0)).unwrap();
        discard_autosave(&temp.store(), &meta.id).unwrap();
        assert!(list_autosaves(&temp.store()).is_empty());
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
        assert!(list_autosaves(&temp.store()).is_empty());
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
            &project_with("panel", 3, 0),
        )
        .unwrap();
        let found = backup_candidates(&path, &temp.store());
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
        for (kind, parts) in kinds {
            let project = load_backup(&path, &temp.store(), kind).unwrap();
            assert_eq!(ProjectSummary::of(&project).parts, parts);
        }
    }

    /// A file saved only once offers no previous save and no autosave.
    /// 一度だけ保存したファイルには、1つ前の保存も自動保存も並ばない。
    #[test]
    fn a_file_saved_once_has_only_the_current_choice() {
        let temp = Temp::new();
        let path = temp.0.join("panel.mdkproj");
        io::save_project(&path, &project_with("panel", 1, 0)).unwrap();
        let found = backup_candidates(&path, &temp.store());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].kind, BackupKind::Current);
        assert!(load_backup(&path, &temp.store(), BackupKind::Bak).is_err());
    }

    /// A broken previous save is offered as unreadable.
    /// 壊れた1つ前の保存は「読み込めない」選択肢として並ぶ。
    #[test]
    fn a_broken_previous_save_is_marked_unreadable() {
        let temp = Temp::new();
        let path = temp.0.join("panel.mdkproj");
        io::save_project(&path, &project_with("panel", 1, 0)).unwrap();
        std::fs::write(io::backup_path(&path), "broken").unwrap();
        let bak = backup_candidates(&path, &temp.store())
            .into_iter()
            .find(|c| c.kind == BackupKind::Bak)
            .unwrap();
        assert!(!bak.readable);
        assert_eq!(bak.summary, None);
    }
}

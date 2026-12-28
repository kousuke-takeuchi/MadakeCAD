//! アプリの画面 (機能シートの下書き) が使う読み取り。ロジックは madake-layout にある。
use std::path::{Path, PathBuf};

use madake_core::draft::DraftSource;
use madake_core::draft_check::SheetCheck;
use uuid::Uuid;

use crate::SharedDoc;

/// 元の図の一覧と、指定されたファイルについてのこと。
#[derive(Debug, Clone, serde::Serialize)]
pub struct DraftSourceInfo {
    /// 読んだファイルの場所 (先頭の `~` はホームフォルダに置き換え済み)。下書きにはこれを渡す。
    pub path: String,
    /// 今開いている図面のファイルそのものか。
    pub is_open_file: bool,
    #[serde(flatten)]
    pub summary: DraftSource,
}

/// 先頭の `~/` (Windowsでは `~\` も) をホームフォルダに置き換える。
pub(crate) fn expand_home(path: &str) -> PathBuf {
    let path = path.trim();
    let rest = path.strip_prefix("~/").or_else(|| path.strip_prefix("~\\").filter(|_| cfg!(windows)));
    match (rest, dirs::home_dir()) {
        (Some(rest), Some(home)) => home.join(rest),
        _ => PathBuf::from(path),
    }
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

impl SharedDoc {
    /// 下書きの画面に出す元の図の一覧。ファイルは読むだけで書き換えない。
    pub fn draft_source(&self, source_path: &str) -> Result<DraftSourceInfo, String> {
        let path = expand_home(source_path);
        let source = madake_core::io::load_project(&path)
            .map_err(|e| format!("cannot read the source file {}: {e}", path.display()))?;
        let is_open_file = self.file_state().path.is_some_and(|open| same_file(&path, Path::new(&open)));
        Ok(DraftSourceInfo {
            path: path.to_string_lossy().into_owned(),
            is_open_file,
            summary: madake_core::draft::source_summary(&source),
        })
    }

    /// 作った1枚のシートだけを元の図と照合する。何も変えない。
    pub fn check_draft_sheet(&self, source_path: &str, sheet_id: Uuid) -> Result<SheetCheck, String> {
        let source = Self::load_draft_source(source_path)?;
        let open = self.snapshot().project;
        madake_core::draft_check::check_sheet(&source, &open, sheet_id).ok_or_else(|| format!("sheet not found: {sheet_id}"))
    }
}

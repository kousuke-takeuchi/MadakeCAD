//! シート名の規則 (デザイン: 画面37)。名前は前後の空白を除き、空と重複は断る。
//! 古いファイルにある重複した名前はそのまま開け、ほかの名前への変更で解消できる。

use crate::model::{Project, SheetId};
use crate::{CoreError, Result};

/// `sheet_id` のシートに付ける名前を整える。空の名前と、ほかのシートが使っている名前は断る。
/// いまの名前のままなら、重複していても受け付ける。
pub(crate) fn checked(project: &Project, sheet_id: Option<SheetId>, name: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(CoreError::InvalidCommand("シート名を入力してください。".into()));
    }
    let keeps = project.sheets.iter().any(|s| Some(s.id) == sheet_id && s.name.trim() == name);
    if !keeps && project.sheets.iter().any(|s| Some(s.id) != sheet_id && s.name.trim() == name) {
        return Err(CoreError::InvalidCommand("同じ名前のシートがあります。".into()));
    }
    Ok(name.to_string())
}

#[cfg(test)]
mod tests {
    use crate::command::{Command, Engine};
    use crate::model::{Orientation, PaperSize, Project, Sheet, SheetId, SheetKind};

    fn engine() -> (Engine, SheetId, SheetId) {
        let mut project = Project::new("p");
        project.sheets = ["電源回路", "制御回路"]
            .map(|n| Sheet::new_kind(n, PaperSize::A3, Orientation::Landscape, SheetKind::default()))
            .into();
        let ids = (project.sheets[0].id, project.sheets[1].id);
        (Engine::new(project), ids.0, ids.1)
    }

    fn rename(engine: &mut Engine, sheet_id: SheetId, name: &str) -> crate::Result<crate::command::Patch> {
        engine.execute(Command::RenameSheet { sheet_id, name: name.into() })
    }

    fn names(engine: &Engine) -> Vec<&str> {
        engine.project().sheets.iter().map(|s| s.name.as_str()).collect()
    }

    /// A new sheet name is saved without the spaces before and after it.
    /// シート名は、前後の空白を取り除いて登録される。
    #[test]
    fn spaces_around_a_sheet_name_are_removed() {
        let (mut engine, _, second) = engine();
        rename(&mut engine, second, "  操作回路\u{3000}").unwrap();
        assert_eq!(names(&engine), ["電源回路", "操作回路"]);
    }

    /// An empty name, or one made of spaces only, is refused and nothing changes.
    /// 空の名前と空白だけの名前は断り、何も変わらない。
    #[test]
    fn an_empty_sheet_name_is_refused() {
        let (mut engine, first, _) = engine();
        for name in ["", "  \u{3000} "] {
            let err = rename(&mut engine, first, name).unwrap_err();
            assert!(err.to_string().contains("シート名を入力してください。"), "{err}");
        }
        assert_eq!(names(&engine), ["電源回路", "制御回路"]);
        assert!(!engine.can_undo());
    }

    /// A name that another sheet already has is refused, also when it only differs in surrounding spaces.
    /// ほかのシートが使っている名前は、前後の空白が違うだけでも断る。
    #[test]
    fn a_sheet_name_in_use_is_refused() {
        let (mut engine, _, second) = engine();
        let err = rename(&mut engine, second, " 電源回路 ").unwrap_err();
        assert!(err.to_string().contains("同じ名前のシートがあります。"), "{err}");
        assert_eq!(names(&engine), ["電源回路", "制御回路"]);
    }

    /// Giving a sheet the name it already has changes nothing and adds nothing to undo.
    /// 今と同じ名前への変更は何も変えず、元に戻す操作も増えない。
    #[test]
    fn renaming_to_the_same_name_is_not_an_edit() {
        let (mut engine, first, _) = engine();
        assert!(rename(&mut engine, first, "電源回路").unwrap().ops.is_empty());
        assert!(!engine.can_undo());
    }

    /// Sheets of an old file that share a name can be renamed, and undo brings the shared name back.
    /// 同じ名前のシートがある古いファイルでも名前を変更でき、元に戻すと元の名前に戻る。
    #[test]
    fn duplicate_names_of_an_old_file_stay_editable() {
        let (engine, _, second) = engine();
        let mut project = engine.project().clone();
        project.sheets[1].name = "電源回路".into();
        let mut engine = Engine::new(project);
        rename(&mut engine, second, "電源回路").unwrap();
        rename(&mut engine, second, "制御回路").unwrap();
        engine.undo().unwrap().unwrap();
        assert_eq!(names(&engine), ["電源回路", "電源回路"]);
    }

    /// A name given to a duplicated sheet follows the same rule as renaming.
    /// 複製で指定する名前も、名前の変更と同じ規則で確認する。
    #[test]
    fn a_duplicate_cannot_take_a_name_in_use() {
        let (mut engine, first, _) = engine();
        let err = engine
            .execute(Command::DuplicateSheet { sheet_id: first, name: Some("制御回路".into()) })
            .unwrap_err();
        assert!(err.to_string().contains("同じ名前のシートがあります。"), "{err}");
        assert_eq!(engine.project().sheets.len(), 2);
    }
}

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
    if !keeps && in_use(project, name) {
        return Err(taken());
    }
    Ok(name.to_string())
}

fn in_use(project: &Project, name: &str) -> bool {
    project.sheets.iter().any(|s| s.name.trim() == name)
}

fn taken() -> CoreError {
    CoreError::InvalidCommand("同じ名前のシートがあります。".into())
}

pub(crate) fn last_sheet() -> CoreError {
    CoreError::InvalidCommand("最後のシートは削除できません。".into())
}

/// `base`に番号を付けた、使われていない名前 (「電源回路 (2)」から)。
pub(crate) fn numbered(project: &Project, base: &str) -> String {
    let base = base.trim();
    let name = |n: u32| format!("{base} ({n})").trim().to_string();
    (2..).map(name).find(|name| !in_use(project, name)).expect("番号は尽きない")
}

/// 自動で付けるシート名。`wanted`が使われていれば番号を付ける。
pub fn free(project: &Project, wanted: &str) -> String {
    match in_use(project, wanted.trim()) {
        true => numbered(project, wanted),
        false => wanted.trim().to_string(),
    }
}

/// 巻き戻した図面のシートを確かめる。シートがなくなる場合と、同じ名前が新しくできる場合は断る。
pub(crate) fn validate_reverted(before: &Project, after: &Project) -> Result<()> {
    if after.sheets.is_empty() && !before.sheets.is_empty() {
        return Err(last_sheet());
    }
    let count = |project: &Project, name: &str| project.sheets.iter().filter(|s| s.name.trim() == name).count();
    let repeated = after.sheets.iter().map(|s| s.name.trim()).any(|name| {
        let now = count(after, name);
        now > 1 && now > count(before, name)
    });
    if repeated { Err(taken()) } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    use crate::command::{Command, EditOrigin, Engine};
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

    fn add(name: &str) -> Command {
        Command::AddSheet {
            id: None,
            name: name.into(),
            size: PaperSize::A3,
            orientation: Orientation::Landscape,
            kind: SheetKind::default(),
        }
    }

    /// A new sheet follows the same rule as renaming: spaces around the name are removed, and an empty name or one in use is refused.
    /// 追加するシートの名前も、名前の変更と同じ規則に従う。前後の空白は取り除き、空の名前と使用中の名前は断る。
    #[test]
    fn an_added_sheet_follows_the_name_rule() {
        let (mut engine, _, _) = engine();
        for (name, message) in [("\u{3000} ", "シート名を入力してください。"), (" 電源回路 ", "同じ名前のシートがあります。")] {
            let err = engine.execute(add(name)).unwrap_err();
            assert!(err.to_string().contains(message), "{err}");
        }
        assert!(!engine.can_undo());
        engine.execute(add(" 予備 ")).unwrap();
        assert_eq!(names(&engine), ["電源回路", "制御回路", "予備"]);
        engine.undo().unwrap().unwrap();
        engine.redo().unwrap().unwrap();
        assert_eq!(names(&engine), ["電源回路", "制御回路", "予備"]);
    }

    /// The last sheet cannot be removed, and a batch that would leave no sheet changes nothing.
    /// 最後の1枚のシートは削除できない。シートがなくなる一括編集は、何も変えずに断る。
    #[test]
    fn the_last_sheet_cannot_be_removed() {
        let (mut engine, first, second) = engine();
        let both = [first, second].map(|sheet_id| Command::RemoveSheet { sheet_id });
        let err = engine.execute_batch(both.to_vec(), EditOrigin::User).unwrap_err();
        assert!(err.to_string().contains("最後のシートは削除できません。"), "{err}");
        assert_eq!(names(&engine), ["電源回路", "制御回路"]);
        engine.execute(Command::RemoveSheet { sheet_id: first }).unwrap();
        assert!(engine.execute(Command::RemoveSheet { sheet_id: second }).is_err());
        assert_eq!(names(&engine), ["制御回路"]);
        engine.undo().unwrap().unwrap();
        assert_eq!(names(&engine), ["電源回路", "制御回路"]);
    }

    /// A sheet added to a file that has no sheet can still be taken back with undo.
    /// シートが1枚もない古いファイルに追加したシートも、元に戻す操作で取り消せる。
    #[test]
    fn adding_the_first_sheet_can_be_undone() {
        let mut project = Project::new("p");
        project.sheets.clear();
        let mut engine = Engine::new(project);
        engine.execute(add("電源回路")).unwrap();
        engine.undo().unwrap().unwrap();
        assert!(names(&engine).is_empty());
        engine.redo().unwrap().unwrap();
        assert_eq!(names(&engine), ["電源回路"]);
    }

    /// Taking back the agent's edits is refused when it would leave no sheet, and the drawing stays as it is.
    /// エージェントの編集の巻き戻しでシートがなくなる場合は断り、図面は変わらない。
    #[test]
    fn a_revert_that_would_leave_no_sheet_is_refused() {
        let (mut engine, first, second) = engine();
        engine.execute_as(add("予備"), EditOrigin::Agent).unwrap();
        for sheet_id in [first, second] {
            engine.execute(Command::RemoveSheet { sheet_id }).unwrap();
        }
        let err = engine.revert_range(0, 3, EditOrigin::Agent).unwrap_err();
        assert!(err.to_string().contains("最後のシートは削除できません。"), "{err}");
        assert_eq!(names(&engine), ["予備"]);
    }

    /// Taking back the agent's rename is refused when another sheet has taken the old name since.
    /// エージェントによる名前の変更の巻き戻しは、元の名前を別のシートが使っている場合は断る。
    #[test]
    fn a_revert_that_would_repeat_a_sheet_name_is_refused() {
        let (mut engine, first, second) = engine();
        engine.execute_as(Command::RenameSheet { sheet_id: first, name: "主回路".into() }, EditOrigin::Agent).unwrap();
        rename(&mut engine, second, "電源回路").unwrap();
        let err = engine.revert_range(0, 2, EditOrigin::Agent).unwrap_err();
        assert!(err.to_string().contains("同じ名前のシートがあります。"), "{err}");
        assert_eq!(names(&engine), ["主回路", "電源回路"]);
    }

    /// The automatic name of a copy skips a number that an old file uses with spaces around it.
    /// 複製の自動の名前は、古いファイルで前後に空白のある名前も使用中と数えて、空いている番号にする。
    #[test]
    fn the_automatic_name_of_a_copy_is_free_when_spaces_are_ignored() {
        let (engine, first, _) = engine();
        let mut project = engine.project().clone();
        project.sheets[0].name = " 電源回路 ".into();
        project.sheets[1].name = "電源回路 (2) ".into();
        let mut engine = Engine::new(project);
        engine.execute(Command::DuplicateSheet { sheet_id: first, name: None }).unwrap();
        assert_eq!(names(&engine)[1], "電源回路 (3)");
    }
}

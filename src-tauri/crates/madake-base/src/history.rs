//! 元に戻す履歴。新しいものから[`HISTORY_LIMIT`]件だけを持つ (規則D)。
//!
//! 深さは「これまでに積んで、まだ戻していない編集の数」で、古い段を捨てても変わらない。AIエージェントの
//! ターンは深さの区間を覚えるので、深さが止まったり減ったりすると、区間が別の編集を指す。

/// 元に戻せる編集の数。
pub const HISTORY_LIMIT: usize = 200;

use std::collections::VecDeque;

use crate::command::EditOrigin;

/// 古い段を捨てる、元に戻す側の履歴。`origin_of`は段の由来。
pub(crate) struct UndoStack<T> {
    entries: VecDeque<T>,
    /// 捨てた段の由来 (古い順)。長さが、いま持つ一番古い段の深さになる。1段1バイトなので削らない。
    dropped: Vec<EditOrigin>,
    origin_of: fn(&T) -> EditOrigin,
}

impl<T> UndoStack<T> {
    pub(crate) fn new(origin_of: fn(&T) -> EditOrigin) -> Self {
        Self { entries: VecDeque::new(), dropped: Vec::new(), origin_of }
    }

    /// 段を積み、上限を超えた分は古いものから捨てる。
    pub(crate) fn push(&mut self, entry: T) {
        self.entries.push_back(entry);
        while self.entries.len() > HISTORY_LIMIT {
            let oldest = self.entries.pop_front();
            self.dropped.extend(oldest.as_ref().map(self.origin_of));
        }
    }

    pub(crate) fn pop(&mut self) -> Option<T> {
        self.entries.pop_back()
    }

    /// 持っている段を全部捨てる (戻せなくなった履歴)。編集は図面に残っているので、上限で捨てた段と同じく
    /// 深さに数え続ける (数えないと、前のAIのターンの区間が、後から積む別の編集を指す)。
    pub(crate) fn discard_all(&mut self) {
        self.dropped.extend(self.entries.drain(..).map(|entry| (self.origin_of)(&entry)));
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// これまでに積んで、まだ戻していない段の数 (捨てた段を含む)。
    pub(crate) fn depth(&self) -> usize {
        self.dropped.len() + self.entries.len()
    }

    /// 持っている段 (古い順)。
    pub(crate) fn iter(&self) -> impl Iterator<Item = &T> {
        self.entries.iter()
    }

    /// 深さ`[start, end)`にある段のうち、持っているもの (古い順)。
    pub(crate) fn range(&self, start: usize, end: usize) -> impl DoubleEndedIterator<Item = &T> {
        let held = |depth: usize| depth.saturating_sub(self.dropped.len()).min(self.entries.len());
        let (from, to) = (held(start), held(end));
        self.entries.range(from.min(to)..to)
    }

    /// 深さ`[start, end)`に、捨ててしまった`origin`の段があるか。
    pub(crate) fn lost(&self, start: usize, end: usize, origin: EditOrigin) -> bool {
        let to = end.min(self.dropped.len());
        self.dropped[start.min(to)..to].contains(&origin)
    }
}

#[cfg(test)]
mod tests {
    use super::HISTORY_LIMIT;
    use crate::command::{Command, EditOrigin, Engine};
    use crate::model::Project;
    use crate::CoreError;

    fn engine() -> Engine {
        Engine::new(Project::new("t"))
    }

    fn rename(engine: &mut Engine, name: &str, origin: EditOrigin) {
        let sheet_id = engine.project().sheets[0].id;
        engine.execute_as(Command::RenameSheet { sheet_id, name: name.into() }, origin).unwrap();
    }

    /// シート名を`S1`から`S<count>`まで順に変える。
    fn rename_times(engine: &mut Engine, count: usize) {
        for i in 1..=count {
            rename(engine, &format!("S{i}"), EditOrigin::User);
        }
    }

    fn name(engine: &Engine) -> &str {
        &engine.project().sheets[0].name
    }

    fn undo_all(engine: &mut Engine) -> usize {
        std::iter::from_fn(|| engine.undo().unwrap()).count()
    }

    /// Only the newest 200 edits can be undone; the oldest one is dropped, and redo brings all 200 back.
    /// 元に戻せるのは新しい200回分の編集だけで、いちばん古い編集は残らない。戻した200回分はすべてやり直せる。
    #[test]
    fn only_the_newest_edits_can_be_undone() {
        assert_eq!(HISTORY_LIMIT, 200);
        let mut engine = engine();
        rename_times(&mut engine, HISTORY_LIMIT + 1);

        assert_eq!(undo_all(&mut engine), HISTORY_LIMIT);
        assert_eq!(name(&engine), "S1", "1回目の編集は戻せない");
        assert!(!engine.can_undo());
        let redone = std::iter::from_fn(|| engine.redo().unwrap()).count();
        assert_eq!(redone, HISTORY_LIMIT);
        assert_eq!(name(&engine), format!("S{}", HISTORY_LIMIT + 1));
    }

    /// Commands run as one batch count as one edit toward the limit.
    /// まとめて実行した複数のコマンドは、上限の数え方では1回の編集になる。
    #[test]
    fn a_batch_counts_as_one_edit() {
        let mut engine = engine();
        let sheet_id = engine.project().sheets[0].id;
        let batch = ["B1", "B2", "B3"].map(|n| Command::RenameSheet { sheet_id, name: n.into() });
        engine.execute_batch(batch.to_vec(), EditOrigin::User).unwrap();
        rename_times(&mut engine, HISTORY_LIMIT - 1);

        assert_eq!(undo_all(&mut engine), HISTORY_LIMIT);
        assert_eq!(name(&engine), Project::new("t").sheets[0].name);
    }

    /// The undo depth keeps growing by one per edit after old edits are dropped, so agent turns still know which edits are theirs.
    /// 古い編集を捨てたあとも、編集1回ごとに深さは1増える。AIのターンは自分の編集の範囲を指し続ける。
    #[test]
    fn the_depth_keeps_counting_past_the_limit() {
        let mut engine = engine();
        rename_times(&mut engine, HISTORY_LIMIT + 5);
        assert_eq!(engine.undo_depth(), HISTORY_LIMIT + 5);
        engine.undo().unwrap().unwrap();
        assert_eq!(engine.undo_depth(), HISTORY_LIMIT + 4);
    }

    /// An agent turn made after old edits were dropped can still be undone as one, and only that turn.
    /// 古い編集を捨てたあとのAIのターンも、そのターンの分だけをまとめて元に戻せる。
    #[test]
    fn a_later_agent_turn_can_still_be_reverted() {
        let mut engine = engine();
        rename_times(&mut engine, HISTORY_LIMIT + 5);
        let start = engine.undo_depth();
        rename(&mut engine, "agent", EditOrigin::Agent);
        let end = engine.undo_depth();

        let reverted = engine.revert_range(start, end, EditOrigin::Agent).unwrap().unwrap();

        assert_eq!(reverted.commands, 1);
        assert_eq!(name(&engine), format!("S{}", HISTORY_LIMIT + 5));
    }

    /// An agent turn whose oldest edits were already dropped is not undone in part; the drawing stays as it is.
    /// AIのターンの古い編集が捨てられていたら、残りだけを戻すことはせず、図面を変えずに断る。
    #[test]
    fn a_turn_with_dropped_edits_is_refused() {
        let mut engine = engine();
        rename(&mut engine, "agent 1", EditOrigin::Agent);
        rename(&mut engine, "agent 2", EditOrigin::Agent);
        rename_times(&mut engine, HISTORY_LIMIT - 1);
        let revision = engine.revision();

        let err = engine.revert_range(0, 2, EditOrigin::Agent).unwrap_err();

        assert!(matches!(err, CoreError::RevertConflict(_)), "{err}");
        assert_eq!(engine.revision(), revision);
        assert_eq!(name(&engine), format!("S{}", HISTORY_LIMIT - 1));
        assert_eq!(engine.undo_depth(), HISTORY_LIMIT + 1);
    }

    /// Dropped edits of the user do not stop the revert of the agent edits that are still in the history.
    /// 捨てられたのが手作業の編集だけなら、残っているAIの編集は元に戻せる。
    #[test]
    fn dropped_user_edits_do_not_block_a_revert() {
        let mut engine = engine();
        rename(&mut engine, "user", EditOrigin::User);
        let sheet_id = engine.project().sheets[0].id;
        let add = Command::AddSheet {
            id: None,
            name: "added".into(),
            size: crate::model::PaperSize::A3,
            orientation: crate::model::Orientation::Landscape,
            kind: Default::default(),
        };
        engine.execute_as(add, EditOrigin::Agent).unwrap();
        for i in 1..HISTORY_LIMIT {
            let name = format!("S{i}");
            engine.execute(Command::RenameSheet { sheet_id, name }).unwrap();
        }

        let reverted = engine.revert_range(0, 2, EditOrigin::Agent).unwrap().unwrap();

        assert_eq!(reverted.commands, 1);
        assert_eq!(engine.project().sheets.len(), 1);
    }

    /// Opening another drawing starts the history and its depth again from zero.
    /// 別の図面を開くと、履歴と深さは0から数え直す。
    #[test]
    fn a_replaced_project_starts_from_zero() {
        let mut engine = engine();
        rename_times(&mut engine, HISTORY_LIMIT + 5);
        engine.replace_project(Project::new("other"));
        assert_eq!(engine.undo_depth(), 0);
        rename_times(&mut engine, 1);
        assert_eq!(engine.undo_depth(), 1);
    }
}

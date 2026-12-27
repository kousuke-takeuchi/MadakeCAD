//! 元に戻す履歴。新しいものから[`HISTORY_LIMIT`]件だけを持つ (規則D)。
//!
//! 深さは「これまでに積んで、まだ戻していない編集の数」で、古い段を捨てても変わらない。AIエージェントの
//! ターンはrevisionの区間を覚え、その間に行って図面に残っている編集を、段の印 ([`Mark`]) から数える。

/// 元に戻せる編集の数。
pub const HISTORY_LIMIT: usize = 200;

use std::collections::{HashSet, VecDeque};

use crate::command::EditOrigin;

/// 段の印。履歴の段は、下から上へ`revision`の順に並ぶ (やり直しで戻る段は、もとの並びの上に積まれ、
/// 新しい編集はやり直しの履歴を捨てて一番上に積まれるため)。
#[derive(Debug, Clone, Copy)]
pub(crate) struct Mark {
    pub origin: EditOrigin,
    /// その編集を行ったときのrevision (元に戻してやり直しても変わらない)。
    pub revision: u64,
    /// 後の巻き戻しで取り消してあるか。
    pub reverted: bool,
}

/// 履歴に積む1段。
pub(crate) trait Step {
    fn origin(&self) -> EditOrigin;
    fn revision(&self) -> u64;
    /// この段が取り消した編集のrevision (巻き戻しの段だけが持つ)。
    fn reverts(&self) -> &[u64];
}

/// 古い段を捨てる、元に戻す側の履歴。
pub(crate) struct UndoStack<T> {
    entries: VecDeque<T>,
    /// 捨てた段の印 (古い順)。長さが、いま持つ一番古い段の深さになる。1段16バイトなので削らない。
    /// `reverted`は、捨てた巻き戻しの分だけ (持っている巻き戻しは、元に戻せばまた変わる)。
    dropped: Vec<Mark>,
}

impl<T: Step> UndoStack<T> {
    pub(crate) fn new() -> Self {
        Self { entries: VecDeque::new(), dropped: Vec::new() }
    }

    /// 段を積み、上限を超えた分は古いものから捨てる。
    pub(crate) fn push(&mut self, entry: T) {
        self.entries.push_back(entry);
        while self.entries.len() > HISTORY_LIMIT {
            self.drop_oldest();
        }
    }

    pub(crate) fn pop(&mut self) -> Option<T> {
        self.entries.pop_back()
    }

    /// 一番新しい段。
    pub(crate) fn last_mut(&mut self) -> Option<&mut T> {
        self.entries.back_mut()
    }

    /// 持っている段を全部捨てる (戻せなくなった履歴)。編集は図面に残っているので、上限で捨てた段と同じく
    /// 深さに数え続ける (数えないと、前のAIのターンの区間が、後から積む別の編集を指す)。
    pub(crate) fn discard_all(&mut self) {
        while !self.entries.is_empty() {
            self.drop_oldest();
        }
    }

    fn drop_oldest(&mut self) {
        let Some(entry) = self.entries.pop_front() else { return };
        self.dropped.push(Mark { origin: entry.origin(), revision: entry.revision(), reverted: false });
        // 捨てた巻き戻しはもう元に戻せないので、取り消した編集に印を残す (どれも先に捨ててある)
        for revision in entry.reverts() {
            if let Ok(at) = self.dropped.binary_search_by_key(revision, |mark| mark.revision) {
                self.dropped[at].reverted = true;
            }
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// これまでに積んで、まだ戻していない段の数 (捨てた段を含む)。
    pub(crate) fn depth(&self) -> usize {
        self.dropped.len() + self.entries.len()
    }

    /// 持っている段 (古い順)。
    pub(crate) fn iter(&self) -> impl DoubleEndedIterator<Item = &T> {
        self.entries.iter()
    }

    /// 深さ`[start, end)`にあり`wanted`に当たる段 (新しい順)。当たる段を1つでも捨てていれば`None`。
    pub(crate) fn matching(&self, start: usize, end: usize, wanted: impl Fn(Mark) -> bool) -> Option<Vec<&T>> {
        let undone = self.held_reverts();
        let end = end.min(self.depth());
        let start = start.min(end);
        let held = self.dropped.len();
        if self.dropped[start.min(held)..end.min(held)].iter().any(|&mark| wanted(seen(mark, &undone))) {
            return None;
        }
        let entries = self.entries.range(start.saturating_sub(held)..end.saturating_sub(held)).rev();
        Some(entries.filter(|entry| wanted(mark_of(*entry, &undone))).collect())
    }

    /// `windows`の区間 (revisionが`(start, end]`) ごとに、図面に残っている`origin`の編集を数える。
    /// 捨てた段も数え、巻き戻しで取り消した編集は数えない。
    pub(crate) fn count_live(&self, windows: &[(u64, u64)], origin: EditOrigin) -> Vec<usize> {
        let undone = self.held_reverts();
        let live = |mark: Mark| mark.origin == origin && !mark.reverted;
        let count = |&(start, end): &(u64, u64)| {
            let from = self.dropped.partition_point(|mark| mark.revision <= start);
            let dropped = self.dropped[from..].iter().take_while(|mark| mark.revision <= end);
            let from = self.entries.partition_point(|entry| entry.revision() <= start);
            let held = self.entries.range(from..).take_while(|entry| entry.revision() <= end);
            dropped.filter(|&&mark| live(seen(mark, &undone))).count()
                + held.filter(|entry| live(mark_of(*entry, &undone))).count()
        };
        windows.iter().map(count).collect()
    }

    /// 持っている巻き戻しが取り消した編集のrevision。
    fn held_reverts(&self) -> HashSet<u64> {
        self.entries.iter().flat_map(|entry| entry.reverts().iter().copied()).collect()
    }
}

fn seen(mark: Mark, undone: &HashSet<u64>) -> Mark {
    Mark { reverted: mark.reverted || undone.contains(&mark.revision), ..mark }
}

fn mark_of(entry: &impl Step, undone: &HashSet<u64>) -> Mark {
    seen(Mark { origin: entry.origin(), revision: entry.revision(), reverted: false }, undone)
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

    /// After the user took an agent turn back with undo, reverting that turn from the chat does not touch a newer agent edit.
    /// AIのターンを［元に戻す］で戻したあと、チャットからそのターンを取り消しても、後のAIの編集は変わらない。
    #[test]
    fn reverting_an_undone_turn_keeps_newer_agent_edits() {
        let mut engine = engine();
        rename(&mut engine, "old turn", EditOrigin::Agent);
        let old = (0, engine.revision());
        engine.undo().unwrap().unwrap();
        rename(&mut engine, "new turn", EditOrigin::Agent);

        assert!(engine.revert_turn(old, EditOrigin::Agent).unwrap().is_none());
        assert_eq!(name(&engine), "new turn");

        // 上限を超えて履歴から外れたあとも同じ
        rename_times(&mut engine, HISTORY_LIMIT);
        assert!(engine.revert_turn(old, EditOrigin::Agent).unwrap().is_none());
        assert_eq!(name(&engine), format!("S{HISTORY_LIMIT}"));
    }

    /// When only the end of an agent turn was undone, reverting the turn takes back what is left of it and keeps newer agent edits.
    /// AIのターンの後半だけを［元に戻す］で戻していた場合、そのターンを取り消すと残りだけが戻り、後のAIの編集は残る。
    #[test]
    fn reverting_a_partly_undone_turn_takes_back_only_what_is_left() {
        let mut engine = engine();
        let add = |name: &str| Command::AddSheet {
            id: None,
            name: name.into(),
            size: crate::model::PaperSize::A3,
            orientation: crate::model::Orientation::Landscape,
            kind: Default::default(),
        };
        engine.execute_as(add("old 1"), EditOrigin::Agent).unwrap();
        engine.execute_as(add("old 2"), EditOrigin::Agent).unwrap();
        let old = (0, engine.revision());
        engine.undo().unwrap().unwrap();
        engine.execute_as(add("new"), EditOrigin::Agent).unwrap();

        let reverted = engine.revert_turn(old, EditOrigin::Agent).unwrap().unwrap();

        assert_eq!(reverted.commands, 1);
        let names: Vec<&str> = engine.project().sheets[1..].iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["new"]);
    }

    /// An agent turn that was undone and then redone can still be reverted from the chat.
    /// ［元に戻す］のあと［やり直し］で戻したAIのターンは、チャットからも取り消せる。
    #[test]
    fn a_redone_turn_can_still_be_reverted() {
        let mut engine = engine();
        let before = name(&engine).to_string();
        rename(&mut engine, "agent", EditOrigin::Agent);
        let turn = (0, engine.revision());
        engine.undo().unwrap().unwrap();
        engine.redo().unwrap().unwrap();

        let reverted = engine.revert_turn(turn, EditOrigin::Agent).unwrap().unwrap();

        assert_eq!(reverted.commands, 1);
        assert_eq!(name(&engine), before);
    }
    /// シートを1枚足す。編集どうしが独立しているので、途中の編集だけを取り消せる。
    fn add_sheet(engine: &mut Engine, name: &str, origin: EditOrigin) {
        let add = Command::AddSheet {
            id: None,
            name: name.into(),
            size: crate::model::PaperSize::A3,
            orientation: crate::model::Orientation::Landscape,
            kind: Default::default(),
        };
        engine.execute_as(add, origin).unwrap();
    }

    /// 足したシートの名前。
    fn added(engine: &Engine) -> Vec<&str> {
        engine.project().sheets[1..].iter().map(|s| s.name.as_str()).collect()
    }

    fn live(engine: &Engine, turn: (u64, u64)) -> usize {
        engine.live_edits(&[turn], EditOrigin::Agent)[0]
    }

    /// The number of agent edits left of a turn goes down with each undo, comes back with each redo, and does not count edits by hand or later edits.
    /// AIのターンで残っている編集の数は、元に戻すと減り、やり直すと増える。手作業の編集と、後の編集は数えない。
    #[test]
    fn the_edits_left_of_a_turn_follow_undo_and_redo() {
        let mut engine = engine();
        add_sheet(&mut engine, "before", EditOrigin::Agent);
        let start = engine.revision();
        add_sheet(&mut engine, "a", EditOrigin::Agent);
        add_sheet(&mut engine, "by hand", EditOrigin::User);
        add_sheet(&mut engine, "b", EditOrigin::Agent);
        let turn = (start, engine.revision());
        add_sheet(&mut engine, "after", EditOrigin::Agent);

        let mut counts = vec![live(&engine, turn)];
        for _ in 0..4 {
            engine.undo().unwrap().unwrap();
            counts.push(live(&engine, turn));
        }
        for _ in 0..4 {
            engine.redo().unwrap().unwrap();
            counts.push(live(&engine, turn));
        }

        assert_eq!(counts, [2, 2, 1, 1, 0, 1, 1, 2, 2]);
        assert_eq!(engine.live_edits(&[(0, start), turn, (0, engine.revision())], EditOrigin::Agent), [1, 2, 4]);
    }

    /// An edit that was reverted through one turn is skipped by the revert of an overlapping turn, until the first revert is undone.
    /// 一方のターンで取り消した編集は、期間の重なるターンの取り消しでは飛ばす。最初の取り消しを元に戻すと、また対象になる。
    #[test]
    fn an_edit_is_reverted_only_once() {
        let mut engine = engine();
        for name in ["1", "2", "3"] {
            add_sheet(&mut engine, name, EditOrigin::Agent);
        }
        let (a, b) = ((0, 2), (1, 3));

        assert_eq!(engine.revert_turn(a, EditOrigin::Agent).unwrap().unwrap().commands, 2);
        assert_eq!((live(&engine, a), live(&engine, b)), (0, 1));
        engine.undo().unwrap().unwrap();
        assert_eq!((live(&engine, a), live(&engine, b)), (2, 2));
        engine.redo().unwrap().unwrap();
        assert_eq!((live(&engine, a), live(&engine, b)), (0, 1));

        assert_eq!(engine.revert_turn(b, EditOrigin::Agent).unwrap().unwrap().commands, 1);
        assert!(added(&engine).is_empty());
        assert!(engine.revert_turn(b, EditOrigin::Agent).unwrap().is_none(), "もう戻すものが無い");
    }

    /// When a later edit already brought the drawing back, reverting the turn changes nothing and the turn counts as reverted; undoing that later edit makes the turn count again.
    /// 後の編集で図面がもう元の内容になっていれば、ターンを取り消しても図面は変わらず、取り消し済みになる。その編集を元に戻すと、また対象になる。
    #[test]
    fn a_revert_without_any_change_still_settles_the_turn() {
        let mut engine = engine();
        let before = name(&engine).to_string();
        rename(&mut engine, "agent", EditOrigin::Agent);
        let turn = (0, engine.revision());
        rename(&mut engine, &before, EditOrigin::User);
        let (depth, revision) = (engine.undo_depth(), engine.revision());

        assert!(engine.revert_turn(turn, EditOrigin::Agent).unwrap().unwrap().patch.ops.is_empty());
        assert_eq!((engine.undo_depth(), engine.revision()), (depth, revision));
        assert_eq!(live(&engine, turn), 0);

        engine.undo().unwrap().unwrap();
        assert_eq!((name(&engine), live(&engine, turn)), ("agent", 1));
        engine.revert_turn(turn, EditOrigin::Agent).unwrap().unwrap();
        assert_eq!(name(&engine), before);
    }

    /// Edits dropped by the 200-edit limit still count as left in the drawing, and reverting their turn is refused.
    /// 200回の上限で履歴から外れた編集も、図面に残っている編集として数える。そのターンの取り消しは断られる。
    #[test]
    fn dropped_edits_still_count_as_left() {
        let mut engine = engine();
        add_sheet(&mut engine, "1", EditOrigin::Agent);
        add_sheet(&mut engine, "2", EditOrigin::Agent);
        let turn = (0, engine.revision());
        rename_times(&mut engine, HISTORY_LIMIT - 1);

        assert_eq!(live(&engine, turn), 2);
        let err = engine.revert_turn(turn, EditOrigin::Agent).unwrap_err();
        assert!(matches!(err, CoreError::RevertConflict(_)), "{err}");
        assert_eq!(added(&engine), ["1", "2"]);
    }

    /// A reverted turn stays reverted when its edits, and later the revert itself, are dropped by the 200-edit limit.
    /// 取り消したターンは、その編集が200回の上限で履歴から外れても、続いて取り消しの操作が外れても、取り消し済みのまま変わらない。
    #[test]
    fn a_reverted_turn_stays_reverted_past_the_limit() {
        let mut engine = engine();
        add_sheet(&mut engine, "1", EditOrigin::Agent);
        add_sheet(&mut engine, "2", EditOrigin::Agent);
        let (a, b) = ((0, 1), (0, 2));
        engine.revert_turn(a, EditOrigin::Agent).unwrap().unwrap();

        // 1件目だけが外れている間、残りの1件は取り消せる
        rename_times(&mut engine, HISTORY_LIMIT - 2);
        assert_eq!((live(&engine, a), live(&engine, b)), (0, 1));
        assert_eq!(engine.revert_turn(b, EditOrigin::Agent).unwrap().unwrap().commands, 1);

        rename_times(&mut engine, HISTORY_LIMIT + 1);
        assert_eq!((live(&engine, a), live(&engine, b)), (0, 0));
        assert!(engine.revert_turn(b, EditOrigin::Agent).unwrap().is_none());
    }

    /// Opening another drawing during a turn leaves only the edits made after it in the turn.
    /// ターンの途中で別の図面を開くと、そのターンに残るのは、開いたあとの編集だけになる。
    #[test]
    fn a_turn_keeps_only_the_edits_made_after_the_drawing_was_replaced() {
        let mut engine = engine();
        rename_times(&mut engine, 3);
        let start = engine.revision();
        add_sheet(&mut engine, "lost", EditOrigin::Agent);
        engine.replace_project(Project::new("other"));
        add_sheet(&mut engine, "new", EditOrigin::Agent);
        let turn = (start, engine.revision());

        assert_eq!(live(&engine, turn), 1);
        assert_eq!(engine.revert_turn(turn, EditOrigin::Agent).unwrap().unwrap().commands, 1);
        assert!(added(&engine).is_empty());
    }
}

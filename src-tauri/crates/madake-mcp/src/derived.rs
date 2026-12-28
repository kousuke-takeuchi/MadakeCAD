//! 図面の写しに対する重い計算と、版ごとの結果の使い回し。
//!
//! 検証・シミュレーション・ネットリスト・接続の表・帳票は、ここを通る (画面のIPC・Link API・MCP・
//! アプリ内エージェントで共通)。手順は次のとおり。
//!
//! 1. [`SharedDoc::snapshot`] で図面の写しと版番号を取り、すぐにロックを放す (中身は分け合うので複製しない)
//! 2. 写しに対してロックの外で計算し、結果にはその版番号を添える
//! 3. 結果は版番号ごとに覚え、同じ版への同じ要求には覚えた結果を返す。同時に来た要求は1回だけ計算する
//!
//! 覚えるのは結果と途中の表だけで、図面の写しは持たない。覚える版は1つで、図面が変わったら
//! ([`SharedDoc::edit`] と図面の置き換え) すぐに捨てる。
//! 版番号は編集・元に戻す・やり直し・図面の入れ替えのたびに進むので、別の版や別の図面の結果は返らない。
//! 図面の外の入力 (ユーザーシンボルの置き場と回路計算プログラム) が変わったときも捨てる。
//! 部品DBを引く部品表と、図枠を描くPDFは覚えない。
//!
//! 重い処理は [`SharedDoc::calculate`] で始める。同時に動く数に上限があり、写しは順番が来てから取るので、
//! 要求がたまっても、図面の写しとスレッドは増え続けない。

use std::any::Any;
use std::borrow::Cow;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};

use madake_core::derived::Memo;
use madake_core::model::{Project, SheetId};
use tokio::sync::Semaphore;

use crate::SharedDoc;

/// ある版の図面の写し。
#[derive(Clone)]
pub struct Snapshot {
    pub project: Arc<Project>,
    pub revision: u64,
    /// どの図面のものか ([`madake_core::Engine::drawing_revision`])。図面を置き換えると変わる。
    pub drawing: u64,
}

impl Snapshot {
    /// 帳票・書き出し・一覧が読む図面。「参照記号だけ」の形式で区別できないデバイスだけ、参照記号を
    /// `+MP1-K1`にする ([`madake_core::device_view::distinct_view`])。区別の要らない図面は写さない。
    pub fn view(&self) -> Arc<Project> {
        match madake_core::device_view::distinct_view(&self.project) {
            Cow::Borrowed(_) => Arc::clone(&self.project),
            Cow::Owned(view) => Arc::new(view),
        }
    }
}

/// 重い処理を頼んだ側。外からの要求がたまっていても画面を待たせないように、順番を分ける。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Caller {
    /// アプリの画面 (Tauri IPC)。
    Window,
    /// Link API・MCP・アプリ内エージェント。
    Api,
}

/// 同時に動かす重い処理の数の上限 ([`Caller`]ごと)。
const CALCULATIONS_AT_ONCE: usize = 4;

pub(crate) struct Gate {
    window: Arc<Semaphore>,
    api: Arc<Semaphore>,
}

impl Default for Gate {
    fn default() -> Self {
        let turns = || Arc::new(Semaphore::new(CALCULATIONS_AT_ONCE));
        Self { window: turns(), api: turns() }
    }
}

/// 覚える結果の種類と引数。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Key {
    VoltageDrops(Option<SheetId>, String),
    Verify(Option<SheetId>),
    Netlist(SheetId),
    NumberLabels(SheetId),
    /// 返すシート (None はプロジェクト全体) と条件。
    Simulation(Option<SheetId>, String),
    /// 帳票の種類と対象 (CSVだけ)。
    ReportCsv(String),
    WireList,
    /// 結果を覚えない計算 ([`SharedDoc::compute`])。
    Uncached,
    /// 試験用。
    Test(u32),
}

/// [`SharedDoc::set_derived_hook`] に知らせる場面。
#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// 結果を受け取りに行く直前 (ほかの要求が計算中なら、ここから待つ)。
    Requested,
    /// 覚えていないので、これから計算する。
    Computing,
}

type Hook = Arc<dyn Fn(Phase, &Key) + Send + Sync>;
type Value = Arc<dyn Any + Send + Sync>;
/// 1つの結果。計算中はロックを持つので、同じ結果を待つ要求はここで待つ。
type Slot = Arc<Mutex<Option<Value>>>;

/// 覚える結果の数の上限 (1つの版で条件を変えたシミュレーションを繰り返しても増え続けない)。
const MAX_SLOTS: usize = 64;

#[derive(Default)]
struct State {
    revision: u64,
    stamp: u64,
    /// この版の図面が、ユーザーシンボルの置き場を見るか (調べるまではNone)。
    reads_library: Option<bool>,
    memo: Arc<Memo>,
    /// 結果と、最後に使った順の番号。
    slots: HashMap<Key, (Slot, u64)>,
    uses: u64,
}

impl State {
    /// `key`の結果の置き場。上限まで覚えていたら、最も長く使っていないものを1つ捨てる。
    fn slot(&mut self, key: &Key) -> Slot {
        if self.slots.len() >= MAX_SLOTS && !self.slots.contains_key(key) {
            let oldest = self.slots.iter().min_by_key(|(_, (_, used))| *used).map(|(key, _)| key.clone());
            oldest.and_then(|oldest| self.slots.remove(&oldest));
        }
        self.uses += 1;
        let (slot, used) = self.slots.entry(key.clone()).or_default();
        *used = self.uses;
        Arc::clone(slot)
    }
}

/// 使わなくなった覚えを捨てる。大きい図面では100MBを超えるので、編集や要求を待たせないように別のスレッドで放す。
fn discard(old: State) {
    if old.slots.is_empty() && old.memo.is_empty() {
        return;
    }
    // スレッドを作れなければ、その場で放される
    let _ = std::thread::Builder::new().name("derived-discard".into()).spawn(move || drop(old));
}

#[derive(Default)]
pub(crate) struct DerivedCache {
    state: Mutex<State>,
    hook: Mutex<Option<Hook>>,
}

/// パニックした計算が持っていたロックも使い続ける (中の値は、計算が終わったときにだけ書く)。
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// 図面の外で結果を左右するもの (ユーザーシンボルの置き場の中身と回路計算プログラム) の目印。
/// 置き場はアプリの外からも書き換えられるので、要求のたびに中身を読んで作る。
fn stamp_of(symbols: Option<&Path>, solver: Option<&Path>) -> u64 {
    let mut hasher = DefaultHasher::new();
    let mut files: Vec<_> = symbols
        .and_then(|dir| std::fs::read_dir(dir).ok())
        .into_iter()
        .flatten()
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.extension().is_some_and(|e| e.eq_ignore_ascii_case("json")))
        .collect();
    files.sort();
    for path in files {
        path.hash(&mut hasher);
        std::fs::read(&path).ok().hash(&mut hasher);
    }
    if let Some(solver) = solver {
        solver.hash(&mut hasher);
        std::fs::metadata(solver).ok().map(|m| (m.len(), m.modified().ok())).hash(&mut hasher);
    }
    hasher.finish()
}

impl DerivedCache {
    /// 図面の外の入力の目印。ユーザーシンボルを使わない図面では、置き場を読まない。
    fn stamp(&self, snapshot: &Snapshot) -> u64 {
        let known = {
            let state = lock(&self.state);
            (state.revision == snapshot.revision).then_some(state.reads_library).flatten()
        };
        let reads = known.unwrap_or_else(|| {
            let reads = madake_core::symbol::reads_user_library(&snapshot.project);
            let mut state = lock(&self.state);
            if state.revision == snapshot.revision {
                state.reads_library = Some(reads);
            }
            reads
        });
        let symbols = if reads { madake_core::symbol_library::user_dir() } else { None };
        stamp_of(symbols.as_deref(), madake_core::ngspice::find_ngspice().as_deref())
    }

    /// `revision`の版の覚え。覚えている版より古ければNone (覚えは使わず、残しもしない)。
    /// 新しい版か、外の入力が変わっていれば、覚えを捨てて作り直す。
    fn state_for(&self, revision: u64, stamp: u64) -> Option<MutexGuard<'_, State>> {
        let mut state = lock(&self.state);
        if revision < state.revision {
            return None;
        }
        if revision > state.revision || stamp != state.stamp {
            let reads_library = (revision == state.revision).then_some(state.reads_library).flatten();
            discard(std::mem::replace(&mut *state, State { revision, stamp, reads_library, ..State::default() }));
        }
        Some(state)
    }

    /// 図面が`revision`の版になった。それより古い版の覚えを捨てる。計算中の要求は、自分の写しで続ける。
    pub(crate) fn retire(&self, revision: u64) {
        let mut state = lock(&self.state);
        if revision > state.revision {
            discard(std::mem::replace(&mut *state, State { revision, ..State::default() }));
        }
    }

    /// 計算の間に外の入力が変わった。途中の表は、どちらの内容で作ったか分からないので捨てる。
    fn forget(&self, memo: &Arc<Memo>) {
        let mut state = lock(&self.state);
        if Arc::ptr_eq(&state.memo, memo) {
            let revision = state.revision;
            let reads_library = state.reads_library;
            discard(std::mem::replace(&mut *state, State { revision, reads_library, ..State::default() }));
        }
    }

    fn call_hook(&self, phase: Phase, key: &Key) {
        let hook = lock(&self.hook).clone();
        if let Some(hook) = hook {
            hook(phase, key);
        }
    }
}

impl SharedDoc {
    /// いまの図面の写しと版番号。ロックは取る間だけ持つ。
    pub fn snapshot(&self) -> Snapshot {
        let engine = self.engine.lock().unwrap();
        Snapshot { project: engine.snapshot(), revision: engine.revision(), drawing: engine.drawing_revision() }
    }

    /// 重い処理を、非同期ランタイムも画面も止めないスレッドで行う。同時に動く数には上限があり、残りは順番を待つ。
    /// 待っている間に頼んだ側がいなくなれば、始めない。`work`は図面の写しを中で取る (順番を待つ間は持たない)。
    pub async fn calculate<T: Send + 'static>(
        &self,
        caller: Caller,
        work: impl FnOnce(SharedDoc) -> T + Send + 'static,
    ) -> Result<T, String> {
        let turns = match caller {
            Caller::Window => &self.gate.window,
            Caller::Api => &self.gate.api,
        };
        let turn = Arc::clone(turns).acquire_owned().await.map_err(|e| e.to_string())?;
        let doc = self.clone();
        crate::blocking(move || {
            let _turn = turn;
            work(doc)
        })
        .await
    }

    /// ファイルへの書き出しを1つずつにする。写しを取る前から書き終わるまで持つと、同じファイルへの書き出しが
    /// 重なっても、内容が混ざったり、古い図面の内容があとに残ったりしない。
    pub fn lock_exports(&self) -> MutexGuard<'_, ()> {
        lock(&self.exports)
    }

    /// 写しに対する計算。結果は覚えないが、途中の表 (接続の表・ネットリスト) は同じ版の間使い回す。
    pub fn compute<R>(&self, snapshot: &Snapshot, run: impl FnOnce(&Project) -> R) -> R {
        let cache = &self.derived_cache;
        let stamp = cache.stamp(snapshot);
        let memo = cache.state_for(snapshot.revision, stamp).map(|state| Arc::clone(&state.memo)).unwrap_or_default();
        cache.call_hook(Phase::Computing, &Key::Uncached);
        let view = snapshot.view();
        let result = memo.scope(&view, || run(&view));
        if cache.stamp(snapshot) != stamp {
            cache.forget(&memo);
        }
        result
    }

    /// 写しに対する計算の結果を、版番号と`key`ごとに覚えて返す。`run`の戻り値の2つ目が`false`の結果と
    /// エラーは覚えない (次の要求で計算し直す)。同じ版の同じ`key`を同時に聞かれたら、1回だけ計算する。
    pub fn derived<T: Send + Sync + 'static, E>(
        &self,
        snapshot: &Snapshot,
        key: Key,
        run: impl FnOnce(&Project) -> Result<(T, bool), E>,
    ) -> Result<Arc<T>, E> {
        let cache = &self.derived_cache;
        let stamp = cache.stamp(snapshot);
        let entry =
            cache.state_for(snapshot.revision, stamp).map(|mut state| (state.slot(&key), Arc::clone(&state.memo)));
        let Some((slot, memo)) = entry else {
            return Ok(Arc::new(run(&snapshot.view())?.0));
        };
        cache.call_hook(Phase::Requested, &key);
        let mut value = lock(&slot);
        if let Some(found) = value.as_ref().and_then(|v| Arc::clone(v).downcast::<T>().ok()) {
            return Ok(found);
        }
        cache.call_hook(Phase::Computing, &key);
        let view = snapshot.view();
        let result = memo.scope(&view, || run(&view));
        // 計算中に外の入力が変わった結果は、どちらの内容で計算したか分からないので覚えない
        let settled = cache.stamp(snapshot) == stamp;
        if !settled {
            cache.forget(&memo);
        }
        let (result, keep) = result?;
        let result = Arc::new(result);
        if keep && settled {
            *value = Some(result.clone());
        }
        Ok(result)
    }

    /// 計算の場面を知らせる関数を付ける (試験用)。
    #[doc(hidden)]
    pub fn set_derived_hook(&self, hook: impl Fn(Phase, &Key) + Send + Sync + 'static) {
        *lock(&self.derived_cache.hook) = Some(Arc::new(hook));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use madake_core::{Command, Engine};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc;
    use std::time::Duration;

    /// 相手の操作が終わらないときに試験を止めるまでの時間 (待つためのsleepではない)。
    const GIVE_UP: Duration = Duration::from_secs(10);

    fn doc() -> SharedDoc {
        SharedDoc::new(Engine::new(Project::new("a")))
    }

    fn rename(doc: &SharedDoc, name: &str) {
        let sheet_id = doc.snapshot().project.sheets[0].id;
        doc.execute_user(Command::RenameSheet { sheet_id, name: name.into() }).unwrap();
    }

    /// 最初のシート名を答える計算。`runs`で回数を数える。
    fn first_sheet(doc: &SharedDoc, key: u32, runs: &AtomicUsize) -> (u64, String) {
        let snapshot = doc.snapshot();
        let name = doc
            .derived(&snapshot, Key::Test(key), |p| {
                runs.fetch_add(1, Ordering::SeqCst);
                Ok::<_, String>((p.sheets[0].name.clone(), true))
            })
            .unwrap();
        (snapshot.revision, (*name).clone())
    }

    /// Asking twice about an unchanged drawing computes once; a different question is computed on its own.
    /// 図面が変わらなければ同じ問い合わせは1回だけ計算し、違う問い合わせは別に計算します。
    #[test]
    fn an_unchanged_drawing_is_computed_once() {
        let doc = doc();
        let runs = AtomicUsize::new(0);
        assert_eq!(first_sheet(&doc, 1, &runs), first_sheet(&doc, 1, &runs));
        assert_eq!(runs.load(Ordering::SeqCst), 1);
        first_sheet(&doc, 2, &runs);
        assert_eq!(runs.load(Ordering::SeqCst), 2);
    }

    /// Every change of revision computes again: an edit, an undo back to an equal drawing, a redo and a replaced drawing.
    /// 編集・内容が元と同じになる「元に戻す」・やり直し・図面の入れ替えのたびに、計算し直します。
    #[test]
    fn every_new_revision_is_computed_again() {
        let doc = doc();
        let runs = AtomicUsize::new(0);
        let original = first_sheet(&doc, 1, &runs).1;
        rename(&doc, "edited");
        assert_eq!(first_sheet(&doc, 1, &runs).1, "edited");
        doc.undo().unwrap();
        assert_eq!(first_sheet(&doc, 1, &runs).1, original);
        doc.redo().unwrap();
        assert_eq!(first_sheet(&doc, 1, &runs).1, "edited");
        doc.replace_document(Project::new("b"), crate::DocumentSource::New);
        assert_eq!(first_sheet(&doc, 1, &runs).1, original);
        assert_eq!(runs.load(Ordering::SeqCst), 5);
    }

    /// An edit completes while a slow calculation is still running, and the calculation answers for the revision it started with.
    /// 時間のかかる計算の途中でも編集は終わり、計算の結果は始めたときの版のものになります。
    #[test]
    fn an_edit_completes_while_a_calculation_runs() {
        let doc = doc();
        let (started_tx, started_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel::<()>();
        std::thread::scope(move |scope| {
            let release = release_tx;
            let running = doc.clone();
            let calculation = scope.spawn(move || {
                let snapshot = running.snapshot();
                let name = running
                    .derived(&snapshot, Key::Test(1), |p| {
                        started_tx.send(()).unwrap();
                        let _ = release_rx.recv();
                        Ok::<_, String>((p.sheets[0].name.clone(), true))
                    })
                    .unwrap();
                (snapshot.revision, (*name).clone())
            });
            started_rx.recv_timeout(GIVE_UP).unwrap();
            let (done_tx, done_rx) = mpsc::channel();
            let editing = doc.clone();
            scope.spawn(move || {
                rename(&editing, "during");
                done_tx.send(()).unwrap();
            });
            done_rx.recv_timeout(GIVE_UP).expect("計算中の編集が終わらない");
            release.send(()).unwrap();
            let (revision, name) = calculation.join().unwrap();
            assert_eq!((revision, name.as_str() == "during"), (0, false));
            assert_eq!(doc.snapshot().revision, 1);
        });
    }

    /// A result still being computed for an older revision is never served for the newer one.
    /// 古い版の計算がまだ終わらなくても、新しい版の要求にその結果は返りません。
    #[test]
    fn a_late_result_is_not_kept_for_the_new_revision() {
        let doc = doc();
        let runs = AtomicUsize::new(0);
        let (started_tx, started_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel::<()>();
        let old = doc.snapshot();
        std::thread::scope(|scope| {
            let release = release_tx;
            let running = doc.clone();
            let old = old.clone();
            let late = scope.spawn(move || {
                running
                    .derived(&old, Key::Test(1), |p| {
                        started_tx.send(()).unwrap();
                        let _ = release_rx.recv();
                        Ok::<_, String>((p.sheets[0].name.clone(), true))
                    })
                    .unwrap()
            });
            started_rx.recv_timeout(GIVE_UP).unwrap();
            rename(&doc, "new");
            assert_eq!(first_sheet(&doc, 1, &runs).1, "new");
            release.send(()).unwrap();
            assert_ne!(*late.join().unwrap(), "new");
        });
        assert_eq!(first_sheet(&doc, 1, &runs).1, "new");
        assert_eq!(runs.load(Ordering::SeqCst), 1);
        // 古い写しで後から聞いても、古い内容を答え、新しい版の覚えは残る
        let again = doc.derived(&old, Key::Test(1), |p| Ok::<_, String>((p.sheets[0].name.clone(), true))).unwrap();
        assert_ne!(*again, "new");
        assert_eq!(first_sheet(&doc, 1, &runs).1, "new");
        assert_eq!(runs.load(Ordering::SeqCst), 1);
    }

    /// Two callers asking at the same time for the same revision get one calculation.
    /// 同じ版を同時に2か所から聞かれても、計算は1回です。
    #[test]
    fn two_callers_at_once_compute_once() {
        let doc = doc();
        let runs = Arc::new(AtomicUsize::new(0));
        let (requested_tx, requested_rx) = mpsc::channel();
        let requested_tx = Mutex::new(requested_tx);
        doc.set_derived_hook(move |phase, _| {
            if phase == Phase::Requested {
                lock(&requested_tx).send(()).unwrap();
            }
        });
        let (release_tx, release_rx) = mpsc::channel::<()>();
        let release_rx = Arc::new(Mutex::new(release_rx));
        std::thread::scope(move |scope| {
            let release = release_tx;
            let calls: Vec<_> = (0..2)
                .map(|_| {
                    let (doc, runs, release_rx) = (doc.clone(), runs.clone(), release_rx.clone());
                    scope.spawn(move || {
                        let snapshot = doc.snapshot();
                        doc.derived(&snapshot, Key::Test(1), |_| {
                            runs.fetch_add(1, Ordering::SeqCst);
                            let _ = lock(&release_rx).recv_timeout(GIVE_UP);
                            Ok::<_, String>((7u32, true))
                        })
                        .unwrap()
                    })
                })
                .collect();
            for _ in 0..2 {
                requested_rx.recv_timeout(GIVE_UP).expect("要求が2つそろわない");
            }
            release.send(()).unwrap();
            let answers: Vec<u32> = calls.into_iter().map(|c| *c.join().unwrap()).collect();
            assert_eq!(answers, [7, 7]);
            assert_eq!(runs.load(Ordering::SeqCst), 1);
        });
    }

    /// A calculation that fails or panics is not remembered and does not break later requests or edits.
    /// 失敗やパニックで終わった計算は覚えず、その後の問い合わせや編集も普段どおり動きます。
    #[test]
    fn a_failed_or_panicked_calculation_is_retried() {
        let doc = doc();
        let snapshot = doc.snapshot();
        let failed = doc.derived::<u32, _>(&snapshot, Key::Test(1), |_| Err("失敗".to_string()));
        assert_eq!(failed.unwrap_err(), "失敗");
        let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            doc.derived::<u32, String>(&snapshot, Key::Test(1), |_| panic!("計算の不具合"))
        }));
        assert!(panicked.is_err());
        assert_eq!(*doc.derived(&snapshot, Key::Test(1), |_| Ok::<_, String>((3u32, true))).unwrap(), 3);
        rename(&doc, "still works");
    }

    /// A result marked as not worth keeping is computed again the next time.
    /// 覚えないと指定した結果は、次の問い合わせで計算し直します。
    #[test]
    fn a_result_not_worth_keeping_is_computed_again() {
        let doc = doc();
        let snapshot = doc.snapshot();
        let ask = |answer: u32| *doc.derived(&snapshot, Key::Test(1), |_| Ok::<_, String>((answer, false))).unwrap();
        assert_eq!((ask(1), ask(2)), (1, 2));
    }

    /// Finished calculations keep no picture of the drawing alive.
    /// 終わった計算は、図面の写しを残しません。
    #[test]
    fn finished_requests_hold_no_snapshot() {
        let doc = doc();
        let runs = AtomicUsize::new(0);
        first_sheet(&doc, 1, &runs);
        doc.compute(&doc.snapshot(), |p| p.sheets.len());
        assert_eq!(doc.engine.lock().unwrap().snapshot_holders(), 0);
    }

    /// 放されたことを知らせる結果。
    struct Tracked(mpsc::Sender<()>);
    impl Drop for Tracked {
        fn drop(&mut self) {
            let _ = self.0.send(());
        }
    }

    /// Remembered results are released as soon as the drawing is edited, undone, redone or replaced, without waiting for another request.
    /// 覚えた結果は、図面を編集・元に戻す・やり直し・入れ替えるとすぐに捨て、次の問い合わせを待ちません。
    #[test]
    fn results_are_released_when_the_drawing_changes() {
        let doc = doc();
        let changes: [fn(&SharedDoc); 4] = [
            |doc| rename(doc, "edited"),
            |doc| drop(doc.undo().unwrap()),
            |doc| drop(doc.redo().unwrap()),
            |doc| drop(doc.replace_document(Project::new("b"), crate::DocumentSource::New)),
        ];
        for change in changes {
            let (dropped_tx, dropped_rx) = mpsc::channel();
            let dropped_tx = Mutex::new(dropped_tx);
            doc.derived(&doc.snapshot(), Key::Test(1), |_| Ok::<_, String>((Tracked(lock(&dropped_tx).clone()), true)))
                .unwrap();
            assert!(dropped_rx.try_recv().is_err(), "変わるまでは覚えている");
            change(&doc);
            dropped_rx.recv_timeout(GIVE_UP).expect("図面が変わっても結果が残っている");
        }
    }

    /// When many different questions are asked about one drawing, the ones used most recently stay remembered.
    /// 1つの図面に多くの違う問い合わせをしても、最近使った結果は覚えたままにします。
    #[test]
    fn the_least_recently_used_result_is_dropped_first() {
        let doc = doc();
        let often = AtomicUsize::new(0);
        let other = AtomicUsize::new(0);
        for key in 1..=2 * MAX_SLOTS as u32 {
            first_sheet(&doc, 0, &often);
            first_sheet(&doc, key, &other);
        }
        assert_eq!(often.load(Ordering::SeqCst), 1);
        assert_eq!(lock(&doc.derived_cache.state).slots.len(), MAX_SLOTS);
    }

    /// When the first of two callers panics in the middle of the calculation, the waiting one calculates by itself and gets its answer.
    /// 2か所から同時に聞かれ、先の計算がパニックで終わっても、待っていた側は自分で計算して答えを受け取ります。
    #[test]
    fn a_waiting_caller_takes_over_after_a_panic() {
        let doc = doc();
        let (requested_tx, requested_rx) = mpsc::channel();
        let requested_tx = Mutex::new(requested_tx);
        doc.set_derived_hook(move |phase, _| {
            if phase == Phase::Requested {
                lock(&requested_tx).send(()).unwrap();
            }
        });
        let (started_tx, started_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel::<()>();
        std::thread::scope(|scope| {
            let first = {
                let doc = doc.clone();
                scope.spawn(move || {
                    doc.derived::<u32, String>(&doc.snapshot(), Key::Test(1), |_| {
                        started_tx.send(()).unwrap();
                        let _ = release_rx.recv();
                        panic!("計算の不具合")
                    })
                })
            };
            started_rx.recv_timeout(GIVE_UP).unwrap();
            requested_rx.recv_timeout(GIVE_UP).unwrap();
            let waiting = {
                let doc = doc.clone();
                scope.spawn(move || *doc.derived(&doc.snapshot(), Key::Test(1), |_| Ok::<_, String>((5u32, true))).unwrap())
            };
            requested_rx.recv_timeout(GIVE_UP).unwrap();
            release_tx.send(()).unwrap();
            assert!(first.join().is_err());
            assert_eq!(waiting.join().unwrap(), 5);
        });
    }

    /// Only a few heavy requests run at the same time, one whose caller has gone away never starts, and the window keeps its own turns.
    /// 重い要求が同時に動く数には上限があり、頼んだ側がいなくなった要求は始めません。画面からの要求は別に数えます。
    #[tokio::test]
    async fn heavy_requests_take_turns() {
        let doc = doc();
        let (started_tx, mut started) = tokio::sync::mpsc::unbounded_channel();
        let releases: Vec<_> = (0..CALCULATIONS_AT_ONCE)
            .map(|_| {
                let (release_tx, release_rx) = mpsc::channel::<()>();
                let (doc, started_tx) = (doc.clone(), started_tx.clone());
                let task = tokio::spawn(async move {
                    doc.calculate(Caller::Api, move |_| {
                        started_tx.send(()).unwrap();
                        let _ = release_rx.recv();
                    })
                    .await
                    .unwrap();
                });
                (release_tx, task)
            })
            .collect();
        for _ in 0..CALCULATIONS_AT_ONCE {
            tokio::time::timeout(GIVE_UP, started.recv()).await.unwrap();
        }
        let ran = Arc::new(AtomicUsize::new(0));
        {
            let ran = ran.clone();
            let mut waiting = Box::pin(doc.calculate(Caller::Api, move |_| ran.fetch_add(1, Ordering::SeqCst)));
            // 順番待ちに入れてから、頼んだ側がいなくなったことにする
            assert!(std::future::poll_fn(|cx| std::task::Poll::Ready(std::future::Future::poll(waiting.as_mut(), cx).is_pending())).await);
        }
        assert_eq!(doc.calculate(Caller::Window, |_| 7).await, Ok(7));
        for (release, task) in releases {
            release.send(()).unwrap();
            task.await.unwrap();
        }
        assert_eq!(doc.calculate(Caller::Api, |_| 8).await, Ok(8));
        assert_eq!(ran.load(Ordering::SeqCst), 0);
    }

    /// While the drawing is edited, undone, redone and replaced from several places, every answer matches a fresh calculation of the revision it was stamped with, and clients hear about the changes in order.
    /// 複数の場所から編集・元に戻す・やり直し・入れ替えをしている間も、どの答えも、付いている版の図面を計算し直した結果と一致し、変更の知らせは順番どおりに届きます。
    #[test]
    fn answers_under_concurrent_edits_match_a_fresh_calculation() {
        const ROUNDS: usize = 60;
        let doc = doc();
        let mut patches = doc.patches.subscribe();
        let fresh = |project: &Project| {
            let sheet = &project.sheets[0];
            (
                format!("{:?}", madake_core::verify::verify_project_report(project)),
                format!("{:?}", madake_core::device_function::named_netlist(project, sheet)),
                madake_core::reports::csv_file_bytes(&madake_core::reports::wire_list_csv(project)),
            )
        };
        let part = |n: usize| -> madake_core::Entity {
            serde_json::from_value(serde_json::json!({
                "kind": "symbol", "id": uuid::Uuid::new_v4(), "symbol_id": "resistor", "value": "",
                "at": { "x": 20.0 + 5.0 * n as f64, "y": 50.0 }, "rotation": 0, "mirror": false, "reference": format!("R{n}"),
            }))
            .unwrap()
        };
        std::thread::scope(|scope| {
            for writer in 0..2 {
                let doc = &doc;
                scope.spawn(move || {
                    for n in 0..ROUNDS {
                        let sheet_id = doc.snapshot().project.sheets[0].id;
                        // 直前に図面が入れ替わっていれば、シートが無くて断られる
                        let _ = doc.execute_user(Command::AddEntity { sheet_id, entity: part(n) });
                        match (n + writer) % 6 {
                            0 => drop(doc.undo().unwrap()),
                            1 => drop(doc.redo().unwrap()),
                            2 => drop(doc.replace_document(Project::new("別の図面"), crate::DocumentSource::New)),
                            _ => {}
                        }
                    }
                });
            }
            for _ in 0..3 {
                let doc = &doc;
                scope.spawn(move || {
                    for _ in 0..ROUNDS {
                        let snapshot = doc.snapshot();
                        let (verify, nets, csv) = fresh(&snapshot.project);
                        assert_eq!(format!("{:?}", doc.verify_report_of(&snapshot, None).unwrap()), verify);
                        assert_eq!(format!("{:?}", doc.netlist_of(&snapshot, None).unwrap()), nets);
                        let list = doc.compute(&snapshot, madake_core::reports::wire_list_csv);
                        assert_eq!(madake_core::reports::csv_file_bytes(&list), csv);
                        let (revision, report) = doc.verify_report(None).unwrap();
                        if revision == snapshot.revision {
                            assert_eq!(format!("{report:?}"), verify);
                        }
                    }
                });
            }
        });
        let mut last = 0;
        loop {
            match patches.try_recv() {
                Ok(patch) => {
                    assert!(patch.revision > last || patch.ops.is_empty(), "{} の後に {}", last, patch.revision);
                    last = patch.revision;
                }
                Err(tokio::sync::broadcast::error::TryRecvError::Lagged(_)) => {}
                Err(_) => break,
            }
        }
        assert_eq!(last, doc.snapshot().revision);
        assert_eq!(doc.engine.lock().unwrap().snapshot_holders(), 0);
    }

    /// Exports take turns from reading the drawing until the file is written, so two exports to one file never mix and the newer drawing stays.
    /// 書き出しは、図面を読んでからファイルに書き終わるまで1つずつ行うので、同じファイルへ重ねて書き出しても内容は混ざらず、新しい図面の内容が残ります。
    #[tokio::test]
    async fn exports_are_written_one_at_a_time() {
        use tower::ServiceExt;
        let file = std::env::temp_dir().join(format!("madake-order-{}", uuid::Uuid::new_v4()));
        let parts = crate::open_parts(&file.with_extension("sqlite")).unwrap();
        for (kind, extra) in [
            ("svg", serde_json::json!({})),
            ("pdf", serde_json::json!({})),
            ("dxf", serde_json::json!({})),
            ("kicad", serde_json::json!({})),
            ("pdf-book", serde_json::json!({ "include_reports": [] })),
            ("report", serde_json::json!({ "kind": "xref", "format": "csv" })),
            ("bom", serde_json::json!({})),
            ("wire-list", serde_json::json!({})),
        ] {
            let doc = doc();
            let router = crate::link_api::router(doc.clone(), crate::agent::manager(&doc, 9310), parts.clone());
            let held = Arc::new(AtomicUsize::new(0));
            let (exports, seen) = (Arc::clone(&doc.exports), Arc::clone(&held));
            doc.set_derived_hook(move |phase, _| {
                if phase == Phase::Computing && exports.try_lock().is_err() {
                    seen.fetch_add(1, Ordering::SeqCst);
                }
            });
            let mut body = extra;
            body["path"] = serde_json::json!(file);
            let request = axum::http::Request::post(format!("/api/v1/export/{kind}"))
                .header("content-type", "application/json")
                .body(axum::body::Body::from(body.to_string()))
                .unwrap();
            assert_eq!(router.oneshot(request).await.unwrap().status(), 200, "{kind}");
            assert_eq!(held.load(Ordering::SeqCst), 1, "{kind}");
        }
        std::fs::remove_file(&file).ok();
        std::fs::remove_file(file.with_extension("sqlite")).ok();
    }

    /// Editing a user symbol file, adding one or removing one changes what results depend on.
    /// ユーザーシンボルのファイルを書き換える・足す・消すと、結果の前提が変わったと分かります。
    #[test]
    fn the_user_symbol_folder_is_part_of_the_key() {
        let dir = std::env::temp_dir().join(format!("madake_stamp_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let stamp = || stamp_of(Some(&dir), None);
        let empty = stamp();
        std::fs::write(dir.join("a.json"), "{\"x\":1}").unwrap();
        let added = stamp();
        std::fs::write(dir.join("a.json"), "{\"x\":2}").unwrap();
        let changed = stamp();
        std::fs::write(dir.join("note.txt"), "not a symbol").unwrap();
        assert_eq!(stamp(), changed, "記号でないファイルは関係しない");
        std::fs::remove_file(dir.join("a.json")).unwrap();
        assert_eq!(stamp(), empty);
        assert!(empty != added && added != changed);
        assert_ne!(stamp_of(Some(&dir), Some(&dir.join("note.txt"))), empty, "回路計算プログラムも前提");
        std::fs::remove_dir_all(&dir).ok();
    }
}

//! 図面の写しに対する重い計算と、版ごとの結果の使い回し。
//!
//! 検証・シミュレーション・ネットリスト・接続の表・帳票は、ここを通る (画面のIPC・Link API・MCP・
//! アプリ内エージェントで共通)。手順は次のとおり。
//!
//! 1. [`SharedDoc::snapshot`] で図面の写しと版番号を取り、すぐにロックを放す (中身は分け合うので複製しない)
//! 2. 写しに対してロックの外で計算し、結果にはその版番号を添える
//! 3. 結果は版番号ごとに覚え、同じ版への同じ要求には覚えた結果を返す。同時に来た要求は1回だけ計算する
//!
//! 覚えるのは結果と途中の表だけで、図面の写しは持たない。覚える版は1つで、新しい版の要求が来たら捨てる。
//! 版番号は編集・元に戻す・やり直し・図面の入れ替えのたびに進むので、別の版や別の図面の結果は返らない。
//! 図面の外の入力 (ユーザーシンボルの置き場と回路計算プログラム) が変わったときも捨てる。
//! 部品DBを引く部品表と、図枠を描くPDFは覚えない。

use std::any::Any;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};

use madake_core::derived::Memo;
use madake_core::model::{Project, SheetId};

use crate::SharedDoc;

/// ある版の図面の写し。
#[derive(Clone)]
pub struct Snapshot {
    pub project: Arc<Project>,
    pub revision: u64,
}

/// 覚える結果の種類と引数。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Key {
    Verify(Option<SheetId>),
    Netlist(SheetId),
    NumberLabels(SheetId),
    Simulation(SheetId, String),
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
    memo: Arc<Memo>,
    slots: HashMap<Key, Slot>,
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

fn external_stamp() -> u64 {
    stamp_of(
        madake_core::symbol_library::user_dir().as_deref(),
        madake_core::ngspice::find_ngspice().as_deref(),
    )
}

impl DerivedCache {
    /// `revision`の版の覚え。覚えている版より古ければNone (覚えは使わず、残しもしない)。
    /// 新しい版か、外の入力が変わっていれば、覚えを捨てて作り直す。
    fn state_for(&self, revision: u64, stamp: u64) -> Option<MutexGuard<'_, State>> {
        let mut state = lock(&self.state);
        if revision < state.revision {
            return None;
        }
        if revision > state.revision || stamp != state.stamp {
            *state = State { revision, stamp, ..State::default() };
        }
        Some(state)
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
        Snapshot { project: engine.snapshot(), revision: engine.revision() }
    }

    /// 写しに対する計算。結果は覚えないが、途中の表 (接続の表・ネットリスト) は同じ版の間使い回す。
    pub fn compute<R>(&self, snapshot: &Snapshot, run: impl FnOnce(&Project) -> R) -> R {
        let memo = self
            .derived_cache
            .state_for(snapshot.revision, external_stamp())
            .map(|state| Arc::clone(&state.memo))
            .unwrap_or_default();
        self.derived_cache.call_hook(Phase::Computing, &Key::Uncached);
        memo.scope(&snapshot.project, || run(&snapshot.project))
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
        let stamp = external_stamp();
        let entry = cache.state_for(snapshot.revision, stamp).map(|mut state| {
            if state.slots.len() >= MAX_SLOTS && !state.slots.contains_key(&key) {
                state.slots.clear();
            }
            (Arc::clone(state.slots.entry(key.clone()).or_default()), Arc::clone(&state.memo))
        });
        let Some((slot, memo)) = entry else {
            return Ok(Arc::new(run(&snapshot.project)?.0));
        };
        cache.call_hook(Phase::Requested, &key);
        let mut value = lock(&slot);
        if let Some(found) = value.as_ref().and_then(|v| Arc::clone(v).downcast::<T>().ok()) {
            return Ok(found);
        }
        cache.call_hook(Phase::Computing, &key);
        let (result, keep) = memo.scope(&snapshot.project, || run(&snapshot.project))?;
        let result = Arc::new(result);
        // 計算中に外の入力が変わった結果は、どちらの内容で計算したか分からないので覚えない
        if keep && external_stamp() == stamp {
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

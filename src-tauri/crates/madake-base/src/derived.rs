//! 1つの図面の写しに対する、途中の表の使い回し。
//!
//! 接続の表とプロジェクトのネットリストは、検証・帳票・端子台のどれもが使う。[`Memo::scope`] の中で
//! **同じ図面の値** (同じ`&Project`) から作るときだけ、最初に作った表を返す。どの版の図面に [`Memo`] を
//! 対応させるかは呼び出し側が決める (madake-mcpの`derived`が版番号と外部の入力で管理する)。
//! 範囲の外、または別の図面 (絞り込んだ写しなど) に対しては、毎回作る。

use std::cell::RefCell;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use crate::connection::ConnectionTable;
use crate::model::Project;
use crate::netlist::SheetNetlist;
use crate::number_query::NumberNets;
use crate::xref::ProjectNetlist;

/// 1つの版の図面から作った途中の表。
#[derive(Default)]
pub struct Memo {
    table: OnceLock<ConnectionTable>,
    netlist: OnceLock<ProjectNetlist>,
    /// シートをまたいで表示する線番を調べた控え。
    lent: Mutex<crate::number_table::Lent>,
    /// 採番のネット (複製シートを除く全シート)。
    sheet_netlists: OnceLock<Arc<Vec<SheetNetlist>>>,
    number_nets: OnceLock<Arc<NumberNets>>,
    /// 接続の表から描く線番。
    drawn_numbers: OnceLock<Arc<crate::connection_number::Drawn>>,
    /// 端子で番号を変える書式の、側ごとの線番 (複製シートを除く全シート)。
    side_numbers: OnceLock<Arc<crate::number_table::SideNumbers>>,
}

impl Memo {
    /// まだ何も作っていないか。
    pub fn is_empty(&self) -> bool {
        self.table.get().is_none()
            && self.netlist.get().is_none()
            && self.sheet_netlists.get().is_none()
            && self.number_nets.get().is_none()
            && self.drawn_numbers.get().is_none()
            && self.side_numbers.get().is_none()
    }

    /// `project`から作る表を、この中に覚えて使い回しながら`run`を実行する (このスレッドの中だけ)。
    pub fn scope<R>(self: &Arc<Self>, project: &Project, run: impl FnOnce() -> R) -> R {
        /// 範囲を抜けたら (パニックでも) 外側の範囲へ戻す。
        struct Restore(Option<Scoped>);
        impl Drop for Restore {
            fn drop(&mut self) {
                let outer = self.0.take();
                SCOPE.with(|scope| *scope.borrow_mut() = outer);
            }
        }
        let inner = Scoped { project: std::ptr::from_ref(project), memo: Arc::clone(self) };
        let _restore = Restore(SCOPE.with(|scope| scope.borrow_mut().replace(inner)));
        run()
    }
}

/// いまのスレッドで使い回している表と、その元の図面。
struct Scoped {
    /// [`Memo::scope`]が`project`を借りている間だけ有効。比べるだけで、たどらない。
    project: *const Project,
    memo: Arc<Memo>,
}

thread_local! {
    static SCOPE: RefCell<Option<Scoped>> = const { RefCell::new(None) };
}

/// `project`が範囲の図面なら、その[`Memo`]。
fn memo_of(project: &Project) -> Option<Arc<Memo>> {
    SCOPE.with(|scope| {
        scope.borrow().as_ref().filter(|s| std::ptr::eq(s.project, project)).map(|s| Arc::clone(&s.memo))
    })
}

/// `project`から作る表を使い回しながら`run`を実行する。[`Memo::scope`]の中なら、その表を使う。
/// 全シートの出力のように、同じ表を何度も使う処理を包む。
pub fn shared<R>(project: &Project, run: impl FnOnce() -> R) -> R {
    match memo_of(project) {
        Some(_) => run(),
        None => Arc::new(Memo::default()).scope(project, run),
    }
}

pub(crate) fn connection_table(project: &Project, build: impl FnOnce() -> ConnectionTable) -> ConnectionTable {
    match memo_of(project) {
        Some(memo) => memo.table.get_or_init(build).clone(),
        None => build(),
    }
}

pub(crate) fn project_netlist(project: &Project, build: impl FnOnce() -> ProjectNetlist) -> ProjectNetlist {
    match memo_of(project) {
        Some(memo) => memo.netlist.get_or_init(build).clone(),
        None => build(),
    }
}

/// 複製シートを除く全シートの、端子の渡りを含むネットリスト (シートの順)。
pub(crate) fn sheet_netlists(project: &Project, build: impl FnOnce() -> Vec<SheetNetlist>) -> Arc<Vec<SheetNetlist>> {
    match memo_of(project) {
        Some(memo) => Arc::clone(memo.sheet_netlists.get_or_init(|| Arc::new(build()))),
        None => Arc::new(build()),
    }
}

/// 図面全体の、ネットごとの線番の状況。
pub(crate) fn number_nets(project: &Project, build: impl FnOnce() -> NumberNets) -> Arc<NumberNets> {
    match memo_of(project) {
        Some(memo) => Arc::clone(memo.number_nets.get_or_init(|| Arc::new(build()))),
        None => Arc::new(build()),
    }
}

/// 接続の表から描く線番。
pub(crate) fn drawn_numbers(
    project: &Project,
    build: impl FnOnce() -> crate::connection_number::Drawn,
) -> Arc<crate::connection_number::Drawn> {
    match memo_of(project) {
        Some(memo) => Arc::clone(memo.drawn_numbers.get_or_init(|| Arc::new(build()))),
        None => Arc::new(build()),
    }
}

/// 端子で番号を変える書式の、側ごとの線番。複製シート `variant` の分は覚えない。
pub(crate) fn side_numbers(
    project: &Project,
    variant: Option<crate::model::SheetId>,
    build: impl FnOnce() -> crate::number_table::SideNumbers,
) -> Arc<crate::number_table::SideNumbers> {
    match memo_of(project).filter(|_| variant.is_none()) {
        Some(memo) => Arc::clone(memo.side_numbers.get_or_init(|| Arc::new(build()))),
        None => Arc::new(build()),
    }
}

/// 線番を借りる相手の控えを使って`run`を実行する。範囲の図面なら控えを次へ残す。
pub(crate) fn with_lent<R>(project: &Project, run: impl FnOnce(&mut crate::number_table::Lent) -> R) -> R {
    let Some(memo) = memo_of(project) else { return run(&mut Default::default()) };
    let mut known = memo.lent.lock().unwrap_or_else(PoisonError::into_inner).clone();
    let out = run(&mut known);
    *memo.lent.lock().unwrap_or_else(PoisonError::into_inner) = known;
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn count_builds(memo: &Arc<Memo>, project: &Project, asked_for: &Project) -> usize {
        let builds = AtomicUsize::new(0);
        memo.scope(project, || {
            for _ in 0..2 {
                connection_table(asked_for, || {
                    builds.fetch_add(1, Ordering::SeqCst);
                    ConnectionTable::default()
                });
                project_netlist(asked_for, || {
                    builds.fetch_add(1, Ordering::SeqCst);
                    ProjectNetlist { nets: Vec::new() }
                });
            }
        });
        builds.load(Ordering::SeqCst)
    }

    /// Inside the scope of a drawing, its connection table and project netlist are each made once and then reused.
    /// 図面の範囲の中では、接続の表とプロジェクトのネットリストは1回だけ作られ、あとは使い回される。
    #[test]
    fn tables_are_built_once_for_the_scoped_drawing() {
        let project = Project::new("a");
        let memo = Arc::new(Memo::default());
        assert_eq!(count_builds(&memo, &project, &project), 2);
        assert_eq!(count_builds(&memo, &project, &project), 0, "次の範囲でも同じ覚え書きなら作り直さない");
    }

    /// A different drawing asked for inside the scope is computed afresh and never gets the remembered tables.
    /// 範囲の中でも、別の図面の表は毎回作り直し、覚えた表を返さない。
    #[test]
    fn another_drawing_never_gets_the_remembered_tables() {
        let project = Project::new("a");
        let other = project.clone();
        let memo = Arc::new(Memo::default());
        count_builds(&memo, &project, &project);
        assert_eq!(count_builds(&memo, &project, &other), 4);
    }

    /// The nets behind the wire number panel and dialog are worked out once per drawing version, however often they ask.
    /// 線番のプロパティと採番の画面が使うネットは、何度問い合わせても、1つの版の図面で1回だけ調べる。
    #[test]
    fn the_nets_of_the_wire_number_screens_are_built_once() {
        let project = Project::new("a");
        let memo = Arc::new(Memo::default());
        let builds = AtomicUsize::new(0);
        for _ in 0..3 {
            memo.scope(&project, || {
                sheet_netlists(&project, || {
                    builds.fetch_add(1, Ordering::SeqCst);
                    vec![SheetNetlist::default()]
                });
                crate::number_query::number_counts(&project, None, &[]);
            });
        }
        assert_eq!(builds.load(Ordering::SeqCst), 1);
        assert!(memo.number_nets.get().is_some() && !memo.is_empty());
    }

    /// Outside any scope, and after a scope that ended in a panic, every request builds its own table.
    /// 範囲の外や、パニックで終わった範囲の後では、毎回その場で表を作る。
    #[test]
    fn nothing_is_remembered_outside_a_scope() {
        let project = Project::new("a");
        let memo = Arc::new(Memo::default());
        let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            memo.scope(&project, || panic!("計算の失敗"))
        }));
        assert!(panicked.is_err());
        let builds = AtomicUsize::new(0);
        for _ in 0..2 {
            connection_table(&project, || {
                builds.fetch_add(1, Ordering::SeqCst);
                ConnectionTable::default()
            });
        }
        assert_eq!(builds.load(Ordering::SeqCst), 2);
    }

    fn shown(t: &ConnectionTable) -> String {
        format!("{:?} {:?} {:?} {:?}", t.ends, t.connections, t.open, t.sheets)
    }

    /// The connection table and the netlist of the whole drawing are the same with and without the scope.
    /// 接続の表と図面全体のネットリストは、範囲の中でも外でも同じ内容になる。
    #[test]
    fn scoped_results_match_unscoped_ones() {
        let mut project = Project::new("a");
        let sheet = &mut project.sheets[0];
        let wire = crate::model::Entity::Wire(serde_json::from_value(serde_json::json!({
            "id": uuid::Uuid::new_v4(), "points": [{"x": 10.0, "y": 10.0}, {"x": 20.0, "y": 10.0}], "color": "black", "sq": 0.75
        })).unwrap());
        sheet.entities.insert(wire.id(), wire);
        let memo = Arc::new(Memo::default());
        let plain = (
            shown(&crate::connection::connection_table(&project)),
            format!("{:?}", crate::netlist::extract_netlist_project(&project)),
        );
        for _ in 0..2 {
            let scoped = memo.scope(&project, || {
                (
                    shown(&crate::connection::connection_table(&project)),
                    format!("{:?}", crate::netlist::extract_netlist_project(&project)),
                )
            });
            assert_eq!(scoped, plain);
        }
    }
}

//! プロジェクト全体のコピーの費用の計測。`Engine::apply_all` は、よく使うコマンドでは写しを取らず
//! 逆コマンドで戻すが、ほかのコマンドでは毎回写しを取る
//! (再設計spec `docs/superpowers/specs/2026-12-25-engine-build-design.md` の判断1の材料)。
//!
//! 通常の検査では実行しない (`#[ignore]`)。計測するとき:
//!
//! ```bash
//! cd src-tauri && cargo test --release -p madake-base --test engine_copy_cost -- --ignored --nocapture
//! ```
//!
//! 図面は合成する (同梱のサンプルは最大でも約20 KBで、費用が見えない)。1シートあたり
//! 抵抗100個・配線200本・注記50個の350要素で、シート数を変えて規模を作る。

use std::time::{Duration, Instant};

use madake_base::{Command, EditOrigin, Engine, Entity, Project, SheetId};
use serde_json::json;
use uuid::Uuid;

const PER_SHEET: usize = 350;

/// 構造体の欄が増えても壊れないよう、要素はJSONから作る (省略した欄は既定値)。
fn entity(value: serde_json::Value) -> Entity {
    serde_json::from_value(value).expect("entity json")
}

/// 参照記号は図面全体で重ならないよう、シートごとに番号をずらす。
fn sheet_entities(sheet: usize) -> Vec<Entity> {
    let mut out = Vec::with_capacity(PER_SHEET);
    for i in 0..100 {
        let x = 20.0 + (i % 20) as f64 * 17.5;
        let y = 20.0 + (i / 20) as f64 * 40.0;
        out.push(entity(json!({
            "kind": "symbol", "id": Uuid::new_v4(), "symbol_id": "resistor",
            "at": {"x": x, "y": y}, "rotation": 0, "mirror": false,
            "reference": format!("R{}", sheet * 100 + i + 1), "value": "10k",
        })));
        for k in 0..2 {
            let yy = y + 10.0 + k as f64 * 5.0;
            out.push(entity(json!({
                "kind": "wire", "id": Uuid::new_v4(), "color": "red", "sq": 0.75,
                "points": [{"x": x, "y": yy}, {"x": x + 10.0, "y": yy}, {"x": x + 10.0, "y": yy + 2.5}],
            })));
        }
        if i % 2 == 0 {
            out.push(entity(json!({
                "kind": "text", "id": Uuid::new_v4(), "at": {"x": x, "y": y - 5.0},
                "text": format!("注記 {i}"), "height": 2.5, "rotation": 0,
            })));
        }
    }
    out
}

/// `sheets` 枚のシートを持つプロジェクトと、動かす対象 (先頭シートの最初の要素)。
fn build(sheets: usize) -> (Engine, SheetId, Uuid) {
    let mut project = Project::new("計測");
    let template = project.sheets[0].clone();
    while project.sheets.len() < sheets {
        let mut sheet = template.clone();
        sheet.id = Uuid::new_v4();
        sheet.name = format!("シート{}", project.sheets.len() + 1);
        project.sheets.push(sheet);
    }
    let mut engine = Engine::new(project);
    let ids: Vec<SheetId> = engine.project().sheets.iter().map(|s| s.id).collect();
    let mut first = None;
    for (n, sheet_id) in ids.iter().enumerate() {
        let commands: Vec<Command> = sheet_entities(n)
            .into_iter()
            .map(|entity| {
                first.get_or_insert(entity.id());
                Command::AddEntity { sheet_id: *sheet_id, entity }
            })
            .collect();
        engine.execute_batch(commands, EditOrigin::User).expect("fill sheet");
    }
    (engine, ids[0], first.expect("one entity"))
}

/// `runs` 回の中央値。
fn median(runs: usize, mut f: impl FnMut() -> Duration) -> Duration {
    let mut times: Vec<Duration> = (0..runs).map(|_| f()).collect();
    times.sort();
    times[times.len() / 2]
}

fn timed<T>(f: impl FnOnce() -> T) -> Duration {
    let start = Instant::now();
    let value = f();
    let elapsed = start.elapsed();
    drop(value);
    elapsed
}

fn us(d: Duration) -> f64 {
    d.as_secs_f64() * 1e6
}

/// Measurement only: how long one edit takes with and without the whole-project copy, for small to very large projects.
/// 計測用: 図面全体のコピーを伴う編集と伴わない編集の所要時間を、小さい図面から非常に大きい図面まで測る。
#[test]
#[ignore = "計測用。--ignored --nocapture で実行する"]
fn measure_the_cost_of_the_whole_project_copy() {
    println!(
        "| シート | 要素 | 配線 | JSON MB | clone µs | drop µs | execute(1件) µs | execute_batch(1件) µs | batch(10件) µs | undo µs | redo µs | コピー(clone+drop)÷batch(1件) |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|");
    for sheets in [1usize, 10, 50, 200] {
        let (mut engine, sheet_id, id) = build(sheets);
        let entities: usize = engine.project().sheets.iter().map(|s| s.entities.len()).sum();
        let wires: usize = engine.project().sheets.iter().flat_map(|s| s.entities.values()).filter(|e| matches!(e, Entity::Wire(_))).count();
        let json_mb = serde_json::to_vec(engine.project()).unwrap().len() as f64 / 1e6;
        let mv = |dx: f64| Command::MoveEntities { sheet_id, ids: vec![id], dx, dy: 0.0 };
        let runs = 31;

        let clone = median(runs, || timed(|| engine.project().clone()));
        // 写しは編集のあとに放すので、放す時間もコピーの費用に含まれる
        let release = median(runs, || {
            let copy = engine.project().clone();
            timed(|| drop(copy))
        });
        let single = median(runs, || timed(|| engine.execute(mv(2.5)).unwrap()));
        let batch1 = median(runs, || {
            timed(|| engine.execute_batch(vec![mv(2.5)], EditOrigin::User).unwrap())
        });
        let batch10 = median(runs, || {
            timed(|| {
                engine
                    .execute_batch((0..10).map(|_| mv(2.5)).collect(), EditOrigin::User)
                    .unwrap()
            })
        });
        // undo / redo は1件の移動を対象にする (どちらも apply_all を通る)
        engine.execute(mv(2.5)).unwrap();
        let mut undo_times = Vec::new();
        let mut redo_times = Vec::new();
        for _ in 0..runs {
            undo_times.push(timed(|| engine.undo().unwrap()));
            redo_times.push(timed(|| engine.redo().unwrap()));
        }
        undo_times.sort();
        redo_times.sort();
        let undo = undo_times[runs / 2];
        let redo = redo_times[runs / 2];

        println!(
            "| {sheets} | {entities} | {wires} | {json_mb:.2} | {:.0} | {:.0} | {:.1} | {:.0} | {:.0} | {:.0} | {:.0} | {:.0}% |",
            us(clone),
            us(release),
            us(single),
            us(batch1),
            us(batch10),
            us(undo),
            us(redo),
            100.0 * (us(clone) + us(release)) / us(batch1).max(1e-9),
        );
    }
}

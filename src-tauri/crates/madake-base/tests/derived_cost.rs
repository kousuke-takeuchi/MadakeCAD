//! 編集のたびに作り直される途中の値の費用の計測 (仕様 `docs/superpowers/specs/2026-12-25-engine-build-design.md`
//! の段階9「シートごとのDerived」を作るかの材料)。
//!
//! 通常の検査では実行しない (`#[ignore]`)。計測するとき:
//!
//! ```bash
//! cd src-tauri && cargo test --release -p madake-base --test derived_cost -- --ignored --nocapture
//! ```
//!
//! 図面は合成する。1シートに抵抗100個を10列に並べ、端子どうしをつなぐ配線を200本引いて、全体に線番を振る。

use std::time::{Duration, Instant};

use madake_base::{Command, EditOrigin, Engine, Entity, Project, RenumberMode, SheetId};
use serde_json::json;
use uuid::Uuid;

fn entity(value: serde_json::Value) -> Entity {
    serde_json::from_value(value).expect("entity json")
}

/// 抵抗100個と配線200本。配線は、隣り合う抵抗の端子どうしを水平に結ぶ。
fn sheet_entities(sheet: usize) -> Vec<Entity> {
    let symbols = madake_base::builtin_symbols();
    let def = symbols.iter().find(|s| s.id == "resistor").expect("resistor");
    let mut out = Vec::new();
    let mut pins = Vec::new();
    for i in 0..100 {
        let x = 20.0 + (i % 10) as f64 * 35.0;
        let y = 20.0 + (i / 10) as f64 * 25.0;
        let value = entity(json!({
            "kind": "symbol", "id": Uuid::new_v4(), "symbol_id": "resistor",
            "at": {"x": x, "y": y}, "rotation": 0, "mirror": false,
            "reference": format!("R{}", sheet * 100 + i + 1), "value": "10k",
        }));
        let Entity::Symbol(s) = &value else { unreachable!() };
        pins.push(madake_base::netlist::pin_positions(s, def));
        out.push(value);
    }
    let mut wire = |a: (f64, f64), b: (f64, f64), down: f64| {
        out.push(entity(json!({
            "kind": "wire", "id": Uuid::new_v4(), "color": "red", "sq": 0.75,
            "points": [{"x": a.0, "y": a.1}, {"x": a.0, "y": a.1 + down}, {"x": b.0, "y": a.1 + down}, {"x": b.0, "y": b.1}],
        })));
    };
    for i in 0..100 {
        let [(_, a), (_, b)] = [&pins[i][0], &pins[i][1]].map(Clone::clone);
        let next = if i % 10 == 9 { i - 9 } else { i + 1 };
        let c = pins[next][0].1;
        wire((b.x, b.y), (c.x, c.y), 5.0);
        wire((a.x, a.y), (a.x + 5.0, a.y), 10.0);
    }
    out
}

fn build(sheets: usize) -> (Engine, Vec<SheetId>) {
    let mut project = Project::new("計測");
    let template = project.sheets[0].clone();
    while project.sheets.len() < sheets {
        let mut sheet = template.clone();
        sheet.id = Uuid::new_v4();
        sheet.name = format!("シート{}", project.sheets.len() + 1);
        project.sheets.push(sheet);
    }
    for (n, sheet) in project.sheets.iter_mut().enumerate() {
        sheet.entities.extend(sheet_entities(n).into_iter().map(|e| (e.id(), e)));
    }
    let mut engine = Engine::new(project);
    engine
        .execute_batch(
            vec![Command::RenumberWires { sheet_id: None, mode: RenumberMode::Renumber, start: 1, fixed: Vec::new(), wires: Vec::new() }],
            EditOrigin::User,
        )
        .expect("renumber");
    let ids = engine.project().sheets.iter().map(|s| s.id).collect();
    (engine, ids)
}

/// 5回の中央値 (ミリ秒)。
fn ms<T>(mut f: impl FnMut() -> T) -> f64 {
    let mut times: Vec<Duration> = (0..5)
        .map(|_| {
            let start = Instant::now();
            let value = std::hint::black_box(f());
            let elapsed = start.elapsed();
            drop(value);
            elapsed
        })
        .collect();
    times.sort();
    times[times.len() / 2].as_secs_f64() * 1e3
}

/// Measurement only: how long the values worked out from the drawing take after one edit on large multi-sheet projects.
/// 計測用: 複数シートの大きい図面で、1回の編集のあとに作り直す値 (ネット、線番、帳票、検証) の時間を測る。
#[test]
#[ignore = "計測用。--ignored --nocapture で実行する"]
fn measure_the_work_repeated_after_an_edit() {
    let symbols = madake_base::builtin_symbols();
    println!("| シート | 配線 | 編集 ms | 1シートのネット ms | 全シートのネット ms | 表示中のネットリスト ms | 表示中の線番 ms | 接続の一覧 ms | 電線表 ms | 全体の検証 ms |");
    println!("|---|---|---|---|---|---|---|---|---|---|");
    for sheets in [1usize, 20, 100] {
        let (mut engine, ids) = build(sheets);
        let moved = engine.project().sheets[0]
            .entities
            .values()
            .find(|e| matches!(e, Entity::Symbol(_)))
            .map(|e| e.id())
            .expect("symbol");
        let mut dx = 2.5;
        let edit = ms(|| {
            dx = -dx;
            engine.execute(Command::MoveEntities { sheet_id: ids[0], ids: vec![moved], dx, dy: 0.0 }).expect("move")
        });
        let project = engine.project();
        let wires = project.sheets.iter().flat_map(|s| s.entities.values()).filter(|e| matches!(e, Entity::Wire(_))).count();
        let sheet = &project.sheets[0];
        let one = ms(|| madake_base::netlist::extract_netlist(sheet, &symbols));
        let all = ms(|| project.sheets.iter().map(|s| madake_base::netlist::extract_netlist(s, &symbols)).collect::<Vec<_>>());
        let shown = ms(|| madake_base::device_function::named_netlist(project, sheet));
        let labels = ms(|| madake_base::number_table::project_number_labels(project, sheet));
        let listing = ms(|| madake_base::connection_data::listing(project));
        let wire_list = ms(|| madake_base::reports::wire_list_rows(project));
        let verify = ms(|| madake_base::verify::verify_project_report(project));
        println!(
            "| {sheets} | {wires} | {edit:.1} | {one:.1} | {all:.1} | {shown:.1} | {labels:.1} | {listing:.1} | {wire_list:.1} | {verify:.1} |"
        );
    }
}

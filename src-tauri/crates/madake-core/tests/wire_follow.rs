//! 部品を動かしたとき、つながった配線がどう付いてくるかの仕様。
//! 見本図面・デモ・同梱テンプレート・スターデルタ始動の主回路の全部の部品を動かして確かめる。

#[path = "../examples/demo_seed/seed.rs"]
#[allow(dead_code)]
mod seed;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use madake_core::model::*;
use madake_core::netlist::{extract_netlist, on_wire, pin_positions, same_point};
use madake_core::symbol::{sheet_symbol_defs, through_pin_key, DefIndex};
use madake_core::transform::{plan_transform, Transform};
use madake_core::verify::{verify_sheet, WIRE_OVERLAP};
use madake_core::{Command, EditOrigin, Engine, Point};
use uuid::Uuid;

fn load(path: &str) -> Project {
    madake_core::io::load_project(&Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).expect("図面を開けない")
}

/// 確かめる図面: 名前とプロジェクト。
fn drawings() -> Vec<(String, Project)> {
    let mut all = vec![
        ("star-delta".to_string(), load("tests/fixtures/star-delta-main.mdkproj")),
        ("demo".to_string(), seed::conveyor_project().expect("デモを作れない")),
    ];
    let samples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../manual/samples");
    let mut files: Vec<PathBuf> = std::fs::read_dir(samples).unwrap().map(|e| e.unwrap().path()).collect();
    files.retain(|p| p.extension().is_some_and(|x| x == "mdkproj"));
    files.sort();
    for file in files {
        let name = file.file_stem().unwrap().to_string_lossy().into_owned();
        all.push((name, madake_core::io::load_project(&file).unwrap()));
    }
    let bundled = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/templates");
    for template in madake_core::templates::list_from(Some(&bundled), None).templates {
        let mut project = Project::new("template");
        project.sheets.push(Sheet::new("s", PaperSize::A3, Orientation::Landscape));
        let sheet_id = project.sheets.last().unwrap().id;
        let mut engine = Engine::new(project);
        // idは書いてあるまま使う (`commands_for` は毎回新しいidを振るので、実行のたびに並びが変わる)
        let text = serde_json::to_string(&template.commands).unwrap().replace(&Uuid::nil().to_string(), &sheet_id.to_string());
        engine.execute_batch(serde_json::from_str(&text).unwrap(), EditOrigin::User).unwrap();
        all.push((template.id.clone(), engine.project().clone()));
    }
    all
}

/// ネットごとの、名前とピンの組。
fn nets(sheet: &Sheet) -> BTreeSet<(Option<String>, Vec<String>)> {
    extract_netlist(sheet, &sheet_symbol_defs(sheet))
        .iter()
        .map(|n| {
            let mut pins: Vec<String> = n.pins.iter().map(|p| format!("{}:{}", p.entity_id, p.pin)).collect();
            pins.sort();
            pins.dedup();
            (n.label.clone(), pins)
        })
        .filter(|(_, pins)| !pins.is_empty())
        .collect()
}

fn wires(sheet: &Sheet) -> Vec<&Wire> {
    sheet.entities.values().filter_map(|e| if let Entity::Wire(w) = e { Some(w) } else { None }).collect()
}

/// 別のネットの配線が同じ直線の上で重なっている組。
fn overlaps(sheet: &Sheet) -> BTreeSet<(Uuid, Uuid)> {
    let mut net_of: BTreeMap<Uuid, usize> = BTreeMap::new();
    for (i, n) in extract_netlist(sheet, &sheet_symbol_defs(sheet)).iter().enumerate() {
        net_of.extend(n.wire_ids.iter().map(|&w| (w, i)));
    }
    let all = wires(sheet);
    let mut found = BTreeSet::new();
    for (i, a) in all.iter().enumerate() {
        for b in &all[i + 1..] {
            if net_of.get(&a.id) == net_of.get(&b.id) {
                continue;
            }
            for s in a.points.windows(2) {
                for t in b.points.windows(2) {
                    let shared = |c: [f64; 4], u: [f64; 4]| {
                        c.iter().all(|v| (v - c[0]).abs() < 0.01)
                            && u[0].max(u[1]).min(u[2].max(u[3])) - u[0].min(u[1]).max(u[2].min(u[3])) > 0.01
                    };
                    let (x, y) = ([s[0].x, s[1].x, t[0].x, t[1].x], [s[0].y, s[1].y, t[0].y, t[1].y]);
                    if shared(x, y) || shared(y, x) {
                        found.insert((a.id, b.id));
                    }
                }
            }
        }
    }
    found
}

fn json(sheet: &Sheet) -> serde_json::Value {
    serde_json::to_value(sheet).unwrap()
}

fn orthogonal(w: &Wire) -> bool {
    w.points.windows(2).all(|s| (s[0].x - s[1].x).abs() < 1e-6 || (s[0].y - s[1].y).abs() < 1e-6)
}

/// 編集前のネットの番号を引く表 (配線と、ピン)。
struct NetIndex {
    wires: BTreeMap<Uuid, usize>,
    pins: BTreeMap<(Uuid, String), usize>,
}

impl NetIndex {
    fn new(sheet: &Sheet) -> Self {
        let mut index = Self { wires: BTreeMap::new(), pins: BTreeMap::new() };
        for (i, n) in extract_netlist(sheet, &sheet_symbol_defs(sheet)).iter().enumerate() {
            index.wires.extend(n.wire_ids.iter().map(|&w| (w, i)));
            index.pins.extend(n.pins.iter().map(|p| ((p.entity_id, p.pin.clone()), i)));
        }
        index
    }
}

/// 動かした部品のピンが、別のネットのピンや配線の上に落ちたか (わざとつなぐ操作なので、ネットは変わってよい)。
fn lands_on_another_net(before: &Sheet, after: &Sheet, moved: &BTreeSet<Uuid>) -> bool {
    let index = NetIndex::new(before);
    let symbols = sheet_symbol_defs(before);
    let defs = DefIndex::new(&symbols);
    let pins = |sheet: &Sheet, inside: bool| -> Vec<(Option<usize>, Point)> {
        sheet
            .entities
            .values()
            .filter_map(|e| if let Entity::Symbol(s) = e { Some(s) } else { None })
            .filter(|s| moved.contains(&s.id) == inside)
            .filter_map(|s| defs.get(s).map(|d| (s.id, pin_positions(s, &d))))
            .flat_map(|(id, pins)| pins.into_iter().map(move |(no, at)| ((id, no), at)))
            .map(|(key, at)| (index.pins.get(&key).copied(), at))
            .collect()
    };
    let others = pins(before, false);
    let differ = |a: Option<usize>, b: Option<usize>| a.is_none() || a != b;
    pins(after, true).iter().any(|(net, p)| {
        others.iter().any(|(other, q)| same_point(p, q) && differ(*net, *other))
            || wires(before).iter().any(|w| on_wire(w, p) && differ(*net, index.wires.get(&w.id).copied()))
    })
}

fn transforms() -> Vec<Transform> {
    let d = |dx: f64, dy: f64| Transform::Translate { dx, dy };
    vec![
        d(22.5, 0.0), d(-22.5, 0.0), d(0.0, 22.5), d(0.0, -22.5), d(5.0, 0.0), d(0.0, 5.0), d(10.0, -7.5),
        d(-12.5, 15.0), d(2.5, 2.5),
        Transform::Rotate { pivot: None }, Transform::MirrorX { pivot: None }, Transform::MirrorY { pivot: None },
    ]
}

/// 編集できる図面1枚。
struct Desk {
    name: String,
    engine: Engine,
    sheet: Uuid,
    before: Sheet,
}

impl Desk {
    fn all() -> Vec<Self> {
        let mut desks = Vec::new();
        for (name, project) in drawings() {
            for sheet in project.sheets.iter().filter(|s| s.kind == SheetKind::Schematic) {
                desks.push(Self { name: name.clone(), engine: Engine::new(project.clone()), sheet: sheet.id, before: sheet.clone() });
            }
        }
        assert!(desks.len() >= 8, "図面が見つからない");
        desks
    }

    fn sheet(&self) -> &Sheet {
        self.engine.project().sheet(self.sheet).unwrap()
    }

    fn parts(&self) -> Vec<Uuid> {
        self.before.entities.values().filter_map(|e| if let Entity::Symbol(s) = e { Some(s.id) } else { None }).collect()
    }

    fn part(&self, reference: &str) -> Uuid {
        let found = self.before.entities.values().find_map(|e| match e {
            Entity::Symbol(s) if s.reference == reference => Some(s.id),
            _ => None,
        });
        found.expect("部品が無い")
    }

    fn go(&mut self, ids: &[Uuid], transform: Transform) {
        let command = Command::TransformEntities { sheet_id: self.sheet, ids: ids.to_vec(), transform, follow_wires: true };
        self.engine.execute(command).unwrap();
    }

    /// 元に戻して、最初の図面と完全に同じになることを確かめる。
    fn undo_all(&mut self) {
        while self.engine.can_undo() {
            self.engine.undo().unwrap();
        }
        assert!(json(self.sheet()) == json(&self.before), "{}: 元に戻らない", self.name);
    }

    /// 編集後の図面を確かめる。`moved`の部品をわざと別のネットに落とした場合は、ネットの検査をしない。
    fn check(&self, moved: &[Uuid], what: &dyn std::fmt::Debug) -> bool {
        let (after, who) = (self.sheet(), format!("{} {moved:?} {what:?}", self.name));
        assert!(wires(after).iter().all(|w| orthogonal(w)), "斜めの配線: {who}");
        if lands_on_another_net(&self.before, after, &moved.iter().copied().collect()) {
            return false;
        }
        assert_eq!(nets(after), nets(&self.before), "ネットが変わった: {who}");
        let new: Vec<_> = overlaps(after).difference(&overlaps(&self.before)).copied().collect();
        // 場所が無くて重なったときは、必ず検証に出る
        let report = verify_sheet(after, &sheet_symbol_defs(after));
        let shown = |a: Uuid, b: Uuid| {
            report.iter().any(|d| d.code == WIRE_OVERLAP && d.entity_ids.contains(&a) && d.entity_ids.contains(&b))
        };
        assert!(new.iter().all(|&(a, b)| shown(a, b)), "検証に出ない重なり: {who}");
        assert!(new.is_empty(), "重なった配線: {who} {new:?}");
        true
    }
}

fn step(dx: f64, dy: f64) -> Transform {
    Transform::Translate { dx, dy }
}

/// 配線の形 (0.001mmまで)。
fn shape(sheet: &Sheet) -> BTreeMap<Uuid, Vec<(i64, i64)>> {
    let round = |v: f64| (v * 1000.0).round() as i64;
    wires(sheet).iter().map(|w| (w.id, w.points.iter().map(|p| (round(p.x), round(p.y))).collect())).collect()
}

fn bends(sheet: &Sheet) -> usize {
    wires(sheet).iter().map(|w| w.points.len()).sum()
}

/// In a star-delta main circuit, the three phase wires of the breaker each turn at their own height when the breaker is moved sideways, so no phase lies on another.
/// スターデルタ始動の主回路で遮断器を横へ動かすと、3相の配線は1本ずつ違う高さで曲がり、別の相の線に重ならない。
#[test]
fn the_phases_of_a_moved_breaker_turn_at_different_heights() {
    let mut desk = Desk::all().remove(0);
    let breaker = desk.part("CB1");
    for dx in [22.5, -22.5] {
        desk.go(&[breaker], step(dx, 0.0));
        assert!(desk.check(&[breaker], &dx));
        let old = shape(&desk.before);
        let changed: Vec<Vec<(i64, i64)>> = shape(desk.sheet()).into_iter().filter(|(id, p)| old[id] != *p).map(|(_, p)| p).collect();
        assert_eq!(changed.len(), 6);
        for (upper, y) in [(true, 70_000), (false, 70_000)] {
            let heights: BTreeSet<i64> = changed.iter().filter(|p| (p[0].1 < y) == upper).map(|p| p[1].1).collect();
            assert_eq!(heights.len(), 3, "{changed:?}");
        }
        desk.undo_all();
    }
}

/// Whichever part of the sample drawings, the demo or the bundled templates is moved, rotated or mirrored, the connections stay the same, every wire stays horizontal or vertical, no wire comes to lie on a wire of another net, and one undo restores the drawing exactly. Only a part whose pin is dropped on another net on purpose changes the connections.
/// 見本図面・デモ・同梱テンプレートのどの部品を移動・回転・反転しても、接続は変わらず、配線は水平か垂直のままで、別のネットの配線の上に重ならない。元に戻すと完全に元どおりになる。接続が変わるのは、ピンをわざと別のネットの上に置いたときだけ。
#[test]
fn transforming_any_part_keeps_connections_and_separates_wires() {
    let mut checked = 0;
    for mut desk in Desk::all() {
        for part in desk.parts() {
            for t in transforms() {
                desk.go(&[part], t);
                checked += usize::from(desk.check(&[part], &t));
                desk.undo_all();
            }
        }
    }
    assert!(checked > 800, "{checked}");
}

/// Moving two parts together keeps the connections and keeps the wires of different nets apart in the same way.
/// 2つの部品を一緒に動かしても、接続は変わらず、別のネットの配線は重ならない。
#[test]
fn moving_two_parts_together_keeps_connections() {
    let mut checked = 0;
    for mut desk in Desk::all() {
        let parts = desk.parts();
        for (i, &part) in parts.iter().enumerate() {
            let pair = [part, parts[(i + 1) % parts.len()]];
            for t in [step(22.5, 0.0), step(0.0, -22.5), step(10.0, -7.5), step(-12.5, 15.0)] {
                desk.go(&pair, t);
                checked += usize::from(desk.check(&pair, &t));
                desk.undo_all();
            }
        }
    }
    assert!(checked > 200, "{checked}");
}

/// Moving a part away and back keeps the connections, and in at least nine of ten cases gives back exactly the wires that were there before; the rest keep a different but equivalent path.
/// 部品を動かして元の位置へ戻すと、接続は変わらず、10回のうち9回以上は配線の形も完全に元へ戻る。残りは、形は違うが同じ接続の経路になる。
#[test]
fn moving_a_part_back_restores_its_wires() {
    let (mut trips, mut same) = (0, 0);
    for mut desk in Desk::all() {
        for part in desk.parts() {
            for (dx, dy) in [(22.5, 0.0), (-22.5, 0.0), (0.0, 22.5), (0.0, -22.5), (5.0, 0.0), (0.0, 5.0), (10.0, -7.5)] {
                desk.go(&[part], step(dx, dy));
                if !lands_on_another_net(&desk.before, desk.sheet(), &BTreeSet::from([part])) {
                    desk.go(&[part], step(-dx, -dy));
                    assert_eq!(nets(desk.sheet()), nets(&desk.before), "{} {part} {dx} {dy}", desk.name);
                    trips += 1;
                    let whole = desk.sheet().entities.len() == desk.before.entities.len();
                    same += usize::from(whole && shape(desk.sheet()) == shape(&desk.before));
                }
                desk.undo_all();
            }
        }
    }
    assert!(trips > 300 && same * 10 >= trips * 9, "{same}/{trips}");
}

/// Moving a part in five small steps keeps the connections and does not pile up bends compared with one large move.
/// 部品を5回に分けて少しずつ動かしても、接続は変わらず、1回で動かしたときに比べて曲がりが増え続けることはない。
#[test]
fn moving_in_steps_does_not_pile_up_bends() {
    let (mut once, mut stepped) = (0, 0);
    for mut desk in Desk::all() {
        for part in desk.parts() {
            for (dx, dy) in [(25.0, 0.0), (-25.0, 0.0), (0.0, 25.0), (12.5, -12.5)] {
                desk.go(&[part], step(dx, dy));
                let on_purpose = lands_on_another_net(&desk.before, desk.sheet(), &BTreeSet::from([part]));
                let one = bends(desk.sheet());
                desk.undo_all();
                // 途中で別のネットの上を通ると、そこでつながる (わざと落としたのと同じ)。その場合は調べない
                let mut touched = on_purpose;
                for _ in 0..5 {
                    desk.go(&[part], step(dx / 5.0, dy / 5.0));
                    touched |= lands_on_another_net(&desk.before, desk.sheet(), &BTreeSet::from([part]));
                }
                if !touched {
                    assert_eq!(nets(desk.sheet()), nets(&desk.before), "{} {part} {dx} {dy}", desk.name);
                    let many = bends(desk.sheet());
                    assert!(many <= one + 16, "{} {part} {dx} {dy}: {one} -> {many}", desk.name);
                    once += one;
                    stepped += many;
                }
                desk.undo_all();
            }
        }
    }
    assert!(once > 0 && stepped * 100 <= once * 102, "{once} -> {stepped}");
}

/// The sample drawings, the demo and the bundled templates have no wires of different nets lying on each other, so verification does not report any.
/// 見本図面・デモ・同梱テンプレートには、別のネットの配線の重なりは無く、検証でも指摘されない。
#[test]
fn the_sample_drawings_have_no_overlapping_wires() {
    for desk in Desk::all() {
        let report = verify_sheet(&desk.before, &sheet_symbol_defs(&desk.before));
        assert!(report.iter().all(|d| d.code != WIRE_OVERLAP), "{}: {report:?}", desk.name);
        assert!(overlaps(&desk.before).is_empty(), "{}", desk.name);
    }
}

/// 図面のうち、配線の追従に関わるものだけを書き出した形 (画面側のテストが読む)。
fn trimmed(sheet: &Sheet) -> serde_json::Value {
    let symbols = sheet_symbol_defs(sheet);
    let defs = DefIndex::new(&symbols);
    let xy = |p: &Point| serde_json::json!([p.x, p.y]);
    let list: Vec<serde_json::Value> = sheet
        .entities
        .values()
        .filter_map(|e| match e {
            Entity::Symbol(s) => {
                let def = defs.get(s)?;
                let pins: Vec<_> = def.pins.iter().map(|p| serde_json::json!([p.at.x, p.at.y, p.dir, through_pin_key(s, &def, &p.number)])).collect();
                let mut out = serde_json::json!({"kind": "symbol", "id": s.id, "at": xy(&s.at), "rotation": s.rotation, "mirror": s.mirror, "pins": pins});
                if let Some(jumpers) = s.attrs.get("jumpers") {
                    out["block"] = serde_json::json!({"symbol_id": s.symbol_id, "jumpers": jumpers});
                }
                Some(out)
            }
            Entity::Wire(w) => Some(serde_json::json!({"kind": "wire", "id": w.id, "points": w.points.iter().map(xy).collect::<Vec<_>>()})),
            Entity::Junction(j) => Some(serde_json::json!({"kind": "junction", "id": j.id, "at": xy(&j.at)})),
            Entity::NetLabel(l) => Some(serde_json::json!({"kind": "net_label", "id": l.id, "at": xy(&l.at), "name": l.name})),
            Entity::Cable(c) if c.is_run() => Some(serde_json::json!({"kind": "run_cable", "id": c.id, "run": c.run.iter().map(xy).collect::<Vec<_>>(), "cores": c.cores.iter().map(|k| serde_json::json!({"end_a": k.end_a, "end_b": k.end_b})).collect::<Vec<_>>()})),
            Entity::Cable(c) => Some(serde_json::json!({"kind": "cable", "id": c.id, "points": c.points.iter().map(xy).collect::<Vec<_>>(), "cores": c.cores.iter().filter_map(|k| k.wire).collect::<Vec<_>>()})),
            _ => None,
        })
        .collect();
    serde_json::json!(list)
}

/// 1つの操作の計画 (形の変わった配線、足す配線、足す接続点、消す接続点)。
fn planned(sheet: &Sheet, ids: &[Uuid], t: &Transform) -> serde_json::Value {
    let symbols = sheet_symbol_defs(sheet);
    let defs = DefIndex::new(&symbols);
    let plan = plan_transform(sheet, &[], &|inst| defs.get(inst), ids, t, true).unwrap();
    // 0.000001mmまでにそろえる (計算の順番による誤差を除く)
    let xy = |p: &Point| serde_json::json!([p.x, p.y].map(|v| (v * 1e6).round() / 1e6 + 0.0));
    let path = |p: &Vec<Point>| p.iter().map(xy).collect::<Vec<_>>();
    let wires: BTreeMap<Uuid, _> = plan.changed_wires.iter().map(|(id, p)| (*id, path(p))).collect();
    let mut out = serde_json::json!({
        "wires": wires,
        "links": plan.links.iter().map(|w| path(&w.points)).collect::<Vec<_>>(),
        "ties": plan.ties.iter().map(xy).collect::<Vec<_>>(),
        "stale": plan.stale,
    });
    // 一緒に動く定義線と、コマンドが断る操作は、あるときだけ書く
    let cables: BTreeMap<Uuid, _> = plan
        .updates
        .iter()
        .filter_map(|e| if let Entity::Cable(c) = e { Some((c.id, path(&c.points))) } else { None })
        .collect();
    if !cables.is_empty() {
        out["cables"] = serde_json::json!(cables);
    }
    let mut project = Project::new("p");
    project.sheets.push(sheet.clone());
    let command = Command::TransformEntities { sheet_id: sheet.id, ids: ids.to_vec(), transform: t.clone(), follow_wires: true };
    if let Err(e) = Engine::new(project).execute(command) {
        assert!(e.to_string().contains("接続が変わる"), "{e}");
        out["refused"] = serde_json::json!(true);
    }
    out
}

/// 定義線のある束と、回すと別のネットに重なる配線の図面。それぞれ、確かめる操作を決めておく。
fn edge_sheets() -> Vec<(&'static str, Sheet, Vec<(Vec<Uuid>, Transform)>)> {
    let id = |n: u128| Uuid::from_u128(n);
    let wire = |n: u128, a: (f64, f64), b: (f64, f64)| {
        serde_json::json!({"kind":"wire","id":id(n),"points":[{"x":a.0,"y":a.1},{"x":b.0,"y":b.1}],"color":"red","sq":0.75})
    };
    let part = |n: u128, x: f64, y: f64, reference: &str| {
        serde_json::json!({"kind":"symbol","id":id(n),"symbol_id":"resistor","at":{"x":x,"y":y},"rotation":0,"mirror":false,"reference":reference})
    };
    let sheet = |entities: Vec<serde_json::Value>| {
        let mut sheet = Sheet::new("s", PaperSize::A3, Orientation::Landscape);
        sheet.id = id(900);
        for e in entities {
            let e: Entity = serde_json::from_value(e).unwrap();
            sheet.entities.insert(e.id(), e);
        }
        sheet
    };
    let at = |x: f64, y: f64| Some(Point { x, y });
    let bundle = sheet(vec![
        part(1, 100.0, 100.0, "R1"),
        part(2, 100.0, 110.0, "R2"),
        wire(10, (107.5, 100.0), (150.0, 100.0)),
        wire(11, (107.5, 110.0), (150.0, 110.0)),
        serde_json::json!({"kind":"cable","id":id(20),"reference":"W1","part_no":"","core_count":2,"sq":0.75,
            "points":[{"x":130.0,"y":95.0},{"x":130.0,"y":115.0}],
            "cores":[{"core":"1","wire":id(10),"color":"red","signal":""},{"core":"2","wire":id(11),"color":"red","signal":""}]}),
    ]);
    let all = vec![id(1), id(2), id(10), id(11)];
    let bundle_cases = vec![
        (all.clone(), step(30.0, 0.0)),
        (all.clone(), step(0.0, 2.5)),
        (all.clone(), Transform::Rotate { pivot: at(130.0, 105.0) }),
        (all.clone(), Transform::MirrorX { pivot: at(120.0, 105.0) }),
        (vec![id(1), id(2)], step(30.0, 0.0)),
    ];
    let join = sheet(vec![
        wire(10, (200.0, 100.0), (260.0, 100.0)),
        wire(11, (230.0, 120.0), (230.0, 140.0)),
        part(1, 237.5, 160.0, "R1"),
    ]);
    let join_cases = vec![
        (vec![id(11)], Transform::MirrorY { pivot: at(230.0, 110.0) }),
        (vec![id(11)], Transform::Rotate { pivot: at(240.0, 110.0) }),
        (vec![id(11)], Transform::Rotate { pivot: at(200.0, 170.0) }),
        (vec![id(1)], Transform::MirrorY { pivot: at(230.0, 130.0) }),
    ];
    // 反転すると、左右の配線の端につながる枝が入れ替わる。左右がつながっていれば接続は変わらない
    let swapped = |tied: Vec<serde_json::Value>| {
        let mut entities = vec![
            wire(10, (92.5, 200.0), (40.0, 200.0)),
            wire(11, (107.5, 200.0), (160.0, 200.0)),
            wire(12, (40.0, 200.0), (40.0, 240.0)),
            wire(13, (160.0, 200.0), (160.0, 230.0)),
        ];
        entities.extend(tied);
        sheet(entities)
    };
    let label = |n: u128, x: f64| serde_json::json!({"kind":"net_label","id":id(n),"at":{"x":x,"y":200.0},"name":"P24"});
    let core = serde_json::json!({"kind":"cable","id":id(20),"reference":"W1","part_no":"","core_count":1,"sq":0.75,"points":[],
        "run":[{"x":95.0,"y":220.0},{"x":105.0,"y":220.0}],
        "cores":[{"core":"1","wire":null,"color":"red","signal":"","end_a":{"kind":"wire","wire":id(10)},"end_b":{"kind":"wire","wire":id(11)}}]});
    let turn = || vec![(vec![id(12), id(13)], Transform::MirrorX { pivot: at(100.0, 220.0) })];
    // 端子2の配線は、端子1の高さまで折り曲げて、左右の端を同じ高さにそろえる
    let block = {
        let symbol = serde_json::json!({"kind":"symbol","id":id(1),"symbol_id":"terminal_block_2p","at":{"x":100.0,"y":200.0},"rotation":0,"mirror":false,"reference":"TB1","attrs":{"jumpers":"1-2"}});
        let only = sheet(vec![symbol.clone()]);
        let symbols = sheet_symbol_defs(&only);
        let Some(Entity::Symbol(s)) = only.entities.get(&id(1)) else { unreachable!() };
        let ends = pin_positions(s, &DefIndex::new(&symbols).get(s).unwrap());
        let end = |no: &str, right: bool| ends.iter().find(|(n, p)| n == no && (p.x > 100.0) == right).unwrap().1;
        let (a, b) = (end("1", false), end("2", true));
        sheet(vec![
            symbol,
            wire(10, (a.x, a.y), (40.0, a.y)),
            serde_json::json!({"kind":"wire","id":id(11),"color":"red","sq":0.75,"points":[
                {"x":b.x,"y":b.y},{"x":130.0,"y":b.y},{"x":130.0,"y":a.y},{"x":160.0,"y":a.y}]}),
            wire(12, (40.0, a.y), (40.0, 240.0)),
            wire(13, (160.0, a.y), (160.0, 240.0)),
        ])
    };
    vec![
        ("bundle", bundle, bundle_cases),
        ("join", join, join_cases),
        ("apart", swapped(vec![]), turn()),
        ("same-label", swapped(vec![label(30, 60.0), label(31, 140.0)]), turn()),
        ("same-core", swapped(vec![core]), turn()),
        ("same-jumper", block, turn()),
    ]
}

/// 画面側と突き合わせる図面: スターデルタ始動の主回路と、配線の途中にピンが載った小さい図面。
fn twin_sheets() -> Vec<(&'static str, Sheet, Vec<Transform>)> {
    let main = load("tests/fixtures/star-delta-main.mdkproj").sheets.remove(0);
    // 縦線の途中と角にピンが載った部品、横線の束
    let id = |n: u128| Uuid::from_u128(n);
    let mut small = Sheet::new("s", PaperSize::A3, Orientation::Landscape);
    let xy = |p: &[(f64, f64)]| p.iter().map(|&(x, y)| serde_json::json!({"x": x, "y": y})).collect::<Vec<_>>();
    let mut entities = vec![
        serde_json::json!({"kind":"symbol","id":id(1),"symbol_id":"contactor_3p","at":{"x":100.0,"y":100.0},"rotation":90,"mirror":false,"reference":"K1"}),
        serde_json::json!({"kind":"symbol","id":id(2),"symbol_id":"resistor","at":{"x":200.0,"y":100.0},"rotation":0,"mirror":false,"reference":"R1"}),
        serde_json::json!({"kind":"symbol","id":id(3),"symbol_id":"resistor","at":{"x":200.0,"y":150.0},"rotation":0,"mirror":false,"reference":"R2"}),
    ];
    let pins = |reference: &str, sheet: &Sheet| -> Vec<Point> {
        let symbols = sheet_symbol_defs(sheet);
        let defs = DefIndex::new(&symbols);
        let s = sheet.entities.values().find_map(|e| match e {
            Entity::Symbol(s) if s.reference == reference => Some(s),
            _ => None,
        });
        let s = s.unwrap();
        pin_positions(s, &defs.get(s).unwrap()).into_iter().map(|(_, at)| at).collect()
    };
    for e in entities.drain(..) {
        let e: Entity = serde_json::from_value(e).unwrap();
        small.entities.insert(e.id(), e);
    }
    let mut n = 10;
    let mut lines: Vec<Vec<(f64, f64)>> = Vec::new();
    for p in pins("K1", &small) {
        let out = if p.x < 100.0 { -40.0 } else { 40.0 };
        lines.push(vec![(p.x, p.y), (p.x + out, p.y)]);
    }
    let (a, b) = (pins("R1", &small), pins("R2", &small));
    lines.push(vec![(a[0].x, a[0].y - 30.0), (a[0].x, a[0].y + 30.0)]);
    lines.push(vec![(a[1].x, a[1].y - 30.0), (a[1].x, a[1].y), (a[1].x + 40.0, a[1].y)]);
    lines.push(vec![(b[0].x, b[0].y), (b[0].x - 30.0, b[0].y)]);
    lines.push(vec![(b[0].x, b[0].y), (b[0].x, b[0].y + 30.0)]);
    for points in &lines {
        let e: Entity = serde_json::from_value(serde_json::json!({"kind":"wire","id":id(n),"points":xy(points),"color":"red","sq":0.75})).unwrap();
        small.entities.insert(e.id(), e);
        n += 1;
    }
    let few = vec![step(22.5, 0.0), step(-12.5, 15.0), Transform::Rotate { pivot: None }, Transform::MirrorY { pivot: None }];
    vec![("star-delta", main, few), ("small", small, transforms())]
}

/// 2つの部品を囲む枠の中に収まる配線と接続点。
fn between(sheet: &Sheet, pair: &[Uuid]) -> Vec<Uuid> {
    let at = |id: &Uuid| if let Some(Entity::Symbol(s)) = sheet.entities.get(id) { s.at } else { unreachable!() };
    let (a, b) = (at(&pair[0]), at(&pair[1]));
    let inside = |p: &Point| {
        (a.x.min(b.x) - 30.0..=a.x.max(b.x) + 30.0).contains(&p.x) && (a.y.min(b.y) - 30.0..=a.y.max(b.y) + 30.0).contains(&p.y)
    };
    sheet
        .entities
        .values()
        .filter_map(|e| match e {
            Entity::Wire(w) => w.points.iter().all(inside).then_some(w.id),
            Entity::Junction(j) => inside(&j.at).then_some(j.id),
            _ => None,
        })
        .collect()
}

/// The screen and the commands (MCP, Link API, the madake command) give following wires the same shape; both are checked against one list of cases.
/// 画面での操作とコマンド (MCP・Link API・madakeコマンド) で、追従する配線の形は同じになる。両方を1つの一覧と比べて確かめる。
#[test]
fn the_shared_cases_match() {
    let (mut sheets, mut cases) = (serde_json::Map::new(), Vec::new());
    for (name, sheet, transforms) in twin_sheets() {
        sheets.insert(name.into(), trimmed(&sheet));
        let parts: Vec<Uuid> = sheet.entities.values().filter_map(|e| if let Entity::Symbol(s) = e { Some(s.id) } else { None }).collect();
        // 1つずつ、隣り合う2つ、隣り合う2つとその間の配線・接続点 (枠で選んだとき)
        let mut picks: Vec<Vec<Uuid>> = parts.iter().map(|&p| vec![p]).collect();
        for pair in parts.windows(2) {
            picks.push(pair.to_vec());
            picks.push(pair.iter().copied().chain(between(&sheet, pair)).collect());
        }
        for ids in picks {
            // 2つ以上のときの回転の中心は、画面では部品の外形で決まる。ここでは1つ目の部品の位置に決めておく
            let Some(Entity::Symbol(first)) = sheet.entities.get(&ids[0]) else { unreachable!() };
            let several = [step(22.5, 0.0), step(-12.5, 15.0), Transform::Rotate { pivot: Some(first.at) }];
            for t in if ids.len() == 1 { &transforms[..] } else { &several[..] } {
                let plan = planned(&sheet, &ids, t);
                if plan["wires"].as_object().is_some_and(|w| !w.is_empty()) || !plan["links"].as_array().unwrap().is_empty() {
                    cases.push(serde_json::json!({"sheet": name, "ids": ids, "transform": t, "plan": plan}));
                }
            }
        }
    }
    for (name, sheet, edits) in edge_sheets() {
        sheets.insert(name.into(), trimmed(&sheet));
        for (ids, t) in edits {
            cases.push(serde_json::json!({"sheet": name, "ids": ids, "transform": t, "plan": planned(&sheet, &ids, &t)}));
        }
    }
    assert!(cases.iter().any(|c| !c["plan"]["links"].as_array().unwrap().is_empty()));
    assert!(cases.iter().any(|c| c["plan"]["refused"] == true));
    // 枝が入れ替わる反転は、左右の配線がもともとつながっていなければ断り、つながっていれば実行する
    let refused = |name: &str| cases.iter().any(|c| c["sheet"] == name && c["plan"]["refused"] == true);
    assert!(refused("apart"));
    for name in ["same-label", "same-core", "same-jumper"] {
        assert!(!refused(name), "{name}");
    }
    assert!(cases.iter().any(|c| c["plan"]["cables"].is_object()));
    let current = serde_json::json!({"sheets": sheets, "cases": cases});
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/wire_follow_cases.json");
    // 規則を変えたときは、MADAKE_WRITE_CASES=1 を付けて実行すると一覧を書き直す (画面側も同じ結果にすること)
    if std::env::var_os("MADAKE_WRITE_CASES").is_some() {
        let lines: Vec<String> = cases.iter().map(|c| c.to_string()).collect();
        let text = format!("{{\"sheets\":{},\n\"cases\":[\n{}\n]}}\n", current["sheets"], lines.join(",\n"));
        std::fs::write(&path, text).unwrap();
    }
    let written: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(written["sheets"], current["sheets"]);
    for (i, c) in cases.iter().enumerate() {
        assert_eq!(&written["cases"][i], c, "{i}");
    }
    assert_eq!(written["cases"].as_array().unwrap().len(), cases.len());
}

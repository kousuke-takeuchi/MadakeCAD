//! チュートリアルのページの表のとおりに作図すると、見本の図面になることの仕様テスト。
//! ページ (manual/tutorials/) の表を読み、画面の操作と同じ規則で作図して、見本と比べる。

#[path = "../examples/tutorial_samples/samples/mod.rs"]
#[allow(dead_code)]
mod samples;

use std::collections::{BTreeMap, BTreeSet};

use madake_core::model::*;
use madake_core::netlist::pin_positions;
use madake_core::plc::{generate_plc_sheet, import_assignments_csv, PlcAddressStyle, PlcIoKind, PlcModuleSpec, PlcSheetOptions};
use madake_core::{panel, resolve_symbol, Command, EditOrigin, Engine, Point};
use uuid::Uuid;

/// 見本の名前と、ページのファイル名。
const PAGES: [(&str, &str); 10] = [
    ("01-push-button-lamp", "push-button-lamp"),
    ("02-self-holding-relay", "self-holding"),
    ("03-control-power-supply", "control-power"),
    ("04-motor-starter", "motor-starter"),
    ("05-forward-reverse", "forward-reverse"),
    ("06-timer-flicker", "timer-flicker"),
    ("07-star-delta", "star-delta"),
    ("08-emergency-stop-reset", "emergency-stop"),
    ("09-plc-io", "plc-io"),
    ("10-conveyor-panel", "conveyor-panel"),
];

fn build(name: &str) -> Project {
    (samples::SAMPLES.iter().find(|s| s.name == name).unwrap().build)().unwrap()
}

fn page(name: &str) -> String {
    let path = samples::default_dir().join(format!("../tutorials/{name}.md"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// 表の1行。`sheet` は、その前に「［名前］のタブをクリック」と書いてあるシート (無ければ空)。
struct Row {
    sheet: String,
    /// 表の前に書いてある線色と線径。
    line: Option<(String, f64)>,
    cells: BTreeMap<String, String>,
}

impl Row {
    fn get(&self, column: &str) -> &str {
        match self.cells.get(column).map(String::as_str) {
            Some("なし") | None => "",
            Some(value) => value,
        }
    }
}

/// 列 `key` を持つ表の行を、ページの順に集める。
fn rows(page: &str, key: &str) -> Vec<Row> {
    let mut found = Vec::new();
    let (mut sheet, mut line, mut header) = (String::new(), None, None::<Vec<String>>);
    for text in page.lines() {
        if let Some((before, _)) = text.split_once("」のタブをクリック") {
            sheet = before.rsplit('「').next().unwrap().to_string();
        }
        if let Some(rest) = text.strip_prefix("線色は［") {
            let (color, rest) = rest.split_once("］、線径は［").unwrap();
            line = Some((color.to_string(), rest.split('］').next().unwrap().parse().unwrap()));
        }
        if !text.starts_with('|') {
            header = None;
            continue;
        }
        let cells: Vec<String> = text.trim_matches('|').split('|').map(|c| c.trim().to_string()).collect();
        match &header {
            None => header = Some(cells),
            Some(_) if cells[0].starts_with("---") => {}
            Some(names) if names.iter().any(|n| n == key) => found.push(Row {
                sheet: sheet.clone(),
                line: line.clone(),
                cells: names.iter().cloned().zip(cells).collect(),
            }),
            Some(_) => {}
        }
    }
    found
}

/// 「80、70」の形の座標。
fn point(text: &str) -> Point {
    let (x, y) = text.split_once('、').unwrap_or_else(|| panic!("座標ではありません: {text}"));
    Point::new(x.parse().unwrap(), y.parse().unwrap())
}

/// 「PB1の左の端子（122.5、90）」の括弧の中の座標。
fn point_in(text: &str) -> Point {
    let inner = text.rsplit_once('（').unwrap_or_else(|| panic!("座標がありません: {text}")).1;
    point(inner.trim_end_matches('）'))
}

/// 一覧に表示されるシンボルの名前から、シンボルを決める。
fn symbol_id(name: &str) -> String {
    if let Some(rest) = name.strip_prefix("端子台(N極)（［極数］は") {
        return format!("terminal_block_{}p", rest.split('、').next().unwrap());
    }
    madake_core::symbol::builtin_symbols()
        .iter()
        .find(|d| d.name_ja == name)
        .unwrap_or_else(|| panic!("シンボルがありません: {name}"))
        .id
        .clone()
}

/// 表の1行のシンボル。［回転］と［左右反転］は、ボタンを押した結果にする。
fn symbol(row: &Row) -> SymbolInstance {
    let (mut rotation, mut mirror) = (0, false);
    for step in row.get("向き").split('、').filter(|s| !s.is_empty()) {
        if let Some(times) = step.strip_prefix("［回転］") {
            rotation = (rotation + 90 * times.trim_end_matches('回').parse::<u16>().unwrap()) % 360;
        } else {
            assert_eq!(step, "［左右反転］1回");
            rotation = (360 - rotation) % 360;
            mirror = !mirror;
        }
    }
    let label = row.get("機能ラベル");
    SymbolInstance {
        device: None,
        function: None,
        id: Uuid::new_v4(),
        symbol_id: symbol_id(row.get("シンボル")),
        at: point(row.get("位置")),
        rotation,
        mirror,
        reference: row.get("参照記号").into(),
        value: row.get("型番/値").into(),
        attrs: if label.is_empty() { BTreeMap::new() } else { [("function_label".into(), label.into())].into() },
    }
}

fn pins(sheet: &Sheet) -> Vec<Point> {
    let mut all = Vec::new();
    for e in sheet.entities.values() {
        if let Entity::Symbol(s) = e {
            all.extend(pin_positions(s, &resolve_symbol(&s.symbol_id).unwrap()).into_iter().map(|(_, p)| p));
        }
    }
    all
}

fn wire_shapes(sheet: &Sheet) -> Vec<Vec<Point>> {
    let points = |e: &Entity| match e {
        Entity::Wire(w) => Some(w.points.clone()),
        _ => None,
    };
    sheet.entities.values().filter_map(points).collect()
}

/// 点が、線の端以外の場所に乗っているか。
fn on_middle(p: Point, line: &[Point]) -> bool {
    let inside = |v: f64, a: f64, b: f64| v >= a.min(b) && v <= a.max(b);
    p != line[0]
        && p != line[line.len() - 1]
        && line.windows(2).any(|s| {
            (s[0].x == s[1].x && p.x == s[0].x && inside(p.y, s[0].y, s[1].y))
                || (s[0].y == s[1].y && p.y == s[0].y && inside(p.x, s[0].x, s[1].x))
        })
}

/// 表の1行を［配線］で作図する。配線の端が別の配線の途中に乗る位置には、画面と同じように接続点を追加する。
fn draw_wire(sheet: &mut Sheet, row: &Row) {
    let context = format!("順{}", row.get("順"));
    let pins = pins(sheet);
    let mut points = vec![point_in(row.get("始点"))];
    points.extend(row.get("途中でクリックする点").split('と').filter(|t| !t.is_empty()).map(point));
    points.push(point_in(row.get("終点")));
    for (i, name) in [(0, "始点"), (points.len() - 1, "終点")] {
        // 端子と書いた点は端子の上にあり、端子の点は端子と書いてある
        let terminal = row.get(name).contains("端子");
        assert_eq!(pins.contains(&points[i]), terminal, "{context} {name}");
        if row.get(name).contains("の配線の") {
            let on_wire = wire_shapes(sheet).iter().any(|w| on_middle(points[i], w) || w.contains(&points[i]));
            assert!(on_wire, "{context} {name}");
        }
    }
    for corner in &points[1..points.len() - 1] {
        // 端子をクリックすると配線が確定するので、角は端子の上に置けない
        assert!(!pins.contains(corner), "{context}");
    }
    assert!(points.windows(2).all(|s| s[0].x == s[1].x || s[0].y == s[1].y), "{context}: 斜めの区間");
    let (color, sq) = row.line.clone().unwrap_or_else(|| panic!("{context}: 線色がありません"));
    let color = [("赤", "red"), ("黒", "black"), ("青", "blue"), ("黄", "yellow"), ("緑", "green")]
        .iter()
        .find(|(ja, _)| *ja == color)
        .unwrap()
        .1;

    let others = wire_shapes(sheet);
    let mut joints: Vec<Point> = Vec::new();
    let taken = |p: &Point, sheet: &Sheet| {
        pins.contains(p) || sheet.entities.values().any(|e| matches!(e, Entity::Junction(j) if j.at == *p))
    };
    for p in [points[0], points[points.len() - 1]] {
        if others.iter().any(|w| on_middle(p, w)) && !taken(&p, sheet) {
            joints.push(p);
        }
    }
    for w in &others {
        for p in [w[0], w[w.len() - 1]] {
            if on_middle(p, &points) && !taken(&p, sheet) && !joints.contains(&p) {
                joints.push(p);
            }
        }
    }
    for at in joints {
        let id = Uuid::new_v4();
        sheet.entities.insert(id, Entity::Junction(Junction { id, at }));
    }
    let id = Uuid::new_v4();
    let wire = serde_json::json!({ "kind": "wire", "id": id, "points": points, "color": color, "sq": sq });
    sheet.entities.insert(id, serde_json::from_value(wire).unwrap());
}

/// 図面の見た目と接続を決める内容。idと、画面で配線するときの向き (始点と終点) は比べない。
fn content(sheet: &Sheet) -> BTreeSet<String> {
    let line = |points: &[Point]| {
        let mut ends: Vec<(f64, f64)> = points.iter().map(|p| (p.x, p.y)).collect();
        if ends[0].partial_cmp(&ends[ends.len() - 1]) == Some(std::cmp::Ordering::Greater) {
            ends.reverse();
        }
        format!("{ends:?}")
    };
    let mut all = Vec::new();
    for e in sheet.entities.values() {
        all.extend(match e {
            Entity::Symbol(s) => Some(format!(
                "シンボル {} {} {} {:?} {} {} {}",
                s.symbol_id,
                s.reference,
                s.value,
                (s.at.x, s.at.y),
                s.rotation,
                s.mirror,
                s.attrs.get("function_label").map_or("", String::as_str)
            )),
            Entity::Wire(w) => Some(format!("配線 {} {} {}", line(&w.points), w.color, w.sq)),
            Entity::Junction(j) => Some(format!("接続点 {:?}", (j.at.x, j.at.y))),
            Entity::NetLabel(l) => Some(format!("ネットラベル {} {:?}", l.name, (l.at.x, l.at.y))),
            Entity::Text(t) => Some(format!("文字 {} {:?} {}", t.text, (t.at.x, t.at.y), t.height)),
            Entity::Cable(c) => Some(format!("ケーブル {} {} {} {}", c.reference, c.part_no, c.sq, line(&c.points))),
            Entity::Footprint(f) => Some(format!("部品 {} {:?} {} {}", f.reference, (f.at.x, f.at.y), f.w, f.h)),
            Entity::Duct(d) => Some(format!("ダクト {:?} {} {}", (d.at.x, d.at.y), d.w, d.h)),
            Entity::DinRail(r) => Some(format!("レール {} {} {}", r.y, r.x1, r.x2)),
            Entity::PanelOutline(o) => Some(format!("盤筐体 {} {:?} {} {}", o.name, (o.at.x, o.at.y), o.w, o.h)),
            Entity::PanelLegend(l) => Some(format!("凡例表 {:?}", (l.at.x, l.at.y))),
            other => panic!("表で扱わない要素です: {other:?}"),
        });
    }
    let count = all.len();
    let set: BTreeSet<String> = all.into_iter().collect();
    assert_eq!(set.len(), count, "重なった要素があります");
    set
}

/// ページの手順でI/O図面を生成し、段の配線、母線、予備の見出しを削除したシートにする。
fn io_sheet(target: &Project, sheet: &Sheet) -> Sheet {
    let module = sheet.name.trim_start_matches("PLC ").to_string();
    let placed = sheet
        .entities
        .values()
        .find_map(|e| match e {
            Entity::Symbol(s) if s.reference == module => Some(s.clone()),
            _ => None,
        })
        .unwrap();
    let mut project = target.clone();
    project.sheets.retain(|s| !s.name.starts_with("PLC "));
    project.plc_assignments.clear();
    let first = project.sheets[0].id;
    let mut engine = Engine::new(project);
    let temporary = SymbolInstance { id: Uuid::new_v4(), device: None, function: None, at: Point::new(140.0, 170.0), ..placed };
    engine.execute(Command::AddEntity { sheet_id: first, entity: Entity::Symbol(temporary) }).unwrap();
    let sample = PAGES.iter().find(|(name, _)| build(name).name == target.name).unwrap().0;
    let csv = std::fs::read_to_string(samples::default_dir().join(format!("{sample}-{module}.csv"))).unwrap();
    import_assignments_csv(&mut engine, &module, &csv, EditOrigin::User).unwrap();
    let (kind, prefix) = if module == "PLC1" { (PlcIoKind::Di, "X") } else { (PlcIoKind::Do, "Y") };
    let spec = PlcModuleSpec {
        points: 16,
        kind,
        address_prefix: prefix.into(),
        address_style: PlcAddressStyle::Mitsubishi,
    };
    let options = PlcSheetOptions { rung_spacing_mm: 12.5, ..Default::default() };
    generate_plc_sheet(&mut engine, &module, &spec, &options, EditOrigin::User).unwrap();
    let mut made = engine.project().sheets.last().unwrap().clone();
    made.entities.retain(|_, e| match e {
        Entity::Wire(_) | Entity::Junction(_) => false,
        Entity::Text(t) => !t.text.ends_with("予備"),
        _ => true,
    });
    made
}

/// 盤レイアウトの表のとおりに、盤の図形と部品を配置する。
fn draw_panel(sheet: &mut Sheet, page: &str, project: &Project) {
    for row in rows(page, "図形") {
        let (a, b) = (point(row.get("始点")), point(row.get("終点")));
        let id = Uuid::new_v4();
        let entity = match row.get("図形") {
            "［盤筐体］" => {
                Entity::PanelOutline(PanelOutline { id, at: a, w: b.x - a.x, h: b.y - a.y, name: row.get("名前").into() })
            }
            "［ダクト］" => Entity::Duct(Duct { id, at: a, w: b.x - a.x, h: b.y - a.y }),
            "［DINレール］" => Entity::DinRail(DinRail { id, y: a.y, x1: a.x, x2: b.x }),
            other => panic!("{other}"),
        };
        sheet.entities.insert(id, entity);
    }
    let rails: Vec<f64> = panel::rails(sheet).map(|r| r.y).collect();
    // 最初から登録されている部品の外形だけを使う
    let db = madake_core::parts::PartsDb::open(std::path::Path::new(":memory:")).unwrap();
    let sizes = db.footprint_sizes().unwrap();
    let unplaced = panel::unplaced_components(project, &sizes);
    for row in rows(page, "クリックする位置") {
        let part = unplaced.iter().find(|c| c.reference == row.get("参照記号")).unwrap();
        let click = point(row.get("クリックする位置"));
        let (w, h): (f64, f64) = (row.get("［幅 mm］").parse().unwrap(), row.get("［高さ mm］").parse().unwrap());
        // 大きさの変更では、左上の位置は変わらない。レールの部品は、その後のドラッグで中心をレールに合わせる
        let y = if rails.contains(&click.y) && panel::rail_snap_y(sheet, click.y, click.x, click.x + 1.0).is_some() {
            click.y - h / 2.0
        } else {
            assert_eq!(panel::rail_snap_y(sheet, click.y, click.x - part.w / 2.0, click.x + part.w / 2.0), None);
            click.y - part.h / 2.0
        };
        let id = Uuid::new_v4();
        let footprint = Footprint {
            id,
            at: Point::new(click.x - part.w / 2.0, y),
            w,
            h,
            rotation: 0,
            reference: part.reference.clone(),
            part_no: part.part_no.clone(),
            item_no: None,
            device: None,
        };
        sheet.entities.insert(id, Entity::Footprint(footprint));
    }
    let legend = page.split("扉の右側（").nth(1).unwrap().split('）').next().unwrap();
    let id = Uuid::new_v4();
    sheet.entities.insert(id, Entity::PanelLegend(PanelLegend { id, at: point(legend) }));
}

/// Drawing with the tables of every tutorial page, by the rules of the drawing tools, gives the finished sample.
/// チュートリアルの表のとおりに作図すると、10種類の見本と同じ図面になる。
#[test]
fn pages_lead_to_the_finished_samples() {
    let mut problems = Vec::new();
    for (sample, file) in PAGES {
        let (target, page) = (build(sample), page(file));
        let in_sheet = |row: &Row, sheet: &Sheet| row.sheet.is_empty() || row.sheet == sheet.name;
        for sheet in &target.sheets {
            let context = format!("{sample} {}", sheet.name);
            let mut drawn = sheet.clone();
            drawn.entities.clear();
            if sheet.is_panel() {
                draw_panel(&mut drawn, &page, &target_without_panel(&target));
            } else {
                if sheet.name.starts_with("PLC ") {
                    drawn = io_sheet(&target, sheet);
                    let title = |s: &Sheet| (s.title_block.drawing_no.clone(), s.title_block.company.clone());
                    assert_eq!(title(&drawn), title(sheet), "{context}");
                }
                for row in rows(&page, "シンボル").iter().filter(|r| in_sheet(r, sheet)) {
                    let s = symbol(row);
                    drawn.entities.insert(s.id, Entity::Symbol(s));
                }
                if sample == "05-forward-reverse" {
                    macro_and_copy(&mut drawn, &page);
                }
                for row in rows(&page, "始点").iter().filter(|r| r.cells.contains_key("順") && in_sheet(r, sheet)) {
                    draw_wire(&mut drawn, row);
                }
                if sample == "03-control-power-supply" && sheet.name == "電源回路" {
                    // ［接続点］の手順。端子の位置の分岐には、接続点が自動で追加されない
                    let (_, steps) = page.split_once("［接続点］をクリックします。").unwrap();
                    let (id, at) = (Uuid::new_v4(), point_in(steps.split("をクリック").next().unwrap()));
                    drawn.entities.insert(id, Entity::Junction(Junction { id, at }));
                }
                for row in rows(&page, "配置する文字").iter().filter(|r| ["", &sheet.name].contains(&r.get("シート"))) {
                    let id = Uuid::new_v4();
                    let text = serde_json::json!({
                        "kind": "text", "id": id, "at": point(row.get("位置")), "text": row.get("配置する文字"), "height": 3.5
                    });
                    drawn.entities.insert(id, serde_json::from_value(text).unwrap());
                }
                for row in rows(&page, "ネット名").iter().filter(|r| in_sheet(r, sheet)) {
                    let id = Uuid::new_v4();
                    let (at, name) = (point(row.get("位置")), row.get("ネット名").to_string());
                    let label = NetLabel { id, at, name, rotation: 0, attrs: BTreeMap::new() };
                    drawn.entities.insert(id, Entity::NetLabel(label));
                }
                cable(&mut drawn, sheet, &page);
            }
            let (drawn, expected) = (content(&drawn), content(sheet));
            let missing: Vec<_> = expected.difference(&drawn).collect();
            let extra: Vec<_> = drawn.difference(&expected).collect();
            if !(missing.is_empty() && extra.is_empty()) {
                problems.push(format!("{context}\n足りない: {missing:#?}\n余分: {extra:#?}"));
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

fn target_without_panel(target: &Project) -> Project {
    let mut p = target.clone();
    p.sheets.retain(|s| !s.is_panel());
    p
}

/// ページに書いてある位置へ、ケーブルを指定する。
fn cable(drawn: &mut Sheet, sheet: &Sheet, page: &str) {
    for e in sheet.entities.values() {
        let Entity::Cable(c) = e else { continue };
        let line = page.lines().find(|l| l.contains("まで、ドラッグします")).unwrap();
        let (from, to) = line.split_once("から").unwrap();
        let mut cable = c.clone();
        cable.points = vec![
            point(from.split_once(". ").unwrap().1),
            point(to.split("まで").next().unwrap()),
        ];
        assert!(page.contains(&format!("［型番］に「{}」、［線径sq］に{}を入力", c.part_no, c.sq)));
        drawn.entities.insert(c.id, Entity::Cable(cable));
    }
}

/// 回路5: 正転の起動回路をマクロで下の段に挿入し、主接点をコピーして、表示灯の番号を振り直す。
fn macro_and_copy(sheet: &mut Sheet, page: &str) {
    let labels: BTreeMap<String, String> =
        rows(page, "部品").iter().map(|r| (r.get("部品").into(), r.get("［機能ラベル］").into())).collect();
    let mut added = Vec::new();
    for e in sheet.entities.values_mut() {
        let Entity::Symbol(s) = e else { continue };
        let copy = |dx: f64, dy: f64, reference: &str, label: &str| {
            let mut c = s.clone();
            c.id = Uuid::new_v4();
            c.at = Point::new(s.at.x + dx, s.at.y + dy);
            c.reference = reference.into();
            if !label.is_empty() {
                c.attrs.insert("function_label".into(), label.into());
            }
            c
        };
        let at = (s.at.x, s.at.y);
        match (s.symbol_id.as_str(), s.reference.as_str()) {
            // マクロの基準点を 282.5、115 から 282.5、175 へ配置する
            ("pushbutton_no", "PB2") => added.push(copy(0.0, 60.0, "PB3", &labels["PB3"])),
            ("relay_coil", "K1") => added.push(copy(0.0, 60.0, "K2", &labels["K2のコイル"])),
            ("relay_contact_no", "K1") if at == (290.0, 115.0) => added.push(copy(0.0, 60.0, "K2", &labels["K2の接点"])),
            // 左下の端子 (75、122.5) を 125、122.5 へ貼り付ける
            ("contactor_3p", "K1") => added.push(copy(50.0, 0.0, "K2", "")),
            _ => {}
        }
        if s.symbol_id == "lamp" {
            s.reference = match s.reference.as_str() {
                "L2" => "L3".into(),
                "L3" => "L2".into(),
                other => other.into(),
            };
        }
    }
    assert_eq!(added.len(), 4);
    sheet.entities.extend(added.into_iter().map(|s| (s.id, Entity::Symbol(s))));
}

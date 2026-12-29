//! 同梱の見本図面 (`manual/samples`) を引き直し・並べ直ししても、図面が悪くならないことの確認。
//! 見本は読むだけで、書き換えない。

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use madake_base::frame_template;
use madake_base::geometry::Point;
use madake_base::io::load_project;
use madake_base::model::{Entity, EntityId, Project, Sheet};
use madake_base::netlist::{extract_netlist, pin_positions};
use madake_base::symbol::{sheet_symbol_defs, DefIndex, SymbolDef};
use madake_base::tidy::{crossing_issues, label_overlaps};
use madake_layout::arrange::{frame_areas, plan_arrange, ArrangeContext, ArrangeOptions};
use madake_layout::route::{plan_reroute, RerouteOptions};

fn samples() -> Vec<(String, Project)> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../manual/samples");
    let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)
        .expect("manual/samples")
        .map(|e| e.expect("entry").path())
        .filter(|p| p.extension().is_some_and(|x| x == "mdkproj"))
        .collect();
    paths.sort();
    assert_eq!(paths.len(), 10, "samples 01 to 10");
    paths.into_iter().map(|p| (p.file_stem().unwrap().to_string_lossy().into_owned(), load_project(&p).expect("load"))).collect()
}

fn off(p: Point) -> bool {
    let off = |v: f64| (v / 2.5 - (v / 2.5).round()).abs() > 1e-6;
    off(p.x) || off(p.y)
}

#[derive(Debug, Clone, Copy, Default)]
struct Measure {
    off_wire: usize,
    off_part: usize,
    crossings: usize,
    overlaps: usize,
}

fn measure(sheet: &Sheet, defs: &[SymbolDef]) -> Measure {
    let mut m = Measure { crossings: crossing_issues(sheet).len(), overlaps: label_overlaps(sheet, defs), ..Default::default() };
    for e in sheet.entities.values() {
        match e {
            Entity::Wire(w) => {
                m.off_wire += w.points.iter().filter(|p| off(**p)).count();
            }
            Entity::Symbol(s) => m.off_part += usize::from(off(s.at)),
            Entity::NetLabel(l) => m.off_part += usize::from(off(l.at)),
            Entity::Junction(j) => m.off_wire += usize::from(off(j.at)),
            _ => {}
        }
    }
    m
}

/// ピンの分け方と、ネットごとの名前 (利用者が付けたもの)。
fn connections(sheet: &Sheet, defs: &[SymbolDef]) -> BTreeSet<(BTreeSet<(EntityId, String)>, Option<String>)> {
    extract_netlist(sheet, defs)
        .into_iter()
        .filter(|n| !n.pins.is_empty())
        .map(|n| (n.pins.iter().map(|p| (p.entity_id, p.pin.clone())).collect(), n.label))
        .collect()
}

fn pins_on_grid(sheet: &Sheet, defs: &[SymbolDef]) -> bool {
    let idx = DefIndex::new(defs);
    sheet.entities.values().all(|e| match e {
        Entity::Symbol(s) => idx.get(s).is_none_or(|d| pin_positions(s, &d).iter().all(|(_, p)| !off(*p))),
        _ => true,
    })
}

fn reroute(sheet: &Sheet, defs: &[SymbolDef], keep_simpler: bool) -> Sheet {
    let opts = RerouteOptions { keep_simpler, ..Default::default() };
    let plan = plan_reroute(sheet, defs, &opts, &[]).expect("plan");
    let mut after = sheet.clone();
    plan.remove.iter().for_each(|id| drop(after.entities.remove(id)));
    after.entities.extend(plan.add.iter().map(|e| (e.id(), e.clone())));
    after
}

fn arrange(project: &Project, sheet: &Sheet, defs: &[SymbolDef]) -> Result<Sheet, String> {
    let template = frame_template::for_sheet(project, sheet);
    let (frame, title_block) = frame_areas(&template, sheet);
    let ctx = ArrangeContext { frame, title_block, ..Default::default() };
    let plan = plan_arrange(sheet, defs, &ArrangeOptions::default(), &ctx)?;
    Ok(plan.after.expect("after"))
}

/// ネット (ピンの組) ごとの曲がり角の数。配線の分け方によらないように、ネットの全部の線を頂点で切って
/// 重ね、線が2本だけ出ていて一直線でない点を数える。
fn bends(sheet: &Sheet, defs: &[SymbolDef]) -> BTreeMap<BTreeSet<(EntityId, String)>, usize> {
    extract_netlist(sheet, defs)
        .into_iter()
        .map(|n| {
            let lines: Vec<&[Point]> = n
                .wire_ids
                .iter()
                .filter_map(|id| if let Some(Entity::Wire(w)) = sheet.entities.get(id) { Some(w.points.as_slice()) } else { None })
                .collect();
            (n.pins.iter().map(|p| (p.entity_id, p.pin.clone())).collect(), corners(&lines))
        })
        .collect()
}

fn corners(lines: &[&[Point]]) -> usize {
    let key = |p: Point| ((p.x * 100.0).round() as i64, (p.y * 100.0).round() as i64);
    let vertices: BTreeSet<(i64, i64)> = lines.iter().flat_map(|l| l.iter().map(|p| key(*p))).collect();
    let mut near: BTreeMap<(i64, i64), BTreeSet<(i64, i64)>> = BTreeMap::new();
    for s in lines.iter().flat_map(|l| l.windows(2)) {
        let (a, b) = (key(s[0]), key(s[1]));
        let between = |v: &&(i64, i64)| {
            (v.0 - a.0) * (b.1 - a.1) == (v.1 - a.1) * (b.0 - a.0)
                && (a.0.min(b.0)..=a.0.max(b.0)).contains(&v.0)
                && (a.1.min(b.1)..=a.1.max(b.1)).contains(&v.1)
        };
        let mut stops: Vec<(i64, i64)> = vertices.iter().filter(between).copied().collect();
        stops.sort_by_key(|v| (v.0 - a.0).abs() + (v.1 - a.1).abs());
        for w in stops.windows(2) {
            near.entry(w[0]).or_default().insert(w[1]);
            near.entry(w[1]).or_default().insert(w[0]);
        }
    }
    near.iter()
        .filter(|(p, n)| n.len() == 2 && !(n.iter().all(|q| q.0 == p.0) || n.iter().all(|q| q.1 == p.1)))
        .count()
}

/// 全部の見本の全部の回路図シートに`check`を当てる。
fn every_sheet(mut check: impl FnMut(&str, &Project, &Sheet, &[SymbolDef])) {
    for (name, project) in samples() {
        for (i, sheet) in project.sheets.iter().enumerate() {
            let defs = sheet_symbol_defs(sheet);
            assert!(pins_on_grid(sheet, &defs), "{name}#{i}");
            check(&format!("{name}#{i}"), &project, sheet, &defs);
        }
    }
}

/// Rerouting any sample sheet keeps every wire point and part on the 2.5 mm grid.
/// どの見本シートを引き直しても、配線の点と部品は2.5mmグリッドの上に残る。
#[test]
fn rerouting_a_sample_stays_on_the_grid() {
    every_sheet(|name, _, sheet, defs| {
        let m = measure(&reroute(sheet, defs, true), defs);
        assert_eq!((m.off_wire, m.off_part), (0, 0), "{name}");
    });
}

/// Rerouting any sample sheet gives no net more corners, adds no crossing and keeps every connection.
/// どの見本シートを引き直しても、どのネットの曲がりも交差も増えず、接続は変わらない。
#[test]
fn rerouting_a_sample_never_makes_it_worse() {
    every_sheet(|name, _, sheet, defs| {
        let after = reroute(sheet, defs, true);
        assert_eq!(connections(&after, defs), connections(sheet, defs), "{name}");
        assert!(measure(&after, defs).crossings <= measure(sheet, defs).crossings, "{name}");
        let old = bends(sheet, defs);
        for (pins, new) in bends(&after, defs) {
            assert!(new <= old[&pins], "{name}: {new} > {} {pins:?}", old[&pins]);
        }
    });
}

/// Arranging any sample sheet keeps the grid, the connections and texts that do not overlap; a sheet with a cable is refused.
/// どの見本シートを並べ直しても、グリッドと接続は保たれ、文字の重なりは増えない。ケーブルのあるシートなどは断る。
#[test]
fn arranging_a_sample_keeps_the_grid_the_connections_and_readable_texts() {
    let mut arranged = 0;
    every_sheet(|name, project, sheet, defs| {
        let Ok(after) = arrange(project, sheet, defs) else { return };
        arranged += 1;
        let (old, new) = (measure(sheet, defs), measure(&after, defs));
        assert_eq!((new.off_wire, new.off_part), (0, 0), "{name}");
        assert!(new.overlaps <= old.overlaps, "{name}: {} overlaps", new.overlaps);
        assert_eq!(connections(&after, defs), connections(sheet, defs), "{name}");
    });
    assert!(arranged >= 10, "{arranged}");
}

/// Arranging the relay samples adds no jog to their wires.
/// リレーの見本を並べ直しても、配線に余分な段差はできない。
#[test]
fn arranging_the_relay_samples_adds_no_jog() {
    every_sheet(|name, project, sheet, defs| {
        if name.starts_with("02-") || name.starts_with("08-") {
            let total = |s: &Sheet| bends(s, defs).values().sum::<usize>();
            let after = arrange(project, sheet, defs).expect("arrange");
            assert!(total(&after) <= total(sheet), "{name}: {} > {}", total(&after), total(sheet));
        }
    });
}

/// Arranging the push-button and star-delta samples adds no bend and no crossing.
/// 押しボタンの見本とスターデルタの見本を並べ直しても、配線の曲がりも交差も増えない。
#[test]
fn arranging_the_motor_and_button_samples_adds_no_bend_or_crossing() {
    let mut checked = 0;
    every_sheet(|name, project, sheet, defs| {
        if name.starts_with("01-") || name.starts_with("07-") {
            checked += 1;
            let total = |s: &Sheet| bends(s, defs).values().sum::<usize>();
            let after = arrange(project, sheet, defs).expect("arrange");
            assert!(total(&after) <= total(sheet), "{name}: {} > {}", total(&after), total(sheet));
            assert!(measure(&after, defs).crossings <= measure(sheet, defs).crossings, "{name}");
        }
    });
    assert_eq!(checked, 2);
}

/// The report of a reroute matches the drawing: a wire reported as kept is still there, and every net with a new wire is named.
/// 引き直しの報告は図面と合っている: 残したと報告した配線は図面にあり、配線が変わったネットの名前は全て載る。
#[test]
fn the_report_of_a_reroute_matches_the_drawing() {
    every_sheet(|name, _, sheet, defs| {
        let options = RerouteOptions { keep_simpler: true, ..Default::default() };
        let plan = plan_reroute(sheet, defs, &options, &[]).expect("plan");
        assert!(plan.kept_wires.iter().chain(&plan.no_route_wires).all(|id| !plan.remove.contains(id)), "{name}");
        for net in extract_netlist(sheet, defs).iter().filter(|n| !n.wire_ids.is_empty()) {
            let gone = net.wire_ids.iter().filter(|id| plan.remove.contains(id)).count();
            assert_eq!(gone > 0, plan.rerouted.contains(&net.name), "{name}: {}", net.name);
            assert!(gone < net.wire_ids.len() || plan.unchanged.iter().all(|u| u.0 != net.name), "{name}: {}", net.name);
        }
    });
}

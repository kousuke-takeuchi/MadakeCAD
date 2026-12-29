//! 配線の引き直しと部品の並べ直しを、同梱の図面 (説明書の見本、デモ、テンプレート) の全てで確かめる。

#[path = "../../madake-core/examples/demo_seed/seed.rs"]
#[allow(dead_code)]
mod seed;

use std::collections::{BTreeMap, BTreeSet};

use madake_core::connection_content::ConnectionData;
use madake_core::connection_data::{listing, recorded, ConnectionDataChange};
use madake_core::model::{FaultTarget, Project, SimCase, SimFault};
use madake_core::netlist::extract_netlist_project;
use madake_core::route::{plan_reroute, RerouteOptions};
use madake_core::symbol::sheet_symbol_defs;
use madake_core::xref::NetMember;
use madake_core::{Command, EditOrigin, Engine, Entity};
use madake_mcp::SharedDoc;
use serde_json::{json, Value};
use uuid::Uuid;

/// 同梱の図面 (名前, 図面)。
fn drawings() -> Vec<(String, Project)> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let mut out = vec![("demo".to_string(), seed::conveyor_project().unwrap())];
    let mut files: Vec<_> = std::fs::read_dir(root.join("manual/samples"))
        .unwrap()
        .map(|f| f.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "mdkproj"))
        .collect();
    files.sort();
    for path in files {
        out.push((path.file_stem().unwrap().to_string_lossy().into_owned(), madake_core::io::load_project(&path).unwrap()));
    }
    for template in madake_core::templates::list_from(Some(&root.join("src-tauri/resources/templates")), None).templates {
        let mut engine = Engine::new(Project::new("sample"));
        let sheet = engine.project().sheets[0].id;
        madake_core::templates::apply_template(&mut engine, &template, sheet, EditOrigin::User).unwrap();
        out.push((template.id.clone(), engine.project().clone()));
    }
    out
}

/// 図面ごと・回路図シートごとに調べる。
fn on_every_sheet(mut check: impl FnMut(&str, &SharedDoc, &Project, Uuid)) {
    for (name, project) in drawings() {
        for sheet in project.sheets.iter().filter(|s| !s.is_panel()) {
            let doc = SharedDoc::new(Engine::new(project.clone()));
            check(&format!("{name}/{}", sheet.name), &doc, &project, sheet.id);
        }
    }
}

/// ケーブルのあるシートか (並べ直しは断る)。
fn has_cable(p: &Project, sheet: Uuid) -> bool {
    p.sheet(sheet).unwrap().entities.values().any(|e| matches!(e, Entity::Cable(_)))
}

fn now(doc: &SharedDoc) -> Project {
    doc.engine.lock().unwrap().project().clone()
}

fn entities(p: &Project, sheet: Uuid) -> Value {
    serde_json::to_value(&p.sheet(sheet).unwrap().entities).unwrap()
}

/// ネットごとのピンの組 (名前は自動で付くので比べない) と、ラベルの名前。
fn nets(p: &Project) -> BTreeSet<(BTreeSet<String>, Vec<String>)> {
    let pins = |m: &NetMember| m.net.pins.iter().map(|q| format!("{}.{}", q.entity_id, q.pin)).collect::<Vec<_>>();
    extract_netlist_project(p).nets.iter().map(|n| (n.members.iter().flat_map(pins).collect(), n.label_names.clone())).collect()
}

/// 端子ごとの線番 (端子に着く接続の線番の集合)。
fn numbers(p: &Project) -> BTreeMap<String, BTreeSet<String>> {
    let mut out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for c in listing(p).connections {
        for end in [c.from, c.to] {
            out.entry(end).or_default().extend(c.numbers.iter().cloned());
        }
    }
    out
}

fn reroute(doc: &SharedDoc, sheet: Uuid) -> Value {
    doc.reroute_wires(sheet, &Default::default(), EditOrigin::User).unwrap()
}

/// 配線でつながる接続の全てに、長さと圧着端子を記録した図面。
fn with_records(doc: &SharedDoc) -> usize {
    let connections = listing(&now(doc)).connections;
    let entries: Vec<ConnectionDataChange> = connections
        .iter()
        .filter(|c| c.conductor == "wire")
        .enumerate()
        .map(|(i, c)| ConnectionDataChange {
            key: c.key.clone(),
            data: Some(ConnectionData { length_m: Some(1.0 + i as f64), note: format!("SAMPLE {i}"), ..Default::default() }),
        })
        .collect();
    doc.execute_as(Command::SetConnectionData { entries, skip_missing: false }, EditOrigin::User).unwrap();
    recorded(&now(doc)).len()
}

/// Rerouting any sheet of the bundled samples, the demo and the templates keeps every net, label and wire number, and one undo restores the drawing.
/// 同梱の見本、デモ、テンプレートのどのシートを引き直しても、ネット、ラベル、線番は変わらず、1回の「元に戻す」で元の図面に戻る。
#[test]
fn rerouting_any_bundled_sheet_keeps_every_net_and_number() {
    let mut changed = 0;
    on_every_sheet(|name, doc, before, sheet| {
        let reply = reroute(doc, sheet);
        let after = now(doc);
        assert_eq!(nets(before), nets(&after), "{name}");
        assert_eq!(numbers(before), numbers(&after), "{name}");
        assert_eq!(before.wire_numbers, after.wire_numbers, "{name}");
        if !reply["revision"].is_null() {
            changed += 1;
            doc.engine.lock().unwrap().undo().unwrap();
            assert_eq!(entities(before, sheet), entities(&now(doc), sheet), "{name}");
        }
    });
    assert!(changed >= 8, "ほとんどのシートで経路が変わるはず: {changed}");
}

/// A reroute through the application keeps the old shape of a clean wire wherever a new one would have more crossings, or more corners without fewer crossings.
/// アプリの操作の引き直しは、部品やほかのネットに触れていない配線の交差が増える所と、交差が減らずに曲がりが増える所では、今の形を残す。
#[test]
fn a_reroute_through_the_application_keeps_the_simpler_shapes() {
    let mut checked = 0;
    on_every_sheet(|name, doc, before, sheet| {
        if !name.starts_with("01-") {
            return;
        }
        checked += 1;
        let shapes = |wires: Vec<&Entity>| -> BTreeSet<String> {
            wires.iter().filter_map(|e| if let Entity::Wire(w) = e { Some(format!("{:?}", w.points)) } else { None }).collect()
        };
        let drawing = before.sheet(sheet).unwrap();
        let options = RerouteOptions { keep_simpler: true, ..Default::default() };
        let plan = plan_reroute(drawing, &sheet_symbol_defs(drawing), &options, &[]).unwrap();
        let kept = drawing.entities.iter().filter(|(id, _)| !plan.remove.contains(id)).map(|(_, e)| e);
        let expected = shapes(kept.chain(&plan.add).collect());
        reroute(doc, sheet);
        assert_eq!(shapes(now(doc).sheet(sheet).unwrap().entities.values().collect()), expected, "{name}");
    });
    assert!(checked > 0);
}

/// The second reroute of any bundled sheet changes no wire and makes no edit.
/// 同梱のどのシートも、2回目の引き直しでは配線が1本も変わらず、編集も発生しない。
#[test]
fn a_second_reroute_of_any_bundled_sheet_makes_no_edit() {
    on_every_sheet(|name, doc, _, sheet| {
        reroute(doc, sheet);
        let again = reroute(doc, sheet);
        assert_eq!((&again["wires"]["changed"], &again["revision"]), (&json!(0), &Value::Null), "{name}: {again}");
    });
}

/// Lengths and notes recorded on connections still belong to a connection after a reroute.
/// 接続に記録した長さと備考は、引き直したあとも、どれも接続に当たったままになる。
#[test]
fn records_of_connections_survive_a_reroute() {
    let mut edited = 0;
    on_every_sheet(|name, doc, _, sheet| {
        let count = with_records(doc);
        assert!(count > 0, "{name}");
        edited += usize::from(!reroute(doc, sheet)["revision"].is_null());
        assert_eq!(recorded(&now(doc)).len(), count, "{name}");
    });
    assert!(edited >= 5, "記録があっても引き直せる配線は引き直す: {edited}");
}

/// Arranging the parts of any bundled sheet keeps the pins of every net together, and one undo restores the drawing; a sheet with a cable is refused unchanged.
/// 同梱のどのシートの部品を並べ直しても、ネットごとのピンの組は変わらず、1回の「元に戻す」で元の図面に戻る。ケーブルのあるシートは断り、図面は変わらない。
#[test]
fn arranging_any_bundled_sheet_keeps_every_net() {
    let mut arranged = 0;
    on_every_sheet(|name, doc, before, sheet| {
        let reply = doc.arrange_sheet(sheet, &Default::default(), EditOrigin::User);
        if has_cable(before, sheet) {
            assert!(reply.is_err(), "{name}");
            assert_eq!(entities(before, sheet), entities(&now(doc), sheet), "{name}");
            return;
        }
        let reply = reply.unwrap_or_else(|e| panic!("{name}: {e}"));
        arranged += 1;
        let pins = |p: &Project| nets(p).into_iter().map(|(pins, _)| pins).collect::<BTreeSet<_>>();
        assert_eq!(pins(before), pins(&now(doc)), "{name}");
        assert_eq!(before.wire_numbers, now(doc).wire_numbers, "{name}");
        if !reply["revision"].is_null() {
            doc.engine.lock().unwrap().undo().unwrap();
            assert_eq!(entities(before, sheet), entities(&now(doc), sheet), "{name}");
        }
    });
    assert!(arranged >= 8, "ほとんどのシートは並べ直せるはず: {arranged}");
}

/// Arranging refuses, naming the connections, when recorded lengths would no longer belong to a connection; otherwise all of them survive.
/// 部品の並べ直しで記録した長さが接続に当たらなくなる場合は、接続を挙げて断る。それ以外では、記録は全て残る。
#[test]
fn arranging_never_loses_records_of_connections() {
    let mut refused = 0;
    on_every_sheet(|name, doc, before, sheet| {
        if has_cable(before, sheet) {
            return;
        }
        let count = with_records(doc);
        if let Err(e) = doc.arrange_sheet(sheet, &Default::default(), EditOrigin::User) {
            assert!(e.contains("並べ直せません") && e.contains(" - "), "{name}: {e}");
            refused += 1;
        }
        assert_eq!(recorded(&now(doc)).len(), count, "{name}");
    });
    assert!(refused >= 1);
}

/// A wire that a simulation case treats as broken stays, so the case still points at a wire.
/// シミュレーションのケースで断線にした配線は残し、ケースが指す配線を失わない。
#[test]
fn a_wire_with_a_simulated_fault_is_kept() {
    let (_, mut project) = drawings().remove(0);
    let sheet = project.sheets[0].clone();
    let doc = SharedDoc::new(Engine::new(project.clone()));
    reroute(&doc, sheet.id);
    let gone = sheet.entities.values().find_map(|e| match e {
        Entity::Wire(w) if !now(&doc).sheets[0].entities.contains_key(&w.id) => Some(w.id),
        _ => None,
    });
    let wire = gone.expect("引き直すと作り直される配線");
    project.sim_cases = vec![SimCase { faults: vec![SimFault::Open { wire_id: wire }], id: Uuid::new_v4(), name: "SAMPLE".into(), open_switches: vec![], overrides: Default::default(), operated: vec![] }];
    let doc = SharedDoc::new(Engine::new(project));
    reroute(&doc, sheet.id);
    assert!(now(&doc).sheets[0].entities.contains_key(&wire));
}

/// Arranging the parts gives a simulated short or break to the redrawn wire of the same net or the same pin, in the same undo step.
/// 部品を並べ直すと、シミュレーションのケースの地絡と断線は、同じネットまたは同じ端子の新しい配線に移り、1回の「元に戻す」で元の配線に戻る。
#[test]
fn arranging_moves_simulated_faults_to_the_new_wires() {
    let mut moved = 0;
    on_every_sheet(|name, doc, before, sheet| {
        if before.sim_cases.iter().all(|c| c.faults.is_empty()) {
            return;
        }
        doc.arrange_sheet(sheet, &Default::default(), EditOrigin::User).unwrap();
        let after = now(doc);
        for (old, new) in before.sim_cases.iter().zip(&after.sim_cases) {
            for fault in &new.faults {
                let (SimFault::Open { wire_id } | SimFault::Short { target: FaultTarget::Wire { wire_id } }) = fault else { continue };
                assert!(after.sheets.iter().any(|s| s.entities.contains_key(wire_id)), "{name}: {}", new.name);
            }
            moved += usize::from(old != new);
        }
        doc.engine.lock().unwrap().undo().unwrap();
        assert_eq!(before.sim_cases, now(doc).sim_cases, "{name}");
    });
    assert!(moved >= 2, "{moved}");
}

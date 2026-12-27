//! 線番の表: 旧ファイルの移行、ネット単位の指定、分割と結合、複製、図面の外から書かれた線番。

use madake_core::command::{Command, EditOrigin, Engine};
use madake_core::io::{load_project, project_text};
use madake_core::model::{Entity, Project, Wire};
use madake_core::wire_number::WireNumberState;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use uuid::Uuid;

/// 形式34 (線番の表が無い) の図面。
const FORMAT34: &str = include_str!("../../madake-base/tests/fixtures/format34-wire-numbers.mdkproj");

fn load(text: &str) -> Project {
    let dir = std::env::temp_dir().join(format!("madake-wire-number-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("drawing.mdkproj");
    std::fs::write(&path, text).unwrap();
    let project = load_project(&path).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    project
}

fn id(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

/// 配線のidごとの (線番の文字, 確定の印)。
fn printed(project: &Project) -> BTreeMap<Uuid, (String, bool)> {
    wires(project).map(|w| (w.id, (w.net.clone().unwrap_or_default(), w.net_fixed))).collect()
}

fn wires(project: &Project) -> impl Iterator<Item = &Wire> {
    project.sheets.iter().flat_map(|s| s.entities.values()).filter_map(|e| match e {
        Entity::Wire(w) => Some(w),
        _ => None,
    })
}

fn wire(project: &Project, n: u128) -> &Wire {
    wires(project).find(|w| w.id == id(n)).unwrap()
}

fn state_of(project: &Project, n: u128) -> Option<WireNumberState> {
    wire(project, n).number.map(|r| project.wire_numbers[&r.id].state)
}

fn command(value: Value) -> Command {
    serde_json::from_value(value).unwrap()
}

fn wire_json(n: u128, from: (f64, f64), to: (f64, f64), net: Option<&str>) -> Value {
    let mut wire = json!({"kind": "wire", "id": id(n), "color": "red", "sq": 0.75, "length_m": null, "part_no": null,
        "points": [{"x": from.0, "y": from.1}, {"x": to.0, "y": to.1}], "net": null});
    if let Some(net) = net {
        wire["net"] = json!(net);
    }
    wire
}

fn codes(engine: &Engine) -> Vec<String> {
    madake_core::verify::verify_project(engine.project())
        .into_iter()
        .map(|d| d.code)
        .filter(|c| c.starts_with("wireno."))
        .collect()
}

/// 端が繋がる2本 (1, 2) と、離れた1本 (3) を持つ図面。
fn engine_with_chain(numbers: [Option<&str>; 3]) -> (Engine, Uuid) {
    let mut engine = Engine::new(Project::new("t"));
    let sheet = engine.project().sheets[0].id;
    let spans = [((20.0, 20.0), (60.0, 20.0)), ((60.0, 20.0), (100.0, 20.0)), ((20.0, 60.0), (60.0, 60.0))];
    for (i, (from, to)) in spans.into_iter().enumerate() {
        let entity = wire_json(i as u128 + 1, from, to, numbers[i]);
        engine.execute(command(json!({"type": "add_entity", "sheet_id": sheet, "entity": entity}))).unwrap();
    }
    (engine, sheet)
}

fn set_number(engine: &mut Engine, anchor: u128, text: &str, state: &str, duplicate: bool) -> madake_core::Result<()> {
    engine
        .execute(command(json!({"type": "set_wire_number", "anchors": [id(anchor)], "text": text,
            "state": state, "allow_duplicate": duplicate})))
        .map(|_| ())
}

/// Opening a drawing made before the wire number table keeps every printed number and fixed mark on every wire, including conflicts, supply names used as numbers and unnumbered wires.
/// 線番の表が無かった形式の図面を開くと、食い違いや電源名の線番、番号の無い配線も含め、すべての配線の線番の文字と確定の印が変わらない。
#[test]
fn migration_keeps_every_printed_number() {
    let before: Value = serde_json::from_str(FORMAT34).unwrap();
    let mut expected = BTreeMap::new();
    for sheet in before["sheets"].as_array().unwrap() {
        for e in sheet["entities"].as_object().unwrap().values().filter(|e| e["kind"] == "wire") {
            let id: Uuid = serde_json::from_value(e["id"].clone()).unwrap();
            let net = e["net"].as_str().unwrap_or_default().to_string();
            expected.insert(id, (net, e["net_fixed"].as_bool().unwrap_or(false)));
        }
    }
    let project = load(FORMAT34);
    let after = printed(&project);
    for (id, (net, fixed)) in &expected {
        assert_eq!(&after[id].0, net, "{id}");
        // 同じネットの確定の番号と同じ文字の配線は、確定になる
        assert!(after[id].1 >= *fixed, "{id}");
    }
    assert_eq!(state_of(&project, 1), Some(WireNumberState::Issued));
    assert_eq!(state_of(&project, 3), Some(WireNumberState::Manual));
    assert_eq!(state_of(&project, 6), None);
}

/// Opening an old drawing whose terminal jumper joins wires numbered 5 and 6 keeps each wire's own number and reports the net with two numbers.
/// 端子の渡りで線番5と6の配線がつながる旧図面を開くと、それぞれの配線の番号は変わらず、1つのネットに2つの番号があると報告する。
#[test]
fn migration_keeps_both_numbers_across_a_jumper() {
    let mut old = Project::new("jumper");
    old.sheets = vec![madake_core::svg::jumpered_numbered_sheet("5", "6")];
    let mut file = serde_json::to_value(&old).unwrap();
    file["format_version"] = json!(34);
    let project = load(&file.to_string());
    assert_eq!(printed(&project), printed(&old));
    assert_eq!(codes(&Engine::new(project)), ["wireno.net_has_two"]);
}

/// A migrated drawing is saved with the table and without per-wire number text, and opening the saved file gives the same drawing.
/// 移行した図面は線番の表を持ち、配線ごとの線番の文字を書かずに保存し、開き直すと同じ図面になる。
#[test]
fn a_saved_drawing_holds_numbers_only_in_the_table() {
    let project = load(FORMAT34);
    let text = project_text(&project).unwrap();
    let saved: Value = serde_json::from_str(&text).unwrap();
    for sheet in saved["sheets"].as_array().unwrap() {
        for e in sheet["entities"].as_object().unwrap().values().filter(|e| e["kind"] == "wire") {
            // 番号の無い配線の空の文字 (旧ファイルの値) はそのまま残る
            assert!(e.get("net").is_none_or(|n| n.is_null() || n == "") && e.get("net_fixed").is_none(), "{e}");
        }
    }
    assert_eq!(serde_json::to_value(load(&text)).unwrap(), serde_json::to_value(&project).unwrap());
}

/// Numbering one wire numbers the whole net, and undo takes the number off the whole net again.
/// 1本の配線に線番を付けるとネット全体に付き、元に戻すとネット全体から消える。
#[test]
fn a_number_belongs_to_the_whole_net() {
    let (mut engine, _) = engine_with_chain([None, None, None]);
    let empty = serde_json::to_value(engine.project()).unwrap();
    set_number(&mut engine, 1, "7", "manual", false).unwrap();
    assert_eq!(printed(engine.project())[&id(2)], ("7".into(), false));
    assert_eq!(printed(engine.project())[&id(3)], (String::new(), false));
    assert_eq!(engine.project().wire_numbers.len(), 1);
    engine.undo().unwrap();
    assert_eq!(serde_json::to_value(engine.project()).unwrap(), empty);
}

/// A number already used on another net is refused unless a duplicate is allowed, and then verification reports it.
/// ほかのネットで使っている線番は、重複を許さない限り断り、許して付けると検証が報告する。
#[test]
fn a_number_used_on_another_net_needs_permission() {
    let (mut engine, _) = engine_with_chain([None, None, None]);
    set_number(&mut engine, 1, "7", "manual", false).unwrap();
    assert!(set_number(&mut engine, 3, "7", "manual", false).is_err());
    assert_eq!(printed(engine.project())[&id(3)].0, "");
    set_number(&mut engine, 3, "7", "issued", true).unwrap();
    assert_eq!(codes(&engine), ["wireno.duplicate_text"]);
}

/// Cutting a numbered net in two keeps the number on both parts and verification reports one number on two nets.
/// 線番のあるネットを2つに分けると両方が番号を持ち続け、検証は1つの線番が2つのネットにあると報告する。
#[test]
fn a_split_net_keeps_the_number_and_is_reported() {
    let (mut engine, sheet) = engine_with_chain([Some("7"), None, None]);
    set_number(&mut engine, 1, "7", "manual", false).unwrap();
    engine
        .execute(command(json!({"type": "move_entities", "sheet_id": sheet, "ids": [id(2)], "dx": 0.0, "dy": 20.0})))
        .unwrap();
    assert_eq!(printed(engine.project())[&id(1)].0, "7");
    assert_eq!(printed(engine.project())[&id(2)].0, "7");
    assert_eq!(codes(&engine), ["wireno.shared_by_nets"]);
}

/// Joining two numbered nets keeps both numbers and verification reports a net with two numbers; deleting one side removes its number from the table, and undo brings it back.
/// 線番のある2つのネットをつなぐと両方の番号が残り、検証は1つのネットに線番が2つあると報告する。片方を消すとその番号は表から消え、元に戻すと戻る。
#[test]
fn a_joined_net_keeps_both_numbers_and_is_reported() {
    let (mut engine, sheet) = engine_with_chain([Some("7"), None, Some("8")]);
    let link = wire_json(4, (20.0, 20.0), (20.0, 60.0), None);
    engine.execute(command(json!({"type": "add_entity", "sheet_id": sheet, "entity": link}))).unwrap();
    assert_eq!(printed(engine.project())[&id(1)].0, "7");
    assert_eq!(printed(engine.project())[&id(3)].0, "8");
    assert!(codes(&engine).contains(&"wireno.net_has_two".to_string()));
    let joined = serde_json::to_value(engine.project()).unwrap();
    engine.execute(command(json!({"type": "delete_entities", "sheet_id": sheet, "ids": [id(3)]}))).unwrap();
    assert_eq!(engine.project().wire_numbers.len(), 1);
    engine.undo().unwrap();
    assert_eq!(serde_json::to_value(engine.project()).unwrap(), joined);
}

/// A wire without its own number shows the net's number in the wire list and in the labels sent to the canvas.
/// 番号を持たない配線は、配線表と画面向けの線番で、ネットの番号を表示する。
#[test]
fn an_unnumbered_wire_shows_the_number_of_its_net() {
    let (engine, sheet) = engine_with_chain([Some("7"), None, None]);
    let rows = madake_core::reports::wire_list_rows(engine.project());
    let sheet = engine.project().sheet(sheet).unwrap();
    let labels = madake_core::number_table::number_labels(sheet, &madake_core::symbol::sheet_symbol_defs(sheet));
    assert_eq!(labels.len(), 1, "{rows:?}");
    assert_eq!(labels[0].wire_ids, [id(1)]);
}

/// A client that writes the number text straight onto a wire entity gets an entry in the table, and an agent's batch of such writes is one undo step.
/// 配線の要素に線番の文字を直接書くクライアントの変更は表に取り込み、エージェントのまとめた編集は1回で元に戻る。
#[test]
fn a_number_written_on_a_wire_goes_into_the_table() {
    let (mut engine, sheet) = engine_with_chain([None, None, None]);
    let before = serde_json::to_value(engine.project()).unwrap();
    let mut entity = serde_json::to_value(&engine.project().sheet(sheet).unwrap().entities[&id(3)]).unwrap();
    entity["net"] = json!("12");
    engine
        .execute_batch(vec![command(json!({"type": "update_entity", "sheet_id": sheet, "entity": entity}))], EditOrigin::Agent)
        .unwrap();
    assert_eq!(state_of(engine.project(), 3), Some(WireNumberState::Manual));
    engine.undo().unwrap();
    assert_eq!(serde_json::to_value(engine.project()).unwrap(), before);
}

/// Duplicating a sheet copies no wire numbers, and the originals stay.
/// シートを複製しても線番は写らず、元の線番は残る。
#[test]
fn a_duplicated_sheet_starts_without_numbers() {
    let (mut engine, sheet) = engine_with_chain([Some("7"), None, None]);
    engine.execute(command(json!({"type": "duplicate_sheet", "sheet_id": sheet}))).unwrap();
    let copy = &engine.project().sheets[1];
    assert!(copy.entities.values().all(|e| !matches!(e, Entity::Wire(w) if w.net.is_some() || w.number.is_some())));
    assert_eq!(engine.project().wire_numbers.len(), 1);
}

/// Pasting a copy of a numbered wire away from its net keeps the number text on the copy and verification reports it.
/// 線番のある配線の写しを離れた場所に貼り付けると、写しは線番の文字を持ち、検証が報告する。
#[test]
fn a_pasted_wire_keeps_the_number_and_is_reported() {
    let (mut engine, sheet) = engine_with_chain([Some("7"), None, None]);
    let mut copy = serde_json::to_value(&engine.project().sheet(sheet).unwrap().entities[&id(1)]).unwrap();
    copy["id"] = json!(id(9));
    copy["points"] = json!([{"x": 20.0, "y": 100.0}, {"x": 60.0, "y": 100.0}]);
    engine.execute(command(json!({"type": "add_entity", "sheet_id": sheet, "entity": copy}))).unwrap();
    assert_eq!(wire(engine.project(), 9).net.as_deref(), Some("7"));
    assert_eq!(codes(&engine), ["wireno.shared_by_nets"]);
}

/// 形式35のファイルの文字を作り、`edit`で書き換えたもの (手で直したファイル)。
fn edited_file(numbers: [Option<&str>; 3], edit: impl FnOnce(&mut Value)) -> String {
    let (engine, _) = engine_with_chain(numbers);
    let mut file: Value = serde_json::from_str(&project_text(engine.project()).unwrap()).unwrap();
    edit(&mut file);
    file.to_string()
}

/// ファイルの中の配線 `n`。
fn file_wire(file: &mut Value, n: u128) -> &mut Value {
    &mut file["sheets"][0]["entities"][id(n).to_string()]
}

fn try_load(text: &str) -> madake_core::Result<Project> {
    let path = std::env::temp_dir().join(format!("madake-wire-number-{}.mdkproj", Uuid::new_v4()));
    std::fs::write(&path, text).unwrap();
    let loaded = load_project(&path);
    std::fs::remove_file(&path).unwrap();
    loaded
}

/// 線番の表と配線が合っていて、保存して開き直しても同じ図面になること。
fn assert_settled(project: &Project, context: &str) {
    let mut used = std::collections::BTreeSet::new();
    for w in wires(project) {
        let text = w.net.as_deref().filter(|n| !n.trim().is_empty());
        let entry = w.number.map(|r| project.wire_numbers.get(&r.id).unwrap_or_else(|| panic!("missing entry: {context}")));
        assert_eq!(entry.map(|e| e.text.as_str()), text, "text: {context}");
        assert_eq!(entry.is_some_and(|e| e.state == WireNumberState::Issued), w.net_fixed, "mark: {context}");
        assert_eq!(w.number.and_then(|r| r.rank), entry.map(|e| e.rank()), "order: {context}");
        used.extend(w.number.map(|r| r.id));
    }
    assert_eq!(project.wire_numbers.keys().copied().collect::<std::collections::BTreeSet<_>>(), used, "unused: {context}");
    let again = try_load(&project_text(project).unwrap()).unwrap();
    assert_eq!(serde_json::to_value(&again).unwrap(), serde_json::to_value(project).unwrap(), "file: {context}");
}

/// A file whose wire points at a number that is not in the table is refused with a message, so the number is not lost silently.
/// 表に無い線番を指す配線があるファイルは、線番が知らないうちに消えないよう、理由を示して開くのを断る。
#[test]
fn a_file_with_a_missing_number_is_refused() {
    let text = edited_file([Some("7"), None, None], |file| file["wire_numbers"] = json!({}));
    let error = try_load(&text).unwrap_err().to_string();
    assert!(error.contains("線番"), "{error}");
}

/// A number text written by hand on a wire of a saved file is kept, and the other wires of the old number keep theirs.
/// 保存したファイルの配線に手で書いた線番の文字はそのまま残り、元の線番のほかの配線の番号も変わらない。
#[test]
fn a_number_written_by_hand_into_a_file_is_kept() {
    let text = edited_file([Some("7"), Some("7"), None], |file| {
        file_wire(file, 1)["net"] = json!("9");
        file_wire(file, 3)["net"] = json!(" 12 ");
    });
    let project = try_load(&text).unwrap();
    assert_eq!(printed(&project), [(1, "9"), (2, "7"), (3, "12")].map(|(n, t)| (id(n), (t.to_string(), false))).into());
    assert_settled(&project, "hand edit");
}

/// A table entry with a wrong id inside, spaces around its text or the largest order number still opens, and new numbers can be added.
/// 表の1件の中のidが違う、文字の前後に空白がある、発行順が最大の値、というファイルも開け、新しい線番を付けられる。
#[test]
fn a_damaged_table_entry_is_repaired() {
    let text = edited_file([Some("7"), None, None], |file| {
        let entry = file["wire_numbers"].as_object_mut().unwrap().values_mut().next().unwrap();
        entry["id"] = json!(id(77));
        entry["text"] = json!(" 7 ");
        entry["seq"] = json!(u64::MAX);
    });
    let project = try_load(&text).unwrap();
    assert_eq!(printed(&project)[&id(1)].0, "7");
    assert_settled(&project, "repaired");
    let mut engine = Engine::new(project);
    set_number(&mut engine, 3, "8", "manual", false).unwrap();
    assert_settled(engine.project(), "new number");
}

/// Spaces around a number in an old drawing are dropped when it is opened, so saving and opening it again gives the same drawing.
/// 旧図面の線番の前後の空白は開いたときに落とし、保存して開き直しても同じ図面になる。
#[test]
fn spaces_around_an_old_number_do_not_change_the_reopened_drawing() {
    let mut old: Value = serde_json::from_str(FORMAT34).unwrap();
    old["sheets"][0]["entities"][id(3).to_string()]["net"] = json!(" 5 ");
    let project = load(&old.to_string());
    assert_eq!(printed(&project)[&id(3)].0, "5");
    assert_settled(&project, "spaces");
}

/// A net that carried two names keeps the same net name after the old drawing is opened.
/// 2つの名前を持っていたネットの名前は、旧図面を開いた後も変わらない。
#[test]
fn migration_keeps_the_name_of_a_net_with_two_names() {
    let mut old: Value = serde_json::from_str(FORMAT34).unwrap();
    for (n, text) in [(3, "W10"), (4, "W9")] {
        old["sheets"][0]["entities"][id(n).to_string()]["net"] = json!(text);
    }
    let project = load(&old.to_string());
    let sheet = &project.sheets[0];
    let nets = madake_core::netlist::extract_netlist(sheet, &madake_core::symbol::sheet_symbol_defs(sheet));
    let net = nets.iter().find(|n| n.wire_ids.contains(&id(3))).unwrap();
    assert_eq!((net.name.as_str(), net.wire_no.as_deref()), ("W9", Some("W9")));
}

/// A client that does not know the number table can recolour a wire: the number keeps its state, its place in the order and the net name.
/// 線番の表を知らないクライアントが配線の色を変えても、線番の状態・発行順・ネットの名前は変わらない。
#[test]
fn an_older_client_updating_a_wire_keeps_its_number() {
    let mut engine = Engine::new(load(FORMAT34));
    let sheet = engine.project().sheets[0].id;
    let before = engine.project().wire_numbers.clone();
    let mut entity = serde_json::to_value(&engine.project().sheets[0].entities[&id(3)]).unwrap();
    entity.as_object_mut().unwrap().remove("number");
    entity.as_object_mut().unwrap().remove("net_name");
    entity["color"] = json!("blue");
    engine.execute(command(json!({"type": "update_entity", "sheet_id": sheet, "entity": entity}))).unwrap();
    assert_eq!(engine.project().wire_numbers, before);
    entity["net"] = json!("55");
    engine.execute(command(json!({"type": "update_entity", "sheet_id": sheet, "entity": entity}))).unwrap();
    assert_eq!(printed(engine.project())[&id(3)].0, "55");
    assert_settled(engine.project(), "older client");
}

/// A net name copied from the number goes away when a client writes another number on the wire.
/// 線番から写したネットの名前は、配線に別の線番を書くと消える。
#[test]
fn a_name_copied_from_the_number_follows_the_number() {
    let mut engine = Engine::new(load(FORMAT34));
    let sheet = engine.project().sheets[0].id;
    let mut entity = serde_json::to_value(&engine.project().sheets[0].entities[&id(8)]).unwrap();
    assert_eq!(entity["net_name"], json!("N24"));
    entity["net"] = json!("8");
    engine.execute(command(json!({"type": "update_entity", "sheet_id": sheet, "entity": entity}))).unwrap();
    assert_eq!(wire(engine.project(), 8).net_name, None);
}

/// In one batch that adds a wire with a typed number and then numbers the drawing, only the generated number is automatic.
/// 線番を書いた配線の追加と自動採番を1回にまとめても、自動の番号になるのは採番が付けた番号だけ。
#[test]
fn a_typed_number_stays_manual_in_a_batch_with_a_numbering_run() {
    let (mut engine, sheet) = engine_with_chain([None, None, None]);
    engine
        .execute_batch(
            vec![
                command(json!({"type": "add_entity", "sheet_id": sheet, "entity": wire_json(4, (20.0, 90.0), (60.0, 90.0), Some("P1"))})),
                command(json!({"type": "renumber_wires", "mode": "append"})),
            ],
            EditOrigin::User,
        )
        .unwrap();
    assert_eq!(state_of(engine.project(), 4), Some(WireNumberState::Manual));
    assert_eq!(state_of(engine.project(), 1), Some(WireNumberState::Auto));
    assert_settled(engine.project(), "batch");
}

/// Numbering everything again gives a net with two typed numbers, one of them not digits, one new number.
/// すべて振り直すと、手で入力した番号が2つある (片方は数字でない) ネットは、新しい1つの番号になる。
#[test]
fn numbering_everything_replaces_both_typed_numbers_of_a_net() {
    let (mut engine, _) = engine_with_chain([Some("7"), Some("P24"), None]);
    engine.execute(command(json!({"type": "renumber_wires", "mode": "renumber", "start": 100}))).unwrap();
    assert_eq!(printed(engine.project())[&id(1)].0, "100");
    assert_eq!(printed(engine.project())[&id(2)].0, "100");
}

/// The command that puts back the number table is only for undo and is refused from outside.
/// 線番の表を書き戻すコマンドは元に戻す操作だけが使い、外からの指定は断る。
#[test]
fn the_restore_command_is_refused_from_outside() {
    let (mut engine, _) = engine_with_chain([Some("7"), None, None]);
    let entry = engine.project().wire_numbers.values().next().unwrap().clone();
    let forged = json!({"id": entry.id, "text": "9", "state": "manual", "seq": 1});
    let result = engine.execute(command(json!({"type": "restore_wire_numbers", "wires": [],
        "numbers": [{"id": entry.id, "entry": forged}]})));
    assert!(result.is_err());
    assert_settled(engine.project(), "refused");
}

fn set_numbers(sheet: Uuid, numbers: &[(u128, Option<&str>)]) -> Command {
    let numbers: Vec<Value> = numbers.iter().map(|(n, t)| json!({"wire_id": id(*n), "number": t})).collect();
    command(json!({"type": "set_wire_numbers", "sheet_id": sheet, "numbers": numbers}))
}

/// On a net with two numbers, changing the number shown for a wire without its own changes that number and leaves the other one.
/// 2つの線番があるネットで、自分の番号を持たない配線に表示された線番を変更すると、その線番だけが変わり、もう一方は残る。
#[test]
fn changing_a_borrowed_number_changes_the_number_that_was_shown() {
    let (mut engine, sheet) = engine_with_chain([Some("5"), Some("8"), None]);
    let link = wire_json(4, (60.0, 20.0), (60.0, 40.0), None);
    engine.execute(command(json!({"type": "add_entity", "sheet_id": sheet, "entity": link}))).unwrap();
    engine.execute(set_numbers(sheet, &[(4, Some("6"))])).unwrap();
    let texts = [1, 2, 4].map(|n| printed(engine.project())[&id(n)].0.clone());
    assert_eq!(texts, ["6", "8", "6"]);
    assert_settled(engine.project(), "borrowed");
}

/// When one old-style command names two wires of one net with different numbers, each named wire gets the number given for it.
/// 旧形式の1つのコマンドが同じネットの2本の配線に別々の線番を指定すると、それぞれ指定した番号になる。
#[test]
fn each_wire_named_in_one_command_gets_its_own_number() {
    let (mut engine, sheet) = engine_with_chain([None, None, None]);
    engine.execute(set_numbers(sheet, &[(1, Some("5")), (2, Some("6"))])).unwrap();
    assert_eq!(printed(engine.project())[&id(1)].0, "5");
    assert_eq!(printed(engine.project())[&id(2)].0, "6");
    engine.execute(set_numbers(sheet, &[(1, Some("9")), (2, Some("9"))])).unwrap();
    assert_eq!(engine.project().wire_numbers.len(), 1);
    assert_settled(engine.project(), "named");
}

/// Old and new number commands, wire edits and a deletion in one batch leave the table and the wires in agreement, and one undo restores the drawing.
/// 旧形式と新形式の線番のコマンド、配線の更新と削除を1回にまとめても、表と配線は一致し、1回で元に戻る。
#[test]
fn a_batch_mixing_old_and_new_commands_stays_consistent() {
    let (mut engine, sheet) = engine_with_chain([Some("5"), None, Some("8")]);
    let before = serde_json::to_value(engine.project()).unwrap();
    let mut second = serde_json::to_value(&engine.project().sheets[0].entities[&id(2)]).unwrap();
    second["net"] = json!("11");
    engine
        .execute_batch(
            vec![
                command(json!({"type": "update_entity", "sheet_id": sheet, "entity": second})),
                set_numbers(sheet, &[(1, Some("12"))]),
                command(json!({"type": "set_wire_number", "anchors": [id(3)], "text": "13", "state": "issued"})),
                command(json!({"type": "move_entities", "sheet_id": sheet, "ids": [id(3)], "dx": 0.0, "dy": -40.0})),
                set_numbers(sheet, &[(3, Some("14"))]),
                command(json!({"type": "delete_entities", "sheet_id": sheet, "ids": [id(1)]})),
            ],
            EditOrigin::User,
        )
        .unwrap();
    assert_eq!(printed(engine.project())[&id(2)].0, "11");
    assert_eq!(printed(engine.project())[&id(3)].0, "14");
    assert_settled(engine.project(), "mixed");
    engine.undo().unwrap();
    assert_eq!(serde_json::to_value(engine.project()).unwrap(), before);
}

/// Shortening a wire and adding the cut-off piece as a copy keeps the number on both pieces as one entry of the table.
/// 配線を短くして、切り離した部分を写しとして追加すると、両方が同じ1件の線番を持つ。
#[test]
fn a_trimmed_wire_keeps_its_number_on_both_pieces() {
    let (mut engine, sheet) = engine_with_chain([Some("7"), None, None]);
    let mut short = serde_json::to_value(&engine.project().sheets[0].entities[&id(1)]).unwrap();
    let mut rest = short.clone();
    short["points"] = json!([{"x": 20.0, "y": 20.0}, {"x": 30.0, "y": 20.0}]);
    rest["points"] = json!([{"x": 50.0, "y": 20.0}, {"x": 60.0, "y": 20.0}]);
    rest["id"] = json!(id(9));
    engine
        .execute_batch(
            vec![
                command(json!({"type": "update_entity", "sheet_id": sheet, "entity": short})),
                command(json!({"type": "add_entity", "sheet_id": sheet, "entity": rest})),
            ],
            EditOrigin::User,
        )
        .unwrap();
    assert_eq!((wire(engine.project(), 1).net.as_deref(), wire(engine.project(), 9).net.as_deref()), (Some("7"), Some("7")));
    assert_eq!(engine.project().wire_numbers.len(), 1);
    assert_settled(engine.project(), "trim");
}

/// 抵抗2個を番号付きの2本の配線でつないだ図面。
fn two_resistors(fixed: bool) -> (Engine, Uuid) {
    let mut engine = Engine::new(Project::new("t"));
    let sheet = engine.project().sheets[0].id;
    let defs = madake_core::symbol::builtin_symbols();
    let mut ends = Vec::new();
    for (n, x, y) in [(11, 80.0, 80.0), (12, 160.0, 120.0)] {
        let part = json!({"kind": "symbol", "id": id(n), "symbol_id": "resistor", "at": {"x": x, "y": y}, "rotation": 0,
            "mirror": false, "reference": format!("R{n}"), "value": "", "attrs": {}});
        engine.execute(command(json!({"type": "add_entity", "sheet_id": sheet, "entity": part}))).unwrap();
        let mut pins: Vec<(f64, f64)> = madake_core::route::pin_points(&engine.project().sheets[0], &defs)
            .into_iter()
            .filter(|p| p.entity == id(n))
            .map(|p| (p.pos.x, p.pos.y))
            .collect();
        pins.sort_by(|a, b| a.partial_cmp(b).unwrap());
        ends.push(pins);
    }
    let (from, to) = (*ends[0].last().unwrap(), ends[1][0]);
    let corner = (from.0 + 10.0, from.1 - 30.0);
    let path = [from, (from.0 + 10.0, from.1), corner, (to.0 - 10.0, corner.1), (to.0 - 10.0, to.1), to];
    for (n, points) in [(1, &path[..3]), (2, &path[2..])] {
        let mut entity = wire_json(n, from, to, Some("7"));
        entity["points"] = points.iter().map(|(x, y)| json!({"x": x, "y": y})).collect();
        entity["net_fixed"] = json!(fixed);
        engine.execute(command(json!({"type": "add_entity", "sheet_id": sheet, "entity": entity}))).unwrap();
    }
    (engine, sheet)
}

/// Re-routing the wires or arranging the parts keeps the number, its fixed mark and its single entry in the table, and one undo restores the drawing.
/// 配線の引き直しと部品の並べ直しで、線番・確定の印・表の1件は変わらず、1回で元に戻る。
#[test]
fn rerouting_and_arranging_keep_the_number() {
    for fixed in [false, true] {
        for arrange in [false, true] {
            let (mut engine, sheet_id) = two_resistors(fixed);
            let before = serde_json::to_value(engine.project()).unwrap();
            let table = engine.project().wire_numbers.clone();
            let sheet = engine.project().sheet(sheet_id).unwrap();
            let defs = madake_core::symbol::sheet_symbol_defs(sheet);
            let (remove, changes, add) = if arrange {
                let template = madake_core::frame_template::for_sheet(engine.project(), sheet);
                let (frame, title_block) = madake_core::arrange::frame_areas(&template, sheet);
                let ctx = madake_core::arrange::ArrangeContext { frame, title_block, ..Default::default() };
                let plan = madake_core::arrange::plan_arrange(sheet, &defs, &Default::default(), &ctx).unwrap();
                let moves = plan.moves.into_iter().map(|(ids, dx, dy)| Command::MoveEntities { sheet_id, ids, dx, dy });
                let updates = plan.updates.into_iter().map(|entity| Command::UpdateEntity { sheet_id, entity });
                (plan.remove, moves.chain(updates).collect(), plan.add)
            } else {
                let plan = madake_core::route::plan_reroute(sheet, &defs, &Default::default(), &[]).unwrap();
                (plan.remove, Vec::new(), plan.add)
            };
            let context = format!("fixed {fixed}, arrange {arrange}");
            assert!(remove.contains(&id(1)) && !add.is_empty(), "{context}: {add:?}");
            let mut commands = vec![Command::DeleteEntities { sheet_id, ids: remove }];
            commands.extend(changes);
            commands.extend(add.into_iter().map(|entity| Command::AddEntity { sheet_id, entity }));
            engine.execute_batch(commands, EditOrigin::User).unwrap();
            assert!(wires(engine.project()).all(|w| w.net.as_deref() == Some("7") && w.net_fixed == fixed), "{context}");
            assert_eq!(engine.project().wire_numbers, table, "{context}");
            assert_settled(engine.project(), &context);
            engine.undo().unwrap();
            assert_eq!(serde_json::to_value(engine.project()).unwrap(), before, "{context}");
        }
    }
}

/// Drafting a function sheet from a numbered drawing leaves the numbers already in the open drawing as they are.
/// 線番のある図面から機能シートを下書きしても、開いている図面の線番は変わらない。
#[test]
fn drafting_a_sheet_keeps_the_numbers_of_the_drawing() {
    let source = include_str!("../../madake-layout/tests/fixtures/draft-source.mdkproj");
    let mut source: Value = serde_json::from_str(source).unwrap();
    for sheet in source["sheets"].as_array_mut().unwrap() {
        for (i, wire) in sheet["entities"].as_object_mut().unwrap().values_mut().filter(|e| e["kind"] == "wire").enumerate() {
            wire["net"] = json!(format!("{}", i + 1));
        }
    }
    let source = load(&source.to_string());
    let (mut engine, _) = engine_with_chain([Some("1"), None, Some("2")]);
    let before = printed(engine.project());
    let request = serde_json::from_value::<madake_core::draft::DraftRequest>(json!({"name": "Sheet A",
        "columns": [["U1", "M1"], ["U2"]], "pins": {"U2": ["1", "2", "3", "4"]}, "power_nets": ["P24X"]}))
    .unwrap();
    let plan = madake_core::draft::plan_function_sheet(&source, engine.project(), &request).unwrap();
    engine.execute(Command::RestoreSheet { index: 1, sheet: Box::new(plan.sheet) }).unwrap();
    let after = printed(engine.project());
    assert!(after.len() > before.len());
    assert!(before.iter().all(|(id, text)| after[id] == *text), "{after:?}");
    assert_settled(engine.project(), "draft");
}

/// The wire list, the terminal chart, the netlist and the labels of the canvas give the same number for a wire that borrows it.
/// 番号を借りる配線の線番は、配線表・端子台の表・ネットリスト・画面の線番で同じになる。
#[test]
fn every_output_shows_the_same_borrowed_number() {
    let mut engine = Engine::new(Project::new("t"));
    let sheet_id = engine.project().sheets[0].id;
    let block = json!({"kind": "symbol", "id": id(20), "symbol_id": "terminal_block_4p", "at": {"x": 100.0, "y": 100.0},
        "rotation": 0, "mirror": false, "reference": "TB1", "value": "", "attrs": {}});
    engine.execute(command(json!({"type": "add_entity", "sheet_id": sheet_id, "entity": block}))).unwrap();
    let defs = madake_core::symbol::sheet_symbol_defs(&engine.project().sheets[0]);
    let pin = madake_core::route::pin_points(&engine.project().sheets[0], &defs)
        .into_iter()
        .min_by(|a, b| (a.pos.x, a.pos.y).partial_cmp(&(b.pos.x, b.pos.y)).unwrap())
        .unwrap();
    let (x, y) = (pin.pos.x, pin.pos.y);
    // 端子に着く配線は番号なし。その先に、先に発行した10と後の9がある (文字の順なら9が勝つ)
    for (n, from, to, net) in [
        (1, (x - 60.0, y), (x - 30.0, y), Some("10")),
        (2, (x - 30.0, y - 30.0), (x - 30.0, y), Some("9")),
        (3, (x - 30.0, y), (x, y), None),
    ] {
        engine.execute(command(json!({"type": "add_entity", "sheet_id": sheet_id, "entity": wire_json(n, from, to, net)}))).unwrap();
    }
    let project = engine.project();
    let sheet = &project.sheets[0];
    let nets = madake_core::netlist::extract_netlist(sheet, &defs);
    let net = nets.iter().find(|n| n.wire_ids.contains(&id(3))).unwrap();
    assert_eq!((net.wire_no.as_deref(), net.name.as_str()), (Some("10"), "10"));
    let labels = madake_core::number_table::number_labels(sheet, &defs);
    let borrowed: Vec<&str> =
        labels.iter().filter(|l| l.borrowing_wire_ids.contains(&id(3))).map(|l| l.number.as_str()).collect();
    assert_eq!(borrowed, ["10"]);
    let chart = madake_core::terminal_chart::terminal_chart(sheet, id(20)).unwrap();
    let numbers: Vec<&str> = chart.rows.iter().map(|r| r.wire_no.as_str()).filter(|n| !n.is_empty()).collect();
    assert_eq!(numbers, ["10"]);
    let rows = madake_core::reports::wire_list_rows(project);
    let count = |number: &str| rows.iter().filter(|r| r.iter().any(|cell| cell == number)).count();
    assert_eq!((count("10"), count("9")), (2, 1), "{rows:?}");
}

/// In one batch, a number typed on a wire just before counts as used: the same text on another net is refused, and a text that was just replaced is free again.
/// 1回にまとめた編集の中でも、直前に配線へ書いた線番は使用中として扱い、別のネットへの同じ番号は断る。書き換えて無くなった番号は使える。
#[test]
fn a_number_typed_earlier_in_the_batch_counts_as_used() {
    let (mut engine, sheet) = engine_with_chain([Some("5"), None, None]);
    let typed = |engine: &Engine, n: u128, text: &str| {
        let mut entity = serde_json::to_value(&engine.project().sheets[0].entities[&id(n)]).unwrap();
        entity["net"] = json!(text);
        command(json!({"type": "update_entity", "sheet_id": sheet, "entity": entity}))
    };
    let set = |n: u128, text: &str| command(json!({"type": "set_wire_number", "anchors": [id(n)], "text": text, "state": "manual"}));
    let refused = vec![typed(&engine, 1, "9"), set(3, "9")];
    assert!(engine.execute_batch(refused, EditOrigin::User).is_err());
    let freed = vec![typed(&engine, 1, "9"), set(3, "5")];
    engine.execute_batch(freed, EditOrigin::User).unwrap();
    assert_eq!(printed(engine.project())[&id(3)].0, "5");
    assert_settled(engine.project(), "typed");
}

struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n
    }
}

/// 端がよく重なる狭い格子の上の、配線と線番に関する編集を1つ作る。
fn random_edit(rng: &mut Rng, project: &Project, next: &mut u128) -> Command {
    let sheet = &project.sheets[rng.below(project.sheets.len())];
    let sheet_id = sheet.id;
    let all: Vec<&Wire> = sheet.entities.values().filter_map(|e| if let Entity::Wire(w) = e { Some(w) } else { None }).collect();
    let some = (!all.is_empty()).then(|| all[rng.below(all.len())]);
    let mut new_id = || {
        *next += 1;
        id(*next)
    };
    let text = |rng: &mut Rng| [None, Some("1"), Some("2"), Some("12"), Some("P24"), Some("COM"), Some(" 2 ")][rng.below(7)];
    let state = |rng: &mut Rng| ["auto", "manual", "issued"][rng.below(3)];
    let at = |rng: &mut Rng| (20.0 + 20.0 * rng.below(4) as f64, 20.0 + 20.0 * rng.below(4) as f64);
    let edit = match (rng.below(23), some) {
        (0..=4, _) | (_, None) => {
            let (from, to) = (at(rng), at(rng));
            let to = if from == to { (from.0 + 20.0, from.1) } else { to };
            let mut wire = wire_json(0, from, to, text(rng));
            wire["id"] = json!(new_id());
            wire["net_fixed"] = json!(rng.below(4) == 0);
            json!({"type": "add_entity", "sheet_id": sheet_id, "entity": wire})
        }
        (5, _) => json!({"type": "add_entity", "sheet_id": sheet_id, "entity": {"kind": "net_label", "id": new_id(),
            "name": (["COM", "GND"][rng.below(2)]), "at": {"x": at(rng).0, "y": at(rng).1}, "rotation": 0}}),
        // 貼り付け (idだけ変えた写し)
        (6, Some(w)) => {
            let mut copy = serde_json::to_value(Entity::Wire(w.clone())).unwrap();
            copy["id"] = json!(new_id());
            json!({"type": "add_entity", "sheet_id": sheet_id, "entity": copy})
        }
        // 更新: 線番を変える、線番の表を知らないクライアント、確定の印
        (7..=9, Some(w)) => {
            let mut entity = serde_json::to_value(Entity::Wire(w.clone())).unwrap();
            if rng.below(2) == 0 {
                entity["net"] = json!(text(rng));
            }
            if rng.below(2) == 0 {
                entity.as_object_mut().unwrap().remove("number");
            }
            entity["net_fixed"] = json!(rng.below(3) == 0);
            json!({"type": "update_entity", "sheet_id": sheet_id, "entity": entity})
        }
        (10, Some(w)) => json!({"type": "delete_entities", "sheet_id": sheet_id, "ids": [w.id]}),
        (11, Some(w)) => json!({"type": "move_entities", "sheet_id": sheet_id, "ids": [w.id], "dx": 20.0, "dy": 0.0}),
        (12..=13, Some(w)) => json!({"type": "set_wire_number", "anchors": [w.id], "text": text(rng).unwrap_or(""),
            "state": state(rng), "allow_duplicate": rng.below(2) == 0}),
        (14..=15, Some(_)) => {
            let numbers: Vec<Value> = (0..2)
                .map(|_| {
                    let text = text(rng);
                    json!({"wire_id": all[rng.below(all.len())].id, "number": text, "fixed": text.map(|_| rng.below(2) == 0)})
                })
                .collect();
            json!({"type": "set_wire_numbers", "sheet_id": sheet_id, "numbers": numbers})
        }
        (16, _) => json!({"type": "renumber_wires", "mode": (["append", "except_manual", "renumber"][rng.below(3)]),
            "sheet_id": (rng.below(2) == 0).then_some(sheet_id)}),
        (17, _) if project.sheets.len() < 4 => {
            if rng.below(2) == 0 {
                json!({"type": "duplicate_sheet", "sheet_id": sheet_id})
            } else {
                let (sheet, _) = madake_core::variants::duplicate_sheet(sheet, "A");
                json!({"type": "restore_sheet", "index": 1, "sheet": sheet})
            }
        }
        (18, _) if project.sheets.len() > 1 => json!({"type": "remove_sheet", "sheet_id": sheet_id}),
        // 発行済みにする・外す
        (19, _) if !project.wire_numbers.is_empty() => {
            let ids: Vec<Uuid> = project.wire_numbers.keys().copied().collect();
            json!({"type": "set_wire_number_state", "ids": [ids[rng.below(ids.len())]], "state": state(rng)})
        }
        // ラベルの名前の変更 (シートをまたぐネットの結び直し)
        (20..=21, _) => {
            let labels = sheet.entities.values().filter(|e| matches!(e, Entity::NetLabel(_))).collect::<Vec<_>>();
            if labels.is_empty() {
                json!({"type": "add_sheet", "id": new_id(), "name": format!("S{}", new_id()), "size": "A3", "orientation": "Landscape"})
            } else {
                let mut label = serde_json::to_value(labels[rng.below(labels.len())]).unwrap();
                label["name"] = json!(["COM", "GND", "L1"][rng.below(3)]);
                json!({"type": "update_entity", "sheet_id": sheet_id, "entity": label})
            }
        }
        // 必ず断られる編集 (まとめた編集の途中で失敗する)
        _ => json!({"type": "delete_entities", "sheet_id": id(0), "ids": []}),
    };
    command(edit)
}

/// Over many generated series of wire edits, in batches, refused batches, undo, redo and reverted agent turns, every wire's number agrees with the table, no unused number stays, and the saved file opens as the same drawing.
/// 自動で作った多数の配線の編集 (まとめた編集・断られた編集・元に戻す・やり直し・エージェントの編集の巻き戻しを含む) のあいだ、配線の線番は常に表と一致し、使わない番号は残らず、保存したファイルは同じ図面として開く。
#[test]
fn the_table_and_the_wires_never_drift_apart() {
    let json = |engine: &Engine| serde_json::to_value(engine.project()).unwrap();
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let mut done = 0;
    for series in 0..40 {
        let mut engine = Engine::new(Project::new("t"));
        let mut next = 1000;
        for step in 0..60 {
            let count = 1 + rng.below(4) * rng.below(2);
            let commands: Vec<Command> = (0..count).map(|_| random_edit(&mut rng, engine.project(), &mut next)).collect();
            let context = format!("series {series} step {step}: {commands:?}");
            let before = json(&engine);
            let depth = engine.undo_depth();
            let origin = [EditOrigin::User, EditOrigin::Agent][rng.below(2)];
            if engine.execute_batch(commands, origin).is_err() {
                assert_eq!(json(&engine), before, "{context}");
                continue;
            }
            done += 1;
            assert_settled(engine.project(), &context);
            if engine.undo_depth() > depth {
                let after = json(&engine);
                engine.undo().unwrap();
                assert_eq!(json(&engine), before, "undo: {context}");
                assert_settled(engine.project(), &context);
                engine.redo().unwrap();
                assert_eq!(json(&engine), after, "redo: {context}");
                assert_settled(engine.project(), &context);
            }
            if rng.below(8) == 0 {
                let before = json(&engine);
                let depth = engine.undo_depth();
                let start = depth.saturating_sub(6);
                if engine.revert_range(start, depth, EditOrigin::Agent).is_ok() && engine.undo_depth() > depth {
                    assert_settled(engine.project(), &format!("revert after {context}"));
                    engine.undo().unwrap();
                }
                assert_eq!(json(&engine), before, "undo of revert after {context}");
            }
        }
    }
    assert!(done > 1000, "{done}");
}

//! 機能 (=) と位置 (+)、参照記号の形式、接頭文字の設定 (設計 `2026-12-25-device-model-design.md` の段階5)。

use std::collections::BTreeMap;

use madake_base::device::{DeviceId, DeviceTag, PrefixSet, TagAspects, TagStyle};
use madake_base::model::{Entity, Project, SimCase, SymbolInstance};
use madake_base::{Command, EditOrigin, Engine, SheetId};
use serde_json::json;
use uuid::Uuid;

fn sym(n: u128, symbol_id: &str, reference: &str, value: &str, y: f64, attrs: &[(&str, &str)]) -> Entity {
    let attrs: BTreeMap<&str, &str> = attrs.iter().copied().collect();
    serde_json::from_value(json!({"kind": "symbol", "id": Uuid::from_u128(n), "symbol_id": symbol_id,
        "at": {"x": 100.0, "y": y}, "reference": reference, "value": value, "attrs": attrs}))
    .unwrap()
}

fn engine() -> (Engine, SheetId) {
    let engine = Engine::new(Project::new("aspects"));
    let sheet = engine.project().sheets[0].id;
    (engine, sheet)
}

fn add(e: &mut Engine, sheet_id: SheetId, entity: Entity) {
    e.execute(Command::AddEntity { sheet_id, entity }).unwrap();
}

fn get(e: &Engine, n: u128) -> SymbolInstance {
    e.project()
        .sheets
        .iter()
        .find_map(|s| match s.entities.get(&Uuid::from_u128(n)) {
            Some(Entity::Symbol(s)) => Some(s.clone()),
            _ => None,
        })
        .expect("symbol")
}

fn device(e: &Engine, n: u128) -> DeviceId {
    get(e, n).device.expect("device")
}

fn refs(e: &Engine, ids: &[u128]) -> Vec<String> {
    ids.iter().map(|n| get(e, *n).reference).collect()
}

fn text(e: &Engine) -> String {
    serde_json::to_string(e.project()).unwrap()
}

fn tag(function: &str, location: &str, product: &str) -> DeviceTag {
    DeviceTag { function: function.into(), location: location.into(), product: product.into() }
}

fn retag(id: DeviceId, tag: DeviceTag) -> Command {
    Command::UpdateDevice { id, tag: Some(tag), parts: None, description: None, attrs: None, tag_fixed: None }
}

fn style(style: TagStyle) -> Command {
    Command::SetTagStyle { style, prefix_set: None }
}

fn undo_redo_is_exact(e: &mut Engine, before: &str) {
    let after = text(e);
    e.undo().unwrap();
    assert_eq!(text(e), before, "undo");
    e.redo().unwrap();
    assert_eq!(text(e), after, "redo");
}

/// コイル1・a接点2 (K1)、コイル11・a接点12 (K2)。
fn relays() -> (Engine, SheetId) {
    let (mut e, s) = engine();
    add(&mut e, s, sym(1, "relay_coil", "K1", "DEMO-1A", 20.0, &[("contact_config", "1NO")]));
    add(&mut e, s, sym(2, "relay_contact_no", "K1", "", 40.0, &[]));
    add(&mut e, s, sym(11, "relay_coil", "K2", "DEMO-1A", 80.0, &[("contact_config", "1NO")]));
    add(&mut e, s, sym(12, "relay_contact_no", "K2", "", 100.0, &[]));
    (e, s)
}

/// K1を+MP1と+MP2の2台にする (K2をK1へ変える)。
fn split_k1() -> (Engine, SheetId) {
    let (mut e, s) = relays();
    let (first, second) = (device(&e, 1), device(&e, 11));
    e.execute(retag(first, tag("", "MP1", "K1"))).unwrap();
    e.execute(retag(second, tag("", "MP2", "K1"))).unwrap();
    (e, s)
}

/// With the default style, adding function and location keeps the reference on the drawing as it was.
/// 既定の形式では、機能と位置を入力しても図面の参照記号は変わりません。
#[test]
fn plain_style_prints_the_reference_only() {
    let (mut e, _) = relays();
    let id = device(&e, 1);
    e.execute(retag(id, tag("A1", "MP1", "K1"))).unwrap();
    assert_eq!(refs(&e, &[1, 2]), ["K1", "K1"]);
}

/// Choosing the style with function and location rewrites every reference, leaving out empty parts, and undo restores the drawing.
/// 「機能と位置を付ける」に変更すると参照記号が入力済みの機能と位置を付けた表示になり、元に戻すと元の内容になります。
#[test]
fn the_aspect_style_rewrites_every_reference_and_undoes() {
    let (mut e, _) = relays();
    let id = device(&e, 1);
    e.execute(retag(id, tag("A1", "MP1", "K1"))).unwrap();
    let before = text(&e);
    e.execute(style(TagStyle::Aspects)).unwrap();
    assert_eq!(refs(&e, &[1, 2, 11, 12]), ["=A1+MP1-K1", "=A1+MP1-K1", "-K2", "-K2"]);
    assert_eq!(device(&e, 2), id);
    undo_redo_is_exact(&mut e, &before);
}

/// Changing the location in the aspect style rewrites the references, and the study cases follow.
/// 「機能と位置を付ける」の形式で位置を変更すると、参照記号と計算ケースの指定も変わります。
#[test]
fn a_new_location_is_printed_and_followed_by_study_cases() {
    let (mut e, _) = relays();
    let case = SimCase {
        id: Uuid::new_v4(),
        name: "c".into(),
        open_switches: vec!["K1".into()],
        overrides: Default::default(),
        faults: vec![],
        operated: vec![],
    };
    e.execute(Command::SetSimCase { case, at: None }).unwrap();
    e.execute(style(TagStyle::Aspects)).unwrap();
    assert_eq!(e.project().sim_cases[0].open_switches, ["-K1"]);
    let before = text(&e);
    e.execute(retag(device(&e, 1), tag("", "MP1", "K1"))).unwrap();
    assert_eq!(refs(&e, &[1, 2]), ["+MP1-K1", "+MP1-K1"]);
    assert_eq!(e.project().sim_cases[0].open_switches, ["+MP1-K1"]);
    undo_redo_is_exact(&mut e, &before);
}

/// In the aspect style a reference typed without signs joins the device with that reference, and a full one is read back into its parts.
/// 「機能と位置を付ける」の形式では、記号の無い参照記号で同じ参照記号のデバイスに入り、記号付きの文字は機能と位置に分けて読みます。
#[test]
fn typed_references_are_read_in_the_aspect_style() {
    let (mut e, s) = relays();
    e.execute(style(TagStyle::Aspects)).unwrap();
    e.execute(retag(device(&e, 1), tag("", "MP1", "K1"))).unwrap();
    add(&mut e, s, sym(3, "relay_contact_no", "K1", "", 60.0, &[]));
    assert_eq!(get(&e, 3).reference, "+MP1-K1");
    assert_eq!(device(&e, 3), device(&e, 1));
    add(&mut e, s, sym(4, "resistor", "=B2+FD1-R7", "", 120.0, &[]));
    assert_eq!(e.project().devices[&device(&e, 4)].tag, tag("B2", "FD1", "R7"));
    assert_eq!(get(&e, 4).reference, "=B2+FD1-R7");
}

/// A new part gets the next number counted over references of every function and location.
/// 新しい部品の番号は、機能と位置に関係なく、すべての参照記号の次の番号になります。
#[test]
fn numbering_counts_references_with_aspects() {
    let (mut e, s) = relays();
    e.execute(retag(device(&e, 11), tag("A1", "MP1", "K2"))).unwrap();
    e.execute(style(TagStyle::Aspects)).unwrap();
    add(&mut e, s, sym(5, "relay_coil", "", "", 140.0, &[]));
    assert_eq!(get(&e, 5).reference, "-K3");
}

/// The same reference is allowed in two locations, and the same function, location and reference twice is refused.
/// 位置が違えば同じ参照記号を使用でき、機能・位置・参照記号がすべて同じデバイスは作成できません。
#[test]
fn the_identity_of_a_device_is_the_triple() {
    let (mut e, _) = split_k1();
    assert_eq!(refs(&e, &[1, 2, 11, 12]), ["K1"; 4]);
    assert_ne!(device(&e, 2), device(&e, 12));
    let before = text(&e);
    let err = e.execute(retag(device(&e, 11), tag("", "MP1", "K1"))).unwrap_err().to_string();
    assert!(err.contains("+MP1-K1 は別のデバイスで使用しています"), "{err}");
    assert_eq!(text(&e), before);
}

/// Function and location that contain =, + or - are refused.
/// 機能と位置に =、+、- を含む文字は入力できません。
#[test]
fn signs_are_refused_in_function_and_location() {
    let (mut e, _) = relays();
    let id = device(&e, 1);
    let before = text(&e);
    for (bad, field) in [(tag("A1-2", "", "K1"), "機能"), (tag("=A", "", "K1"), "機能"), (tag("", "MP+1", "K1"), "位置")] {
        let err = e.execute(retag(id, bad)).unwrap_err().to_string();
        assert!(err.contains(&format!("{field}に使用できない文字があります。=、+、- を除いて入力してください。")), "{err}");
    }
    assert_eq!(text(&e), before);
}

/// Going back to reference only is refused while two devices would print the same reference.
/// 参照記号だけでは区別できないデバイスがある間は、「参照記号だけ」に変更できません。
#[test]
fn plain_style_is_refused_while_references_repeat() {
    let (mut e, _) = split_k1();
    e.execute(style(TagStyle::Aspects)).unwrap();
    assert_eq!(refs(&e, &[1, 11]), ["+MP1-K1", "+MP2-K1"]);
    let before = text(&e);
    let err = e.execute(style(TagStyle::Plain)).unwrap_err().to_string();
    assert!(err.contains("区別できない部品が 1 組あります (+MP1-K1 と +MP2-K1)"), "{err}");
    assert_eq!(text(&e), before);
}

/// Two relays with one reference in two locations keep their own contacts, parts list count and no duplicate error.
/// 位置の違う同じ参照記号のリレーは、接点表と部品表の台数が分かれ、重複の指摘も出ません。
#[test]
fn devices_in_two_locations_are_never_merged() {
    let (e, _) = split_k1();
    let found = madake_base::verify::verify_project(e.project());
    assert!(found.iter().all(|d| d.code != "device.tag_duplicate" && d.code != "erc.duplicate_reference"), "{found:?}");
    let relays = madake_base::relay_xref::relay_devices(e.project());
    assert_eq!(relays.iter().map(|d| (d.coils.len(), d.contacts.len())).collect::<Vec<_>>(), [(1, 1), (1, 1)]);
    let bom = madake_base::reports::bom_rows(e.project());
    let row = bom.iter().find(|r| r.iter().any(|c| c == "DEMO-1A")).expect("relay row");
    assert!(row.iter().any(|c| c == "2"), "{row:?}");
}

/// With the Japanese prefix set, new contactors, relays, breakers and lamps start with MC, CR, MCCB and PL, and placed parts keep theirs.
/// 「日本の慣用」では、新しい電磁接触器・リレー・遮断器・表示灯の接頭文字が MC・CR・MCCB・PL になり、配置済みの部品は変わりません。
#[test]
fn the_japanese_prefix_set_numbers_new_parts_only() {
    let (mut e, s) = relays();
    let before = text(&e);
    e.execute(Command::SetTagStyle { style: TagStyle::Plain, prefix_set: Some(PrefixSet::Japanese) }).unwrap();
    assert_eq!(refs(&e, &[1, 11]), ["K1", "K2"]);
    undo_redo_is_exact(&mut e, &before);
    for (n, symbol) in [(20, "contactor_3p"), (21, "relay_coil"), (22, "breaker_3p"), (23, "lamp"), (24, "resistor")] {
        add(&mut e, s, sym(n, symbol, "", "", 200.0 + n as f64, &[]));
    }
    assert_eq!(refs(&e, &[20, 21, 22, 23, 24]), ["MC1", "CR1", "MCCB1", "PL1", "R1"]);
}

/// Setting the location of several devices in one operation is one undo step.
/// 複数のデバイスの位置をまとめて変更する操作は、1回で元に戻せます。
#[test]
fn several_devices_change_in_one_step() {
    let (mut e, _) = relays();
    let before = text(&e);
    let cmds = vec![retag(device(&e, 1), tag("", "MP1", "K1")), retag(device(&e, 11), tag("", "MP1", "K2"))];
    e.execute_batch(cmds, EditOrigin::User).unwrap();
    e.undo().unwrap();
    assert_eq!(text(&e), before);
}

/// A file with the aspect style opens as it was saved.
/// 「機能と位置を付ける」の図面は、保存した内容のまま開きます。
#[test]
fn an_aspect_project_reloads_unchanged() {
    let (mut e, _) = split_k1();
    e.execute(style(TagStyle::Aspects)).unwrap();
    let mut project: Project = serde_json::from_str(&text(&e)).unwrap();
    madake_base::device_table::normalize(&mut project);
    assert_eq!(serde_json::to_string(&project).unwrap(), text(&e));
}

fn move_to(sheet_id: SheetId, n: u128, reference: &str, aspects: Option<(&str, &str)>) -> Command {
    let aspects = aspects.map(|(f, l)| TagAspects { function: f.into(), location: l.into() });
    Command::MoveToDevice { sheet_id, entity_id: Uuid::from_u128(n), reference: reference.into(), aspects }
}

/// With K1 at two locations, a new contact typed as K1 joins neither of them by chance: it is a separate device without a location.
/// 参照記号がK1の部品が2つの位置にあるとき、K1と入力した新しい接点は、どちらにも黙って入らず、位置の無い別の部品になる。
#[test]
fn an_ambiguous_reference_never_joins_a_device_by_chance() {
    let (mut e, s) = split_k1();
    let before = text(&e);
    let (first, second) = (device(&e, 1), device(&e, 11));
    add(&mut e, s, sym(3, "relay_contact_no", "K1", "", 140.0, &[]));
    let added = device(&e, 3);
    assert!(![first, second].contains(&added), "黙って入った");
    assert_eq!(e.project().devices[&added].tag, tag("", "", "K1"), "機能と位置の無い別のデバイス");
    undo_redo_is_exact(&mut e, &before);
}

/// The full name printed in the reports can be typed as it is, and the drawing goes on showing the reference alone.
/// 帳票に出る「+MP2-K1」をそのまま入力するとその部品に入り、図面の表示は参照記号だけのままになる。
#[test]
fn a_name_copied_from_a_report_finds_the_device() {
    let (mut e, s) = split_k1();
    let second = device(&e, 11);
    e.execute(Command::DeleteEntities { sheet_id: s, ids: vec![Uuid::from_u128(12)] }).unwrap();
    let before = text(&e);
    add(&mut e, s, sym(3, "relay_contact_no", "+MP2-K1", "", 140.0, &[]));
    assert_eq!((device(&e, 3), get(&e, 3).reference.as_str()), (second, "K1"));
    undo_redo_is_exact(&mut e, &before);
}

/// Moving one contact to K1 asks for the location while K1 is used at two of them, and moves it in one step when the location is given.
/// K1が2つの位置にあるときに接点だけをK1へ移すと、機能と位置の指定を求める。指定すると1回の操作で移る。
#[test]
fn moving_a_contact_to_an_ambiguous_reference_needs_the_location() {
    let (mut e, s) = split_k1();
    add(&mut e, s, sym(21, "relay_coil", "K3", "DEMO-1A", 150.0, &[("contact_config", "2NO")]));
    add(&mut e, s, sym(22, "relay_contact_no", "K3", "", 170.0, &[]));
    e.execute(Command::DeleteEntities { sheet_id: s, ids: vec![Uuid::from_u128(12)] }).unwrap();
    let before = text(&e);
    let refused = e.execute(move_to(s, 22, "K1", None)).unwrap_err().to_string();
    assert!(refused.contains("+MP1-K1、+MP2-K1"), "{refused}");
    assert_eq!(text(&e), before);
    e.execute(move_to(s, 22, "K1", Some(("", "MP2")))).unwrap();
    assert_eq!((device(&e, 22), get(&e, 22).reference.as_str()), (device(&e, 11), "K1"));
    undo_redo_is_exact(&mut e, &before);
}

/// Moving one contact to a reference and location nobody uses makes that device in the same step.
/// 接点だけを、使われていない参照記号と位置へ移すと、その機能と位置を持つ部品が同じ操作で作られる。
#[test]
fn moving_a_contact_to_a_new_location_is_one_step() {
    let (mut e, s) = split_k1();
    let first = device(&e, 1);
    let before = text(&e);
    e.execute(move_to(s, 2, "K1", Some(("A1", "MP3")))).unwrap();
    assert_eq!(device(&e, 1), first);
    assert_eq!(e.project().devices[&first].tag, tag("", "MP1", "K1"), "残りの部品は変わらない");
    assert_eq!(e.project().devices[&device(&e, 2)].tag, tag("A1", "MP3", "K1"));
    undo_redo_is_exact(&mut e, &before);
    let refused = e.execute(move_to(s, 2, "K1", Some(("A+1", "")))).unwrap_err().to_string();
    assert!(refused.contains("機能に使用できない文字があります"), "{refused}");
}

/// A copied relay keeps the location of the original, in both display styles, and two copied relays stay two.
/// 複写したリレーは元の位置を引き継ぎ、位置の違うK1を2台まとめて複写しても2台のままになる。
#[test]
fn copies_keep_the_location_of_the_original() {
    for aspects in [false, true] {
        let (mut e, s) = split_k1();
        if aspects {
            e.execute(style(TagStyle::Aspects)).unwrap();
        }
        let before = text(&e);
        e.execute(Command::DuplicateSheet { sheet_id: s, name: None }).unwrap();
        let mut tags: Vec<String> = e.project().devices.values().map(|d| d.tag.designation()).collect();
        tags.sort();
        assert_eq!(tags, ["+MP1-K1", "+MP1-K2", "+MP2-K1", "+MP2-K2"], "aspects: {aspects}");
        undo_redo_is_exact(&mut e, &before);
    }
}

fn pointers(e: &Engine) -> (String, bool, String, bool, String, Vec<String>) {
    let p = e.project();
    let all = || p.sheets.iter().flat_map(|s| s.entities.values());
    let footprint = all().find_map(|x| match x {
        Entity::Footprint(f) => Some(f.clone()),
        _ => None,
    });
    let footprint = footprint.unwrap();
    let plc = p.plc_assignments[0].clone();
    let mate = get(e, 31).attrs["mates_with"].clone();
    (footprint.reference, footprint.device.is_some(), plc.module_ref, plc.device.is_some(), mate, p.sim_cases[0].open_switches.clone())
}

/// 盤の部品K1、PLC割付PLC1、相手がCN1のコネクタ、計算ケースのK1を持つ図面。どれも位置MP1のデバイスを指す。
fn pointed() -> (Engine, SheetId) {
    let (mut e, s) = relays();
    for (n, id, reference, y) in [
        (41, "plc_di_8p", "PLC1", 200.0),
        (42, "plc_di_8p", "PLC2", 260.0),
        (32, "connector_3p", "CN1", 320.0),
        (33, "connector_3p", "CN2", 360.0),
    ] {
        add(&mut e, s, sym(n, id, reference, "", y, &[]));
    }
    add(&mut e, s, sym(31, "connector_3p", "CN9", "", 400.0, &[("mates_with", "CN1")]));
    let plc = json!([{"id": Uuid::from_u128(90), "module_ref": "PLC1", "address": "X0"}]);
    e.execute(Command::SetPlcAssignments { assignments: serde_json::from_value(plc).unwrap() }).unwrap();
    let case = json!({"id": Uuid::from_u128(91), "name": "c", "open_switches": ["K1"], "overrides": {}, "faults": []});
    e.execute(Command::SetSimCase { case: serde_json::from_value(case).unwrap(), at: None }).unwrap();
    let panel = json!({"type": "add_sheet", "name": "panel", "size": "A3", "orientation": "Landscape", "kind": "panel"});
    e.execute(serde_json::from_value(panel).unwrap()).unwrap();
    let sheet = e.project().sheets[1].id;
    let footprint = json!({"kind": "footprint", "id": Uuid::from_u128(92), "at": {"x": 50.0, "y": 50.0},
        "w": 20.0, "h": 40.0, "reference": "K1", "part_no": "DEMO"});
    add(&mut e, sheet, serde_json::from_value(footprint).unwrap());
    for n in [1, 41, 32] {
        let id = device(&e, n);
        let product = e.project().devices[&id].tag.product.clone();
        e.execute(retag(id, tag("", "MP1", &product))).unwrap();
    }
    (e, s)
}

/// When a second K1 appears at another location, the panel part, PLC table, mating connector and study case go on pointing at the first one by its full name, and return to the short name when it is unique again.
/// 別の位置に2台目のK1ができると、盤の部品、PLC割付、相手のコネクタ、計算ケースは、元のK1を「+MP1-K1」で指し続ける。1台に戻ると「K1」に戻る。
#[test]
fn what_points_at_a_device_by_name_keeps_pointing_at_it() {
    let (mut e, _) = pointed();
    let short = ("K1".to_string(), true, "PLC1".to_string(), true, "CN1".to_string(), vec!["K1".to_string()]);
    let full = |l: &str| {
        let n = |p: &str| format!("+{l}-{p}");
        (n("K1"), true, n("PLC1"), true, n("CN1"), vec![n("K1")])
    };
    assert_eq!(pointers(&e), short);
    let before = text(&e);
    let second = [(11, "K1"), (42, "PLC1"), (33, "CN1")];
    let commands = second.map(|(n, product)| retag(device(&e, n), tag("", "MP2", product))).to_vec();
    e.execute_batch(commands, EditOrigin::User).unwrap();
    assert_eq!(pointers(&e), full("MP1"));
    undo_redo_is_exact(&mut e, &before);
    // 指しているデバイスの位置を変える
    let commands = [1, 41, 32].map(|n| {
        let id = device(&e, n);
        retag(id, tag("", "MP3", &e.project().devices[&id].tag.product.clone()))
    });
    e.execute_batch(commands.to_vec(), EditOrigin::User).unwrap();
    assert_eq!(pointers(&e), full("MP3"));
    // 形式を往復しても同じデバイスを指す
    e.execute(style(TagStyle::Aspects)).unwrap();
    assert_eq!(pointers(&e), full("MP3"));
    e.undo().unwrap();
    let commands = second.map(|(n, product)| retag(device(&e, n), tag("", "MP2", &format!("{product}9")))).to_vec();
    e.execute_batch(commands, EditOrigin::User).unwrap();
    assert_eq!(pointers(&e), short);
}

/// Swapping the locations of two relays in one step takes the study case and the panel part along with their own relay.
/// 2台のK1の位置を1回の操作で入れ替えても、計算ケースと盤の部品は、それぞれ元のリレーを指す。
#[test]
fn swapping_two_locations_keeps_every_pointer_on_its_own_device() {
    let (mut e, _) = pointed();
    let (first, second) = (device(&e, 1), device(&e, 11));
    e.execute(retag(second, tag("", "MP2", "K1"))).unwrap();
    let before = text(&e);
    // 使用中の名前には変えられないので、1台を空いた位置へよけてから入れ替える
    let swap = [(first, "MP9"), (second, "MP1"), (first, "MP2")].map(|(id, l)| retag(id, tag("", l, "K1")));
    e.execute_batch(swap.to_vec(), EditOrigin::User).unwrap();
    let (footprint, _, _, _, _, case) = pointers(&e);
    assert_eq!((footprint.as_str(), case), ("+MP2-K1", vec!["+MP2-K1".to_string()]));
    let panel = e.project().sheets[1].entities.values().find_map(|x| match x {
        Entity::Footprint(f) => f.device,
        _ => None,
    });
    assert_eq!(panel, Some(first));
    undo_redo_is_exact(&mut e, &before);
}

/// Copying a sheet with two connector pairs that share a reference pairs each copy with the copied partner at the same location.
/// 参照記号が同じで位置の違う嵌合コネクタのあるシートを複製すると、複製したコネクタは、同じ位置の複製した相手と組になる。
#[test]
fn copied_connectors_pair_with_the_copied_partner() {
    let (mut e, _) = pointed();
    e.execute(retag(device(&e, 33), tag("", "MP2", "CN1"))).unwrap();
    assert_eq!(get(&e, 31).attrs["mates_with"], "+MP1-CN1");
    let s = e.project().sheets[0].id;
    e.execute(Command::DuplicateSheet { sheet_id: s, name: None }).unwrap();
    let copy = &e.project().sheets[1];
    let symbols: Vec<&SymbolInstance> = copy.entities.values().filter_map(|x| match x {
        Entity::Symbol(s) => Some(s),
        _ => None,
    }).collect();
    let mate = symbols.iter().find_map(|s| s.attrs.get("mates_with")).unwrap();
    let partner = symbols
        .iter()
        .filter_map(|s| e.project().devices.get(&s.device?))
        .find(|d| d.tag.location == "MP1" && d.tag.product.starts_with("CN"))
        .unwrap();
    assert_ne!(partner.tag.product, "CN1");
    assert!([partner.tag.designation(), partner.tag.product.clone()].contains(mate), "{mate}: {:?}", partner.tag);
}

/// Two contacts without a coil that share a reference in two locations stay two devices when other parts are edited, copied or removed.
/// 位置の違う同じ参照記号の接点は、コイルが無くても、ほかの部品の追加や削除で1つのデバイスにまとまらない。
#[test]
fn contacts_in_two_locations_are_not_joined_by_later_edits() {
    let (mut e, s) = engine();
    add(&mut e, s, sym(1, "relay_contact_no", "K1", "", 20.0, &[]));
    add(&mut e, s, sym(2, "relay_contact_no", "K2", "", 40.0, &[]));
    e.execute(retag(device(&e, 1), tag("", "MP1", "K1"))).unwrap();
    e.execute(retag(device(&e, 2), tag("", "MP2", "K1"))).unwrap();
    let before = text(&e);
    add(&mut e, s, sym(3, "relay_contact_no", "K1", "", 60.0, &[]));
    e.execute(Command::DeleteEntities { sheet_id: s, ids: vec![Uuid::from_u128(3)] }).unwrap();
    assert_ne!(device(&e, 1), device(&e, 2));
    let place = |n| e.project().devices[&device(&e, n)].tag.designation();
    assert_eq!([place(1), place(2)], ["+MP1-K1", "+MP2-K1"]);
    assert_eq!(text(&e), before);
}

/// The chart of a terminal strip drawn with two symbols is headed by its location when another strip has the same reference.
/// 2つのシンボルで描いた端子台の端子台表は、同じ参照記号の端子台が別の位置にあると、位置を付けた名前になる。
#[test]
fn a_strip_drawn_with_two_symbols_is_named_by_its_location() {
    let (mut e, s) = engine();
    add(&mut e, s, sym(1, "terminal_block_4p", "TB1", "", 20.0, &[]));
    add(&mut e, s, sym(2, "terminal_block_4p", "TB1", "", 80.0, &[("strip_poles", "5-8")]));
    add(&mut e, s, sym(3, "terminal_block_4p", "TB2", "", 140.0, &[]));
    assert_eq!(device(&e, 1), device(&e, 2), "one strip");
    let name = |e: &Engine| {
        let chart = madake_base::terminal_chart::terminal_chart_in_project(e.project(), Uuid::from_u128(1)).unwrap();
        assert_eq!(chart.symbols, 2);
        chart.reference
    };
    assert_eq!(name(&e), "TB1");
    e.execute(retag(device(&e, 1), tag("", "MP1", "TB1"))).unwrap();
    e.execute(retag(device(&e, 3), tag("", "MP2", "TB1"))).unwrap();
    assert_eq!(name(&e), "+MP1-TB1");
}

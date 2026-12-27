//! 機能 (=) と位置 (+)、参照記号の形式、接頭文字の設定 (設計 `2026-12-25-device-model-design.md` の段階5)。

use std::collections::BTreeMap;

use madake_base::device::{DeviceId, DeviceTag, PrefixSet, TagStyle};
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

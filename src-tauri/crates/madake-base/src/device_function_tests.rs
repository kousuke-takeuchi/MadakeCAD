//! 機能と端子番号 (機器モデルの段階3) のエンジンを通した振る舞い。

use std::collections::BTreeMap;

use uuid::Uuid;

use crate::command::{Command, EditOrigin, Engine};
use crate::device::{DeviceId, Function, FunctionKind, FunctionOrigin};
use crate::geometry::Point;
use crate::model::*;

fn uid(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

fn symbol(n: u128, symbol_id: &str, reference: &str, x: f64, attrs: &[(&str, &str)]) -> Entity {
    Entity::Symbol(SymbolInstance {
        device: None,
        function: None,
        id: uid(n),
        symbol_id: symbol_id.into(),
        at: Point::new(x, 50.0),
        rotation: 0,
        mirror: false,
        reference: reference.into(),
        value: String::new(),
        attrs: attrs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
    })
}

fn coil(n: u128, config: &str) -> Entity {
    symbol(n, "relay_coil", "K1", 20.0, &[("contact_config", config)])
}
fn no(n: u128, x: f64) -> Entity {
    symbol(n, "relay_contact_no", "K1", x, &[])
}
fn nc(n: u128, x: f64) -> Entity {
    symbol(n, "relay_contact_nc", "K1", x, &[])
}

fn engine() -> Engine {
    let mut project = Project::new("t");
    project.sheets[0].id = uid(0xF000);
    Engine::new(project)
}

fn sheet(e: &Engine) -> SheetId {
    e.project().sheets[0].id
}

fn add(e: &mut Engine, entity: Entity) {
    let sheet_id = sheet(e);
    e.execute(Command::AddEntity { sheet_id, entity }).unwrap();
}

fn get(e: &Engine, n: u128) -> &SymbolInstance {
    e.project()
        .sheets
        .iter()
        .find_map(|s| match s.entities.get(&uid(n)) {
            Some(Entity::Symbol(s)) => Some(s),
            _ => None,
        })
        .expect("symbol")
}

/// 端子の表記 (ピン番号順にカンマでつなぐ)。
fn pins(e: &Engine, n: u128) -> String {
    let s = get(e, n);
    let def = crate::symbol::resolve_symbol(&s.symbol_id).unwrap();
    let labels = crate::conn::PinLabels::of(&e.project().devices, s, Some(&def));
    def.pins.iter().map(|p| labels.display(&p.number)).collect::<Vec<_>>().join(",")
}

fn json<T: serde::Serialize>(v: &T) -> serde_json::Value {
    serde_json::to_value(v).unwrap()
}

fn device_of(e: &Engine, n: u128) -> DeviceId {
    get(e, n).device.expect("device")
}

fn map(e: &Engine) -> Vec<String> {
    crate::relay_xref::relay_devices(e.project())[0].contact_map().into_iter().map(|r| r.terminals).collect()
}

fn codes(e: &Engine) -> Vec<String> {
    crate::relay_xref::relay_diagnostics(e.project()).into_iter().map(|d| d.code).collect()
}

/// Each contact of a relay with a contact configuration takes its own terminals: 13-14, 23-24, 31-32.
/// 接点構成のあるリレーは、接点ごとに別の端子番号 (13-14、23-24、31-32) になります。
#[test]
fn each_contact_takes_its_own_terminals() {
    let mut e = engine();
    add(&mut e, coil(1, "2NO+1NC"));
    add(&mut e, no(2, 60.0));
    add(&mut e, no(3, 100.0));
    add(&mut e, nc(4, 140.0));
    assert_eq!([pins(&e, 1), pins(&e, 2), pins(&e, 3), pins(&e, 4)], ["A1,A2", "13,14", "23,24", "31,32"]);
    assert_eq!(map(&e), ["13-14", "23-24", "31-32"]);
}

/// Adding, moving or deleting a contact leaves the numbers of the other contacts as they are, and undo restores them.
/// 接点の追加・移動・削除をしても、ほかの接点の番号は変わらず、元に戻すと元の番号になります。
#[test]
fn other_contacts_keep_their_numbers() {
    let mut e = engine();
    add(&mut e, coil(1, "3NO"));
    add(&mut e, no(2, 100.0));
    add(&mut e, no(3, 140.0));
    add(&mut e, no(4, 60.0));
    assert_eq!([pins(&e, 2), pins(&e, 3), pins(&e, 4)], ["13,14", "23,24", "33,34"]);
    let mut moved = get(&e, 3).clone();
    moved.at.x = 20.0;
    moved.at.y = 200.0;
    let sheet_id = sheet(&e);
    e.execute(Command::UpdateEntity { sheet_id, entity: Entity::Symbol(moved) }).unwrap();
    assert_eq!([pins(&e, 2), pins(&e, 3), pins(&e, 4)], ["13,14", "23,24", "33,34"]);
    let before = e.project().clone();
    e.execute(Command::DeleteEntities { sheet_id, ids: vec![uid(2)] }).unwrap();
    assert_eq!([pins(&e, 3), pins(&e, 4)], ["23,24", "33,34"]);
    e.undo().unwrap();
    assert_eq!(json(&e.project().sheets), json(&before.sheets));
    assert_eq!(e.project().devices, before.devices);
}

/// A contact beyond what the part has gets no number, keeps the symbol pins and is reported.
/// 部品の接点の数を超えた接点には番号を作らず、シンボルのピン番号のままにして指摘します。
#[test]
fn a_contact_beyond_the_part_gets_no_number() {
    let mut e = engine();
    add(&mut e, coil(1, "1NO"));
    add(&mut e, no(2, 60.0));
    add(&mut e, no(3, 100.0));
    assert_eq!([pins(&e, 2), pins(&e, 3)], ["13,14", "1,2"]);
    assert_eq!(map(&e), ["13-14", "—"]);
    assert_eq!(codes(&e), ["erc.contact_overflow"]);
}

/// A relay without a contact configuration or part template keeps the pin numbers it printed before.
/// 接点構成も部品の端子の定義も無いリレーは、これまでと同じピン番号のままです。
#[test]
fn a_relay_without_a_template_is_unchanged() {
    let mut e = engine();
    add(&mut e, symbol(1, "relay_coil", "K1", 20.0, &[]));
    add(&mut e, no(2, 60.0));
    add(&mut e, no(3, 100.0));
    assert_eq!([pins(&e, 2), pins(&e, 3)], ["1,2", "1,2"]);
    assert_eq!(get(&e, 2).function, None);
    assert!(e.project().devices.values().all(|d| d.functions.is_empty()));
    assert_eq!(map(&e), ["13-14", "23-24"]);
}

/// The contact configuration added after the contacts keeps the numbers that the contact map showed.
/// 接点を描いたあとで接点構成を入れると、接点表に出ていた番号がそのまま端子番号になります。
#[test]
fn a_configuration_added_later_keeps_the_contact_map_numbers() {
    let mut e = engine();
    add(&mut e, symbol(1, "relay_coil", "K1", 20.0, &[]));
    add(&mut e, nc(3, 100.0));
    add(&mut e, no(2, 60.0));
    let shown = map(&e);
    let sheet_id = sheet(&e);
    let mut c = get(&e, 1).clone();
    c.attrs.insert("contact_config".into(), "2NO+2NC".into());
    e.execute(Command::UpdateEntity { sheet_id, entity: Entity::Symbol(c) }).unwrap();
    assert_eq!([pins(&e, 2), pins(&e, 3)], ["13,14", "21,22"]);
    assert_eq!(map(&e)[..2], shown[..]);
    assert_eq!(map(&e), ["13-14", "21-22", "33-34", "41-42"]);
}

/// A file saved without functions gets the numbers of the reading order when it is opened, and a second load changes nothing.
/// 機能の無いファイルを開くと読み順の番号が入り、もう一度開いても変わりません。
#[test]
fn loading_a_file_without_functions_keeps_the_reading_order() {
    let mut project = Project::new("t");
    for entity in [coil(1, "2NO+2NC"), nc(4, 40.0), no(2, 60.0), no(3, 100.0)] {
        project.sheets[0].entities.insert(entity.id(), entity);
    }
    let first = Engine::new(project).project().clone();
    let e = Engine::new(first.clone());
    assert_eq!(json(e.project()), json(&first));
    assert_eq!([pins(&e, 4), pins(&e, 2), pins(&e, 3)], ["11,12", "23,24", "33,34"]);
    assert_eq!(map(&e), ["11-12", "23-24", "33-34", "41-42"]);
}

/// A changeover pole serves a make contact as common and make terminal, and a changeover contact as all three.
/// c接点の極は、a接点として描くと共通とa側の端子、c接点として描くと3端子を使います。
#[test]
fn a_changeover_pole_serves_make_and_changeover_contacts() {
    let mut e = engine();
    add(&mut e, coil(1, "2CO"));
    add(&mut e, no(2, 60.0));
    add(&mut e, symbol(3, "relay_contact_co", "K1", 100.0, &[]));
    assert_eq!([pins(&e, 2), pins(&e, 3)], ["11,14", "21,24,22"]);
    assert_eq!(map(&e), ["11-14", "21-22-24"]);
}

/// A pasted contact takes the next free pole and the original keeps its number.
/// 貼り付けた接点は次の空いた極になり、元の接点の番号は変わりません。
#[test]
fn a_pasted_contact_takes_the_next_free_pole() {
    let mut e = engine();
    add(&mut e, coil(1, "2NO"));
    add(&mut e, no(2, 100.0));
    let mut copy = get(&e, 2).clone();
    copy.id = uid(9);
    copy.at.x = 40.0;
    add(&mut e, Entity::Symbol(copy));
    assert_eq!([pins(&e, 2), pins(&e, 9)], ["13,14", "23,24"]);
}

/// A contact renamed to another relay takes a pole there, and one without a device template loses its number.
/// 接点の参照記号をほかのリレーに変えると移った先の極になり、端子の定義が無いリレーでは番号が無くなります。
#[test]
fn a_contact_moved_to_another_relay_takes_a_pole_there() {
    let mut e = engine();
    add(&mut e, coil(1, "2NO"));
    add(&mut e, no(2, 60.0));
    add(&mut e, no(3, 100.0));
    add(&mut e, symbol(5, "relay_coil", "K2", 200.0, &[]));
    let sheet_id = sheet(&e);
    let mut moved = get(&e, 3).clone();
    moved.reference = "K2".into();
    moved.device = None;
    moved.function = None;
    e.execute(Command::UpdateEntity { sheet_id, entity: Entity::Symbol(moved) }).unwrap();
    assert_eq!([pins(&e, 2), pins(&e, 3)], ["13,14", "1,2"]);
}

/// A client that sends a symbol back without its device and function fields does not change its terminals.
/// 機器と機能の項目を落として送り返す利用側の編集でも、端子番号は変わりません。
#[test]
fn a_client_that_drops_the_link_keeps_the_terminals() {
    let mut e = engine();
    add(&mut e, coil(1, "2NO"));
    add(&mut e, no(2, 60.0));
    add(&mut e, no(3, 100.0));
    let sheet_id = sheet(&e);
    e.execute(Command::DeleteEntities { sheet_id, ids: vec![uid(2)] }).unwrap();
    let mut moved = get(&e, 3).clone();
    (moved.device, moved.function) = (None, None);
    moved.at.y += 10.0;
    e.execute(Command::UpdateEntity { sheet_id, entity: Entity::Symbol(moved) }).unwrap();
    assert_eq!(pins(&e, 3), "23,24");
}

/// Contacts on a comparison sheet show the numbers of their originals and use no pole.
/// 整え案のシートの接点は元と同じ番号になり、極を使いません。
#[test]
fn a_comparison_sheet_uses_no_pole() {
    let mut e = engine();
    add(&mut e, coil(1, "2NO"));
    add(&mut e, no(2, 60.0));
    let (commands, _) = crate::variants::start_commands(&e.project().sheets[0], 1, 1).unwrap();
    e.execute_batch(commands, EditOrigin::User).unwrap();
    add(&mut e, no(3, 100.0));
    assert_eq!([pins(&e, 2), pins(&e, 3)], ["13,14", "23,24"]);
    let copy = e.project().sheets[1].entities.values().find_map(|e| match e {
        Entity::Symbol(s) if s.symbol_id == "relay_contact_no" => Some(s.function.clone()),
        _ => None,
    });
    assert_eq!(copy.unwrap().as_deref(), Some("13-14"));
}

/// Terminal numbers written in the part's function list are used as they are, including the main poles of a contactor.
/// 部品の端子の定義にある番号は、電磁接触器の主接点も含めてそのまま使います。
#[test]
fn part_terminals_are_used_as_written() {
    let template = r#"[{"kind":"coil","terminals":["A1","A2"]},
        {"kind":"main_pole","terminals":["1/L1","2/T1","3/L2","4/T2","5/L3","6/T3"]},
        {"kind":"contact_no","terminals":["53","54"]}]"#;
    let mut e = engine();
    add(&mut e, symbol(1, "relay_coil", "K1", 20.0, &[("function_template", template), ("contact_config", "4NO")]));
    add(&mut e, symbol(2, "contactor_3p", "K1", 60.0, &[]));
    add(&mut e, no(3, 100.0));
    add(&mut e, no(4, 140.0));
    assert_eq!(pins(&e, 2), "1/L1,2/T1,3/L2,4/T2,5/L3,6/T3");
    assert_eq!([pins(&e, 3), pins(&e, 4)], ["53,54", "1,2"]);
    assert_eq!(codes(&e), ["device.function_unassigned"]);
}

/// A part function list that cannot be read is reported and ignored.
/// 読み取れない端子の定義は使わずに指摘します。
#[test]
fn an_unreadable_part_template_is_reported() {
    let mut e = engine();
    add(&mut e, symbol(1, "relay_coil", "K1", 20.0, &[("function_template", "13-14")]));
    add(&mut e, no(2, 60.0));
    assert_eq!(pins(&e, 2), "1,2");
    assert_eq!(codes(&e), ["device.invalid_function_template"]);
}

fn manual(kind: FunctionKind, terminals: &[&str]) -> Function {
    Function {
        key: terminals.join("-"),
        kind,
        terminals: terminals.iter().map(|t| t.to_string()).collect(),
        origin: FunctionOrigin::Manual,
        delay: Default::default(),
    }
}

/// Terminal numbers set by hand replace the derived ones, and undo brings the derived ones back.
/// 手で指定した端子番号は自動の番号より優先し、元に戻すと自動の番号に戻ります。
#[test]
fn manual_functions_replace_derived_ones_and_undo() {
    let mut e = engine();
    add(&mut e, coil(1, "2NO"));
    add(&mut e, no(2, 60.0));
    let before = e.project().clone();
    let id = device_of(&e, 1);
    let functions = vec![
        manual(FunctionKind::Coil, &["A1", "A2"]),
        manual(FunctionKind::ContactNo, &["13", "14"]),
        manual(FunctionKind::ContactNo, &["43", "44"]),
    ];
    e.execute(Command::SetDeviceFunctions { id, functions }).unwrap();
    add(&mut e, no(3, 100.0));
    assert_eq!([pins(&e, 2), pins(&e, 3)], ["13,14", "43,44"]);
    e.undo().unwrap();
    e.undo().unwrap();
    assert_eq!(e.project().devices, before.devices);
    assert_eq!(json(&e.project().sheets), json(&before.sheets));
}

/// A function list that drops a function in use, or repeats a key, is refused.
/// 使っている機能を取り除く指定や、鍵の重なる指定は断ります。
#[test]
fn a_function_list_that_drops_a_used_function_is_refused() {
    let mut e = engine();
    add(&mut e, coil(1, "2NO"));
    add(&mut e, no(2, 60.0));
    let id = device_of(&e, 1);
    let dropped = vec![manual(FunctionKind::ContactNo, &["43", "44"])];
    assert!(e.execute(Command::SetDeviceFunctions { id, functions: dropped }).is_err());
    let twice = vec![manual(FunctionKind::ContactNo, &["13", "14"]), manual(FunctionKind::ContactNo, &["13", "14"])];
    assert!(e.execute(Command::SetDeviceFunctions { id, functions: twice }).is_err());
}

/// A contact can be placed on a free pole; a pole that another contact uses is refused until it is released.
/// 接点は空いた極へ移せます。ほかの接点が使っている極は、空けるまで断ります。
#[test]
fn a_contact_moves_to_a_free_pole() {
    let mut e = engine();
    add(&mut e, coil(1, "3NO"));
    add(&mut e, no(2, 60.0));
    add(&mut e, no(3, 100.0));
    let sheet_id = sheet(&e);
    let place = |n: u128, key: Option<&str>| Command::PlaceFunction {
        sheet_id,
        entity_id: uid(n),
        function: key.map(str::to_string),
    };
    assert!(e.execute(place(2, Some("23-24"))).is_err());
    assert!(e.execute(place(2, Some("41-42"))).is_err());
    e.execute(place(2, Some("33-34"))).unwrap();
    assert_eq!([pins(&e, 2), pins(&e, 3)], ["33,34", "23,24"]);
    // 2つを入れ替えるには、1つを空けてから置く
    let swap = vec![place(2, None), place(3, Some("33-34")), place(2, Some("23-24"))];
    e.execute_batch(swap, EditOrigin::User).unwrap();
    assert_eq!([pins(&e, 2), pins(&e, 3)], ["23,24", "33,34"]);
    e.undo().unwrap();
    assert_eq!([pins(&e, 2), pins(&e, 3)], ["33,34", "23,24"]);
}

/// Draws one wire at y = 50 between two x positions.
fn wire(e: &mut Engine, from: f64, to: f64) {
    let sheet_id = sheet(&e);
    let wire = Entity::Wire(Wire {
        dashed: false,
        weight_mm: None,
        id: uid(20),
        points: vec![Point::new(from, 50.0), Point::new(to, 50.0)],
        color: "red".into(),
        sq: 0.75,
        length_m: None,
        length_source: Default::default(),
        part_no: None,
        net: None,
        net_fixed: false,
        number: None,
        net_name: None,
    });
    e.execute(Command::AddEntity { sheet_id, entity: wire }).unwrap();
}

/// The wire list names each contact by its own terminals, while the nets stay the same.
/// 電線リストは接点ごとの端子番号で端を書き、ネットは変わりません。
#[test]
fn the_wire_list_prints_the_terminals() {
    let mut e = engine();
    add(&mut e, coil(1, "2NO"));
    add(&mut e, no(2, 60.0));
    add(&mut e, no(3, 100.0));
    wire(&mut e, 67.5, 92.5);
    let rows = crate::reports::wire_list_rows(e.project());
    let ends: BTreeMap<&str, &str> = rows.iter().map(|r| (r[1].as_str(), r[2].as_str())).collect();
    assert_eq!(ends, BTreeMap::from([("K1:14", "K1:23")]));
}

/// Two NO contacts of a 2NO relay, ready for pin queries.
fn two_contacts() -> Engine {
    let mut e = engine();
    add(&mut e, coil(1, "2NO"));
    add(&mut e, no(2, 60.0));
    add(&mut e, no(3, 100.0));
    e
}

/// A pin can be named by its terminal number, which also tells apart the contacts of one relay.
/// ピンは端子番号で指定でき、同じリレーの接点を区別できる。
#[test]
fn a_pin_is_found_by_its_terminal_number() {
    let e = two_contacts();
    let sheet = &e.project().sheets[0];
    let defs = crate::symbol::sheet_symbol_defs(sheet);
    let hit = crate::pin_wiring::resolve_pin(&e.project().devices, sheet, &defs, "K1.23").unwrap();
    assert_eq!((hit.entity_id, hit.pin.number.as_str()), (Uuid::from_u128(3), "1"));
    assert_eq!(hit.pin.terminal.as_deref(), Some("23"));
    let by_id = format!("{}.2", Uuid::from_u128(3));
    let old = crate::pin_wiring::resolve_pin(&e.project().devices, sheet, &defs, &by_id).unwrap();
    assert_eq!(old.pin.terminal.as_deref(), Some("24"));
}

/// An old pin key that now matches several contacts is refused with the terminal numbers to use instead.
/// 複数の接点に当たる古いピン指定は、代わりに指定する端子番号を挙げて断る。
#[test]
fn an_ambiguous_old_pin_key_names_the_terminals() {
    let e = two_contacts();
    let sheet = &e.project().sheets[0];
    let defs = crate::symbol::sheet_symbol_defs(sheet);
    let err = crate::pin_wiring::resolve_pin(&e.project().devices, sheet, &defs, "K1.1").unwrap_err();
    assert!(err.contains("K1.13") && err.contains("K1.23"), "{err}");
}

/// The netlist sent to other programs carries the terminal number beside the symbol pin, and the nets stay the same.
/// ほかのプログラムへ渡すネットの一覧は、シンボルのピン番号に端子番号を添える。ネットのまとまりは変わらない。
#[test]
fn the_netlist_names_the_terminals() {
    let mut e = two_contacts();
    wire(&mut e, 67.5, 92.5);
    let sheet = &e.project().sheets[0];
    let defs = crate::symbol::sheet_symbol_defs(sheet);
    let mut nets = crate::netlist::extract_netlist(sheet, &defs);
    let before: Vec<usize> = nets.iter().map(|n| n.pins.len()).collect();
    crate::device_function::annotate_nets(e.project(), &mut nets);
    assert_eq!(nets.iter().map(|n| n.pins.len()).collect::<Vec<_>>(), before);
    let named: Vec<(String, String)> = nets
        .iter()
        .filter(|n| n.pins.len() == 2)
        .flat_map(|n| n.pins.iter().map(|p| (p.pin.clone(), p.terminal.clone().unwrap_or_default())))
        .collect();
    assert_eq!(named.len(), 2);
    assert!(named.iter().any(|(pin, t)| pin == "2" && t == "14"), "{named:?}");
    assert!(named.iter().any(|(pin, t)| pin == "1" && t == "23"), "{named:?}");
}

/// The unconnected pin finding names the terminals printed in the reports.
/// 未接続のピンの指摘は、帳票に出る端子番号を挙げる。
#[test]
fn the_unconnected_pin_finding_names_the_terminals() {
    let e = two_contacts();
    let messages: Vec<String> = crate::verify::verify_project(e.project())
        .into_iter()
        .filter(|d| d.code == "erc.unconnected_pin")
        .map(|d| d.message.to_string())
        .collect();
    assert!(messages.contains(&"K1: 未接続のピン: 23, 24".to_string()), "{messages:?}");
}

/// An empty function list returns the device to the functions derived from the part.
/// 空の機能の一覧を指定すると、部品から作る一覧に戻る。
#[test]
fn an_empty_function_list_returns_to_the_derived_one() {
    let mut e = two_contacts();
    let id = device_of(&e, 2);
    let manual = |kind, t: [&str; 2]| Function {
        key: format!("{}-{}", t[0], t[1]),
        kind,
        terminals: t.iter().map(|t| t.to_string()).collect(),
        origin: FunctionOrigin::Manual,
        delay: Default::default(),
    };
    let mut functions = vec![manual(FunctionKind::Coil, ["A1", "A2"])];
    functions.extend([manual(FunctionKind::ContactNo, ["13", "14"]), manual(FunctionKind::ContactNo, ["23", "24"])]);
    functions.push(manual(FunctionKind::ContactNo, ["43", "44"]));
    e.execute(Command::SetDeviceFunctions { id, functions }).unwrap();
    assert_eq!(e.project().devices[&id].functions.len(), 4);
    e.execute(Command::SetDeviceFunctions { id, functions: Vec::new() }).unwrap();
    assert_eq!(e.project().devices[&id].functions.len(), 3);
    assert_eq!([pins(&e, 2), pins(&e, 3)], ["13,14", "23,24"]);
}

/// The device list shows each relay function with the terminals the reports print, including a part's own coil terminals.
/// デバイスの一覧は、帳票と同じ端子番号で機能を表示する。部品独自のコイル端子も同じ。
#[test]
fn the_device_list_shows_the_terminals_of_the_reports() {
    let mut e = engine();
    let template = r#"[{"kind":"coil","terminals":["1","2"]},{"kind":"contact_no","terminals":["7","8"]}]"#;
    add(&mut e, symbol(1, "relay_coil", "K1", 20.0, &[("function_template", template)]));
    add(&mut e, no(2, 60.0));
    let tree = crate::search::device_tree(e.project());
    let shown: Vec<&str> = tree
        .iter()
        .find(|d| d.reference == "K1")
        .unwrap()
        .functions
        .iter()
        .map(|f| f.terminals.as_str())
        .collect();
    assert_eq!(shown, ["1-2", "7-8"]);
}

fn co(n: u128, x: f64) -> Entity {
    symbol(n, "relay_contact_co", "K1", x, &[])
}

/// Replaces one symbol through the engine.
fn update(e: &mut Engine, n: u128, change: impl FnOnce(&mut SymbolInstance)) {
    let sheet_id = sheet(e);
    let mut s = get(e, n).clone();
    change(&mut s);
    e.execute(Command::UpdateEntity { sheet_id, entity: Entity::Symbol(s) }).unwrap();
}

fn delete(e: &mut Engine, n: u128) {
    let sheet_id = sheet(e);
    e.execute(Command::DeleteEntities { sheet_id, ids: vec![uid(n)] }).unwrap();
}

/// A project as an older version saved it: no device table yet.
fn drawn(entities: Vec<Entity>) -> Engine {
    let mut project = Project::new("t");
    project.sheets[0].id = uid(0xF000);
    for entity in entities {
        project.sheets[0].entities.insert(entity.id(), entity);
    }
    Engine::new(project)
}

const TWO_PAIRS: &str = r#"[{"kind":"coil","terminals":["13","14"]},{"kind":"contact_no","terminals":["9","5"]},
    {"kind":"contact_no","terminals":["10","6"]}]"#;

/// Deleting the coil and pasting it back leaves the contacts with the terminals they had, in any order on the sheet.
/// コイルを削除して貼り直しても、図面のどの順に並んでいても、接点の端子番号は元のままです。
#[test]
fn contacts_keep_their_terminals_while_the_coil_is_away() {
    let mut e = engine();
    add(&mut e, coil(1, "2NO"));
    add(&mut e, no(2, 100.0));
    add(&mut e, no(3, 60.0));
    let cut = Entity::Symbol(get(&e, 1).clone());
    delete(&mut e, 1);
    assert_eq!([pins(&e, 2), pins(&e, 3)], ["13,14", "23,24"]);
    add(&mut e, cut);
    assert_eq!([pins(&e, 2), pins(&e, 3)], ["13,14", "23,24"]);
}

/// Every edit gives the same terminals after undo and redo, and after saving and opening the file.
/// どの編集のあとも、元に戻してやり直しても、保存して開き直しても、端子番号は同じです。
#[test]
fn undo_redo_and_reopening_give_the_same_terminals() {
    let mut e = engine();
    add(&mut e, coil(1, "2NO+1NC"));
    add(&mut e, no(2, 100.0));
    add(&mut e, no(3, 60.0));
    add(&mut e, nc(4, 80.0));
    update(&mut e, 2, |s| s.at.x = 10.0);
    delete(&mut e, 3);
    update(&mut e, 1, |s| {
        s.attrs.insert("contact_config".into(), "3NO+1NC".into());
    });
    add(&mut e, no(5, 5.0));
    let after = e.project().clone();
    let mut steps = 0;
    while e.undo().unwrap().is_some() {
        steps += 1;
    }
    assert_eq!(steps, 8);
    while e.redo().unwrap().is_some() {}
    assert_eq!(json(e.project()), json(&after));
    let reopened: Project = serde_json::from_str(&serde_json::to_string(&after).unwrap()).unwrap();
    assert_eq!(json(Engine::new(reopened).project()), json(&after));
}

/// The terminals of an old drawing depend on where the contacts are, not on their ids.
/// 以前の図面の端子番号は、接点の位置で決まり、内部のidには左右されません。
#[test]
fn the_terminals_do_not_depend_on_ids() {
    let one = drawn(vec![coil(1, "2NO+1NC"), no(2, 60.0), nc(3, 80.0), no(4, 100.0)]);
    let two = drawn(vec![coil(9, "2NO+1NC"), no(8, 60.0), nc(7, 80.0), no(6, 100.0)]);
    assert_eq!([pins(&one, 2), pins(&one, 3), pins(&one, 4)], ["13,14", "21,22", "33,34"]);
    assert_eq!([pins(&two, 8), pins(&two, 7), pins(&two, 6)], ["13,14", "21,22", "33,34"]);
}

/// Contacts left of the sheet origin are counted in the same order as the contact table.
/// 用紙の左の外に描いた接点も、接点表と同じ順に数えます。
#[test]
fn contacts_at_negative_positions_follow_the_contact_table_order() {
    let before = drawn(vec![symbol(1, "relay_coil", "K1", 20.0, &[]), no(2, -5.0), no(3, -2.5)]);
    let order: Vec<Option<Uuid>> =
        crate::relay_xref::relay_devices(before.project())[0].contact_map().iter().map(|r| r.entity_id).collect();
    assert_eq!(order, [Some(uid(2)), Some(uid(3))]);
    let e = drawn(vec![coil(1, "2NO"), no(2, -5.0), no(3, -2.5)]);
    assert_eq!([pins(&e, 2), pins(&e, 3)], ["13,14", "23,24"]);
}

/// A make contact changed into a break contact takes a break pole, and going back gives the first number again.
/// a接点をb接点に変えるとb接点の端子になり、a接点に戻すと元の番号になります。
#[test]
fn a_contact_changed_to_another_kind_takes_a_pole_of_that_kind() {
    let mut e = engine();
    add(&mut e, coil(1, "1NO+1NC"));
    add(&mut e, no(2, 60.0));
    update(&mut e, 2, |s| s.symbol_id = "relay_contact_nc".into());
    assert_eq!(pins(&e, 2), "21,22");
    update(&mut e, 2, |s| s.symbol_id = "relay_contact_no".into());
    assert_eq!(pins(&e, 2), "13,14");
}

/// A larger contact configuration keeps the numbers in use; a smaller one takes the number only from contacts beyond it.
/// 接点構成を増やしても使用中の番号は変わりません。減らすと、超えた接点だけが番号を失います。
#[test]
fn changing_the_configuration_keeps_the_numbers_that_still_exist() {
    let mut e = engine();
    add(&mut e, coil(1, "2NO"));
    add(&mut e, no(2, 100.0));
    add(&mut e, no(3, 60.0));
    let set = |e: &mut Engine, config: &str| {
        let config = config.to_string();
        update(e, 1, |s| {
            s.attrs.insert("contact_config".into(), config);
        })
    };
    set(&mut e, "4NO+2NC");
    assert_eq!([pins(&e, 2), pins(&e, 3)], ["13,14", "23,24"]);
    set(&mut e, "1NO");
    let left: Vec<String> = [2, 3].iter().map(|n| pins(&e, *n)).filter(|p| p != "1,2").collect();
    assert_eq!(left.len(), 1, "one contact keeps a number: {left:?}");
    assert_eq!(codes(&e), ["erc.contact_overflow"]);
    e.undo().unwrap();
    assert_eq!([pins(&e, 2), pins(&e, 3)], ["13,14", "23,24"]);
}

/// A contact beyond the configuration does not shift the numbers of the contacts that fit.
/// 接点構成を超えた接点があっても、収まっている接点の番号は接点表に出ていた番号のままです。
#[test]
fn an_overflow_does_not_shift_the_other_contacts() {
    let e = drawn(vec![coil(1, "1NO+1NC"), no(2, 60.0), no(3, 80.0), nc(4, 100.0)]);
    assert_eq!([pins(&e, 2), pins(&e, 3), pins(&e, 4)], ["13,14", "1,2", "31,32"]);
    assert_eq!(map(&e), ["13-14", "—", "31-32"]);
    // もう一度開いても同じ
    let again = Engine::new(e.project().clone());
    assert_eq!(json(again.project()), json(e.project()));
}

/// Changeover contacts get their poles before make and break contacts borrow the rest.
/// c接点は、a接点やb接点がc接点の極を借りるより先に極を取ります。
#[test]
fn changeover_contacts_come_before_borrowed_poles() {
    let e = drawn(vec![coil(1, "1CO"), no(2, 60.0), co(3, 100.0)]);
    assert_eq!([pins(&e, 2), pins(&e, 3)], ["1,2", "21,24,22"]);
    assert_eq!(codes(&e), ["erc.contact_overflow"]);
    let mut e = engine();
    let template = r#"[{"kind":"contact_co","terminals":["9","5","1"]},{"kind":"contact_co","terminals":["10","6","2"]}]"#;
    add(&mut e, no(2, 60.0));
    add(&mut e, co(3, 100.0));
    add(&mut e, co(4, 140.0));
    add(&mut e, symbol(1, "relay_coil", "K1", 20.0, &[("function_template", template)]));
    assert_eq!([pins(&e, 2), pins(&e, 3), pins(&e, 4)], ["1,2", "9,5,1", "10,6,2"]);
}

/// The two halves of one changeover pole print the common terminal of that pole, never of another one.
/// c接点の極をa接点やb接点として描くと、その極の共通端子を印字します。
#[test]
fn a_borrowed_changeover_pole_prints_its_own_common_terminal() {
    let template = r#"[{"kind":"contact_co","terminals":["9","5","1"]},{"kind":"contact_co","terminals":["10","6","2"]}]"#;
    let mut e = engine();
    add(&mut e, symbol(1, "relay_coil", "K1", 20.0, &[("function_template", template)]));
    add(&mut e, no(2, 60.0));
    add(&mut e, nc(3, 100.0));
    assert_eq!([pins(&e, 2), pins(&e, 3)], ["9,5", "10,2"]);
    assert_eq!(map(&e), ["9-5", "10-2"]);
}

/// A pole that a deleted make contact had borrowed is free again for a changeover contact.
/// a接点が借りていたc接点の極は、a接点を削除するとc接点に使えます。
#[test]
fn a_borrowed_pole_returns_to_a_changeover_pole() {
    let mut e = drawn(vec![coil(1, "1CO"), no(2, 60.0)]);
    assert_eq!(pins(&e, 2), "13,14");
    delete(&mut e, 2);
    add(&mut e, co(3, 100.0));
    assert_eq!(pins(&e, 3), "11,14,12");
    assert!(codes(&e).is_empty(), "{:?}", codes(&e));
}

/// Changing the part moves each contact to the same pole of the new part, not to the first free one.
/// 部品を変えると、接点は新しい部品の同じ順番の極に移ります。
#[test]
fn changing_the_part_keeps_the_order_of_the_poles() {
    let mut e = engine();
    add(&mut e, coil(1, "2NO"));
    add(&mut e, no(2, 100.0));
    add(&mut e, no(3, 60.0));
    assert_eq!([pins(&e, 2), pins(&e, 3)], ["13,14", "23,24"]);
    update(&mut e, 1, |s| {
        s.attrs.insert("function_template".into(), TWO_PAIRS.into());
    });
    assert_eq!([pins(&e, 1), pins(&e, 2), pins(&e, 3)], ["13,14", "9,5", "10,6"]);
    delete(&mut e, 2);
    let other = TWO_PAIRS.replace("\"9\"", "\"3\"").replace("\"10\"", "\"4\"");
    update(&mut e, 1, |s| {
        s.attrs.insert("function_template".into(), other);
    });
    assert_eq!(pins(&e, 3), "4,6");
}

/// A part list that names the same terminals twice is refused, so two contacts never print the same numbers.
/// 同じ端子を2回書いた端子の定義は使いません。2つの接点が同じ番号になることはありません。
#[test]
fn repeated_terminals_are_refused() {
    let twice = r#"[{"kind":"contact_no","terminals":["13","14"]},{"kind":"contact_no","terminals":["13","14"]}]"#;
    let mut e = engine();
    add(&mut e, symbol(1, "relay_coil", "K1", 20.0, &[("function_template", twice)]));
    add(&mut e, no(2, 60.0));
    add(&mut e, no(3, 100.0));
    assert_eq!([pins(&e, 2), pins(&e, 3)], ["1,2", "1,2"]);
    assert_eq!(codes(&e), ["device.invalid_function_template"]);
    let id = device_of(&e, 1);
    let mut second = manual(FunctionKind::ContactNo, &["13", "14"]);
    second.key = "other".into();
    let functions = vec![manual(FunctionKind::ContactNo, &["13", "14"]), second];
    assert!(e.execute(Command::SetDeviceFunctions { id, functions }).is_err());
}

/// The check names the relays whose terminal numbers come from the contact configuration, and not those with part data.
/// 検証は、接点構成から作った端子番号を使うリレーを挙げます。部品の端子の定義があるリレーは挙げません。
#[test]
fn generated_terminals_are_reported() {
    let mut e = two_contacts();
    let found = |e: &Engine| -> Vec<crate::diagnostic::Diagnostic> {
        crate::verify::verify_project(e.project()).into_iter().filter(|d| d.code == "device.generated_terminals").collect()
    };
    let diags = found(&e);
    assert_eq!(diags.len(), 1);
    assert_eq!(diags[0].severity, crate::diagnostic::Severity::Info);
    assert!(diags[0].message.starts_with("K1: ") && diags[0].message.contains("2NO"), "{}", diags[0].message);
    assert!(diags[0].message.contains("13-14, 23-24"), "{}", diags[0].message);
    assert_eq!(diags[0].entity_ids, [uid(2), uid(3)]);
    update(&mut e, 1, |s| {
        s.attrs.insert("function_template".into(), TWO_PAIRS.into());
    });
    assert!(found(&e).is_empty());
}

/// A duplicated sheet draws relays of its own, and the originals keep their terminals.
/// シートを複製すると別のリレーになり、元の接点の端子番号は変わりません。
#[test]
fn a_duplicated_sheet_has_its_own_poles() {
    let mut e = two_contacts();
    let sheet_id = sheet(&e);
    e.execute(Command::DuplicateSheet { sheet_id, name: None }).unwrap();
    assert_eq!([pins(&e, 2), pins(&e, 3)], ["13,14", "23,24"]);
    let relays = crate::relay_xref::relay_devices(e.project());
    assert_eq!(relays.len(), 2);
    for relay in &relays {
        let rows: Vec<String> = relay.contact_map().into_iter().map(|r| r.terminals).collect();
        assert_eq!(rows, ["13-14", "23-24"], "{}", relay.reference);
    }
    let labels = printed_contacts(&e, 1);
    assert_eq!(labels, ["13,14", "23,24"]);
    e.undo().unwrap();
    e.redo().unwrap();
    assert_eq!(printed_contacts(&e, 1), labels);
}

/// The printed terminals of the contacts of a sheet, left to right.
fn printed_contacts(e: &Engine, index: usize) -> Vec<String> {
    let mut found: Vec<(f64, String)> = e.project().sheets[index]
        .entities
        .values()
        .filter_map(|x| match x {
            Entity::Symbol(s) if s.symbol_id.starts_with("relay_contact") => {
                let labels = crate::device_function::pin_labels(&e.project().devices, s);
                Some((s.at.x, labels.map_or("-".into(), |l| l.into_iter().map(|p| p.1).collect::<Vec<_>>().join(","))))
            }
            _ => None,
        })
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().map(|f| f.1).collect()
}

/// Adopting or discarding a comparison sheet leaves the terminals of the drawing as they were.
/// 整え案を採用しても破棄しても、図面の端子番号は変わりません。
#[test]
fn adopting_or_discarding_a_comparison_sheet_keeps_the_terminals() {
    for adopt in [true, false] {
        let mut e = engine();
        add(&mut e, coil(1, "2NO"));
        add(&mut e, no(2, 100.0));
        add(&mut e, no(3, 60.0));
        let (commands, copies) = crate::variants::start_commands(&e.project().sheets[0], 1, 1).unwrap();
        e.execute_batch(commands, EditOrigin::User).unwrap();
        let copy = e.project().sheets[1].id;
        assert_eq!(printed_contacts(&e, 1), ["23,24", "13,14"]);
        if adopt {
            let (original, copy) = (e.project().sheets[0].clone(), e.project().sheets[1].clone());
            let commands = crate::variants::adopt_commands(&original, &copy, &copies.variants[0].id_map, &[copy.id]);
            e.execute_batch(commands, EditOrigin::User).unwrap();
        } else {
            e.execute_batch(crate::variants::discard_commands(&[copy]), EditOrigin::User).unwrap();
        }
        assert_eq!(e.project().sheets.len(), 1);
        assert_eq!(printed_contacts(&e, 0), ["23,24", "13,14"], "adopt = {adopt}");
    }
}

/// Two relays that end up with one reference keep one contact table that agrees with the pins on the drawing.
/// 同じ参照記号のリレーが2台になっても、接点表の端子は図面のピンの番号と一致します。
#[test]
fn the_contact_table_agrees_with_the_pins_when_a_reference_is_shared() {
    let mut e = two_contacts();
    for (n, id, x) in [(11, "relay_coil", 200.0), (12, "relay_contact_no", 240.0)] {
        let attrs: &[(&str, &str)] = if n == 11 { &[("contact_config", "2NO")] } else { &[] };
        add(&mut e, symbol(n, id, "K2", x, attrs));
    }
    // 同じ参照記号の2台は編集では作れない (アプリの外で作ったファイルを開いた状態)
    let mut project = e.project().clone();
    for n in [11, 12] {
        if let Some(Entity::Symbol(s)) = project.sheets[0].entities.get_mut(&uid(n)) {
            s.reference = "K1".into();
        }
    }
    let e = Engine::new(project);
    assert_ne!(device_of(&e, 1), device_of(&e, 11));
    let relay = &crate::relay_xref::relay_devices(e.project())[0];
    for row in relay.contact_map().iter().filter(|r| r.entity_id.is_some()) {
        let n = row.entity_id.unwrap().as_u128();
        assert_eq!(row.terminals, pins(&e, n).replace(',', "-"), "contact {n}");
    }
}

/// A pin that is one contact's symbol pin and another symbol's real terminal is refused, with specifications that work.
/// ある接点のシンボルのピン番号が、別のシンボルの実際の端子番号でもあるときは断り、使える指定を挙げます。
#[test]
fn a_pin_that_is_also_a_real_terminal_is_refused() {
    let mut e = engine();
    let template = r#"[{"kind":"coil","terminals":["1","2"]},{"kind":"contact_no","terminals":["7","8"]}]"#;
    add(&mut e, symbol(1, "relay_coil", "K1", 20.0, &[("function_template", template)]));
    add(&mut e, no(2, 60.0));
    let sheet = &e.project().sheets[0];
    let defs = crate::symbol::sheet_symbol_defs(sheet);
    let resolve = |spec: &str| crate::pin_wiring::resolve_pin(&e.project().devices, sheet, &defs, spec);
    let err = resolve("K1.1").unwrap_err();
    let coil_pin = format!("{}.1", uid(1));
    assert!(err.contains(&coil_pin) && err.contains("K1.7"), "{err}");
    assert_eq!(resolve(&coil_pin).unwrap().entity_id, uid(1));
    assert_eq!(resolve("K1.7").unwrap().entity_id, uid(2));
}

/// Terminals that swap the symbol's own pin numbers are never exchanged silently: the choice is asked for.
/// シンボルのピン番号と実際の端子番号が入れ替わっているときは、黙って選ばずに指定し直しを求めます。
#[test]
fn swapped_terminals_ask_for_a_choice() {
    let mut e = engine();
    let template = r#"[{"kind":"contact_no","terminals":["2","1"]}]"#;
    add(&mut e, symbol(1, "relay_coil", "K1", 20.0, &[("function_template", template)]));
    add(&mut e, no(2, 60.0));
    let sheet = &e.project().sheets[0];
    let defs = crate::symbol::sheet_symbol_defs(sheet);
    let resolve = |spec: &str| crate::pin_wiring::resolve_pin(&e.project().devices, sheet, &defs, spec);
    let err = resolve("K1.1").unwrap_err();
    assert!(err.contains("K1.1#1") && err.contains("K1.1#2"), "{err}");
    assert_eq!(resolve("K1.1#1").unwrap().pin.number, "2", "the first choice is the terminal");
    assert_eq!(resolve("K1.1#2").unwrap().pin.number, "1");
}

/// The netlist and the pin list carry a terminal only where it differs from the symbol pin.
/// ネットの一覧とピンの一覧は、シンボルのピン番号と違うときだけ端子番号を添えます。
#[test]
fn a_terminal_equal_to_the_pin_is_not_repeated() {
    let mut e = two_contacts();
    wire(&mut e, 27.5, 52.5);
    let named = crate::device_function::named_netlist(e.project(), &e.project().sheets[0]);
    let coil_pin = named.iter().flat_map(|n| &n.pins).find(|p| p.entity_id == uid(1)).unwrap();
    assert_eq!((coil_pin.pin.as_str(), coil_pin.terminal.as_deref()), ("A2", None));
    let sheet = &e.project().sheets[0];
    let defs = crate::symbol::sheet_symbol_defs(sheet);
    let parts = crate::pin_wiring::find_parts(&e.project().devices, sheet, &defs, &uid(1).to_string());
    assert!(parts[0].pins.iter().all(|p| p.terminal.is_none()));
}

/// A make contact on a changeover pole keeps that pole when the relay gets more poles.
/// c接点の極に置いたa接点は、極を増やしても同じ極のままです。
#[test]
fn a_make_contact_on_a_changeover_pole_keeps_it() {
    let mut e = engine();
    add(&mut e, coil(1, "2CO"));
    add(&mut e, no(2, 60.0));
    add(&mut e, no(3, 100.0));
    delete(&mut e, 2);
    assert_eq!(pins(&e, 3), "21,24");
    update(&mut e, 1, |s| {
        s.attrs.insert("contact_config".into(), "1NO+3CO".into());
    });
    assert_eq!(pins(&e, 3), "21,24");
    assert_eq!(map(&e), ["21-24", "13-14", "31-32-34", "41-42-44"]);
}

/// Opening an old drawing prints exactly the contact table it had, for every small relay; only contacts beyond the configuration lose their number.
/// 以前の図面を開いても、接点表の端子はどの組み合わせでも元のままです。接点構成を超えた接点だけが番号を失います。
#[test]
fn an_old_drawing_keeps_its_contact_table() {
    let kinds = ["relay_contact_no", "relay_contact_nc", "relay_contact_co"];
    let mut checked = 0;
    for config in 0..27usize {
        let (n, c, o) = (config % 3, config / 3 % 3, config / 9);
        if n + c + o == 0 {
            continue;
        }
        for len in 0..=4u32 {
            for order in 0..3usize.pow(len) {
                let mut entities = vec![coil(1, &format!("{n}NO+{c}NC+{o}CO"))];
                let contacts: Vec<&str> = (0..len).map(|i| kinds[order / 3usize.pow(i) % 3]).collect();
                for (i, kind) in contacts.iter().enumerate() {
                    entities.push(symbol(100 - i as u128, kind, "K1", 40.0 + 20.0 * i as f64, &[]));
                }
                let e = drawn(entities);
                let relay = crate::relay_xref::relay_devices(e.project()).remove(0);
                let now = relay.contact_map();
                let before = crate::relay_xref::RelayDevice { terminals: None, ..relay }.contact_map();
                let over = codes(&e).contains(&"erc.contact_overflow".to_string());
                assert_eq!(now.len(), before.len(), "{n}NO+{c}NC+{o}CO {contacts:?}");
                for (a, b) in now.iter().zip(&before) {
                    let lost = over && a.terminals == "—" && a.entity_id.is_some();
                    assert!(a == b || lost, "{n}NO+{c}NC+{o}CO {contacts:?}: {} was {}", a.terminals, b.terminals);
                }
                assert!(!over || now.iter().any(|r| r.terminals == "—"));
                checked += 1;
            }
        }
    }
    assert_eq!(checked, 26 * 121);
}

/// Messages of verification, wiring and simulation name the terminal printed on the drawing, not the pin of the symbol.
/// 検証、配線、シミュレーションのメッセージは、シンボルのピン番号ではなく、図面に印字した端子番号で書きます。
#[test]
fn messages_name_the_printed_terminal() {
    use crate::model::{FaultTarget, SimCase, SimFault};
    // 右の接点の左のピン (23) を、左の接点の右のピン (14) から引いた線が通る
    let mut e = drawn(vec![coil(1, "2NO"), no(2, 60.0), no(3, 100.0), symbol(4, "resistor", "R1", 160.0, &[]), symbol(5, "battery", "BT1", 220.0, &[("voltage", "24")])]);
    let sheet = e.project().sheets[0].clone();
    let defs = crate::symbol::sheet_symbol_defs(&sheet);
    let err = crate::pin_wiring::plan_connection(&e.project().devices, &sheet, &defs, "K1.14", "R1.2", &[]).unwrap_err();
    assert!(err.contains("K1.23") && !err.contains("K1.1,"), "{err}");

    let mut case: SimCase = serde_json::from_value(serde_json::json!({"id": uid(0xC), "name": "c"})).unwrap();
    case.faults = vec![SimFault::Short { target: FaultTarget::Pin { entity_id: uid(3), pin: "1".into() } }];
    e.execute(Command::SetSimCase { case, at: None }).unwrap();
    let opts = crate::sim::options_for_case(e.project(), Some(sheet.id), Some(uid(0xC)), Default::default()).unwrap();
    assert_eq!(opts.pin_names.get(&(uid(3), "1".to_string())).map(String::as_str), Some("23"));
    let deck = crate::spice::DeckOptions { faults: opts.faults, pin_names: opts.pin_names, ..Default::default() };
    let warnings = match crate::spice::build_deck_with(&sheet, &defs, &deck) {
        Ok(deck) => deck.warnings,
        Err(e) => panic!("{e}"),
    };
    assert!(warnings.iter().any(|w| w == "短絡指定: K1 ピン23"), "{warnings:?}");
}

/// A relay contact wired to a port without naming a contact is warned with the printed terminal.
/// ポートにつないだ接点の警告も、印字した端子番号で書きます。
#[test]
fn the_port_warning_names_the_printed_terminal() {
    let e = drawn(vec![coil(1, "2NO"), no(2, 60.0)]);
    let mut diags = vec![crate::verify::Diagnostic {
        severity: crate::verify::Severity::Warning,
        code: crate::port::PORT_TO_PLAIN_PIN.into(),
        message: "K1:1 は 39:U3 (GND) につながっています".into(),
        sheet_id: sheet(&e),
        entity_ids: vec![uid(2)],
    }];
    crate::device_function::name_terminals(e.project(), &mut diags);
    assert_eq!(diags[0].message, "K1:13 は 39:U3 (GND) につながっています");
}

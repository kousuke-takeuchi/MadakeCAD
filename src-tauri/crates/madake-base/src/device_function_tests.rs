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
        .map(|d| d.message)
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

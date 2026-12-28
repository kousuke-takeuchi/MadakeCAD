use std::collections::BTreeMap;

use uuid::Uuid;

use super::*;
use crate::command::{Command, Engine};
use crate::device::DeviceId;
use crate::geometry::Point;
use crate::model::Entity;

fn text(t: &str) -> RatingValue {
    RatingValue::Text(t.into())
}

fn number(n: f64) -> RatingValue {
    RatingValue::Number(n)
}

fn symbol(symbol_id: &str, reference: &str, value: &str, attrs: &[(&str, &str)]) -> Entity {
    Entity::Symbol(SymbolInstance {
        device: None,
        function: None,
        id: Uuid::new_v4(),
        symbol_id: symbol_id.into(),
        at: Point::new(100.0, 100.0),
        rotation: 0,
        mirror: false,
        reference: reference.into(),
        value: value.into(),
        attrs: attrs.iter().map(|(k, v)| ((*k).into(), (*v).into())).collect(),
    })
}

/// シンボルを置いたエンジンと、シートとシンボルと機器のid。
fn placed(entity: Entity) -> (Engine, SheetId, EntityId, DeviceId) {
    let mut engine = Engine::new(Project::new("t"));
    let sheet_id = engine.project().sheets[0].id;
    let id = entity.id();
    engine.execute(Command::AddEntity { sheet_id, entity }).unwrap();
    let device = symbol_of(&engine, id).device.expect("参照記号のある部品には機器がある");
    (engine, sheet_id, id, device)
}

fn symbol_of(engine: &Engine, id: EntityId) -> SymbolInstance {
    match &engine.project().sheets[0].entities[&id] {
        Entity::Symbol(s) => s.clone(),
        other => panic!("{other:?}"),
    }
}

fn set(engine: &mut Engine, id: DeviceId, field: Field, value: Option<RatingValue>) -> crate::Result<crate::command::Patch> {
    engine.execute(Command::SetDeviceElectrical { id, values: BTreeMap::from([(field, value)]) })
}

fn resolved_attr(engine: &Engine, id: EntityId, key: &str) -> Option<String> {
    let project = engine.project();
    let sheet = resolved_sheet(project, &project.sheets[0]);
    match &sheet.entities[&id] {
        Entity::Symbol(s) => s.attrs.get(key).cloned(),
        other => panic!("{other:?}"),
    }
}

/// A number with a prefix and unit is read into the base unit of the field.
/// 接頭語と単位を付けた数値は、項目の基本の単位の値として読み取ります。
#[test]
fn input_with_prefix_and_unit_is_read() {
    for (field, input, value) in [
        (Field::RatedA, "500mA", 0.5),
        (Field::RatedA, "0.5 A", 0.5),
        (Field::RatedA, "0.5", 0.5),
        (Field::RatedW, "0.75kW", 750.0),
        (Field::CoilV, "DC", f64::NAN),
        (Field::ResistanceOhm, "10kΩ", 10_000.0),
        (Field::BreakingKa, "2.5kA", 2.5),
        (Field::BreakingKa, "2.5", 2.5),
        (Field::PickupRatio, "85%", 0.85),
        (Field::PickupRatio, "85 %", 0.85),
        (Field::Poles, "3", 3.0),
    ] {
        match parse_input(field, &text(input)) {
            Ok(RatingValue::Number(n)) => assert!((n - value).abs() < 1e-9, "{input}: {n}"),
            other => assert!(value.is_nan() && other.is_err(), "{input}: {other:?}"),
        }
    }
}

/// Text that holds more than one value, such as "3P 20A", is refused instead of being guessed.
/// 「3P 20A」のように数が複数ある文字は、推測せずに形式のエラーにします。
#[test]
fn input_with_several_numbers_is_refused() {
    for input in ["3P 20A", "2.5-4A", "20A 30A", "abc", "500MA"] {
        assert_eq!(parse_input(Field::RatedA, &text(input)), Err(InputError::Format), "{input}");
    }
}

/// A value with the unit of another quantity is refused as a wrong unit.
/// 別の量の単位を付けた値は、単位のエラーにします。
#[test]
fn input_with_another_unit_is_refused() {
    assert_eq!(parse_input(Field::CoilV, &text("24 A")), Err(InputError::Unit));
    assert_eq!(parse_input(Field::PickupRatio, &text("85V")), Err(InputError::Unit));
}

/// A negative value, a ratio above 100 % and a fractional number of poles are refused.
/// 負の値、100%を超える割合、小数の極数は、範囲のエラーにします。
#[test]
fn input_out_of_range_is_refused() {
    for (field, input) in [(Field::RatedA, "-1"), (Field::PickupRatio, "120%"), (Field::Poles, "1.5"), (Field::Eta, "90")] {
        assert_eq!(parse_input(field, &text(input)), Err(InputError::Range), "{input}");
    }
}

/// Values are shown with their unit, using m and k prefixes.
/// 値は、単位と m・k の接頭語を付けて表示します。
#[test]
fn values_are_shown_with_their_unit() {
    for (field, value, shown) in [
        (Field::CoilA, 0.04, "40 mA"),
        (Field::RatedA, 5.0, "5 A"),
        (Field::RatedW, 1500.0, "1.5 kW"),
        (Field::ResistanceOhm, 10_000.0, "10 kΩ"),
        (Field::BreakingKa, 2.5, "2.5 kA"),
        (Field::PickupRatio, 0.85, "85 %"),
        (Field::Poles, 3.0, "3"),
    ] {
        assert_eq!(format_value(field, &number(value)), shown);
    }
}

/// An entered value is stored on the device with its unit converted, and undo removes it again.
/// 入力した値は単位を換算して機器に保存し、元に戻すと消えます。
#[test]
fn an_entered_value_is_stored_on_the_device_and_undone() {
    let (mut engine, _, _, device) = placed(symbol("lamp", "L1", "", &[]));
    set(&mut engine, device, Field::RatedA, Some(text("500mA"))).unwrap();
    assert_eq!(engine.project().devices[&device].electrical, BTreeMap::from([(Field::RatedA, number(0.5))]));
    engine.undo().unwrap();
    assert!(engine.project().devices[&device].electrical.is_empty());
    engine.redo().unwrap();
    assert_eq!(engine.project().devices[&device].electrical[&Field::RatedA], number(0.5));
}

/// An entry that cannot be read changes nothing.
/// 読み取れない入力は、何も変えずにエラーにします。
#[test]
fn an_unreadable_entry_changes_nothing() {
    let (mut engine, _, _, device) = placed(symbol("fuse", "F1", "", &[]));
    assert!(set(&mut engine, device, Field::RatedA, Some(text("3P 20A"))).is_err());
    assert!(engine.project().devices[&device].electrical.is_empty());
}

/// Entering a value removes the older attribute for the same item, so the attribute does not hide the entry, and undo brings both back.
/// 値を入力すると、同じ項目の以前の属性は取り除き (属性が入力を隠さないように)、元に戻すと両方戻ります。
#[test]
fn an_entry_replaces_the_older_attribute() {
    let (mut engine, _, id, device) = placed(symbol("lamp", "L1", "", &[("current_a", "2")]));
    set(&mut engine, device, Field::RatedA, Some(number(0.5))).unwrap();
    assert!(!symbol_of(&engine, id).attrs.contains_key("current_a"));
    assert_eq!(resolved_attr(&engine, id, "current_a").as_deref(), Some("0.5"));
    engine.undo().unwrap();
    assert_eq!(symbol_of(&engine, id).attrs["current_a"], "2");
    assert!(engine.project().devices[&device].electrical.is_empty());
}

/// Removing an entered value goes back to the value of the parts database.
/// 入力した値を消すと、部品DBの値に戻ります。
#[test]
fn removing_an_entry_returns_to_the_part_value() {
    let (mut engine, _, id, device) = placed(symbol("fuse", "F1", "", &[("part_ratings", r#"{"rated_a":5.0}"#)]));
    set(&mut engine, device, Field::RatedA, Some(number(3.0))).unwrap();
    assert_eq!(resolved_attr(&engine, id, "rating_a").as_deref(), Some("3"));
    set(&mut engine, device, Field::RatedA, None).unwrap();
    assert_eq!(resolved_attr(&engine, id, "rating_a").as_deref(), Some("5"));
}

/// An attribute written by the Link API, MCP or CLI is stronger than the entered and the part values.
/// Link API・MCP・CLI が書いた属性は、入力値と部品DBの値より優先します。
#[test]
fn an_attribute_is_stronger_than_the_stored_values() {
    let (engine, _, id, _) = placed(symbol("lamp", "L1", "", &[("current_a", "2"), ("part_ratings", r#"{"rated_a":5.0}"#)]));
    assert_eq!(resolved_attr(&engine, id, "current_a").as_deref(), Some("2"));
}

/// A direct current load with only its power and voltage gets the current from the two.
/// 消費電力と電圧だけの直流の負荷は、割り算した電流で計算します。
#[test]
fn a_dc_load_current_comes_from_power_and_voltage() {
    let (engine, _, id, _) = placed(symbol("lamp", "L1", "", &[("part_ratings", r#"{"rated_w":6.0,"rated_v":24.0}"#)]));
    assert_eq!(resolved_attr(&engine, id, "current_a").as_deref(), Some("0.25"));
}

/// An alternating current load gets no current from its power, because AC is not calculated.
/// 交流の負荷は、交流を計算しないため消費電力から電流を作りません。
#[test]
fn an_ac_load_current_is_not_derived() {
    let (engine, _, id, _) =
        placed(symbol("lamp", "L1", "", &[("part_ratings", r#"{"system":"ac3","rated_w":750.0,"rated_v":200.0}"#)]));
    assert_eq!(resolved_attr(&engine, id, "current_a"), None);
}

/// Copying a part under a new reference designator keeps the values entered for it.
/// 参照記号を変えて複製した部品には、元の部品で入力した値を引き継ぎます。
#[test]
fn a_copy_keeps_the_entered_values() {
    let (mut engine, sheet_id, id, device) = placed(symbol("lamp", "L1", "", &[]));
    set(&mut engine, device, Field::RatedA, Some(number(0.5))).unwrap();
    let mut copy = symbol_of(&engine, id);
    copy.id = Uuid::new_v4();
    copy.reference = "L2".into();
    let copy_id = copy.id;
    engine.execute(Command::AddEntity { sheet_id, entity: Entity::Symbol(copy) }).unwrap();
    let made = symbol_of(&engine, copy_id).device.unwrap();
    assert_ne!(made, device);
    assert_eq!(engine.project().devices[&made].electrical[&Field::RatedA], number(0.5));
}

/// The project settings are stored by a command, rejected when out of range, and restored by undo.
/// 電気の設定はコマンドで保存し、範囲外は断り、元に戻せます。
#[test]
fn electrical_settings_are_stored_and_undone() {
    let mut engine = Engine::new(Project::new("t"));
    let settings = ElectricalSettings { voltage_drop_percent: 5.0, ..Default::default() };
    engine.execute(Command::SetElectricalSettings { settings: settings.clone() }).unwrap();
    assert_eq!(engine.project().electrical, settings);
    engine.undo().unwrap();
    assert!(engine.project().electrical.is_default());
    for bad in [
        ElectricalSettings { reduction_factor: 1.5, ..Default::default() },
        ElectricalSettings { voltage_drop_percent: 0.0, ..Default::default() },
        ElectricalSettings { default_source_voltage: -1.0, ..Default::default() },
        ElectricalSettings { ampacity_table: "other".into(), ..Default::default() },
    ] {
        assert!(engine.execute(Command::SetElectricalSettings { settings: bad }).is_err());
    }
}

/// Default settings are not written into the project file.
/// 既定の設定は、図面のファイルに書きません。
#[test]
fn default_settings_are_not_saved() {
    let json = crate::io::project_text(&Project::new("t")).unwrap();
    assert!(!json.contains("voltage_drop_percent"), "{json}");
}

/// The panel shows where each value comes from, and offers the part value when the entry differs.
/// 画面には値の出所を示し、部品DBと違う値を入力したときは部品DBの値も示します。
#[test]
fn the_view_names_the_source_of_each_value() {
    let ratings = r#"{"coil_v":24.0,"coil_system":"dc","coil_a":0.04,"contact_a":5.0}"#;
    let (mut engine, sheet_id, id, device) = placed(symbol("relay_coil", "K1", "RLY-24V", &[("part_ratings", ratings)]));
    set(&mut engine, device, Field::ContactA, Some(number(3.0))).unwrap();
    let view = view(engine.project(), sheet_id, &[id], &BTreeMap::new()).unwrap();
    assert_eq!(view.role, Role::Coil);
    let field = |f: Field| view.fields.iter().find(|v| v.field == f).unwrap();
    assert_eq!((field(Field::CoilV).text.as_str(), field(Field::CoilV).source), ("24 V", ValueSource::Part));
    let contact = field(Field::ContactA);
    assert_eq!((contact.text.as_str(), contact.source, contact.part_text.as_deref()), ("3 A", ValueSource::Input, Some("5 A")));
    let pickup = field(Field::PickupRatio);
    assert_eq!((pickup.text.as_str(), pickup.source, pickup.detail), ("85 %", ValueSource::Default, true));
    let dropout = field(Field::DropoutRatio);
    assert_eq!((dropout.text.as_str(), dropout.source, dropout.detail), ("10 %", ValueSource::Default, true));
}

/// A value that could not be read stays visible as text and the item is shown as not set.
/// 読み取れない以前の値は文字のまま示し、項目は未設定にします。
#[test]
fn the_view_keeps_an_unreadable_old_value() {
    let (engine, sheet_id, id, _) = placed(symbol("fuse", "F2", "", &[("rating_a", "2.5-4A")]));
    let view = view(engine.project(), sheet_id, &[id], &BTreeMap::new()).unwrap();
    let rated = view.fields.iter().find(|f| f.field == Field::RatedA).unwrap();
    assert_eq!((rated.source, rated.old_text.as_deref(), rated.text.as_str()), (ValueSource::Unset, Some("2.5-4A"), ""));
}

/// A draft that cannot be read is marked with its reason before it is applied.
/// 読み取れない下書きには、適用の前に理由を示します。
#[test]
fn the_view_reports_a_bad_draft() {
    let (engine, sheet_id, id, _) = placed(symbol("relay_coil", "K2", "", &[]));
    let drafts = BTreeMap::from([(Field::CoilV, "24 A".to_string())]);
    let view = view(engine.project(), sheet_id, &[id], &drafts).unwrap();
    assert_eq!(view.fields.iter().find(|f| f.field == Field::CoilV).unwrap().error, Some(InputError::Unit));
}

/// Terminals and parts without a reference designator have no electrical section.
/// 端子台と、参照記号のない部品には、電気特性を表示しません。
#[test]
fn parts_without_an_electrical_role_have_no_view() {
    let (engine, sheet_id, id, _) = placed(symbol("terminal_block_4p", "TB1", "", &[]));
    assert!(view(engine.project(), sheet_id, &[id], &BTreeMap::new()).is_none());
}

/// With several parts of one role selected, differing values are marked as mixed; different roles show nothing.
/// 同じ役割の部品を複数選ぶと、違う値は「複数の値」になり、役割が違うと表示しません。
#[test]
fn several_parts_share_one_view() {
    let (mut engine, sheet_id, first, _) = placed(symbol("lamp", "L1", "", &[("current_a", "1")]));
    let second = symbol("lamp", "L2", "", &[("current_a", "2")]);
    let fuse = symbol("fuse", "F1", "", &[]);
    let (second_id, fuse_id) = (second.id(), fuse.id());
    engine.execute(Command::AddEntity { sheet_id, entity: second }).unwrap();
    engine.execute(Command::AddEntity { sheet_id, entity: fuse }).unwrap();
    let both = view(engine.project(), sheet_id, &[first, second_id], &BTreeMap::new()).unwrap();
    assert_eq!(both.devices.len(), 2);
    assert!(both.fields.iter().find(|f| f.field == Field::RatedA).unwrap().mixed);
    assert!(both.fields.iter().all(|f| !f.detail));
    assert!(view(engine.project(), sheet_id, &[first, fuse_id], &BTreeMap::new()).is_none());
}

/// 版37の図面 (属性で定格を持つ) を読み込む。
fn old_file(entities: Vec<Entity>) -> crate::io::Loaded {
    old_file_with(entities, |_| {})
}

/// `old_file`と同じ。編集では作れない古い内容を、書き出す前に`change`で作る。
fn old_file_with(entities: Vec<Entity>, change: impl FnOnce(&mut Project)) -> crate::io::Loaded {
    let mut engine = Engine::new(Project::new("t"));
    let sheet_id = engine.project().sheets[0].id;
    for entity in entities {
        engine.execute(Command::AddEntity { sheet_id, entity }).unwrap();
    }
    let mut project = engine.project().clone();
    project.format_version = ELECTRICAL_DATA_FORMAT - 1;
    change(&mut project);
    let dir = std::env::temp_dir().join(format!("madake-elec-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("old.mdkproj");
    std::fs::write(&path, serde_json::to_string(&project).unwrap()).unwrap();
    let loaded = crate::io::load_project_with_notes(&path).unwrap();
    std::fs::remove_dir_all(&dir).ok();
    loaded
}

/// Opening an older drawing moves readable rating attributes to the device and leaves unreadable ones, listing what to check.
/// 以前の図面を開くと、読み取れる定格の属性は機器へ移し、読み取れないものは残して、確認する値を知らせます。
#[test]
fn migration_moves_readable_values_and_lists_the_rest() {
    let lamp = symbol("lamp", "L1", "", &[("current_a", "500mA")]);
    let fuse = symbol("fuse", "F1", "", &[("rating_a", "2.5-4A")]);
    let (lamp_id, fuse_id) = (lamp.id(), fuse.id());
    let loaded = old_file(vec![lamp, fuse]);
    let sheet = &loaded.project.sheets[0];
    let of = |id| match &sheet.entities[&id] {
        Entity::Symbol(s) => s.clone(),
        other => panic!("{other:?}"),
    };
    let lamp = of(lamp_id);
    assert!(!lamp.attrs.contains_key("current_a"));
    assert_eq!(loaded.project.devices[&lamp.device.unwrap()].electrical[&Field::RatedA], number(0.5));
    let fuse = of(fuse_id);
    assert_eq!(fuse.attrs["rating_a"], "2.5-4A");
    assert!(loaded.project.devices[&fuse.device.unwrap()].electrical.is_empty());
    let notes: Vec<&str> = loaded.migration_notes.iter().map(|n| n.message.as_str()).collect();
    assert!(notes.iter().any(|n| n.starts_with("L1: ") && n.contains("500") && n.contains("500 mA")), "{notes:?}");
    assert!(notes.iter().any(|n| n.starts_with("F1: ") && n.contains("読み取れません")), "{notes:?}");
}

/// After an old file is converted, a value that is read differently is listed as a change, and a value that cannot be read is listed as something to check.
/// 旧形式の図面を変換したとき、読み方が変わった値は「変更」、読み取れない値は「要確認」として知らせる。
#[test]
fn the_conversion_list_separates_changes_from_values_to_check() {
    use crate::conversion::NoteKind;
    let loaded = old_file(vec![
        symbol("lamp", "L1", "", &[("current_a", "500mA")]),
        symbol("fuse", "F1", "", &[("rating_a", "2.5-4A")]),
    ]);
    let kind = |start: &str, part: &str| {
        loaded.migration_notes.iter().find(|n| n.message.starts_with(start) && n.message.contains(part)).unwrap().kind
    };
    assert_eq!(kind("L1: ", "以前の版では"), NoteKind::Changed);
    assert_eq!(kind("F1: ", "読み取れません"), NoteKind::NeedsCheck);
}

/// Two parts that carry the same reference designator by mistake are separate devices, and each keeps its own value.
/// 誤って同じ参照記号を付けた2つの部品は別の機器のままで、それぞれの値を移します。
#[test]
fn migration_keeps_each_duplicate_value() {
    // 重複した参照記号は、いまの版の編集では作れない
    let lamps = vec![symbol("lamp", "L1", "", &[("current_a", "1")]), symbol("lamp", "L2", "", &[("current_a", "2")])];
    let loaded = old_file_with(lamps, |project| {
        project.devices.values_mut().for_each(|d| d.tag.product = "L1".into());
        for e in project.sheets[0].entities.values_mut() {
            if let Entity::Symbol(s) = e {
                s.reference = "L1".into();
            }
        }
    });
    assert_eq!(loaded.project.devices.len(), 2);
    let mut values: Vec<_> = loaded.project.devices.values().filter_map(|d| d.electrical.get(&Field::RatedA)).collect();
    values.sort_by(|a, b| format!("{a:?}").cmp(&format!("{b:?}")));
    assert_eq!(values, vec![&number(1.0), &number(2.0)]);
}

/// An AC voltage attribute is not moved into a plain voltage, so the alternating mark is not lost.
/// 交流の電圧の属性は、交流の印が失われないように移しません。
#[test]
fn migration_keeps_an_ac_voltage_as_text() {
    let battery = symbol("battery", "G1", "", &[("voltage", "AC200V")]);
    let id = battery.id();
    let loaded = old_file(vec![battery]);
    let Entity::Symbol(s) = &loaded.project.sheets[0].entities[&id] else { panic!() };
    assert_eq!(s.attrs["voltage"], "AC200V");
}

/// An older file that will change meaning keeps a copy of the original when it is saved.
/// 意味の変わる変換をした図面は、保存すると古いファイルの写しを残します。
#[test]
fn saving_a_migrated_drawing_keeps_the_old_file() {
    let dir = std::env::temp_dir().join(format!("madake-elec-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("old.mdkproj");
    let mut project = Project::new("t");
    project.format_version = ELECTRICAL_DATA_FORMAT - 1;
    std::fs::write(&path, serde_json::to_string(&project).unwrap()).unwrap();
    let loaded = crate::io::load_project_with_notes(&path).unwrap();
    crate::io::save_project(&path, &loaded.project).unwrap();
    assert!(dir.join(format!("old.v{}.mdkproj.bak", ELECTRICAL_DATA_FORMAT - 1)).is_file());
    std::fs::remove_dir_all(&dir).ok();
}

/// A parts database of the previous version gets the ratings column, keeps a copy, and reads typed ratings from the older columns.
/// 前の版の部品DBは、写しを残して定格の列を足し、以前の列から型付きの定格を読み取ります。
#[test]
fn an_older_parts_database_reads_typed_ratings() {
    let dir = std::env::temp_dir().join(format!("madake-elec-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("parts.sqlite");
    drop(crate::parts::PartsDb::open(&path).unwrap());
    let conn = rusqlite::Connection::open(&path).unwrap();
    conn.execute_batch("ALTER TABLE parts DROP COLUMN ratings; UPDATE meta SET value='8' WHERE key='schema_version';").unwrap();
    drop(conn);
    let db = crate::parts::PartsDb::open(&path).unwrap();
    let relay = db.get_part("MDK-RLY-24V").unwrap().unwrap();
    assert_eq!(relay.ratings[&Field::CoilV], number(24.0));
    assert_eq!(relay.ratings[&Field::CoilSystem], text("dc"));
    assert_eq!(relay.ratings[&Field::CoilA], number(0.05));
    assert_eq!(db.get_part("MDK-FUSE-5A").unwrap().unwrap().ratings[&Field::RatedA], number(5.0));
    assert!(dir.join("parts.v8.sqlite.bak").is_file());
    std::fs::remove_dir_all(&dir).ok();
}

/// A copied or registered macro part carries the values entered for it, so pasting does not lose them.
/// コピーやマクロに登録した部品は、入力した値を持って行くので、貼り付けても値を失いません。
#[test]
fn a_macro_carries_the_entered_values() {
    let (mut engine, sheet_id, id, device) = placed(symbol("lamp", "L1", "", &[]));
    set(&mut engine, device, Field::RatedA, Some(number(0.5))).unwrap();
    let meta = crate::macros::MacroMeta { name: "m".into(), ..Default::default() };
    let saved = crate::macros::save_macro(engine.project(), sheet_id, &[id], &meta).unwrap();
    assert_eq!(saved.commands[0]["entity"]["attrs"]["current_a"], "500 mA");
    assert!(!symbol_of(&engine, id).attrs.contains_key("current_a"), "元の図面は変えない");
}

/// A drawing file of format 37 opens with its readable ratings moved to the devices and the rest listed for review.
/// 形式37の図面ファイルは、読み取れる定格を機器へ移し、残りを確認の対象として知らせて開きます。
#[test]
fn a_format_37_file_is_migrated() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/electrical-v37.mdkproj");
    let loaded = crate::io::load_project_with_notes(&path).unwrap();
    assert_eq!(loaded.project.format_version, crate::model::FORMAT_VERSION);
    let values: Vec<&Ratings> = loaded.project.devices.values().map(|d| &d.electrical).filter(|r| !r.is_empty()).collect();
    assert_eq!(values, vec![&BTreeMap::from([(Field::RatedA, number(0.5))])]);
    assert!(loaded.migration_notes.iter().any(|n| n.message.starts_with("F1: ")));
}

/// A number is not accepted for a choice such as the kind of supply, and an empty text is not stored.
/// 電源の種類のような選択肢に数は入力できず、空の文字も保存しません。
#[test]
fn a_choice_refuses_a_number_and_text_must_not_be_empty() {
    assert_eq!(parse_input(Field::System, &number(1.0)), Err(InputError::Format));
    assert_eq!(parse_input(Field::Curve, &text(" ")), Err(InputError::Format));
}

/// Decimal commas, thousands separators, shared units and percent in a current are refused; full-width digits are read.
/// 小数や桁区切りのコンマ、単位を共有する値、電流の「%」は断り、全角の数字は読み取ります。
#[test]
fn input_is_never_partly_read() {
    for input in ["2,5", "1,000", "200/220V", "5%", "1e3", "2.5KA", "1 500", "", "-"] {
        assert!(parse_input(Field::RatedA, &text(input)).is_err(), "{input}");
    }
    assert!(parse_input(Field::NominalV, &text("200/220V")).is_err());
    assert_eq!(parse_input(Field::RatedA, &text("５００ｍＡ")), Ok(number(0.5)));
}

/// The pick-up voltage written as an attribute means the same in the panel and in the calculation.
/// 属性に書いた動作電圧は、画面の表示と計算で同じ値になります。
#[test]
fn the_panel_and_the_calculation_read_the_same_pickup() {
    for (raw, shown, ratio) in [("0.7", "70 %", 0.7), ("70 %", "70 %", 0.7), ("70%", "70 %", 0.7)] {
        let (engine, sheet_id, id, _) = placed(symbol("relay_coil", "K1", "", &[("pickup_ratio", raw)]));
        let seen = view(engine.project(), sheet_id, &[id], &BTreeMap::new()).unwrap();
        assert_eq!(seen.fields.iter().find(|f| f.field == Field::PickupRatio).unwrap().text, shown, "{raw}");
        let used = crate::sim::pickup_ratio(&Default::default(), &symbol_of(&engine, id));
        assert!((used - ratio).abs() < 1e-9, "{raw}: {used}");
    }
}

/// A value field such as "24V 5W" is shown as voltage and power, and an entered voltage is used with that power.
/// 値の欄の「24V 5W」は電圧と電力として表示し、電圧を入力するとその電力と合わせて計算します。
#[test]
fn the_power_in_the_value_field_is_shown_and_used() {
    let (mut engine, sheet_id, id, device) = placed(symbol("lamp", "L1", "24V 5W", &[]));
    let seen = view(engine.project(), sheet_id, &[id], &BTreeMap::new()).unwrap();
    assert_eq!(seen.fields.iter().find(|f| f.field == Field::RatedW).unwrap().text, "5 W");
    assert_eq!(resolved_attr(&engine, id, "current_a"), None, "値の欄だけなら、値の欄の読み取りを使う");
    set(&mut engine, device, Field::RatedV, Some(number(12.0))).unwrap();
    let amps: f64 = resolved_attr(&engine, id, "current_a").unwrap().parse().unwrap();
    assert!((amps - 5.0 / 12.0).abs() < 1e-9, "{amps}");
}

/// The resistance in the value field of a resistor is shown, with or without the ohm sign.
/// 抵抗器の値の欄の抵抗値は、「Ω」を省いても表示します。
#[test]
fn the_resistance_comes_from_the_value_field() {
    for (value, shown) in [("10k", "10 kΩ"), ("4.7kΩ", "4.7 kΩ"), ("RES-10K-A", "")] {
        let (engine, sheet_id, id, _) = placed(symbol("resistor", "R1", value, &[]));
        let seen = view(engine.project(), sheet_id, &[id], &BTreeMap::new()).unwrap();
        assert_eq!(seen.fields[0].text, shown, "{value}");
    }
}

/// A part number in the value field is not shown as an old value that could not be read.
/// 値の欄の型番は、読み取れなかった以前の値としては表示しません。
#[test]
fn a_part_number_is_not_an_old_value() {
    let (engine, sheet_id, id, _) = placed(symbol("fuse", "F1", "DEMO-FU-2A", &[]));
    let seen = view(engine.project(), sheet_id, &[id], &BTreeMap::new()).unwrap();
    let rated = seen.fields.iter().find(|f| f.field == Field::RatedA).unwrap();
    assert_eq!((rated.old_text.as_deref(), rated.source), (None, ValueSource::Unset));
}

/// Values that differ between the selected parts are not represented by the value of the first part.
/// 選択した部品で値が違うときは、最初の部品の値を表示しません。
#[test]
fn a_mixed_value_shows_no_text() {
    let (mut engine, sheet_id, first, _) = placed(symbol("lamp", "L1", "", &[("current_a", "1")]));
    let second = symbol("lamp", "L2", "", &[("current_a", "2")]);
    let id = second.id();
    engine.execute(Command::AddEntity { sheet_id, entity: second }).unwrap();
    let seen = view(engine.project(), sheet_id, &[first, id], &BTreeMap::new()).unwrap();
    assert_eq!(seen.fields.iter().find(|f| f.field == Field::RatedA).unwrap().text, "");
}

/// A coil renamed away from its contacts keeps the values entered for it, and undo restores the drawing exactly.
/// 接点を残してコイルの参照記号だけを変えても入力した値は残り、元に戻すと図面は完全に元どおりになります。
#[test]
fn a_renamed_coil_keeps_its_entered_values() {
    let (mut engine, sheet_id, id, device) = placed(symbol("relay_coil", "K1", "", &[]));
    engine.execute(Command::AddEntity { sheet_id, entity: symbol("relay_contact_no", "K1", "", &[]) }).unwrap();
    set(&mut engine, device, Field::CoilV, Some(number(48.0))).unwrap();
    let before = serde_json::to_value(engine.project()).unwrap();
    let mut coil = symbol_of(&engine, id);
    coil.reference = "K2".into();
    engine.execute(Command::UpdateEntity { sheet_id, entity: Entity::Symbol(coil) }).unwrap();
    let made = symbol_of(&engine, id).device.unwrap();
    assert_ne!(made, device);
    assert_eq!(engine.project().devices[&made].electrical, BTreeMap::from([(Field::CoilV, number(48.0))]));
    let after = serde_json::to_value(engine.project()).unwrap();
    engine.undo().unwrap();
    assert_eq!(serde_json::to_value(engine.project()).unwrap(), before);
    engine.redo().unwrap();
    assert_eq!(serde_json::to_value(engine.project()).unwrap(), after);
}

/// A duplicated sheet keeps the entered values of every part on it.
/// シートを複製しても、部品に入力した値は残ります。
#[test]
fn a_duplicated_sheet_keeps_the_entered_values() {
    let (mut engine, sheet_id, _, device) = placed(symbol("lamp", "L1", "", &[]));
    set(&mut engine, device, Field::RatedA, Some(number(0.5))).unwrap();
    engine.execute(Command::DuplicateSheet { sheet_id, name: None }).unwrap();
    let project = engine.project();
    let copy = project.sheets.iter().find(|s| s.id != sheet_id).unwrap();
    let Some(Entity::Symbol(s)) = copy.entities.values().next() else { panic!() };
    assert_eq!(project.devices[&s.device.unwrap()].electrical[&Field::RatedA], number(0.5));
}

/// Values carried by a copy are read back exactly, including percent, hertz and values with many digits.
/// 複製が持って行く値は、%、Hz、桁の多い値も含めて、同じ値に戻ります。
#[test]
fn carried_values_are_read_back_exactly() {
    for (symbol_id, field, value) in [
        ("relay_coil", Field::PickupRatio, 0.7),
        ("battery", Field::FrequencyHz, 60.0),
        ("battery", Field::ShortCircuitKa, 2.5),
        ("lamp", Field::RatedA, 1.0 / 3.0),
        ("lamp", Field::RatedA, 5e-9),
        ("lamp", Field::RatedW, 1234.56789012),
    ] {
        let (mut engine, _, id, device) = placed(symbol(symbol_id, "X1", "", &[]));
        set(&mut engine, device, field, Some(number(value))).unwrap();
        let mut copy = Entity::Symbol(symbol_of(&engine, id));
        carry_inputs(engine.project(), &mut copy);
        let Entity::Symbol(copy) = copy else { panic!() };
        let key = attr_names(role_of(&crate::symbol::resolve_symbol(symbol_id).unwrap()).unwrap(), field)[0].clone();
        assert_eq!(read_old(field, &copy.attrs[&key]), Some(number(value)), "{}", copy.attrs[&key]);
    }
}

/// Opening an old drawing says that a part's rated current cannot be told from an entered one, and that it stays entered.
/// 以前の図面を開くと、定格電流が部品DBの値か入力した値かを区別できず、「入力」の値として残すことを知らせます。
#[test]
fn migration_says_when_the_source_is_unknown() {
    let lamp = symbol("lamp", "L1", "SAMPLE-LAMP", &[("current_a", "0.5")]);
    let loaded = old_file(vec![lamp, symbol("lamp", "L2", "", &[("current_a", "1")])]);
    let notes: Vec<&str> = loaded.migration_notes.iter().map(|n| n.message.as_str()).filter(|n| n.contains("区別できない")).collect();
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].starts_with("L1: "), "{notes:?}");
}

/// An AC supply that older versions calculated as DC is listed when the drawing is opened.
/// 以前の版が直流として計算していた交流の電源は、図面を開いたときに知らせます。
#[test]
fn migration_lists_ac_supplies() {
    let loaded = old_file(vec![symbol("battery", "G1", "", &[("voltage", "AC200V")]), symbol("battery", "G2", "AC100V", &[])]);
    for label in ["G1: ", "G2: "] {
        assert!(loaded.migration_notes.iter().any(|n| n.message.starts_with(label) && n.message.contains("交流")), "{label}");
    }
}

/// Every unreadable value is listed, however many there are, and opening the saved drawing again lists nothing.
/// 読み取れない値は件数にかかわらず全部知らせ、保存して開き直すと何も知らせません。
#[test]
fn migration_lists_every_unreadable_value_once() {
    let fuses = (1..=40).map(|n| symbol("fuse", &format!("F{n}"), "", &[("rating_a", "2.5-4A")])).collect();
    let loaded = old_file(fuses);
    assert_eq!(loaded.migration_notes.iter().filter(|n| n.message.contains("読み取れません")).count(), 40);
    let path = std::env::temp_dir().join(format!("madake-elec-{}.mdkproj", Uuid::new_v4()));
    crate::io::save_project(&path, &loaded.project).unwrap();
    let again = crate::io::load_project_with_notes(&path).unwrap();
    std::fs::remove_file(&path).ok();
    assert!(again.migration_notes.is_empty(), "{:?}", again.migration_notes);
    assert_eq!(serde_json::to_value(&again.project).unwrap(), serde_json::to_value(&loaded.project).unwrap());
}

/// A part with a rating that cannot be read is refused and changes nothing; a readable text is stored as a number.
/// 読み取れない定格を持つ部品の登録は断って何も変えず、読み取れる文字は数として登録します。
#[test]
fn registering_a_part_checks_its_ratings() {
    let dir = std::env::temp_dir().join(format!("madake-elec-{}", Uuid::new_v4()));
    let db = crate::parts::PartsDb::open(&dir.join("parts.sqlite")).unwrap();
    let part = |value: RatingValue| crate::parts::Part {
        part_no: "SAMPLE-1".into(),
        symbol_id: "fuse".into(),
        ratings: BTreeMap::from([(Field::RatedA, value)]),
        ..Default::default()
    };
    let error = db.upsert_part(&part(text("3P 20A"))).unwrap_err().to_string();
    assert!(error.contains("SAMPLE-1") && error.contains("rated_a") && error.contains("3P 20A"), "{error}");
    assert!(db.upsert_part(&part(number(-1.0))).is_err());
    assert!(db.get_part("SAMPLE-1").unwrap().is_none());
    db.upsert_part(&part(text("500 mA"))).unwrap();
    assert_eq!(db.get_part("SAMPLE-1").unwrap().unwrap().ratings, BTreeMap::from([(Field::RatedA, number(0.5))]));
    drop(db);
    std::fs::remove_dir_all(&dir).ok();
}

/// The AC voltage of a load in the parts database is not used as a DC voltage to work out a current.
/// 部品DBの負荷の交流の電圧は、直流の電圧として電流の計算に使いません。
#[test]
fn an_ac_part_voltage_gives_no_dc_current() {
    let dir = std::env::temp_dir().join(format!("madake-elec-{}", Uuid::new_v4()));
    let db = crate::parts::PartsDb::open(&dir.join("parts.sqlite")).unwrap();
    let part = crate::parts::Part { part_no: "M".into(), symbol_id: "lamp".into(), rated_voltage: "AC200V".into(), ..Default::default() };
    db.upsert_part(&part).unwrap();
    assert!(db.get_part("M").unwrap().unwrap().ratings.is_empty());
    drop(db);
    std::fs::remove_dir_all(&dir).ok();
}

/// One unreadable item in the ratings copied from a part does not discard the others.
/// 部品から写した定格に読み取れない項目があっても、ほかの項目は使います。
#[test]
fn one_bad_part_rating_does_not_hide_the_others() {
    let (engine, _, id, _) = placed(symbol("fuse", "F1", "", &[("part_ratings", r#"{"rated_a":"5 A","poles":"x","unknown":1}"#)]));
    assert_eq!(part_values(&symbol_of(&engine, id)), BTreeMap::from([(Field::RatedA, number(5.0))]));
}

/// A coil that joins an existing device never overwrites a value of that device; it only adds the missing ones.
/// 既にある機器の参照記号に変えたコイルは、その機器の値を上書きせず、ない項目だけを足します。
#[test]
fn joining_a_device_does_not_overwrite_its_values() {
    let (mut engine, sheet_id, id, first) = placed(symbol("relay_coil", "K1", "", &[]));
    engine.execute(Command::AddEntity { sheet_id, entity: symbol("relay_contact_no", "K2", "", &[]) }).unwrap();
    let second = engine.project().devices.values().find(|d| d.tag.product == "K2").unwrap().id;
    set(&mut engine, first, Field::CoilV, Some(number(48.0))).unwrap();
    set(&mut engine, first, Field::CoilA, Some(number(0.04))).unwrap();
    set(&mut engine, second, Field::CoilV, Some(number(24.0))).unwrap();
    let mut coil = symbol_of(&engine, id);
    coil.reference = "K2".into();
    engine.execute(Command::UpdateEntity { sheet_id, entity: Entity::Symbol(coil) }).unwrap();
    assert_eq!(symbol_of(&engine, id).device, Some(second));
    let expected = BTreeMap::from([(Field::CoilV, number(24.0)), (Field::CoilA, number(0.04))]);
    assert_eq!(engine.project().devices[&second].electrical, expected);
}

/// The reference for the settings dialog holds the same ampacity table the verification uses, and the default settings.
/// 電気の設定の画面が読む値は、検証が使う許容電流の表と、既定の設定と同じになる。
#[test]
fn the_reference_values_come_from_the_tables_in_use() {
    let reference = crate::electrical::reference();
    assert_eq!(reference.defaults, ElectricalSettings::default());
    assert!(!reference.ampacity.is_empty());
    for row in &reference.ampacity {
        assert_eq!(crate::rating::ampacity(row.sq), Some(row.amps), "{}sq", row.sq);
    }
    assert!(reference.ampacity.windows(2).all(|w| w[0].sq < w[1].sq));
    assert_eq!(crate::rating::ampacity(reference.ampacity[0].sq / 2.0), None);
    assert_eq!(crate::rating::ampacity(reference.ampacity.last().unwrap().sq + 1.0), None);
}

//! タイマ (画面47): コイルと接点が1台になること、限時接点の端子番号、形式46への変換。

use std::path::{Path, PathBuf};

use madake_base::io::{load_project_with_notes, save_project};
use madake_base::model::{Entity, Project, FORMAT_VERSION};
use madake_base::relay_xref::{relay_devices, CONTACT_UNUSED};
use madake_base::timer::{Delay, TIMER_DELAY_FORMAT};
use madake_base::{Command, Engine};
use serde_json::{json, Value};
use uuid::Uuid;

fn id(n: u32) -> Uuid {
    format!("00000000-0000-0000-0000-{n:012}").parse().unwrap()
}

/// 参照記号K1のシンボルを順に置いた図面。`x`の順が読み順。
fn placed(symbols: &[(&str, Value)]) -> Engine {
    let mut engine = Engine::new(Project::new("timer"));
    let sheet_id = engine.project().sheets[0].id;
    for (n, (symbol_id, attrs)) in symbols.iter().enumerate() {
        let entity: Entity = serde_json::from_value(json!({"kind": "symbol", "id": id(n as u32 + 1), "symbol_id": symbol_id,
            "at": {"x": 30.0 + 40.0 * n as f64, "y": 50.0}, "reference": "K1", "value": "", "attrs": attrs}))
        .unwrap();
        engine.execute(Command::AddEntity { sheet_id, entity }).unwrap();
    }
    engine
}

/// 置いた順 (読み順) の、シンボルごとの端子番号。
fn labels(engine: &Engine) -> Vec<String> {
    let project = engine.project();
    let mut symbols: Vec<_> = project.sheets[0]
        .entities
        .values()
        .filter_map(|e| match e {
            Entity::Symbol(s) => Some(s),
            _ => None,
        })
        .collect();
    symbols.sort_by(|a, b| a.at.x.total_cmp(&b.at.x));
    symbols
        .into_iter()
        .map(|s| {
            madake_base::device_function::pin_labels(&project.devices, s)
                .map_or("-".into(), |l| l.into_iter().map(|p| p.1).collect::<Vec<_>>().join(" "))
        })
        .collect()
}

fn table(engine: &Engine) -> Vec<(String, bool)> {
    let devices = relay_devices(engine.project());
    assert_eq!(devices.len(), 1, "コイルと接点で1台");
    devices[0].contact_map().into_iter().map(|r| (r.terminals, r.address == CONTACT_UNUSED)).collect()
}

fn rows(list: &[(&str, bool)]) -> Vec<(String, bool)> {
    list.iter().map(|(t, unused)| (t.to_string(), *unused)).collect()
}

/// A timer with a contact configuration numbers its timed contacts 15-16/18 and 25-26/28, and an immediate contact of the same reference designator keeps the numbers of a relay contact.
/// 接点構成のあるタイマは、限時接点に15-16/18、2組目に25-26/28の番号を付けます。同じ参照記号の遅延のない接点は、リレー接点の番号のままです。
#[test]
fn timed_and_immediate_contacts_are_numbered_separately() {
    let engine = placed(&[
        ("timer_on_coil", json!({"contact_config": "1NO+2CO"})),
        ("relay_contact_no", json!({})),
        ("timer_on_contact_co", json!({})),
        ("timer_on_contact_co", json!({})),
    ]);
    assert_eq!(labels(&engine), ["A1 A2", "13 14", "15 18 16", "25 28 26"]);
    assert_eq!(table(&engine), rows(&[("13-14", false), ("15-16-18", false), ("25-26-28", false)]));
    let project = engine.project();
    let device = project.devices.values().next().unwrap();
    let delays: Vec<Delay> = device.functions.iter().map(|f| f.delay).collect();
    assert_eq!(delays, [Delay::On, Delay::None, Delay::On, Delay::On]);
}

/// Timed a contacts end in 7 and 8 and timed b contacts in 5 and 6, the unused contacts of the configuration are listed with timed numbers, and undo restores the numbers.
/// 限時のa接点は7と8、b接点は5と6で終わる番号になります。未使用の接点も限時の番号で接点表に出て、取り消すと番号が戻ります。
#[test]
fn timed_make_and_break_contacts_and_spares() {
    let mut engine = placed(&[("timer_off_coil", json!({"contact_config": "2NO+1NC"})), ("timer_off_contact_nc", json!({}))]);
    assert_eq!(labels(&engine), ["A1 A2", "35 36"]);
    assert_eq!(table(&engine), rows(&[("35-36", false), ("17-18", true), ("27-28", true)]));
    let sheet_id = engine.project().sheets[0].id;
    engine.execute(Command::DeleteEntities { sheet_id, ids: vec![id(2)] }).unwrap();
    engine.undo().unwrap();
    assert_eq!(labels(&engine), ["A1 A2", "35 36"]);
}

/// Without a contact configuration the contact table numbers the timed and the immediate contacts each from one, in reading order.
/// 接点構成が無いタイマの接点表は、限時接点と遅延のない接点を、それぞれ読み順に1番から数えます。
#[test]
fn a_timer_without_a_configuration_counts_each_kind_from_one() {
    let engine = placed(&[
        ("timer_on_coil", json!({})),
        ("timer_on_contact_no", json!({})),
        ("relay_contact_no", json!({})),
        ("timer_on_contact_nc", json!({})),
    ]);
    assert_eq!(table(&engine), rows(&[("17-18", false), ("13-14", false), ("25-26", false)]));
    assert!(madake_base::device_function::verify_sheet_named(engine.project(), &engine.project().sheets[0]).iter().all(|d| d.code != "erc.orphan_contact"));
}

/// A part template may name the delay of each function; a timed symbol only takes a function of its own delay.
/// 部品の端子の定義には、機能ごとの遅延の区分を書けます。限時接点のシンボルは、同じ区分の機能だけを使います。
#[test]
fn a_template_names_the_delay_of_each_function() {
    let template = r#"[{"kind":"coil","terminals":["A1","A2"],"delay":"on"},{"kind":"contact_no","terminals":["67","68"],"delay":"on"},{"kind":"contact_no","terminals":["13","14"]}]"#;
    let engine = placed(&[
        ("timer_on_coil", json!({"function_template": template})),
        ("relay_contact_no", json!({})),
        ("timer_on_contact_no", json!({})),
        ("timer_off_contact_no", json!({})),
    ]);
    assert_eq!(labels(&engine), ["A1 A2", "13 14", "67 68", "-"]);
}

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("before-timer-delay.mdkproj")
}

/// A drawing of the previous format opens with the same terminal numbers, and the first save keeps the old file under a name with its version.
/// 前の形式の図面は同じ端子番号で開き、最初の保存で、前の形式のファイルを版番号の付いた名前で残します。
#[test]
fn a_drawing_of_format_45_is_converted_and_kept() {
    assert_eq!((TIMER_DELAY_FORMAT, FORMAT_VERSION), (46, 46));
    let dir = std::env::temp_dir().join(format!("madake-timer-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("a.mdkproj");
    std::fs::copy(fixture(), &path).unwrap();
    let before = std::fs::read(&path).unwrap();
    assert!(String::from_utf8_lossy(&before).contains("\"format_version\": 45"));
    let loaded = load_project_with_notes(&path).unwrap();
    assert_eq!(loaded.project.format_version, FORMAT_VERSION);
    assert_eq!(labels(&Engine::new(loaded.project.clone())), ["A1 A2", "23 24", "11 12"]);
    save_project(&path, &loaded.project).unwrap();
    assert_eq!(std::fs::read(dir.join("a.v45.mdkproj.bak")).unwrap(), before);
    let again = load_project_with_notes(&path).unwrap();
    assert!(again.migration_notes.is_empty());
    assert_eq!(again.project.devices, loaded.project.devices);
    std::fs::remove_dir_all(&dir).ok();
}

/// When a part with a terminal definition replaces the contact configuration, each drawn contact moves to the terminal of its own delay, whatever the order of the definition.
/// 接点構成のタイマを端子の定義のある部品に変更すると、定義の並びによらず、それぞれの接点が同じ遅延の区分の端子に移ります。
#[test]
fn a_definition_set_later_keeps_the_order_within_each_delay() {
    let mut engine = placed(&[
        ("timer_on_coil", json!({"contact_config": "3NO"})),
        ("relay_contact_no", json!({})),
        ("timer_on_contact_no", json!({})),
        ("timer_on_contact_no", json!({})),
    ]);
    assert_eq!(labels(&engine), ["A1 A2", "13 14", "17 18", "27 28"]);
    let template = r#"[{"kind":"coil","terminals":["A1","A2"],"delay":"on"},{"kind":"contact_no","terminals":["57","58"],"delay":"on"},{"kind":"contact_no","terminals":["67","68"],"delay":"on"},{"kind":"contact_no","terminals":["13","14"]}]"#;
    let sheet_id = engine.project().sheets[0].id;
    let mut coil = engine.project().sheets[0].entities[&id(1)].clone();
    let Entity::Symbol(s) = &mut coil else { panic!("symbol") };
    s.attrs = [("function_template".to_string(), template.to_string())].into();
    engine.execute(Command::UpdateEntity { sheet_id, entity: coil }).unwrap();
    assert_eq!(labels(&engine), ["A1 A2", "13 14", "57 58", "67 68"]);
}

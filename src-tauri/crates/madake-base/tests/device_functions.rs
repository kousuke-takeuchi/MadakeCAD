//! 機能と端子番号 (設計 `2026-12-25-device-model-design.md` の段階3): 前の形式からの移行と、図面をまとめて入れる操作。

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use madake_base::device::DEVICE_FUNCTION_FORMAT;
use madake_base::conversion::NoteKind;
use madake_base::io::{load_project, load_project_with_notes, save_project};
use madake_base::macros::{insert_macro, save_macro, MacroMeta};
use madake_base::model::{Entity, Project, SymbolInstance};
use madake_base::{Command, EditOrigin, Engine, Point};
use serde_json::json;
use uuid::Uuid;

/// 見本の図面のid (末尾の12桁が番号)。
fn id(n: u32) -> Uuid {
    format!("00000000-0000-0000-0000-{n:012}").parse().unwrap()
}

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("before-device-functions.mdkproj")
}

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("madake-functions-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

fn contact_tables(project: &Project) -> Vec<(String, Vec<String>)> {
    madake_base::relay_xref::relay_devices(project)
        .into_iter()
        .map(|d| (d.reference.clone(), d.contact_map().into_iter().map(|r| r.terminals).collect()))
        .collect()
}

/// 参照記号ごとの、接点の端子番号 (左から順)。
fn printed(project: &Project, reference: &str) -> Vec<String> {
    let mut found: Vec<(f64, String)> = project
        .sheets
        .iter()
        .flat_map(|s| s.entities.values())
        .filter_map(|e| match e {
            Entity::Symbol(s) if s.reference == reference && s.symbol_id != "relay_coil" => Some((s.at.x, label(project, s))),
            _ => None,
        })
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().map(|f| f.1).collect()
}

fn label(project: &Project, s: &SymbolInstance) -> String {
    let labels = madake_base::device_function::pin_labels(&project.devices, s);
    labels.map_or("-".into(), |l| l.into_iter().map(|p| p.1).collect::<Vec<_>>().join("-"))
}

/// Opening a drawing of the previous format gives the contacts the numbers their contact table already showed, and the wire list prints them.
/// 前の形式の図面を開くと、接点表に出ていた番号が接点の端子番号になり、電線リストにも印字されます。
#[test]
fn a_drawing_of_the_previous_format_gets_the_numbers_of_its_contact_table() {
    let p = load_project(&fixture()).unwrap();
    assert_eq!(printed(&p, "K1"), ["11-12", "23-24"]);
    assert_eq!(printed(&p, "K2"), ["-"], "no contact configuration: symbol pins as before");
    assert_eq!(printed(&p, "K3"), ["13-14", "-"]);
    let tables = contact_tables(&p);
    assert_eq!(tables[0].1, ["11-12", "23-24", "33-34"]);
    assert_eq!(tables[1].1, ["13-14"]);
    assert_eq!(tables[2].1, ["13-14", "—"], "a contact beyond the configuration has no terminal");
    let rows = madake_base::reports::wire_list_rows(&p);
    assert_eq!((rows[0][1].as_str(), rows[0][2].as_str()), ("K1:12", "K1:23"));
}

/// The user is told to check the relays that print other numbers after opening the drawing, and only once.
/// 開いたことで印字する番号が変わったリレーを、要確認の項目として知らせます。知らせは変換した1回だけです。
#[test]
fn opening_an_old_drawing_tells_which_numbers_changed() {
    let loaded = load_project_with_notes(&fixture()).unwrap();
    let notes: Vec<&str> =
        loaded.migration_notes.iter().filter(|n| n.step == DEVICE_FUNCTION_FORMAT).map(|n| n.message.as_str()).collect();
    assert_eq!(notes.len(), 2, "{notes:?}");
    assert!(notes[0].contains("K1, K3") && !notes[0].contains("K2"), "{}", notes[0]);
    assert!(notes[0].contains("K1:1") && notes[0].contains("K1:11"), "{}", notes[0]);
    assert!(notes[1].contains("K3") && !notes[1].contains("K1"), "{}", notes[1]);
    let kinds: Vec<NoteKind> =
        loaded.migration_notes.iter().filter(|n| n.step == DEVICE_FUNCTION_FORMAT).map(|n| n.kind).collect();
    assert_eq!(kinds, [NoteKind::NeedsCheck, NoteKind::NeedsCheck]);
    let dir = TempDir::new("notes");
    let path = dir.0.join("a.mdkproj");
    save_project(&path, &loaded.project).unwrap();
    assert!(load_project_with_notes(&path).unwrap().migration_notes.is_empty());
}

/// The first save after opening an old drawing keeps the old file, because the printed numbers changed.
/// 印字する番号が変わるので、変換した図面の最初の保存で、前の形式のファイルを別の名前で残します。
#[test]
fn the_first_save_keeps_the_file_of_the_previous_format() {
    let dir = TempDir::new("backup");
    let path = dir.0.join("a.mdkproj");
    std::fs::copy(fixture(), &path).unwrap();
    let before = std::fs::read(&path).unwrap();
    let p = load_project(&path).unwrap();
    save_project(&path, &p).unwrap();
    let kept = dir.0.join(format!("a.v{}.mdkproj.bak", DEVICE_FUNCTION_FORMAT - 1));
    assert_eq!(std::fs::read(kept).unwrap(), before);
}

/// Opening, saving and opening again gives the same terminals every time.
/// 開いて保存して開き直しても、端子番号は毎回同じです。
#[test]
fn a_converted_drawing_reopens_unchanged() {
    let dir = TempDir::new("again");
    let path = dir.0.join("a.mdkproj");
    let first = load_project(&fixture()).unwrap();
    let second = load_project(&fixture()).unwrap();
    assert_eq!(serde_json::to_string(&first).unwrap(), serde_json::to_string(&second).unwrap());
    save_project(&path, &first).unwrap();
    let again = load_project(&path).unwrap();
    assert_eq!(serde_json::to_string(&first).unwrap(), serde_json::to_string(&again).unwrap());
}

/// A drawing without a relay that has a contact configuration is converted without a notice.
/// 接点構成のあるリレーが無い図面では、知らせは出ません。
#[test]
fn a_drawing_without_configured_relays_gives_no_notice() {
    let dir = TempDir::new("quiet");
    let path = dir.0.join("a.mdkproj");
    let text = std::fs::read_to_string(fixture()).unwrap().replace("contact_config", "note");
    std::fs::write(&path, text).unwrap();
    assert!(load_project_with_notes(&path).unwrap().migration_notes.is_empty());
}

fn symbol(n: u32, symbol_id: &str, reference: &str, x: f64, attrs: serde_json::Value) -> Entity {
    serde_json::from_value(json!({"kind": "symbol", "id": id(n), "symbol_id": symbol_id,
        "at": {"x": x, "y": 50.0}, "reference": reference, "value": "", "attrs": attrs}))
    .unwrap()
}

/// K1 (3NO) の接点2個。先に描いた右の接点が 13-14、左の接点が 23-24。
fn relay() -> Engine {
    let mut engine = Engine::new(Project::new("functions"));
    let sheet_id = engine.project().sheets[0].id;
    for entity in [
        symbol(1, "relay_coil", "K1", 20.0, json!({"contact_config": "3NO"})),
        symbol(2, "relay_contact_no", "K1", 100.0, json!({})),
        symbol(3, "relay_contact_no", "K1", 60.0, json!({})),
    ] {
        engine.execute(Command::AddEntity { sheet_id, entity }).unwrap();
    }
    assert_eq!(printed(engine.project(), "K1"), ["23-24", "13-14"]);
    engine
}

/// A circuit macro with a relay inserts a new relay with its own terminals and does not touch the one it was made from.
/// リレーを含むマクロを挿入すると、別のリレーとして端子番号が付きます。元のリレーの番号は変わりません。
#[test]
fn a_macro_inserts_a_relay_with_its_own_terminals() {
    let mut inserted = BTreeSet::new();
    for _ in 0..8 {
        inserted.insert(insert_relay_macro());
    }
    assert_eq!(inserted.len(), 1, "the numbers do not depend on the new ids: {inserted:?}");
}

/// マクロにしたリレーを挿入し、入ったリレーの接点の端子番号 (左から順) を返す。
fn insert_relay_macro() -> Vec<String> {
    let mut engine = relay();
    let sheet_id = engine.project().sheets[0].id;
    let meta = MacroMeta { name: "relay".into(), ..Default::default() };
    let saved = save_macro(engine.project(), sheet_id, &[id(1), id(2), id(3)], &meta).unwrap();
    insert_macro(&mut engine, &saved, None, None, sheet_id, Point::new(200.0, 200.0), 0, EditOrigin::User).unwrap();
    assert_eq!(printed(engine.project(), "K1"), ["23-24", "13-14"]);
    let first = printed(engine.project(), "K2");
    let mut sorted = first.clone();
    sorted.sort();
    assert_eq!(sorted, ["13-14", "23-24"]);
    engine.undo().unwrap();
    engine.redo().unwrap();
    assert_eq!(printed(engine.project(), "K2"), first);
    first
}

/// A template draws its relay with terminals of its own, the same ones every time it is applied to an empty drawing.
/// テンプレートのリレーにも端子番号が付き、空の図面に適用すると毎回同じ番号になります。
#[test]
fn a_template_draws_a_relay_with_terminals() {
    let entity = |symbol_id: &str, reference: &str, x: f64, attrs: serde_json::Value| {
        json!({"type": "add_entity", "sheet_id": Uuid::nil(), "entity": {"kind": "symbol", "id": Uuid::new_v4(), "symbol_id": symbol_id,
            "at": {"x": x, "y": 50.0}, "reference": reference, "value": "", "attrs": attrs}})
    };
    for _ in 0..8 {
        let template: madake_base::templates::Template = serde_json::from_value(json!({
            "id": "relay", "name": "relay", "name_ja": "relay", "name_en": "relay", "commands": [
                entity("relay_contact_nc", "K1", 100.0, json!({})),
                entity("relay_contact_no", "K1", 60.0, json!({})),
                entity("relay_coil", "K1", 20.0, json!({"contact_config": "1NO+1NC"})),
            ]
        }))
        .unwrap();
        let mut engine = Engine::new(Project::new("template"));
        let sheet_id = engine.project().sheets[0].id;
        madake_base::templates::apply_template(&mut engine, &template, sheet_id, EditOrigin::User).unwrap();
        assert_eq!(printed(engine.project(), "K1"), ["13-14", "21-22"]);
    }
}

fn rename(engine: &mut Engine, n: u32, reference: &str) {
    let sheet_id = engine.project().sheets[0].id;
    let Some(Entity::Symbol(s)) = engine.project().sheets[0].entities.get(&id(n)) else { panic!("symbol {n}") };
    let mut s = s.clone();
    s.reference = reference.into();
    engine.execute(Command::UpdateEntity { sheet_id, entity: Entity::Symbol(s) }).unwrap();
}

/// Renaming a relay symbol by symbol ends with the terminals it started with.
/// リレーの参照記号を1つずつ変えても、最後は元と同じ端子番号になります。
#[test]
fn renaming_a_relay_symbol_by_symbol_keeps_the_terminals() {
    for order in [[1, 2, 3], [2, 3, 1], [3, 1, 2]] {
        let mut engine = relay();
        for n in order {
            rename(&mut engine, n, "K7");
        }
        let mut numbers = printed(engine.project(), "K7");
        assert_eq!(engine.project().devices.len(), 1);
        if order == [1, 2, 3] {
            assert_eq!(numbers, ["23-24", "13-14"], "{order:?}");
        }
        numbers.sort();
        assert_eq!(numbers, ["13-14", "23-24"], "{order:?}");
    }
}

/// Contacts drawn before their coil join it when it is drawn, and one that leaves gives its pole back.
/// コイルより先に描いた接点は、コイルを描くとその機器に入ります。抜けた接点の極は、次の接点が使えます。
#[test]
fn joining_and_leaving_a_relay_takes_and_frees_a_pole() {
    let mut engine = Engine::new(Project::new("join"));
    let sheet_id = engine.project().sheets[0].id;
    let mut add = |entity: Entity| engine.execute(Command::AddEntity { sheet_id, entity }).map(|_| ()).unwrap();
    add(symbol(2, "relay_contact_no", "K1", 100.0, json!({})));
    add(symbol(3, "relay_contact_no", "K1", 60.0, json!({})));
    add(symbol(1, "relay_coil", "K1", 20.0, json!({"contact_config": "2NO"})));
    assert_eq!(printed(engine.project(), "K1"), ["13-14", "23-24"]);
    rename(&mut engine, 3, "K9");
    assert_eq!(printed(engine.project(), "K1"), ["23-24"]);
    assert_eq!(printed(engine.project(), "K9"), ["-"]);
    rename(&mut engine, 3, "K1");
    assert_eq!(printed(engine.project(), "K1"), ["13-14", "23-24"]);
}

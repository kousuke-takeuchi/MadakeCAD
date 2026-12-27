//! 利用者のシンボル (`~/MadakeCAD/symbols`) を使った図面の機器表。置き場を環境変数で差し替えるので、
//! ほかのテストと別のプロセス (このファイル) にする。

use std::path::PathBuf;
use std::sync::OnceLock;

use madake_base::device::DEVICE_TABLE_FORMAT;
use madake_base::io::{load_project, migrate, save_project};
use madake_base::model::{Entity, Project};
use madake_base::symbol::SymbolDef;
use madake_base::symbol_library::{save_to, USER_SYMBOLS_PATH_ENV};
use serde_json::json;
use uuid::Uuid;

/// このテストだけのシンボルの置き場 (利用者のフォルダを使わない)。
fn symbols_dir() -> PathBuf {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let dir = std::env::temp_dir().join(format!("madake-device-symbols-{}", std::process::id()));
        // プロセス番号は使い回される。前の実行のシンボルが残っていると「シンボルが無い端末」にならない
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var(USER_SYMBOLS_PATH_ENV, &dir);
        dir
    })
    .clone()
}

/// 両側のピンが同じ番号の、貫通のシンボルを保存する。
fn save_through(id: &str) {
    let mut def = contact();
    def.id = id.into();
    save_to(&symbols_dir(), &def).unwrap();
}

fn contact() -> SymbolDef {
    let builtin = madake_base::builtin_symbols();
    builtin.into_iter().find(|d| d.id == "connector_contact").unwrap()
}

fn drawing(symbols: &[(&str, &str, &str)]) -> Project {
    let mut p = Project::new("user symbols");
    for (symbol_id, reference, value) in symbols {
        let e: Entity = serde_json::from_value(json!({"kind": "symbol", "id": Uuid::new_v4(), "symbol_id": symbol_id,
            "at": {"x": 100.0, "y": 100.0}, "reference": reference, "value": value}))
        .unwrap();
        p.sheets[0].entities.insert(e.id(), e);
    }
    p.format_version = DEVICE_TABLE_FORMAT - 1;
    p
}

fn references(p: &Project) -> Vec<String> {
    let entities = p.sheets[0].entities.values();
    entities.filter_map(|e| if let Entity::Symbol(s) = e { Some(s.reference.clone()) } else { None }).collect()
}

/// Connector contacts drawn with the user's own symbol are one connector device when an old file is opened.
/// 利用者のシンボルで描いたコネクタの接点は、前の形式のファイルを開くと1台のコネクタの機器になる。
#[test]
fn contacts_drawn_with_a_user_symbol_are_one_device() {
    save_through("my_contact");
    let mut p = drawing(&[("my_contact", "J1", "1"), ("my_contact", "J1", "2"), ("my_contact", "J2", "1")]);
    migrate(&mut p).unwrap();
    assert_eq!(p.devices.len(), 2);
}

/// A file first opened where the user's symbols are missing keeps the contacts apart, and they become one device once it is opened where the symbols exist. No reference changes.
/// 利用者のシンボルの無い端末で先に開いて保存したファイルでは接点が別々の機器になり、シンボルのある端末で開くと1台にまとまる。参照記号は変わらない。
#[test]
fn devices_split_without_the_user_symbols_join_where_the_symbols_exist() {
    let path = symbols_dir().join("drawing.mdkproj");
    let mut p = drawing(&[("late_contact", "J1", "1"), ("late_contact", "J1", "2")]);
    migrate(&mut p).unwrap();
    assert_eq!(p.devices.len(), 2);
    save_project(&path, &p).unwrap();
    save_through("late_contact");
    let joined = load_project(&path).unwrap();
    assert_eq!(joined.devices.len(), 1);
    assert_eq!(references(&joined), ["J1", "J1"]);
}

/// A ground mark drawn with the user's own symbol gets no device, also when the file was first opened where the symbol was missing.
/// 利用者のシンボルで描いた接地の印は機器にならない。シンボルの無い端末で先に開いたファイルでも、ある端末で開くと機器が無くなる。
#[test]
fn a_user_ground_mark_has_no_device() {
    symbols_dir();
    let mut p = drawing(&[("late_ground", "E1", "GND")]);
    migrate(&mut p).unwrap();
    assert_eq!(p.devices.len(), 1);
    let mut def = contact();
    def.id = "late_ground".into();
    def.through = false;
    def.net = Some("GND".into());
    def.pins.truncate(1);
    save_to(&symbols_dir(), &def).unwrap();
    madake_base::device_table::normalize(&mut p);
    assert!(p.devices.is_empty());
    assert_eq!(references(&p), ["E1"]);
}

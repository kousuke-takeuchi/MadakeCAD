//! 形式の移行の確認: 版上げの表を通した読み込みが、表を使う前の読み込み (そのまま型へ読み、
//! 版番号を現行にして、線番の無い配線の固定の印を外す) と同じ内容になること。

use madake_core::io::load_project;
use madake_core::model::{Entity, Project, FORMAT_VERSION};

/// 版上げの表を使う前の読み込み方。
fn load_as_before(json: &str) -> Project {
    let mut project: Project = serde_json::from_str(json).unwrap();
    project.format_version = project.format_version.max(FORMAT_VERSION);
    for entity in project.sheets.iter_mut().flat_map(|s| s.entities.values_mut()) {
        if let Entity::Wire(w) = entity {
            w.net_fixed &= w.net.as_deref().is_some_and(|n| !n.trim().is_empty());
        }
    }
    project
}

fn assert_same_content(path: &std::path::Path) {
    let json = std::fs::read_to_string(path).unwrap();
    let mut new = serde_json::to_value(load_project(path).unwrap()).unwrap();
    without_device_table(&mut new);
    let old = serde_json::to_value(load_as_before(&json)).unwrap();
    assert_eq!(new, old, "{}", path.display());
}

/// 機器表の移行が足す機器表と機器id (中身は`madake-base/tests/device_table.rs`が調べる) を外す。
/// ほかの項目はすべてそのまま比べる。
fn without_device_table(project: &mut serde_json::Value) {
    project.as_object_mut().unwrap().remove("devices");
    for sheet in project["sheets"].as_array_mut().unwrap() {
        for entity in sheet["entities"].as_object_mut().unwrap().values_mut() {
            // シンボルとフットプリント以外に付いていれば、足してはいけない項目として比較に残す
            let kind = entity["kind"].as_str().unwrap().to_string();
            let entity = entity.as_object_mut().unwrap();
            if matches!(kind.as_str(), "symbol" | "port_block" | "footprint") {
                entity.remove("device");
            }
            if matches!(kind.as_str(), "symbol" | "port_block") {
                entity.remove("function");
            }
        }
    }
    for row in project["plc_assignments"].as_array_mut().into_iter().flatten() {
        row.as_object_mut().unwrap().remove("device");
    }
}

/// Every project file kept with the tests opens with the same contents as before the table of format changes was introduced.
/// テスト用に置いているすべてのプロジェクトファイルは、形式の変更の表を使う前と同じ内容で開く。
#[test]
fn the_fixture_files_open_with_the_same_contents_as_before() {
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    for fixture in [
        "madake-base/tests/fixtures/format27-drawing.mdkproj",
        "madake-layout/tests/fixtures/draft-source.mdkproj",
        "madake-layout/tests/fixtures/draft-source-bars.mdkproj",
    ] {
        assert_same_content(&crates.join(fixture));
    }
}

/// A file of every format version so far opens with the same contents as before, including a fixed mark left on a wire without a number being removed.
/// これまでのどの版のファイルも以前と同じ内容で開き、線番の無い配線に残った固定の印は外れる。
#[test]
fn a_file_of_every_format_version_opens_with_the_same_contents_as_before() {
    let dir = std::env::temp_dir().join(format!("madake-migration-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for version in 1..=FORMAT_VERSION {
        let json = format!(
            r#"{{"format_version":{version},"name":"旧図面","sheets":[{{
                "id":"00000000-0000-0000-0000-000000000001","name":"1","size":"A3","orientation":"Landscape",
                "zone_cols":4,"zone_rows":6,"title_block":{{}},"revisions":[],
                "entities":{{"00000000-0000-0000-0000-000000000002":{{
                    "kind":"wire","id":"00000000-0000-0000-0000-000000000002",
                    "points":[{{"x":10.1,"y":0.3}},{{"x":20.0,"y":0.3}}],"color":"red","sq":0.75,
                    "length_m":0.1,"net_fixed":true}}}}}}]}}"#
        );
        let path = dir.join(format!("v{version}.mdkproj"));
        std::fs::write(&path, json).unwrap();
        assert_same_content(&path);
        assert_eq!(load_project(&path).unwrap().format_version, FORMAT_VERSION);
    }
    std::fs::remove_dir_all(&dir).ok();
}

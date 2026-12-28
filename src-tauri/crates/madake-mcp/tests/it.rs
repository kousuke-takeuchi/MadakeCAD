//! One test binary for every integration test file that leaves the process environment alone.
//! Linking one binary instead of one per file is what keeps the check fast; a file that sets
//! environment variables stays its own binary (see `[[test]]` in Cargo.toml), because variables
//! are shared by the whole process.

mod arrange_api;
mod auto_draw_api;
mod auto_draw_samples;
mod connections_api;
mod derived_api;
mod derived_cost;
mod draft_api;
mod drawing_tools;
mod frame_templates_api;
mod instance_guard;
mod link_export;
mod origin;
mod plc_api;
mod potential_list_api;
mod project_tools;
mod reroute_api;
mod rules_settings_api;
mod search_api;
mod session_state;
mod split_devices_api;
mod sheet_image;
mod stroke_fonts_api;
mod templates_api;
mod tidy_api;
mod tool_bridge;
mod tools;
mod transform_api;
mod wire_number_api;
mod wire_parts_api;

/// Points the user's own folders (frame templates, start templates) at empty folders made for
/// this run, so a test that lists them sees only what ships with the app and not the files of
/// whoever runs the tests. The value is the same for every caller and is set once.
pub(crate) fn isolate_user_folders() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let root = std::env::temp_dir().join(format!("madake-it-{}", std::process::id()));
        // Process ids are reused: a folder left by an earlier run must not leak into this one.
        let _ = std::fs::remove_dir_all(&root);
        for (var, sub) in [
            (madake_core::frame_template::USER_FRAME_TEMPLATES_PATH_ENV, "frames"),
            (madake_core::templates::USER_TEMPLATES_PATH_ENV, "templates"),
        ] {
            let dir = root.join(sub);
            std::fs::create_dir_all(&dir).expect("temp folder");
            std::env::set_var(var, &dir);
        }
    });
}

/// Every test file in this folder is run: it is either a module of the merged binary or listed as its own test in Cargo.toml.
/// このフォルダのテストファイルは必ず実行される。まとめた実行ファイルのモジュールか、Cargo.tomlに書いた単独のテストのどちらかになっている。
#[test]
fn every_test_file_is_registered() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let merged = include_str!("it.rs");
    let manifest = include_str!("../Cargo.toml");
    let mut missing = Vec::new();
    for entry in std::fs::read_dir(&dir).expect("tests folder") {
        let path = entry.expect("entry").path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or_default().to_string();
        let as_module = merged.lines().any(|line| line == format!("mod {stem};"));
        let as_target = manifest.lines().any(|line| line == format!("path = \"tests/{stem}.rs\""));
        if !(as_module || as_target) {
            missing.push(stem);
        }
    }
    assert!(missing.is_empty(), "実行されないテストファイル: {missing:?} (tests/it.rs に mod を足すか、Cargo.toml に [[test]] を足す)");
}

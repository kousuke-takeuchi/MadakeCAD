//! One test binary for every integration test file that leaves the process environment alone.
//! Linking one binary instead of one per file is what keeps the check fast; a file that sets
//! environment variables stays its own binary (see `[[test]]` in Cargo.toml), because variables
//! are shared by the whole process.

mod anthropic_api;
mod backend;
mod conversation;
mod copilot_cli;
mod copilot_events;
mod gemini;
mod knowledge;
mod manager;
mod manager_copilot_provider;
mod manager_openai_provider;
mod openai_compat;
mod parser;
mod secrets;
mod tool_bridge;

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

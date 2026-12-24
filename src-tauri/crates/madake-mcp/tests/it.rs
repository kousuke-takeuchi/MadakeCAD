//! One test binary for every integration test file that leaves the process environment alone.
//! Linking one binary instead of one per file is what keeps the check fast; a file that sets
//! environment variables stays its own binary (see `[[test]]` in Cargo.toml), because variables
//! are shared by the whole process.

mod arrange_api;
mod draft_api;
mod drawing_tools;
mod frame_templates_api;
mod instance_guard;
mod link_export;
mod origin;
mod plc_api;
mod project_tools;
mod reroute_api;
mod search_api;
mod sheet_image;
mod stroke_fonts_api;
mod templates_api;
mod tidy_api;
mod tool_bridge;
mod tools;
mod wire_parts_api;

/// Points the user's own folders (frame templates, start templates) at empty folders made for
/// this run, so a test that lists them sees only what ships with the app and not the files of
/// whoever runs the tests. The value is the same for every caller and is set once.
pub(crate) fn isolate_user_folders() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let root = std::env::temp_dir().join(format!("madake-it-{}", std::process::id()));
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

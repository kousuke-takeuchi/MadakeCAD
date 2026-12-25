//! アプリの終了 (macOSの ⌘Q) でも未保存の確認を出すための処理。
//!
//! Tauriの既定メニューの「終了」(`PredefinedMenuItem::quit`) は、macOSではウィンドウへ
//! 「閉じる要求」を送らずにアプリを終了する (mudaが`terminate:`を直接呼び、taoは
//! `applicationShouldTerminate:`を実装していない)。そのためフロントの`onCloseRequested`
//! (`src/composables/closeGuard.ts`) が呼ばれず、未保存の編集が確認なしで消える。
//!
//! ここでは既定と同じ構成のメニューを組み、「終了」だけを自前の項目に差し替える。
//! 自前の項目は全ウィンドウへ「閉じる要求」を送る ([`request_quit`])。ウィンドウの × と同じ
//! 経路になるので、フロントの3択の確認 (保存する・保存しない・キャンセル) がそのまま使われる。
//! 最後のウィンドウが閉じればアプリは終了する (Tauriの既定の動作)。
//!
//! 対象外: Dockの「終了」、ログアウト・システム終了はメニューを通らないので、この処理では
//! 止められない (taoが`applicationShouldTerminate:`を扱えるようになるまで未対応)。

use tauri::{AppHandle, Manager, Runtime};

/// 自前の「終了」メニュー項目のid。
pub const QUIT_MENU_ID: &str = "madake-quit";

/// 自前の「終了」のショートカット (既定の「終了」と同じ)。
pub const QUIT_ACCELERATOR: &str = "CmdOrCtrl+Q";

/// メニューのイベントが自前の「終了」かどうか。
pub fn is_quit_menu(id: &str) -> bool {
    id == QUIT_MENU_ID
}

/// 終了の要求。全ウィンドウへ「閉じる要求」を送る (未保存の確認はフロントが出す)。
/// ウィンドウが1つも無ければ、確認する相手がいないのでそのまま終了する。
pub fn request_quit<R: Runtime>(app: &AppHandle<R>) {
    let windows = app.webview_windows();
    if windows.is_empty() {
        app.exit(0);
        return;
    }
    for window in windows.values() {
        if let Err(e) = window.close() {
            eprintln!("warning: ウィンドウへ閉じる要求を送れませんでした: {e}");
        }
    }
}

/// macOSのメニューバー。Tauriの既定 (`Menu::default`) と同じ構成で、「終了」だけを
/// [`QUIT_MENU_ID`] の項目に差し替える。
#[cfg(target_os = "macos")]
pub fn app_menu<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<tauri::menu::Menu<R>> {
    use tauri::menu::{AboutMetadata, Menu, MenuItem, PredefinedMenuItem, Submenu};

    let pkg_info = app.package_info();
    let config = app.config();
    let about_metadata = AboutMetadata {
        name: Some(pkg_info.name.clone()),
        version: Some(pkg_info.version.to_string()),
        copyright: config.bundle.copyright.clone(),
        authors: config.bundle.publisher.clone().map(|p| vec![p]),
        ..Default::default()
    };
    let quit = MenuItem::with_id(
        app,
        QUIT_MENU_ID,
        format!("Quit {}", pkg_info.name),
        true,
        Some(QUIT_ACCELERATOR),
    )?;

    Menu::with_items(
        app,
        &[
            &Submenu::with_items(
                app,
                pkg_info.name.clone(),
                true,
                &[
                    &PredefinedMenuItem::about(app, None, Some(about_metadata))?,
                    &PredefinedMenuItem::separator(app)?,
                    &PredefinedMenuItem::services(app, None)?,
                    &PredefinedMenuItem::separator(app)?,
                    &PredefinedMenuItem::hide(app, None)?,
                    &PredefinedMenuItem::hide_others(app, None)?,
                    &PredefinedMenuItem::separator(app)?,
                    &quit,
                ],
            )?,
            &Submenu::with_items(
                app,
                "File",
                true,
                &[&PredefinedMenuItem::close_window(app, None)?],
            )?,
            &Submenu::with_items(
                app,
                "Edit",
                true,
                &[
                    &PredefinedMenuItem::undo(app, None)?,
                    &PredefinedMenuItem::redo(app, None)?,
                    &PredefinedMenuItem::separator(app)?,
                    &PredefinedMenuItem::cut(app, None)?,
                    &PredefinedMenuItem::copy(app, None)?,
                    &PredefinedMenuItem::paste(app, None)?,
                    &PredefinedMenuItem::select_all(app, None)?,
                ],
            )?,
            &Submenu::with_items(
                app,
                "View",
                true,
                &[&PredefinedMenuItem::fullscreen(app, None)?],
            )?,
            &Submenu::with_id_and_items(
                app,
                tauri::menu::WINDOW_SUBMENU_ID,
                "Window",
                true,
                &[
                    &PredefinedMenuItem::minimize(app, None)?,
                    &PredefinedMenuItem::maximize(app, None)?,
                    &PredefinedMenuItem::separator(app)?,
                    &PredefinedMenuItem::close_window(app, None)?,
                ],
            )?,
            &Submenu::with_id_and_items(app, tauri::menu::HELP_SUBMENU_ID, "Help", true, &[])?,
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Choosing Quit from the app menu asks the window to close, so the unsaved-changes question appears.
    /// アプリのメニューの「終了」は自前の項目で、ウィンドウの「閉じる要求」に変わる(未保存の確認が出る)。
    #[test]
    fn the_quit_menu_item_is_recognised() {
        assert!(is_quit_menu(QUIT_MENU_ID));
    }

    /// Other menu items (copy, paste, close window and so on) do not quit the app.
    /// ほかのメニュー項目(コピー、貼り付け、ウィンドウを閉じる など)ではアプリは終了しない。
    #[test]
    fn other_menu_items_do_not_quit() {
        assert!(!is_quit_menu("quit"));
        assert!(!is_quit_menu(""));
    }

    /// Quit keeps the usual shortcut (Cmd+Q on macOS).
    /// 「終了」のショートカットは従来どおり(macOSでは ⌘Q)。
    #[test]
    fn quit_keeps_the_usual_shortcut() {
        assert_eq!(QUIT_ACCELERATOR, "CmdOrCtrl+Q");
    }
}

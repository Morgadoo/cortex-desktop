//! The app menu, the tray icon and its menu, and what closing the window does with or without
//! that icon.

use std::sync::atomic::{AtomicBool, Ordering};

use log::{error, warn};
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, Theme};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};

use crate::{main_window, settings, updater};

const TRAY_ICON_ID: &str = "cortex-tray";
const TRAY_ICON_LIGHT: Image<'static> = tauri::include_image!("icons/tray-icon-light.png");
const TRAY_ICON_DARK: Image<'static> = tauri::include_image!("icons/tray-icon-dark.png");
// The macOS menu bar follows the wallpaper, not the app theme, so let AppKit tint the icon.
const TRAY_ICON_IS_TEMPLATE: bool = cfg!(target_os = "macos");

/// Marks that the person was told that closing the window quits.
const TOLD_FILE: &str = "no-tray-notice-seen";

/// Whether this computer can show the icon. The library that draws it is loaded when the icon is
/// made and its binding panics without it, so it is looked for first, by the names that binding
/// tries. macOS and Windows have a tray of their own.
fn available() -> bool {
    #[cfg(target_os = "linux")]
    {
        static FOUND: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
            ["libayatana-appindicator3.so.1", "libappindicator3.so.1"]
                .into_iter()
                // SAFETY: the same system libraries the tray binding loads a moment later.
                .any(|name| unsafe { libloading::Library::new(name) }.is_ok())
        });
        *FOUND
    }
    #[cfg(not(target_os = "linux"))]
    true
}

#[derive(Debug, PartialEq)]
enum Close {
    /// Keep running behind the tray icon.
    Hide,
    /// Say, this once, that closing quits.
    Tell,
    Quit,
}

fn close_action(tray: bool, told: bool) -> Close {
    match (tray, told) {
        (true, _) => Close::Hide,
        (false, false) => Close::Tell,
        (false, true) => Close::Quit,
    }
}

/// Whether the question about quitting is on screen, so closing again does not ask twice.
#[derive(Default)]
pub struct Asking(AtomicBool);

/// The main window's close button. Without a tray icon a hidden window could not be brought
/// back from anywhere on screen, so Cortex quits instead, and says so the first time.
pub fn close_window(app: &AppHandle) {
    let config = settings::get_config_dir(app).ok();
    let told = config
        .as_ref()
        .is_some_and(|dir| dir.join(TOLD_FILE).exists());
    match close_action(available(), told) {
        Close::Hide => main_window::hide(app),
        Close::Quit => app.exit(0),
        Close::Tell => {
            if app.state::<Asking>().0.swap(true, Ordering::SeqCst) {
                return;
            }
            let text = config
                .as_deref()
                .map(crate::chat::ui_language::shown_text)
                .map(|ui_text| {
                    [
                        ui_text("Closing the window quits Cortex"),
                        ui_text("This computer has no tray icon for Cortex, so it can’t wait in the background. When you close the window it quits, and routines only run while it is open."),
                        ui_text("Quit Cortex"),
                        ui_text("Keep it open"),
                    ]
                });
            // Without a data folder there is nothing to translate from or to remember it in.
            let Some([title, body, quit, keep]) = text else {
                app.exit(0);
                return;
            };
            if let Some(dir) = &config {
                if let Err(e) = std::fs::write(dir.join(TOLD_FILE), "") {
                    warn!("could not remember the tray notice: {e}");
                }
            }
            let handle = app.clone();
            app.dialog()
                .message(body)
                .title(title)
                .buttons(MessageDialogButtons::OkCancelCustom(quit, keep))
                .show(move |quit| {
                    handle.state::<Asking>().0.store(false, Ordering::SeqCst);
                    if quit {
                        handle.exit(0);
                    }
                });
        }
    }
}

fn icon_for_theme(theme: Theme) -> Image<'static> {
    match theme {
        Theme::Dark if !TRAY_ICON_IS_TEMPLATE => TRAY_ICON_DARK,
        _ => TRAY_ICON_LIGHT,
    }
}

/// The desktop's theme, which the panel the icon sits on follows. On Linux the windows' theme is
/// the one the app forces (Settings → Appearance), so the desktop portal is asked instead.
#[cfg(target_os = "linux")]
fn system_theme(_app: &AppHandle) -> Theme {
    portal_color_scheme().map_or(Theme::Light, theme_of_color_scheme)
}

#[cfg(not(target_os = "linux"))]
fn system_theme(app: &AppHandle) -> Theme {
    app.get_webview_window(main_window::LABEL)
        .and_then(|window| window.theme().ok())
        .unwrap_or(Theme::Light)
}

/// The portal's `org.freedesktop.appearance` `color-scheme`; `None` without a session bus or
/// portal. Short timeout: it runs on the event loop when the theme changes.
#[cfg(target_os = "linux")]
pub(crate) fn portal_color_scheme() -> Option<u32> {
    use dbus::arg::Variant;
    use dbus::blocking::Connection;
    use std::time::Duration;

    let conn = Connection::new_session().ok()?;
    let proxy = conn.with_proxy(
        "org.freedesktop.portal.Desktop",
        "/org/freedesktop/portal/desktop",
        Duration::from_millis(500),
    );
    let (value,): (Variant<Variant<u32>>,) = proxy
        .method_call(
            "org.freedesktop.portal.Settings",
            "Read",
            ("org.freedesktop.appearance", "color-scheme"),
        )
        .ok()?;
    Some(value.0 .0)
}

/// 1 is "prefer dark"; 0 (no preference) and 2 (prefer light) show light.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn theme_of_color_scheme(scheme: u32) -> Theme {
    if scheme == 1 {
        Theme::Dark
    } else {
        Theme::Light
    }
}

pub fn sync_icon_for_theme(app: &AppHandle) {
    if TRAY_ICON_IS_TEMPLATE {
        return;
    }
    let Some(tray) = app.tray_by_id(TRAY_ICON_ID) else {
        return;
    };
    if let Err(e) = tray.set_icon(Some(icon_for_theme(system_theme(app)))) {
        warn!("failed to update tray icon for theme: {e}");
    }
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let show_item = MenuItem::with_id(app, "show", "Show App", true, None::<&str>)?;
    let settings_item = MenuItem::with_id(app, "settings", "Settings", true, Some("CmdOrCtrl+,"))?;
    let update_item = MenuItem::with_id(
        app,
        "check-updates",
        "Check for Updates",
        true,
        None::<&str>,
    )?;
    let about_item = MenuItem::with_id(app, "about", "About Cortex", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", "Quit", true, Some("CmdOrCtrl+Q"))?;

    #[cfg(target_os = "macos")]
    let app_menu = Menu::default(app)?;
    #[cfg(not(target_os = "macos"))]
    let app_menu = Menu::new(app)?;
    let cortex_menu = Submenu::with_items(
        app,
        "Cortex",
        true,
        &[
            &about_item,
            &update_item,
            &PredefinedMenuItem::separator(app)?,
            &settings_item,
            &show_item,
            &PredefinedMenuItem::separator(app)?,
            #[cfg(target_os = "macos")]
            &PredefinedMenuItem::services(app, None)?,
            #[cfg(target_os = "macos")]
            &PredefinedMenuItem::separator(app)?,
            #[cfg(target_os = "macos")]
            &PredefinedMenuItem::hide(app, None)?,
            #[cfg(target_os = "macos")]
            &PredefinedMenuItem::hide_others(app, None)?,
            #[cfg(target_os = "macos")]
            &PredefinedMenuItem::separator(app)?,
            &quit_item,
        ],
    )?;
    #[cfg(target_os = "macos")]
    app_menu.remove_at(0)?;
    app_menu.insert(&cortex_menu, 0)?;
    #[cfg(target_os = "macos")]
    app.set_menu(app_menu)?;
    #[cfg(not(target_os = "macos"))]
    {
        let window = app
            .get_webview_window(main_window::LABEL)
            .ok_or(tauri::Error::WindowNotFound)?;
        window.set_menu(app_menu)?;
        // On Windows and Linux the menu would be a bar of its own under the title bar, with only
        // "Cortex" in it: the title said twice. It stays attached, hidden, so its shortcuts
        // (Ctrl+, for Settings, Ctrl+Q to quit) keep working where the platform allows; the same
        // items are in the tray menu and the window's own menu at the top left.
        window.hide_menu()?;
    }

    if available() {
        let menu = Menu::with_items(
            app,
            &[
                &show_item,
                &settings_item,
                &update_item,
                &about_item,
                &quit_item,
            ],
        )?;

        TrayIconBuilder::with_id(TRAY_ICON_ID)
            .icon(icon_for_theme(system_theme(app)))
            .icon_as_template(TRAY_ICON_IS_TEMPLATE)
            .menu(&menu)
            .build(app)?;
    } else {
        warn!("no tray icon: neither libayatana-appindicator3 nor libappindicator3 is installed");
    }

    let app_handle = app.clone();
    // App-level listeners receive tray events too; registering once avoids running twice.
    app.on_menu_event(move |_app, event| match event.id.as_ref() {
        "show" => {
            if let Err(e) = main_window::show(&app_handle) {
                error!("could not show main window: {e}");
            }
        }
        "settings" => {
            if let Err(e) = settings::window::show(&app_handle) {
                error!("could not show settings: {e}");
            }
        }
        "check-updates" => {
            let handle = app_handle.clone();
            tauri::async_runtime::spawn(async move {
                updater::check_and_prompt(&handle).await;
            });
        }
        "about" => show_about(&app_handle),
        "quit" => app_handle.exit(0),
        _ => {}
    });
    Ok(())
}

// Version comes from tauri.conf.json via package_info.
/// The app menu's actions from the window's own menu (Vibe's menu at the top left): the same
/// as the tray's.
#[tauri::command]
pub fn app_menu_action(app: AppHandle, action: String) -> Result<(), String> {
    match action.as_str() {
        "check-updates" => {
            let handle = app.clone();
            tauri::async_runtime::spawn(async move {
                updater::check_and_prompt(&handle).await;
            });
        }
        "about" => show_about(&app),
        "quit" => app.exit(0),
        other => return Err(format!("unknown action {other}")),
    }
    Ok(())
}

fn show_about(app: &AppHandle) {
    // The page's About screen, which carries the licence notices (GPL-3.0 §5(d)); a native
    // dialog had room only for the version.
    if let Err(e) = crate::about::show(app) {
        error!("could not show About: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_a_tray_closing_says_so_once_and_then_quits() {
        assert_eq!(close_action(true, false), Close::Hide);
        assert_eq!(close_action(false, false), Close::Tell);
        assert_eq!(close_action(false, true), Close::Quit);
    }

    #[test]
    fn only_prefer_dark_is_dark() {
        assert_eq!(theme_of_color_scheme(1), Theme::Dark);
        assert_eq!(theme_of_color_scheme(0), Theme::Light);
        assert_eq!(theme_of_color_scheme(2), Theme::Light);
    }
}

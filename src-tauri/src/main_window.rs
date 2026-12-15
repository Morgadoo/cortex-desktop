//! The main window: the native chat page, kept running in the tray when closed.

use log::warn;
use tauri::{App, AppHandle, Manager, WebviewWindow};

use crate::{tray, updater, webview};

pub const LABEL: &str = "cortex-window";

/// Refuses a command called from any webview but the main window's, with `refusal` as the
/// reason, so a satellite window or an embedded frame cannot call it.
pub fn require(label: &str, refusal: &str) -> Result<(), String> {
    if label == LABEL {
        Ok(())
    } else {
        Err(refusal.to_string())
    }
}

pub fn build(app: &App) -> tauri::Result<WebviewWindow> {
    let builder = tauri::WebviewWindowBuilder::new(app, LABEL, webview::app_page_url())
        .title("Cortex")
        .inner_size(1280.0, 840.0)
        .min_inner_size(720.0, 520.0)
        .prevent_overflow()
        .center()
        .initialization_script(format!(
            "window.lumoDesktopVersion = {};",
            serde_json::to_string(&app.package_info().version.to_string())?,
        ));
    let window = builder
        .disable_drag_drop_handler()
        .on_navigation({
            let app_handle = app.handle().clone();
            move |url| webview::handle_navigation(&app_handle, url)
        })
        .on_new_window({
            let app_handle = app.handle().clone();
            move |url, _features| webview::handle_new_window(&app_handle, &url)
        })
        .build()?;

    #[cfg(target_os = "linux")]
    allow_microphone(&window);
    #[cfg(target_os = "macos")]
    crate::subframe_navigation::install(&window);
    #[cfg(target_os = "macos")]
    crate::microphone::install(&window);

    let app_handle = app.handle().clone();
    window.on_window_event(move |event| match event {
        tauri::WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            hide(&app_handle);
        }
        tauri::WindowEvent::ThemeChanged(_) => tray::sync_icon_for_theme(&app_handle),
        _ => {}
    });

    Ok(window)
}

/// WebKitGTK denies getUserMedia unless the permission-request signal is answered, and wry never
/// connects it. Audio only, and only while the page is the native chat page.
#[cfg(target_os = "linux")]
pub(crate) fn allow_microphone(window: &WebviewWindow) {
    use webkit2gtk::glib::prelude::*;
    use webkit2gtk::{PermissionRequestExt, UserMediaPermissionRequestExt, WebViewExt as _};

    // Under `tauri dev` the page comes from the CLI's own server, not from tauri://localhost.
    let dev_url = window.config().build.dev_url.clone();
    if let Err(e) = window.with_webview(move |webview| {
        // getUserMedia only exists with media streams on, which WebKitGTK leaves off.
        if let Some(settings) = webview.inner().settings() {
            use webkit2gtk::SettingsExt as _;
            settings.set_enable_media_stream(true);
        }
        webview
            .inner()
            .connect_permission_request(move |view, request| {
                let Some(media) = request.downcast_ref::<webkit2gtk::UserMediaPermissionRequest>()
                else {
                    return false;
                };
                let on_app_page = view
                    .uri()
                    .and_then(|uri| uri.parse::<url::Url>().ok())
                    .is_some_and(|url| crate::microphone::is_allowed_in(&url, dev_url.as_ref()));
                if on_app_page && media.is_for_audio_device() && !media.is_for_video_device() {
                    media.allow();
                } else {
                    warn!(
                        "refused a media capture request from {:?} (audio {}, video {})",
                        view.uri(),
                        media.is_for_audio_device(),
                        media.is_for_video_device()
                    );
                    media.deny();
                }
                true
            });
    }) {
        warn!("could not hook microphone permissions: {e}");
    }
}

pub fn show(app_handle: &AppHandle) -> Result<(), String> {
    if updater::is_required(app_handle) {
        return Ok(());
    }
    if let Some(window) = app_handle.get_window(LABEL) {
        #[cfg(target_os = "macos")]
        app_handle
            .set_dock_visibility(true)
            .map_err(|e| e.to_string())?;

        window.show().map_err(|e| e.to_string())?;
        // GTK shows every part of a window as it appears, the hidden menu bar included; it stays
        // hidden (see tray.rs), its shortcuts still working.
        #[cfg(target_os = "linux")]
        window.hide_menu().map_err(|e| e.to_string())?;
        window.unminimize().map_err(|e| e.to_string())?;
        window.set_focus().map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Closing the window keeps Cortex running in the tray; on macOS the Dock icon goes with it.
pub(crate) fn hide(app_handle: &AppHandle) {
    let Some(window) = app_handle.get_window(LABEL) else {
        return;
    };
    if let Err(e) = window.hide() {
        warn!("failed to hide main window: {e}");
    }
    #[cfg(target_os = "macos")]
    {
        if let Err(e) = AppHandle::hide(app_handle) {
            warn!("failed to hide app: {e}");
        }
        if let Err(e) = app_handle.set_dock_visibility(false) {
            warn!("failed to hide Dock icon: {e}");
        }
    }
}

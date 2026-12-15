//! Opening Settings from outside the page (the tray): the native page's own settings dialog.

use tauri::{AppHandle, Emitter, Manager};

use crate::{main_window, updater};

/// Shows the main window and asks its page to open Settings.
pub fn show(app_handle: &AppHandle) -> Result<(), String> {
    if updater::is_required(app_handle) {
        return Ok(());
    }
    main_window::show(app_handle)?;
    app_handle
        .get_webview(main_window::LABEL)
        .ok_or_else(|| "Cortex window is not open".to_string())?
        .emit("chat://open-settings", ())
        .map_err(|e| e.to_string())
}

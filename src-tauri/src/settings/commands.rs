use log::info;
use tauri::{AppHandle, State};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_global_shortcut::GlobalShortcutExt;

use super::{
    load_account_settings, load_device_settings, quick_ask_shortcut, save_account_settings,
    save_device_settings, AccountSettings, AppSettings,
};
use crate::account::ActiveAccount;
use crate::tools::commands::{on_settings_saved, on_shell_setting_changed};
use crate::tools::registry::ToolRegistry;

#[tauri::command]
pub fn get_app_settings(
    app_handle: AppHandle,
    active: State<ActiveAccount>,
) -> Result<AppSettings, String> {
    let device = load_device_settings(&app_handle)?;
    let account = match active.get() {
        Some(account) => load_account_settings(&app_handle, &account)?,
        None => AccountSettings::default(),
    };
    Ok(AppSettings::merge(device, account))
}

#[tauri::command]
pub async fn save_app_settings(
    app_handle: AppHandle,
    settings: AppSettings,
    active: State<'_, ActiveAccount>,
    registry: State<'_, ToolRegistry>,
) -> Result<(), String> {
    // An empty field turns quick ask off; anything else must be a shortcut.
    let new_active = quick_ask_shortcut(&settings.search_shortcut)?;

    let current_settings = load_device_settings(&app_handle)?;
    let old_active = quick_ask_shortcut(&current_settings.search_shortcut)
        .ok()
        .flatten();

    if old_active != new_active {
        if let Some(old) = old_active {
            let _ = app_handle.global_shortcut().unregister(old);
            // global-hotkey 0.8 on X11 buffers UngrabKey without flushing; the second call's
            // keyboard-mapping round trip sends it.
            #[cfg(target_os = "linux")]
            let _ = app_handle.global_shortcut().unregister(old);
        }

        if let Some(new) = new_active {
            if let Err(e) = app_handle.global_shortcut().register(new) {
                if let Some(old) = old_active {
                    let _ = app_handle.global_shortcut().register(old);
                }
                return Err(format!("Failed to register new shortcut: {}", e));
            }
        }
    }

    if current_settings.launch_at_startup != settings.launch_at_startup {
        let autostart_manager = app_handle.autolaunch();
        if settings.launch_at_startup || crate::speech_service::login(&app_handle) {
            autostart_manager
                .enable()
                .map_err(|e| format!("Failed to enable autostart: {}", e))?;
        } else {
            autostart_manager
                .disable()
                .map_err(|e| format!("Failed to disable autostart: {}", e))?;
        }
    }

    let (device, mut account_settings) = settings.split();
    save_device_settings(&app_handle, &device)?;

    match active.get() {
        Some(account) => {
            // Code folders are approved only through the folder picker
            // (`chat_approve_code_folder`), never by a page saving its settings.
            let before = load_account_settings(&app_handle, &account)?;
            account_settings.code_folders = before.code_folders;
            save_account_settings(&app_handle, &account, &account_settings)?;
            on_settings_saved(&app_handle, registry.inner(), &account).await;
            // One switch for the Shell: the setting and the Ligações toggle move together.
            if before.bash_enabled != account_settings.bash_enabled {
                on_shell_setting_changed(
                    &app_handle,
                    registry.inner(),
                    &account,
                    account_settings.bash_enabled,
                )?;
            }
        }
        None => info!("signed out; kept device settings only"),
    }

    Ok(())
}

use log::info;
use tauri::{AppHandle, State};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_global_shortcut::GlobalShortcutExt;

use super::{
    load_account_settings, load_device_settings, quick_ask_shortcut, save_account_settings,
    save_device_settings, AccountSettings, AppSettings, FolderState, FolderUse,
};
use crate::account::ActiveAccount;
use crate::tools::commands::{on_settings_saved, on_shell_setting_changed};
use crate::tools::registry::ToolRegistry;

#[tauri::command]
pub fn get_app_settings(
    app_handle: AppHandle,
    active: State<ActiveAccount>,
) -> Result<AppSettings, String> {
    let account = match active.get() {
        Some(account) => load_account_settings(&app_handle, &account)?,
        None => AccountSettings::default(),
    };
    shown(&app_handle, account)
}

/// The settings for the page: only folders that can be used now are in the two lists.
fn shown(app_handle: &AppHandle, account: AccountSettings) -> Result<AppSettings, String> {
    let folders = account.folder_views();
    let on = |for_use| {
        let on = folders
            .iter()
            .filter(|f| f.for_use == for_use && f.state == FolderState::On);
        on.map(|f| f.path.clone()).collect()
    };
    let (every_chat, code) = (on(FolderUse::EveryChat), on(FolderUse::Code));
    Ok(AppSettings {
        filesystem_allowed_roots: every_chat,
        code_folders: code,
        folders,
        ..AppSettings::merge(load_device_settings(app_handle)?, account)
    })
}

/// Changes the signed-in account's folders with `change`, and has the tools go by it at once.
async fn change_folders(
    app_handle: &AppHandle,
    active: &ActiveAccount,
    registry: &ToolRegistry,
    change: impl FnOnce(&mut AccountSettings) -> Result<(), String>,
) -> Result<AppSettings, String> {
    let account = active.get().ok_or("Sign in first.")?;
    let mut settings = load_account_settings(app_handle, &account)?;
    change(&mut settings)?;
    save_account_settings(app_handle, &account, &settings)?;
    on_settings_saved(app_handle, registry, &account).await;
    shown(app_handle, settings)
}

/// Lets every chat read a folder the person just chose in the folder picker.
#[tauri::command]
pub async fn allow_folder(
    app_handle: AppHandle,
    dir: String,
    active: State<'_, ActiveAccount>,
    registry: State<'_, ToolRegistry>,
    chat: State<'_, crate::chat::ChatState>,
) -> Result<AppSettings, String> {
    let picked = chat.part::<crate::chat::code::PickedFolders>();
    let place = crate::chat::code::picked_place(&picked, &dir)?;
    change_folders(&app_handle, &active, &registry, |settings| {
        settings.allow_folder(FolderUse::EveryChat, place);
        Ok(())
    })
    .await
}

/// The person's answer about a folder that is off until they confirm it, shown to them as `path`.
#[tauri::command]
pub async fn confirm_folder(
    app_handle: AppHandle,
    folder_use: FolderUse,
    path: String,
    allow: bool,
    active: State<'_, ActiveAccount>,
    registry: State<'_, ToolRegistry>,
) -> Result<AppSettings, String> {
    change_folders(&app_handle, &active, &registry, |settings| {
        settings.confirm_folder(folder_use, &path, allow)
    })
    .await
}

/// Takes a folder back.
#[tauri::command]
pub async fn forget_folder(
    app_handle: AppHandle,
    folder_use: FolderUse,
    path: String,
    active: State<'_, ActiveAccount>,
    registry: State<'_, ToolRegistry>,
) -> Result<AppSettings, String> {
    change_folders(&app_handle, &active, &registry, |settings| {
        settings.forget_folder(folder_use, &path);
        Ok(())
    })
    .await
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
            // Folders are allowed only through the folder picker (`allow_folder`,
            // `chat_approve_code_folder`), never by a page saving its settings.
            let before = load_account_settings(&app_handle, &account)?;
            account_settings.filesystem_allowed_roots = before.filesystem_allowed_roots;
            account_settings.code_folders = before.code_folders;
            account_settings.folder_places = before.folder_places;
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

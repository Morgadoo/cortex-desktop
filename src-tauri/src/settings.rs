pub mod commands;
pub mod window;
// Read only by its tests and its export to the window for now (see the module).
#[cfg(test)]
mod schema;

use super::reporting::config_failure;
use crate::account::AccountId;
use crate::support::settings_file::{self, Storage};
use crate::tools::allowed_folder::AllowedFolder;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

/// The bundle identifier; matches `identifier` in tauri.conf.json and names the app's folders.
pub const APP_ID: &str = "io.github.morgadoo.cortex-desktop";
pub const KEYCHAIN_SERVICE: &str = APP_ID;

/// The quick-ask shortcut of a new install. Not Ctrl+L, the default before: browsers and GTK file
/// dialogs use that for "go to the address", and a global shortcut takes it from them.
pub const DEFAULT_SEARCH_SHORTCUT: &str = "Ctrl+Alt+Space";

/// The quick-ask shortcut a settings value names. An empty value is `None`, which turns quick
/// ask off: one field instead of a field and a switch.
pub fn quick_ask_shortcut(
    value: &str,
) -> Result<Option<tauri_plugin_global_shortcut::Shortcut>, String> {
    let value = value.trim();
    if value.is_empty() {
        return Ok(None);
    }
    value
        .parse()
        .map(Some)
        .map_err(|e| format!("Invalid shortcut: {e}"))
}

mod folders;
pub use folders::{FolderPlaces, FolderState, FolderUse, FolderView};

/// The IPC shape the settings page reads and writes. Persisted as [`DeviceSettings`] plus
/// [`AccountSettings`] in separate files.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct AppSettings {
    /// Empty turns quick ask off.
    pub search_shortcut: String,
    pub launch_at_startup: bool,
    #[serde(default)]
    pub filesystem_allowed_roots: Vec<String>,
    #[serde(default)]
    pub filesystem_write_enabled: bool,
    #[serde(default)]
    pub bash_enabled: bool,
    /// The folders that can be used. Read-only here, as `filesystem_allowed_roots` and `folders`:
    /// [`commands::save_app_settings`] keeps the stored ones, which only their own commands change.
    #[serde(default)]
    pub code_folders: Vec<String>,
    /// Every folder the person allowed, with its real place and whether it can be used.
    #[serde(default, skip_deserializing)]
    pub folders: Vec<FolderView>,
    /// Sending messages and paying ask in every approval mode, scheduled runs included.
    #[serde(default)]
    pub always_ask_to_send: bool,
    /// Every built-in tool goes out with each request (off: the occasional ones load on demand).
    #[serde(default)]
    pub send_all_tools: bool,
    /// The assistant may not show widgets (charts, timers) in its answers.
    #[serde(default)]
    pub answer_widgets_off: bool,
}

/// Global rather than per-account: the shortcut is registered before any account is known, and
/// launch-at-startup is a single OS registration.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct DeviceSettings {
    /// Empty turns quick ask off.
    pub search_shortcut: String,
    pub launch_at_startup: bool,
}

/// Capability grants, stored per account. A grant made under one account must not apply under
/// another.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct AccountSettings {
    #[serde(default)]
    pub filesystem_allowed_roots: Vec<String>,
    #[serde(default)]
    pub filesystem_write_enabled: bool,
    #[serde(default)]
    pub bash_enabled: bool,
    /// Folders the user approved, in the folder picker and its confirmation, for Code chats on
    /// this computer. Not a grant by itself: no chat can read one until a Code chat is started
    /// in it (or in a worktree of it), and then only that chat.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub code_folders: Vec<String>,
    /// Where the folders of the two lists really are.
    #[serde(default, skip_serializing_if = "FolderPlaces::is_empty")]
    pub folder_places: FolderPlaces,
    /// Sending messages and paying ask in every approval mode, scheduled runs included (off by
    /// default: a scheduled run the user allowed to make changes may send).
    #[serde(default)]
    pub always_ask_to_send: bool,
    /// Every built-in tool goes out with each request (audit M4). Off by default: a plain "Olá"
    /// then sends the core tools only, and the occasional ones load when the model asks.
    #[serde(default)]
    pub send_all_tools: bool,
    /// Widgets in answers turned off (change `answer-widgets-core`): the `show` tool leaves every
    /// request, so it costs nothing. On by default: a chart or a timer appears when it helps.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub answer_widgets_off: bool,
}

impl Default for DeviceSettings {
    fn default() -> Self {
        Self {
            search_shortcut: DEFAULT_SEARCH_SHORTCUT.to_string(),
            launch_at_startup: false,
        }
    }
}

impl AppSettings {
    pub fn merge(device: DeviceSettings, account: AccountSettings) -> Self {
        Self {
            search_shortcut: device.search_shortcut,
            launch_at_startup: device.launch_at_startup,
            filesystem_allowed_roots: account.filesystem_allowed_roots,
            filesystem_write_enabled: account.filesystem_write_enabled,
            bash_enabled: account.bash_enabled,
            code_folders: account.code_folders,
            folders: Vec::new(),
            always_ask_to_send: account.always_ask_to_send,
            send_all_tools: account.send_all_tools,
            answer_widgets_off: account.answer_widgets_off,
        }
    }

    pub fn split(&self) -> (DeviceSettings, AccountSettings) {
        (
            DeviceSettings {
                search_shortcut: self.search_shortcut.clone(),
                launch_at_startup: self.launch_at_startup,
            },
            AccountSettings {
                filesystem_allowed_roots: self.filesystem_allowed_roots.clone(),
                filesystem_write_enabled: self.filesystem_write_enabled,
                bash_enabled: self.bash_enabled,
                code_folders: self.code_folders.clone(),
                folder_places: FolderPlaces::default(),
                always_ask_to_send: self.always_ask_to_send,
                send_all_tools: self.send_all_tools,
                answer_widgets_off: self.answer_widgets_off,
            },
        )
    }
}

/// Whether the user turned on "always ask before sending messages and paying", for the one local
/// account. Read from its file under `config_dir`, since a turn (a scheduled run's too) knows its
/// data folder, not the app. Off when the file is missing or unreadable, as by default.
pub fn always_ask_to_send(config_dir: &std::path::Path) -> bool {
    local_account(config_dir).is_some_and(|settings| settings.always_ask_to_send)
}

/// Whether the user turned on "Send every tool with each request", for the one local account, as
/// [`always_ask_to_send`] reads its file. Off when the file is missing or unreadable.
pub fn send_all_tools(config_dir: &std::path::Path) -> bool {
    local_account(config_dir).is_some_and(|settings| settings.send_all_tools)
}

/// Whether the assistant may show widgets in its answers, as [`always_ask_to_send`] reads its
/// file. On when the file is missing or unreadable, as by default.
pub fn answer_widgets(config_dir: &std::path::Path) -> bool {
    local_account(config_dir).is_none_or(|settings| !settings.answer_widgets_off)
}

/// The folders open to every chat, and whether shell commands may start in them, as
/// [`always_ask_to_send`] reads its file. None when the file is missing or unreadable.
pub fn open_folders(config_dir: &std::path::Path) -> (Vec<AllowedFolder>, bool) {
    local_account(config_dir).map_or_else(Default::default, |mut settings| {
        settings.settle_folders();
        (
            settings.folders(FolderUse::EveryChat),
            settings.bash_enabled,
        )
    })
}

/// The local account's settings, read from under `config_dir`.
fn local_account(config_dir: &std::path::Path) -> Option<AccountSettings> {
    let path = config_dir
        .join("accounts")
        .join(crate::chat::LOCAL_ACCOUNT)
        .join("settings.json");
    settings_file::read_json::<AccountSettings>(&path, Storage::Plain)
        .ok()
        .flatten()
}

/// The app's own settings stay plain JSON: they are read before encryption at rest is unlocked.
fn read_json<T: Default + for<'de> Deserialize<'de>>(path: PathBuf) -> Result<T, String> {
    settings_file::read_json(&path, Storage::Plain)
        .map(Option::unwrap_or_default)
        .inspect_err(|_| config_failure("Settings load failed"))
        .map_err(String::from)
}

fn write_json<T: Serialize>(path: PathBuf, value: &T) -> Result<(), String> {
    settings_file::write_json(&path, Storage::Plain, value)
        .inspect_err(|_| config_failure("Settings save failed"))
        .map_err(String::from)
}

pub fn get_settings_path(app_handle: &AppHandle) -> Result<PathBuf, String> {
    get_config_dir(app_handle).map(|dir| dir.join("settings.json"))
}

fn account_settings_path(app_handle: &AppHandle, account: &AccountId) -> Result<PathBuf, String> {
    account_config_dir(app_handle, account).map(|dir| dir.join("settings.json"))
}

pub fn load_device_settings(app_handle: &AppHandle) -> Result<DeviceSettings, String> {
    read_json(get_settings_path(app_handle)?)
}

pub fn save_device_settings(
    app_handle: &AppHandle,
    settings: &DeviceSettings,
) -> Result<(), String> {
    write_json(get_settings_path(app_handle)?, settings)
}

pub fn load_account_settings(
    app_handle: &AppHandle,
    account: &AccountId,
) -> Result<AccountSettings, String> {
    let mut settings: AccountSettings = read_json(account_settings_path(app_handle, account)?)?;
    settings.settle_folders();
    Ok(settings)
}

/// Keeps the real places of the folders that were allowed before those were kept, at the first
/// start after an update, before anything uses one.
pub fn settle_folders(app_handle: &AppHandle, account: &AccountId) -> Result<(), String> {
    let mut settings: AccountSettings = read_json(account_settings_path(app_handle, account)?)?;
    if settings.settle_folders() {
        save_account_settings(app_handle, account, &settings)?;
        log::info!("kept the real places of the allowed folders");
    }
    Ok(())
}

pub fn save_account_settings(
    app_handle: &AppHandle,
    account: &AccountId,
    settings: &AccountSettings,
) -> Result<(), String> {
    write_json(account_settings_path(app_handle, account)?, settings)
}

/// The folders approved for Code chats under the signed-in account, the ones that are off too: who
/// uses one checks it. None when signed out.
pub fn code_folders(app_handle: &AppHandle) -> Vec<AllowedFolder> {
    let Some(account) = app_handle.state::<crate::account::ActiveAccount>().get() else {
        return Vec::new();
    };
    load_account_settings(app_handle, &account)
        .unwrap_or_default()
        .folders(FolderUse::Code)
}

/// Adds the folder at `place` to the signed-in account's Code folders. The caller has checked that
/// the user chose it in the folder picker or confirmed the startup request in a native dialog.
pub fn approve_code_folder(app_handle: &AppHandle, place: AllowedFolder) -> Result<(), String> {
    let account = app_handle
        .state::<crate::account::ActiveAccount>()
        .get()
        .ok_or("Sign in first.")?;
    let mut settings = load_account_settings(app_handle, &account)?;
    if !settings.folders(FolderUse::Code).contains(&place) {
        settings.allow_folder(FolderUse::Code, place);
        save_account_settings(app_handle, &account, &settings)?;
    }
    Ok(())
}

pub fn get_config_dir<R: tauri::Runtime>(app_handle: &AppHandle<R>) -> Result<PathBuf, String> {
    app_handle
        .path()
        .app_config_dir()
        .map_err(|e| format!("Could not find config directory: {e}"))
}

/// Where code tasks' git worktrees live: a folder the app owns, outside the repositories and the
/// user's own folders. Local data rather than data, so that on Windows a checkout with its
/// dependencies does not roam with the profile.
pub fn worktrees_dir(app_handle: &AppHandle) -> Result<PathBuf, String> {
    app_handle
        .path()
        .app_local_data_dir()
        .map(|dir| dir.join("worktrees"))
        .map_err(|e| format!("Could not find the app's data folder: {e}"))
}

/// Uses the account id as a path segment, which [`AccountId`] validation makes safe.
pub fn account_config_dir(app_handle: &AppHandle, account: &AccountId) -> Result<PathBuf, String> {
    get_config_dir(app_handle).map(|dir| dir.join("accounts").join(account.as_str()))
}

#[cfg(test)]
mod tests {
    use super::{AccountSettings, AppSettings, DeviceSettings, DEFAULT_SEARCH_SHORTCUT};
    use tauri_plugin_global_shortcut::{Code, Modifiers, Shortcut};

    #[test]
    fn the_identifier_matches_the_tauri_config() {
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        assert_eq!(config["identifier"], super::APP_ID);
        assert_eq!(super::KEYCHAIN_SERVICE, super::APP_ID);
    }

    #[test]
    fn the_default_shortcut_is_one_the_hotkey_parser_reads() {
        assert_eq!(
            DEFAULT_SEARCH_SHORTCUT.parse::<Shortcut>().unwrap(),
            Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::Space)
        );
        assert_eq!(
            DeviceSettings::default().search_shortcut,
            DEFAULT_SEARCH_SHORTCUT
        );
    }

    #[test]
    fn an_empty_quick_ask_shortcut_turns_quick_ask_off() {
        assert_eq!(super::quick_ask_shortcut("").unwrap(), None);
        assert_eq!(super::quick_ask_shortcut("   ").unwrap(), None);
        assert_eq!(
            super::quick_ask_shortcut(" Ctrl+Alt+Space ").unwrap(),
            Some(Shortcut::new(
                Some(Modifiers::CONTROL | Modifiers::ALT),
                Code::Space
            ))
        );
        assert!(super::quick_ask_shortcut("not a shortcut")
            .unwrap_err()
            .starts_with("Invalid shortcut"));
    }

    /// A field dropped by either direction would silently reset a capability grant.
    #[test]
    fn splitting_and_merging_preserves_every_field() {
        let merged = AppSettings::merge(
            DeviceSettings {
                search_shortcut: "Cmd+K".to_string(),
                launch_at_startup: true,
            },
            AccountSettings {
                filesystem_allowed_roots: vec!["/tmp/work".to_string()],
                filesystem_write_enabled: true,
                bash_enabled: true,
                code_folders: vec!["/tmp/code".to_string()],
                folder_places: super::FolderPlaces::default(),
                always_ask_to_send: true,
                send_all_tools: true,
                answer_widgets_off: true,
            },
        );

        let (device, account) = merged.split();

        assert_eq!(device.search_shortcut, "Cmd+K");
        assert!(device.launch_at_startup);
        assert_eq!(
            account.filesystem_allowed_roots,
            vec!["/tmp/work".to_string()]
        );
        assert!(account.filesystem_write_enabled);
        assert!(account.bash_enabled);
        assert_eq!(account.code_folders, vec!["/tmp/code".to_string()]);
        assert!(account.always_ask_to_send);
        assert!(account.send_all_tools);
        assert!(account.answer_widgets_off);
    }
}

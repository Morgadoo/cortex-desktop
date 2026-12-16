pub mod commands;
pub mod window;

use super::reporting::config_failure;
use crate::account::AccountId;
use crate::support::settings_file::{self, Storage};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

pub const KEYCHAIN_SERVICE: &str = crate::rename_migration::ID;
/// Lumo Desktop's keychain service; secrets still there move over when first read.
#[cfg(not(windows))]
pub const LEGACY_KEYCHAIN_SERVICE: &str = crate::rename_migration::LEGACY_ID;

/// The quick-ask shortcut of a new install. Not Ctrl+L, the default before: browsers and GTK file
/// dialogs use that for "go to the address", and a global shortcut takes it from them.
pub const DEFAULT_SEARCH_SHORTCUT: &str = "Ctrl+Alt+Space";
const OLD_DEFAULT_SEARCH_SHORTCUT: &str = "Ctrl+L";
/// The format of `settings.json` this build writes; a file with none is format 0.
/// 1: the quick-ask default moved off Ctrl+L.
const DEVICE_SETTINGS_FORMAT: u32 = 1;

/// The IPC shape the settings page reads and writes. Persisted as [`DeviceSettings`] plus
/// [`AccountSettings`] in separate files.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct AppSettings {
    pub search_shortcut: String,
    #[serde(default = "default_true")]
    pub search_shortcut_enabled: bool,
    pub launch_at_startup: bool,
    #[serde(default)]
    pub filesystem_allowed_roots: Vec<String>,
    #[serde(default)]
    pub filesystem_write_enabled: bool,
    #[serde(default)]
    pub bash_enabled: bool,
    #[serde(default = "default_true")]
    pub settings_hotkey_enabled: bool,
}

/// Global rather than per-account: the shortcut is registered before any account is known, and
/// launch-at-startup is a single OS registration.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct DeviceSettings {
    pub search_shortcut: String,
    #[serde(default = "default_true")]
    pub search_shortcut_enabled: bool,
    pub launch_at_startup: bool,
    #[serde(default = "default_true")]
    pub settings_hotkey_enabled: bool,
    /// See [`DEVICE_SETTINGS_FORMAT`]; absent from files written before it existed.
    #[serde(default)]
    pub format: u32,
}

/// Capability grants, stored per account. A grant made under one account must not apply under
/// another.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct AccountSettings {
    #[serde(default)]
    pub filesystem_allowed_roots: Vec<String>,
    #[serde(default)]
    pub filesystem_write_enabled: bool,
    #[serde(default)]
    pub bash_enabled: bool,
}

fn default_true() -> bool {
    true
}

impl Default for DeviceSettings {
    fn default() -> Self {
        Self {
            search_shortcut: DEFAULT_SEARCH_SHORTCUT.to_string(),
            search_shortcut_enabled: true,
            launch_at_startup: false,
            settings_hotkey_enabled: true,
            format: DEVICE_SETTINGS_FORMAT,
        }
    }
}

impl DeviceSettings {
    /// Brings settings read from an older file up to date; `None` when they already are.
    ///
    /// A file from before format 1 always held the shortcut, so one that says Ctrl+L may be the
    /// old default or the user's choice; both move to the new default, once. Any other shortcut
    /// was chosen and stays, and Ctrl+L chosen after this migration stays too.
    fn migrated(mut self) -> Option<Self> {
        if self.format >= DEVICE_SETTINGS_FORMAT {
            return None;
        }
        if self.search_shortcut == OLD_DEFAULT_SEARCH_SHORTCUT {
            self.search_shortcut = DEFAULT_SEARCH_SHORTCUT.to_string();
        }
        self.format = DEVICE_SETTINGS_FORMAT;
        Some(self)
    }
}

impl AppSettings {
    pub fn merge(device: DeviceSettings, account: AccountSettings) -> Self {
        Self {
            search_shortcut: device.search_shortcut,
            search_shortcut_enabled: device.search_shortcut_enabled,
            launch_at_startup: device.launch_at_startup,
            settings_hotkey_enabled: device.settings_hotkey_enabled,
            filesystem_allowed_roots: account.filesystem_allowed_roots,
            filesystem_write_enabled: account.filesystem_write_enabled,
            bash_enabled: account.bash_enabled,
        }
    }

    pub fn split(&self) -> (DeviceSettings, AccountSettings) {
        (
            DeviceSettings {
                search_shortcut: self.search_shortcut.clone(),
                search_shortcut_enabled: self.search_shortcut_enabled,
                launch_at_startup: self.launch_at_startup,
                settings_hotkey_enabled: self.settings_hotkey_enabled,
                format: DEVICE_SETTINGS_FORMAT,
            },
            AccountSettings {
                filesystem_allowed_roots: self.filesystem_allowed_roots.clone(),
                filesystem_write_enabled: self.filesystem_write_enabled,
                bash_enabled: self.bash_enabled,
            },
        )
    }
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
    let path = get_settings_path(app_handle)?;
    let stored: DeviceSettings = read_json(path.clone())?;
    match stored.clone().migrated() {
        Some(settings) => {
            // Left for the next load when the file cannot be written now.
            let _ = write_json(path, &settings);
            Ok(settings)
        }
        None => Ok(stored),
    }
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
    read_json(account_settings_path(app_handle, account)?)
}

pub fn save_account_settings(
    app_handle: &AppHandle,
    account: &AccountId,
    settings: &AccountSettings,
) -> Result<(), String> {
    write_json(account_settings_path(app_handle, account)?, settings)
}

pub fn get_config_dir(app_handle: &AppHandle) -> Result<PathBuf, String> {
    app_handle
        .path()
        .app_config_dir()
        .map_err(|e| format!("Could not find config directory: {e}"))
}

/// Uses the account id as a path segment, which [`AccountId`] validation makes safe.
pub fn account_config_dir(app_handle: &AppHandle, account: &AccountId) -> Result<PathBuf, String> {
    get_config_dir(app_handle).map(|dir| dir.join("accounts").join(account.as_str()))
}

#[cfg(test)]
mod tests {
    use super::{AccountSettings, AppSettings, DeviceSettings, DEFAULT_SEARCH_SHORTCUT};
    use tauri_plugin_global_shortcut::{Code, Modifiers, Shortcut};

    fn stored(json: &str) -> DeviceSettings {
        serde_json::from_str(json).unwrap()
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
        assert!(DeviceSettings::default().migrated().is_none());
    }

    #[test]
    fn a_file_still_on_the_old_default_moves_to_the_new_one() {
        let old = stored(r#"{"search_shortcut":"Ctrl+L","launch_at_startup":true}"#);
        let now = old.migrated().unwrap();
        assert_eq!(now.search_shortcut, DEFAULT_SEARCH_SHORTCUT);
        assert!(now.launch_at_startup && now.search_shortcut_enabled);
        assert!(now.migrated().is_none(), "the migration runs once");
    }

    #[test]
    fn a_chosen_shortcut_is_kept() {
        let old = stored(r#"{"search_shortcut":"Alt+Shift+K","launch_at_startup":false}"#);
        assert_eq!(old.migrated().unwrap().search_shortcut, "Alt+Shift+K");
        // Ctrl+L chosen again after the migration is the user's choice.
        let chosen = stored(r#"{"search_shortcut":"Ctrl+L","launch_at_startup":false,"format":1}"#);
        assert!(chosen.clone().migrated().is_none());
        let (device, _) = AppSettings::merge(chosen, AccountSettings::default()).split();
        assert_eq!(device.search_shortcut, "Ctrl+L");
        assert!(device.migrated().is_none());
    }

    /// A field dropped by either direction would silently reset a capability grant.
    #[test]
    fn splitting_and_merging_preserves_every_field() {
        let merged = AppSettings::merge(
            DeviceSettings {
                search_shortcut: "Cmd+K".to_string(),
                search_shortcut_enabled: false,
                launch_at_startup: true,
                settings_hotkey_enabled: false,
                format: 0,
            },
            AccountSettings {
                filesystem_allowed_roots: vec!["/tmp/work".to_string()],
                filesystem_write_enabled: true,
                bash_enabled: true,
            },
        );

        let (device, account) = merged.split();

        assert_eq!(device.search_shortcut, "Cmd+K");
        assert!(!device.search_shortcut_enabled);
        assert!(device.launch_at_startup);
        assert!(!device.settings_hotkey_enabled);
        assert_eq!(
            account.filesystem_allowed_roots,
            vec!["/tmp/work".to_string()]
        );
        assert!(account.filesystem_write_enabled);
        assert!(account.bash_enabled);
    }
}

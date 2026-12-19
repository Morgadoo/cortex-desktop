//! Failures worth a line in the local log, the diagnostics preferences in `diagnostics.json`,
//! and the config folder as found before Tauri starts. Nothing here leaves the computer.

use crate::support::settings_file::SettingsFile;

pub(super) fn config_failure(message: &'static str) {
    capture_failure("cortex.config", message);
}

pub(super) fn credential_failure(message: &'static str) {
    capture_failure("cortex.credentials", message);
}

pub(crate) fn approval_failure(message: &'static str) {
    capture_failure("cortex.approvals", message);
}

pub(super) fn mcp_result_serialization_failure() {
    capture_failure("cortex.connectors", "MCP result serialization failed");
}

/// Fixed messages only, so the log that Export diagnostics saves never holds a path or a secret.
fn capture_failure(logger: &'static str, message: &'static str) {
    log::error!(target: logger, "{message}");
}

/// The app's update preferences (Settings → General → Updates and diagnostics), kept in
/// `diagnostics.json` and read before the app starts. Files from earlier versions may also hold
/// `errorReports`, from the error reporting the app no longer has; it is ignored.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DiagnosticsPrefs {
    /// Look for a newer version when the app starts. Off until the person turns it on (the welcome
    /// asks once; Settings → Updates): nothing leaves without the person having configured it.
    /// Checking from the menu or Settings always works.
    pub update_checks: bool,
    /// Stable releases only, or previews too.
    pub update_channel: crate::updater::UpdateChannel,
}

/// Match Tauri's `app_local_data_dir`, distinct from config on Linux and Windows.
pub(crate) fn early_local_data_dir() -> Option<std::path::PathBuf> {
    dirs::data_local_dir().map(|dir| dir.join(crate::settings::APP_ID))
}

/// The app's config folder, found before Tauri runs (as Tauri finds it for this identifier).
pub fn early_config_dir() -> Option<std::path::PathBuf> {
    use crate::settings::APP_ID as ID;
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
    match std::env::consts::OS {
        "macos" => home.map(|h| h.join("Library/Application Support").join(ID)),
        "windows" => std::env::var_os("APPDATA").map(|a| std::path::PathBuf::from(a).join(ID)),
        _ => std::env::var_os("XDG_CONFIG_HOME")
            .map(std::path::PathBuf::from)
            .or_else(|| home.map(|h| h.join(".config")))
            .map(|c| c.join(ID)),
    }
}

/// Plain, because it is read before the app starts and before encryption at rest is unlocked.
const PREFS_FILE: SettingsFile<DiagnosticsPrefs> = SettingsFile::plain("diagnostics.json");

pub fn load_prefs(config_dir: &std::path::Path) -> DiagnosticsPrefs {
    PREFS_FILE.load(config_dir)
}

pub fn save_prefs(config_dir: &std::path::Path, prefs: &DiagnosticsPrefs) -> Result<(), String> {
    PREFS_FILE.save(config_dir, prefs).map_err(String::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefs_saved_with_error_reports_still_load() {
        let prefs: DiagnosticsPrefs =
            serde_json::from_str(r#"{"errorReports":true,"updateChecks":false}"#).unwrap();
        assert!(!prefs.update_checks);
        assert_eq!(prefs.update_channel, Default::default());
    }

    #[test]
    fn updates_are_not_checked_until_the_person_chooses() {
        assert!(!DiagnosticsPrefs::default().update_checks);
        let fresh: DiagnosticsPrefs = serde_json::from_str("{}").unwrap();
        assert!(!fresh.update_checks);
    }
}

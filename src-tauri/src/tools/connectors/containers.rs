//! The Ligação "Podman / Docker" (R6.1): status only. It gives the model no tools, so it is not
//! in the tool registry; Ligações draws it as a card and asks for its status when the page
//! opens or the person presses "Verificar". Detection is `cortex_machines`'; this module keeps
//! the one setting, which engine to prefer, and runs detection off the async runtime.

use std::path::Path;

use cortex_machines::status::ContainersStatus;
use cortex_machines::Preference;
use serde::{Deserialize, Serialize};

use crate::support::settings_file::SettingsFile;

/// The Ligação's settings: plain JSON, nothing secret in it.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
struct ContainersSettings {
    preference: Preference,
}

const SETTINGS: SettingsFile<ContainersSettings> = SettingsFile::plain("machines/containers.json");

/// Which engine to prefer ("Motor de contentores"; Automático unless changed).
pub(crate) fn preference(config_dir: &Path) -> Preference {
    SETTINGS.load(config_dir).preference
}

pub(crate) fn set_preference(config_dir: &Path, preference: Preference) -> Result<(), String> {
    SETTINGS
        .save(config_dir, &ContainersSettings { preference })
        .map_err(|e| e.to_string())
}

/// Detects the engine now, with the saved preference.
pub(crate) async fn status(config_dir: &Path) -> Result<ContainersStatus, String> {
    let preference = preference(config_dir);
    tokio::task::spawn_blocking(move || cortex_machines::check(preference))
        .await
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_preference_is_automatic_until_changed() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(preference(dir.path()), Preference::Auto);
        set_preference(dir.path(), Preference::Docker).unwrap();
        assert_eq!(preference(dir.path()), Preference::Docker);
        let saved = std::fs::read_to_string(dir.path().join("machines/containers.json")).unwrap();
        assert!(saved.contains("\"docker\""), "{saved}");
    }
}

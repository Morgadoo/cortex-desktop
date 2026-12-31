//! The privacy filter: personal data is swapped for placeholders before a request leaves for a
//! cloud provider, and swapped back in the reply.
//!
//! Emails, phone numbers, IBANs and card numbers in what the user typed are replaced with
//! `[EMAIL_1]`-style placeholders in the request only; the stored conversation keeps the real
//! text, and the model's reply is restored before the user sees it. Local providers (Ollama,
//! llama.cpp) never leave the machine, so nothing is filtered for them.

use crate::chat::error::ChatError;
use crate::support::settings_file::SettingsFile;
use serde::{Deserialize, Serialize};
use std::path::Path;

pub use cortex_kernel::privacy::*;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", default)]
#[derive(Default)]
pub struct PrivacySettings {
    pub enabled: bool,
    /// The classification a new artifact gets (R5.10): `internal` unless the person chose
    /// otherwise in the advanced setting "Classification of new artifacts".
    #[schemars(with = "String")]
    pub default_classification: cortex_artifacts::Classification,
    /// A mini app may use the model and Ligações together (decision B13, R6.10): off unless the
    /// person turned on the advanced setting, after its warning.
    pub apps_model_with_connections: bool,
    /// "Always allow" on a tool also covers its calls from live panels (mini apps and MCP
    /// interfaces, R6.10) after the chat read outside content. Off: each such call asks, as the
    /// model's do.
    pub always_allow_live_panels: bool,
}

const PRIVACY_FILE: SettingsFile<PrivacySettings> = SettingsFile::sealed("chat/privacy.json");

/// The saved settings, or the defaults with no file. With a file that cannot be read the filter is
/// on and what is new is confidential: what the person chose is not known.
pub(crate) fn load(config_dir: &Path) -> PrivacySettings {
    view(config_dir).settings
}

/// The settings as Settings shows them.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrivacyView {
    #[serde(flatten)]
    settings: PrivacySettings,
    /// The file could not be read, so the stricter choices count until it is saved again.
    unreadable: bool,
}

pub(in crate::chat) fn view(config_dir: &Path) -> PrivacyView {
    match PRIVACY_FILE.try_load(config_dir) {
        Ok(settings) => PrivacyView {
            settings,
            unreadable: false,
        },
        Err(e) => {
            log::warn!("{e}; the privacy filter counts as on");
            PrivacyView {
                settings: PrivacySettings {
                    enabled: true,
                    default_classification: cortex_artifacts::Classification::Confidential,
                    ..Default::default()
                },
                unreadable: true,
            }
        }
    }
}

/// The classification a new artifact the person or the assistant makes gets.
pub(crate) fn new_artifacts(config_dir: &Path) -> cortex_artifacts::Classification {
    load(config_dir).default_classification
}

pub(crate) fn save(config_dir: &Path, settings: &PrivacySettings) -> Result<(), ChatError> {
    PRIVACY_FILE
        .save(config_dir, settings)
        .map_err(String::from)
        .map_err(ChatError::Invalid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_that_cannot_be_read_count_as_the_stricter_ones() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        let now = || {
            let view = serde_json::to_value(view(dir)).unwrap();
            let read = |name: &str| view[name].clone();
            (
                read("enabled"),
                read("unreadable"),
                new_artifacts(dir).stays_here(),
            )
        };
        assert_eq!(now(), (false.into(), false.into(), false));
        std::fs::create_dir_all(dir.join("chat")).unwrap();
        std::fs::write(PRIVACY_FILE.path(dir), "{ damaged").unwrap();
        assert_eq!(now(), (true.into(), true.into(), true));
        save(dir, &PrivacySettings::default()).unwrap();
        assert_eq!(now(), (false.into(), false.into(), false));
    }
}

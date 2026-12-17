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

pub(crate) fn load(config_dir: &Path) -> PrivacySettings {
    PRIVACY_FILE.load(config_dir)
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

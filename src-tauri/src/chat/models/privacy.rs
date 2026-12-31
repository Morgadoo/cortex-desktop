//! The privacy filter: personal data is swapped for placeholders before a request leaves for a
//! cloud provider, and swapped back in the reply.
//!
//! Emails, phone numbers, IBANs and card numbers in what the user typed are replaced with
//! `[EMAIL_1]`-style placeholders in the request only; the stored conversation keeps the real
//! text, and the model's reply is restored before the user sees it. Nothing is
//! filtered for a model on this computer (`profiles::runs_here`).

use crate::chat::error::ChatError;
use crate::support::settings_file::SettingsFile;
use rig_core::completion::{CompletionRequest, Message};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Arc;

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

/// Whether the filter applies to a request for `model`: it is on, and the model or the `backup`
/// that may take over its request is not on this computer.
pub(in crate::chat) fn applies(config_dir: &Path, model: &str, backup: Option<&str>) -> bool {
    let file = crate::chat::providers::load(config_dir);
    load(config_dir).enabled
        && [Some(model), backup]
            .into_iter()
            .flatten()
            .any(|m| !crate::chat::profiles::runs_here(&file, m))
}

/// The filter over a whole request for `model`, system text included, when it applies: for what
/// the app asks besides a chat's replies, whose own messages the turn redacts. What the model
/// writes is given back through the answer's `restore`.
pub(in crate::chat) fn filter(
    config_dir: &Path,
    model: &str,
    request: &mut CompletionRequest,
) -> Redactions {
    let mut redactions = Redactions::default();
    if applies(config_dir, model, None) {
        let messages: Vec<Message> = request
            .chat_history
            .iter()
            .map(|m| match m.as_ref() {
                Message::System { content } => Message::system(redactions.redact(content)),
                other => other.clone(),
            })
            .collect();
        request.chat_history = redact_messages(&messages, &mut redactions)
            .into_iter()
            .map(Arc::new)
            .collect();
    }
    redactions
}

/// Restores placeholders in streamed text. A placeholder can arrive split across chunks, so an
/// unclosed `[` is held back until its `]` arrives (or it is clearly not a placeholder).
pub(in crate::chat) fn restore_streamed(
    redactions: &Redactions,
    held: &mut String,
    chunk: &str,
) -> String {
    held.push_str(chunk);
    let cut = match held.rfind('[') {
        Some(open) if !held[open..].contains(']') && held.len() - open < 24 => open,
        _ => held.len(),
    };
    let ready: String = held.drain(..cut).collect();
    redactions.restore(&ready)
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

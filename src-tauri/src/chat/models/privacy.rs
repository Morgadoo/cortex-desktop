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

/// The saved settings, or the defaults with no file. With a file that cannot be read the filter is
/// on and what is new is confidential: what the person chose is not known. An eval's copy goes by
/// the folder it was copied from, as for Private.
pub(crate) fn load(config_dir: &Path) -> PrivacySettings {
    view(crate::chat::providers::live_folder(config_dir)).settings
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
    // An eval's copy has no file that waits for the person: the folder it was copied from says.
    let live = crate::chat::providers::live_folder(config_dir);
    if live != config_dir {
        return view(live);
    }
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
/// writes is given back through the answer's `restore`. `before`: whether it applied before the
/// model's client was made, which may have read other settings than these.
pub(in crate::chat) fn filter(
    config_dir: &Path,
    model: &str,
    request: &mut CompletionRequest,
    before: bool,
) -> Redactions {
    let mut redactions = Redactions::default();
    if before || applies(config_dir, model, None) {
        redact_request(request, &mut redactions);
    }
    redactions
}

/// Puts `request` through the filter, system text included. What went through it before stays.
pub(in crate::chat) fn redact_request(
    request: &mut CompletionRequest,
    redactions: &mut Redactions,
) {
    let messages: Vec<Message> = request
        .chat_history
        .iter()
        .map(|m| match m.as_ref() {
            Message::System { content } => Message::system(redactions.redact(content)),
            other => other.clone(),
        })
        .collect();
    request.chat_history = redact_messages(&messages, redactions)
        .into_iter()
        .map(Arc::new)
        .collect();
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
            let request = &mut CompletionRequest::new(Message::user("a@example.com"));
            filter(dir, "openai/gpt-5.5", request, false);
            let sent = serde_json::to_string(&request.chat_history).unwrap();
            (
                read("enabled"),
                read("unreadable"),
                new_artifacts(dir).stays_here(),
                !sent.contains("a@example.com"),
            )
        };
        assert_eq!(now(), (false.into(), false.into(), false, false));
        std::fs::create_dir_all(dir.join("chat")).unwrap();
        std::fs::write(PRIVACY_FILE.path(dir), "{ damaged").unwrap();
        assert_eq!(now(), (true.into(), true.into(), true, true));
        save(dir, &PrivacySettings::default()).unwrap();
        assert_eq!(now(), (false.into(), false.into(), false, false));
    }
}

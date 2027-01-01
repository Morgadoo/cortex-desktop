//! What Privado changed for isolated code, said to the person in the chat.

use super::*;

/// What the person reads in the chat when Privado kept isolated code offline (`CODE_NOTICES`
/// in the window's `core/privado.ts` carries both for translation).
pub(in crate::chat::turn::engine) const PRIVATE_OFFLINE: &str =
    "Private is on, so this code ran without the internet.";
pub(in crate::chat::turn::engine) const PRIVATE_IMAGE: &str =
    "Private is on, so the container image for this code was not downloaded.";

/// Said when a tool gave the chat something confidential, from when on the chat counts as that.
pub(in crate::chat::turn::engine) const READ_CONFIDENTIAL: &str =
    "This chat looked up something confidential, so it stays on this computer from now on.";

pub(super) const PRIVATE_NOTES: [&str; 2] = [PRIVATE_OFFLINE, PRIVATE_IMAGE];

impl Runner<'_> {
    /// Tells the person, in the chat, what Privado changed for isolated code: no network where
    /// they had allowed it, or no container image downloaded.
    pub(super) fn note_private(&self, tool: &ChatTool, input: &Value, done: &tools::Outcome) {
        if tool.connector_id.as_deref() != Some("bash")
            || !crate::chat::egress::private_in(self.config_dir)
        {
            return;
        }
        if done.text.contains(bash::NOT_DOWNLOADED) {
            self.note(PRIVATE_IMAGE);
        }
        let isolated = bash::place(self.scope, self.config_dir, input) != bash::Place::Computer;
        if isolated && !done.is_error {
            self.note_offline(bash::always_online(self.scope, self.config_dir));
        }
    }

    /// Says that isolated code ran offline, when only Privado took the network it `had`, by the
    /// settings or by the agent's.
    pub(super) fn note_offline(&self, had: bool) {
        let had = had || self.agent.is_some_and(|a| a.code_network);
        if had && crate::chat::egress::private_in(self.config_dir) {
            self.note(PRIVATE_OFFLINE);
        }
    }

    pub(super) fn note(&self, text: &str) {
        let mut notes = self.auto_notes.lock().unwrap_or_else(|e| e.into_inner());
        if !notes.iter().any(|said| said == text) {
            notes.push(text.into());
        }
    }
}

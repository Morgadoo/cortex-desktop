//! A new title does not fix a missing payload. Never interpret a title as executable HTML.
use super::*;

pub(super) const MISSING: &str = "Missing canvas content. Nothing was saved. Omit title. Put the complete text or HTML in the top-level string field `content`, not inside another field. For a new app use {\"kind\":\"app\",\"content\":\"<html>…</html>\"}.";
pub(super) const LOCKED: &str =
    "Canvas storage is locked. Do not retry or use another destination.";

#[derive(Default)]
pub(super) struct Failures(u8);

pub(super) enum Stop {
    Locked,
    Missing,
}

impl Failures {
    pub(super) fn observe(&mut self, outcome: &tools::Outcome) -> Option<Stop> {
        // The runner may append after-tool notes. Match only a fixed handler error on line one.
        match (outcome.is_error, outcome.text.lines().next()) {
            (true, Some(LOCKED)) => Some(Stop::Locked),
            (true, Some(MISSING)) => {
                self.0 = self.0.saturating_add(1);
                (self.0 >= 3).then_some(Stop::Missing)
            }
            _ => {
                self.0 = 0;
                None
            }
        }
    }
}

impl Stop {
    pub(super) fn explain(self, dir: &std::path::Path, chat: &mut Conversation) {
        let ui_text = crate::chat::ui_language::shown_text(dir);
        let text = match self {
            Self::Locked => ui_text("I could not save the artifact. Unlock the system keychain, then continue."),
            Self::Missing => ui_text("I stopped after three attempts without usable content. Try a different model or ask for a smaller first version."),
        };
        chat.messages.push(Message::assistant(text));
        chat.times.push((chat.messages.len() - 1, Utc::now()));
    }
}

//! Keeping what a running reply has written (`partials`), so that closing Cortex does not lose
//! it: about a second after it arrives, whether or not more follows.

use crate::chat::{partials, store};
use std::path::PathBuf;
use std::time::Duration;
use tokio::time::Instant;

const EVERY: Duration = Duration::from_secs(1);
/// Fast models write a paragraph a second: this much is saved without waiting for the timer.
const PARAGRAPH: usize = 400;

/// The checkpoint of one model call.
pub(super) struct Checkpoint {
    config_dir: Option<PathBuf>,
    id: String,
    saved: usize,
    at: Instant,
    /// Whether this chat is kept at all, read at the first save.
    keep: Option<bool>,
}

impl Checkpoint {
    pub(super) fn new(config_dir: Option<PathBuf>, id: &str) -> Self {
        Self {
            config_dir,
            id: id.into(),
            saved: 0,
            at: Instant::now(),
            keep: None,
        }
    }

    /// When `text` has to be saved by, if part of it is not saved yet.
    pub(super) fn due(&self, text: &str) -> Option<Instant> {
        if text.len() <= self.saved || self.keep == Some(false) {
            None
        } else if text.len() >= self.saved + PARAGRAPH {
            Some(Instant::now())
        } else {
            Some(self.at + EVERY)
        }
    }

    pub(super) fn save(&mut self, text: &str) {
        self.at = Instant::now();
        self.saved = text.len();
        let Some(dir) = self.config_dir.as_deref() else {
            return;
        };
        // A temporary chat's words never reach the disk; nor do those of a chat nobody can read.
        let keep = *self.keep.get_or_insert_with(|| {
            store::load_conversation(dir, &self.id).is_ok_and(|c| !c.temporary)
        });
        if keep {
            if let Err(e) = partials::save(dir, &self.id, text) {
                log::warn!("could not keep the answer so far: {e}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chat(dir: &std::path::Path, id: &str, temporary: bool) -> Checkpoint {
        let mut c = store::Conversation::new(id.into(), None, None);
        c.temporary = temporary;
        store::save_conversation(dir, &c).unwrap();
        Checkpoint::new(Some(dir.into()), id)
    }

    #[test]
    fn a_few_words_are_due_within_a_second_and_a_paragraph_at_once() {
        let dir = tempfile::tempdir().unwrap();
        let mut checkpoint = chat(dir.path(), "c1", false);
        assert_eq!(checkpoint.due(""), None);
        assert!(checkpoint.due("Here").unwrap() <= Instant::now() + EVERY);
        assert!(checkpoint.due(&"x".repeat(PARAGRAPH)).unwrap() <= Instant::now());
        checkpoint.save("Here");
        assert_eq!(checkpoint.due("Here"), None);
        assert_eq!(partials::get(dir.path(), "c1").as_deref(), Some("Here"));
    }

    #[test]
    fn a_temporary_chat_is_never_written() {
        let dir = tempfile::tempdir().unwrap();
        let mut checkpoint = chat(dir.path(), "c2", true);
        checkpoint.save("A surprise");
        assert_eq!(partials::get(dir.path(), "c2"), None);
        assert_eq!(checkpoint.due("A surprise party"), None);
    }
}

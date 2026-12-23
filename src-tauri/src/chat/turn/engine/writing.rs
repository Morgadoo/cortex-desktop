//! How much of a call the model has written so far. A long file takes minutes to arrive, and until
//! it runs nothing else says that it is coming.

use std::time::{Duration, Instant};

use crate::chat::base::events::ChatEvent;

/// How often the person is told while the call grows.
const EVERY: Duration = Duration::from_secs(1);

/// A call the model is writing.
#[derive(Default)]
pub(super) struct Writing {
    name: String,
    lines: usize,
    said: Option<Instant>,
    /// The last piece ended in the middle of an escape: a line break may arrive cut in two.
    escaped: bool,
}

impl Writing {
    pub(super) fn begin(name: String) -> Self {
        Self {
            name,
            said: Some(Instant::now()),
            ..Self::default()
        }
    }

    /// Counts the line breaks in `json`, the next piece of the arguments as they are sent.
    fn count(&mut self, json: &str) {
        for c in json.chars() {
            self.lines += usize::from(self.escaped && c == 'n');
            self.escaped = !self.escaped && c == '\\';
        }
    }

    /// Takes the next piece of the arguments. Whether to tell the person now.
    pub(super) fn grew(&mut self, json: &str) -> bool {
        self.count(json);
        let due = self.lines > 0 && self.said.is_some_and(|at| at.elapsed() >= EVERY);
        if due {
            self.said = Some(Instant::now());
        }
        due
    }

    pub(super) fn event(&self, conversation: &str) -> ChatEvent {
        ChatEvent::ToolPending {
            conversation_id: conversation.into(),
            name: self.name.clone(),
            lines: self.lines,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_breaks_are_counted_across_pieces_and_a_written_escape_is_not_one() {
        let mut writing = Writing::begin("canvas".into());
        // A break, a break cut in two, and `'\n'` in the file's own code, which stays on its line.
        for piece in [r#"{"html":"a\nb\"#, "nc", r"join('\\n')\t", r"\n"] {
            writing.count(piece);
        }
        assert_eq!(writing.lines, 3);
    }

    #[test]
    fn the_person_is_told_about_once_a_second() {
        let mut writing = Writing::begin("canvas".into());
        assert!(!writing.grew(r"a\nb"), "it has only just begun");
        writing.said = Instant::now().checked_sub(EVERY);
        assert!(writing.grew(r"\n"));
        assert!(!writing.grew(r"\n"), "said a moment ago");
        assert!(matches!(
            writing.event("c1"),
            ChatEvent::ToolPending { lines: 3, .. }
        ));
    }
}

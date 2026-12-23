//! How much of a tool call the model has written so far (change `calm-long-runs`). A call that
//! carries a program or a page takes minutes to write, so the page shows its lines growing. Only
//! the number leaves the engine: the text itself goes to the page when the call is whole.

use std::time::{Duration, Instant};

/// The shortest time between two counts sent to the page.
const EVERY: Duration = Duration::from_millis(250);

/// Counts the lines of a call's text while its argument JSON arrives in fragments.
pub(super) struct Written {
    pub name: String,
    lines: u32,
    /// The fragment before ended in a backslash, so the next character is escaped.
    escaped: bool,
    sent: u32,
    sent_at: Option<Instant>,
}

impl Written {
    /// A call to `name` whose arguments have not begun.
    pub(super) fn new(name: String) -> Self {
        Self {
            name,
            lines: 1,
            escaped: false,
            sent: 1,
            sent_at: None,
        }
    }

    /// Reads the next fragment. The count to show now, when it grew and the last one was sent
    /// long enough ago.
    pub(super) fn add(&mut self, json: &str, now: Instant) -> Option<u32> {
        for byte in json.bytes() {
            match byte {
                _ if self.escaped => {
                    self.lines += u32::from(byte == b'n');
                    self.escaped = false;
                }
                b'\\' => self.escaped = true,
                _ => {}
            }
        }
        let due = self
            .sent_at
            .is_none_or(|at| now.duration_since(at) >= EVERY);
        if !due || self.lines == self.sent {
            return None;
        }
        self.sent = self.lines;
        self.sent_at = Some(now);
        Some(self.lines)
    }
}

#[cfg(test)]
mod tests {
    use super::{Written, EVERY};
    use std::time::Instant;

    /// The lines counted when `fragments` arrive with time enough between them.
    fn count(fragments: &[&str]) -> u32 {
        let (mut written, mut now) = (Written::new("run_code".into()), Instant::now());
        let mut lines = 1;
        for fragment in fragments {
            now += EVERY;
            lines = written.add(fragment, now).unwrap_or(lines);
        }
        lines
    }

    #[test]
    fn line_breaks_in_the_arguments_are_lines() {
        assert_eq!(count(&[r#"{"code":"a\nb\nc"}"#]), 3);
        assert_eq!(count(&[r#"{"query":"one line"}"#]), 1);
    }

    #[test]
    fn a_break_split_between_two_fragments_counts_once() {
        assert_eq!(count(&[r#"{"code":"a\"#, r#"nb"}"#]), 2);
    }

    #[test]
    fn a_backslash_and_an_n_in_the_code_are_no_line() {
        // The program itself says "\n", which JSON writes as two backslashes and an n.
        assert_eq!(count(&[r#"{"code":"print('a\\nb')\nprint(2)"}"#]), 2);
        assert_eq!(count(&[r#"{"code":"a\\"#, r#"nb"}"#]), 1);
    }

    #[test]
    fn counts_are_sent_a_few_times_a_second() {
        let (mut written, start) = (Written::new("canvas".into()), Instant::now());
        assert_eq!(written.add(r"a\nb", start), Some(2));
        assert_eq!(written.add(r"\nc", start + EVERY / 2), None);
        assert_eq!(written.add("d", start + EVERY), Some(3));
        assert_eq!(written.add("e", start + EVERY * 3), None, "nothing new");
    }
}

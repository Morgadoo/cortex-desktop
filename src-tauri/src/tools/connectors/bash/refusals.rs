//! What a command that did not run to its end answers, and how the app tells those answers apart.

use super::{collapse_carriage_returns, MAX_TIMEOUT_MS, TIMEOUT_TAIL_CHARS};

/// Why a call that must be isolated was refused.
pub(super) const NOT_ISOLATED: &str =
    "The commands of this folder cannot be isolated right now, and this one was \
     allowed only isolated, so it was not run. Tell the user.";

/// Whether a refused or failed call's text says the command ran into its time limit
/// ([`timed_out`]).
pub(crate) fn is_timeout(text: &str) -> bool {
    text.starts_with("execution failed: command timed out after ")
}

/// Whether it says that nothing here could isolate a command that must be.
pub(crate) fn is_not_isolated(text: &str) -> bool {
    text.strip_prefix("access denied: ")
        .is_some_and(|said| said.starts_with(NOT_ISOLATED))
}

/// What the model is told when a command is stopped at its time limit: what to do next, and the
/// end of what the command had printed.
pub(super) fn timed_out(timeout_ms: u64, stdout: &[u8], stderr: &[u8]) -> String {
    let mut text = format!(
        "command timed out after {timeout_ms}ms and was stopped. If it needs longer, call it \
         again with a larger `timeout` (milliseconds, up to {MAX_TIMEOUT_MS}), or start it in \
         the background and read its output as it runs."
    );
    for (name, bytes) in [("stdout", stdout), ("stderr", stderr)] {
        let shown = String::from_utf8_lossy(bytes);
        let shown = collapse_carriage_returns(shown.trim_end());
        if shown.is_empty() {
            continue;
        }
        let total = shown.chars().count();
        let tail: String = shown
            .chars()
            .skip(total.saturating_sub(TIMEOUT_TAIL_CHARS))
            .collect();
        text.push_str(&format!("\n\nThe end of its {name} until then:\n{tail}"));
    }
    text
}

//! What the model reads for a call whose arguments could not be read (change `one-prompt-loop`).
//!
//! The usual cause is a reply that reached its output limit inside the arguments: the call stops
//! in the middle. A model told only that the arguments were wrong sends the same long call again,
//! and is cut again.

use super::*;

/// Characters of unreadable arguments given back; the model has the whole call in its own message.
const ECHOED: usize = 400;

const CUT: &str = "Nothing was done: the arguments of this call stop before their end. That happens when \
    a reply reaches the limit of what one reply can hold, thinking included. Do not send the same call \
    again. Think briefly, and do the work in parts: ";
const WITH_CANVAS: &str =
    "first a small version that works, with `content`, then one addition in each \
    call, with its `id` and `edits`.";
const PLAIN: &str =
    "several short calls, each complete. For a long file, write its first part in one \
    call and add the next parts in the calls after it.";

/// The result of a call to `tool` with the arguments `raw`, which are not a JSON object.
pub(super) fn unreadable(tool: &str, raw: &str) -> tools::Outcome {
    let cut = serde_json::from_str::<serde::de::IgnoredAny>(raw).is_err_and(|e| e.is_eof());
    tools::Outcome::err(if cut {
        let how = if tool == builtins::CANVAS {
            WITH_CANVAS
        } else {
            PLAIN
        };
        format!("{CUT}{how}")
    } else {
        let raw = crate::support::text::clip(raw, ECHOED);
        format!("The arguments were not a JSON object: {raw}")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_call_cut_in_the_middle_says_so_and_how_to_go_on() {
        for raw in [
            r#"{"kind":"app","content":"<html><script>let a = 1;\n"#,
            r#"{"language": "bash", "timeout_seconds": 120"#,
            r#"{"content":"a \"#,
        ] {
            let said = unreadable(builtins::CANVAS, raw);
            assert!(said.is_error && said.text.contains("stop before their end"));
            assert!(said.text.contains("`edits`") && !said.text.contains("<html>"));
            assert!(!unreadable("run_code", raw).text.contains("`edits`"));
        }
    }

    #[test]
    fn other_unreadable_arguments_come_back_as_they_were_and_short() {
        let said = unreadable("run_code", "[1, 2]").text;
        assert_eq!(said, "The arguments were not a JSON object: [1, 2]");
        let long = unreadable("run_code", &format!("{{\"code\" \"{}", "x".repeat(50_000)));
        assert!(long.text.contains("not a JSON object") && long.text.len() < 600);
    }
}

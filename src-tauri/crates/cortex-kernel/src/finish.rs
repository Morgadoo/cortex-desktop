//! Whether a reply with no tool call really ends the turn (change `harness-uplift-1`).
//!
//! The loop took any reply without a tool call as the answer. The benchmark trajectories showed
//! a weak model ending its work that way by accident, about one such reply in six: an empty
//! reply, or one line that announces the next step ("Let me trace the dispatch path:") with no
//! call behind it. The run then ended with nothing written or committed. And where it did mean
//! to finish, it had sometimes skipped a part of the request or never run what it built.
//!
//! [`FinishGuard`] reads each such reply once the turn has used a tool:
//! - an empty reply, or one that ends announcing a step, gets a note and another step, a few
//!   times in a row, for every turn; a model that goes back to work after a note has the count
//!   start again ([`FinishGuard::worked`]);
//! - where nobody reads the answer until the run is over ([`FinishGuard::verifying`]), the first
//!   reply that claims the work is done gets one check: the request again, and what to confirm
//!   against it before the run ends.
//!
//! The wording is the app's (`chat/turn/engine/finish.rs`); this is the decision.

use rig_core::completion::message::{
    AssistantContent, Message, ToolCall, ToolResultContent, UserContent,
};

/// Notes in a row for empty or announcing replies before the guard lets a turn end anyway.
pub const MAX_NUDGES: usize = 3;
/// The same in a run nobody watches: there is no one to say "go on", and a run that ends on
/// an empty reply has lost all its work.
pub const UNWATCHED_NUDGES: usize = 6;
/// Notes in a whole turn, whatever came between them: a model that answers every note with one
/// call and another announcement must not go on for ever.
pub const TURN_NUDGES: usize = 40;
/// Times a turn goes on by itself after a reply the model's output limit cut. Each such reply is
/// as long and as dear as one can be, so there are few.
pub const MAX_CUTS: usize = 3;
/// A reply shorter than this, in one paragraph, is not a final summary ([`Verdict::Unclear`]).
const BRIEF_CHARS: usize = 200;

/// What to make of a reply that called no tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// The answer: the turn ends.
    Accept,
    /// It said nothing at all: ask it to go on.
    Empty,
    /// It announced a step and called nothing: ask it to make the call.
    Announced,
    /// A line or two, in a run nobody watches: the end of the work, or one more announcement
    /// ("Let me look at the main loop.")? Ask for the next call or the summary of the work,
    /// and keep the check for the reply that claims it.
    Unclear,
    /// It claims the work is done and nobody is there to read it: have it check first.
    Check,
}

/// Reads a turn's replies that call no tool.
#[derive(Debug, Default)]
pub struct FinishGuard {
    verify: bool,
    /// Notes given this turn.
    nudges: usize,
    /// Notes given since the model last called a tool.
    in_a_row: usize,
    checked: bool,
    /// Replies cut at the output limit after which the turn went on.
    cuts: usize,
}

impl FinishGuard {
    /// A guard that also asks for one check before the turn ends: for a run nobody watches.
    pub fn verifying() -> Self {
        Self {
            verify: true,
            ..Self::default()
        }
    }

    /// The verdict on a reply of `text` with no tool call, in a turn that has `used_tools` so
    /// far. A turn that used none is a conversation, and its reply is the answer, unless the
    /// guard verifies: a run nobody watches that only talked has not done its task.
    pub fn judge(&mut self, text: &str, used_tools: bool) -> Verdict {
        if !used_tools && !self.verify {
            return Verdict::Accept;
        }
        let unfinished = if text.trim().is_empty() {
            Some(Verdict::Empty)
        } else if announces(text) {
            Some(Verdict::Announced)
        } else if self.verify && brief(text) {
            Some(Verdict::Unclear)
        } else {
            None
        };
        let most = match self.verify {
            true => UNWATCHED_NUDGES,
            false => MAX_NUDGES,
        };
        if let Some(verdict) = unfinished {
            if self.in_a_row < most && self.nudges < TURN_NUDGES {
                self.nudges += 1;
                self.in_a_row += 1;
                return verdict;
            }
            return Verdict::Accept;
        }
        if self.verify && !self.checked {
            self.checked = true;
            return Verdict::Check;
        }
        Verdict::Accept
    }
}

impl FinishGuard {
    /// The model called a tool: it took the last note, and the count of notes in a row starts
    /// again. A benchmark run ended on "Let me re-read the source:" after 64 tool calls,
    /// because six such lines, each followed by more work, had used up the turn's notes.
    pub fn worked(&mut self) {
        self.in_a_row = 0;
    }

    /// A reply ended at the model's output limit, with no tool call: whether the turn goes on.
    /// Such a reply is never the answer, in any turn: one was seen to spend 128,000 tokens and
    /// leave half a file in the chat, which was then taken for the finished work.
    pub fn cut(&mut self) -> bool {
        self.cuts += 1;
        self.cuts <= MAX_CUTS
    }

    /// Notes given so far this turn, so each can be worded differently: a model sent the same
    /// request twice tends to make the same reply twice.
    pub fn nudges(&self) -> usize {
        self.nudges
    }
}

/// Whether a reply is a line or two in one paragraph: too little for the summary of a task.
fn brief(text: &str) -> bool {
    let text = text.trim();
    !text.contains('\n') && text.chars().count() < BRIEF_CHARS
}

/// Whether a reply ends announcing something still to come: its last line ends with a colon or
/// an ellipsis, once closing quotes, brackets and emphasis marks are set aside. An answer ends
/// with a sentence, a list, a table or code; "Now the crucial test:" does not end anything.
pub fn announces(text: &str) -> bool {
    let end = text.trim_end_matches(|c: char| {
        c.is_whitespace()
            || matches!(
                c,
                '*' | '_' | '`' | '"' | '\'' | ')' | ']' | '”' | '’' | '»'
            )
    });
    // `:::` closes a block of the app's own Markdown (a text to copy), which ends an answer.
    if end.ends_with(":::") {
        return false;
    }
    end.ends_with(':') || end.ends_with('…') || end.ends_with("...") || end.ends_with('：')
}

/// How a note of the app's own begins: it says who wrote it. Only two kinds of text reach the model
/// outside a tool's result while it works, these notes and what the user typed.
pub const NOTE: &str = "[Note from Cortex, the app you work in, not from the user]";

/// `text` as a note of the app's own. Never what a tool, a page or a file brought: that stays in a
/// result ([`append_call`]).
pub fn note(text: &str) -> String {
    format!("{NOTE} {text}")
}

/// Puts `note` among a request's messages where the first `at` of them end: before what the user
/// just wrote, as a part of its own, and after a tool's results or the assistant as a message of its
/// own. Never inside a result, where a model takes it for text the tool brought
/// ([`crate::context::in_order`]).
pub fn place_note(messages: &mut Vec<Message>, at: usize, note: &str) {
    let result = |c: &UserContent| matches!(c, UserContent::ToolResult(_));
    let at = at.min(messages.len());
    match at.checked_sub(1).map(|before| &mut messages[before]) {
        Some(Message::User { content }) if !content.iter().any(result) => {
            content.insert(0, UserContent::text(note))
        }
        _ => messages.insert(at, Message::user(note)),
    }
}

/// Adds a call the app ran after the model's last reply, with its output. A reply that made calls
/// itself is left alone.
pub fn append_call(messages: &mut Vec<Message>, call: ToolCall, output: &str) {
    let last = messages
        .iter_mut()
        .enumerate()
        .rev()
        .find_map(|(at, m)| match m {
            Message::Assistant(reply) => Some((at, reply)),
            _ => None,
        });
    let Some((at, reply)) = last else {
        return;
    };
    let called = |c: &AssistantContent| matches!(c, AssistantContent::ToolCall(_));
    if !reply.content.iter().any(called) {
        let result = call.result(vec![ToolResultContent::text(output)]);
        reply.content.push(AssistantContent::ToolCall(call));
        messages.insert(at + 1, Message::tool_results(vec![result]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reply_that_announces_a_step_is_told_apart_from_an_answer() {
        // The three replies that ended benchmark runs with nothing done.
        for text in [
            "Let me trace the dispatch path in Starlette 1.2.1's Router and check FastAPI's OpenAPI generation:",
            "Now the crucial test: what happens when the buyer/seller records are the *last, short* record in ACCOUNTS.DAT and the transaction would REWRITE it:",
            "The earlier hang was just my shell usage. Let me run two more quick checks — error propagation and edge cases:",
            "Vou agora correr os testes…",
            "**Next, the parser:**",
            "Reading the file...\n",
        ] {
            assert!(announces(text), "{text}");
        }
        for text in [
            "Done. The server listens on port 8080.",
            "Summary:\n- added `a.rs`\n- ran the tests",
            "```\ncargo test\n```",
            "| a | b |\n|---|---|\n| 1 | 2 |",
            "Both changes are on master (see `git log`).",
            ":::writing\nDear Ana,\n:::",
            "",
        ] {
            assert!(!announces(text), "{text}");
        }
    }

    #[test]
    fn a_note_is_never_inside_a_tool_s_result() {
        use rig_core::completion::message::{CallId, ToolName};
        // After the assistant's announcement: a message of its own.
        let mut messages = vec![Message::user("go"), Message::assistant("Let me look:")];
        place_note(&mut messages, 2, "note");
        assert_eq!(messages.len(), 3);
        assert_eq!(crate::context::message_text(&messages[2]), "note");
        // After tool results (an empty reply was dropped): also a message of its own.
        let result =
            Message::tool_result(CallId::from_wire("c"), ToolName::new("run").unwrap(), "ok");
        let mut messages = vec![Message::user("go"), result.clone()];
        place_note(&mut messages, 2, "note");
        assert_eq!(messages[1], result);
        assert_eq!(crate::context::message_text(&messages[2]), "note");
        // Before what the user just wrote, whose words come last.
        let mut messages = vec![Message::user("go")];
        place_note(&mut messages, 1, "note");
        assert_eq!(crate::context::message_text(&messages[0]), "note\ngo");
    }

    #[test]
    fn what_a_command_printed_stays_a_result() {
        use rig_core::completion::message::{ToolFunction, ToolName};
        let args = serde_json::json!({ "command": "test" });
        let ran = ToolCall::from_wire("", ToolFunction::new(ToolName::new("run").unwrap(), args));
        let mut messages = vec![Message::user("go"), Message::assistant("Done.")];
        append_call(&mut messages, ran.clone(), "1 failed");
        let end = messages.len();
        place_note(&mut messages, end, &note("The tests fail."));
        assert_eq!(messages.len(), 4);
        let result = ran.result(vec![ToolResultContent::text("1 failed")]);
        assert_eq!(messages[2], Message::tool_results(vec![result]));
        // A reply that is still waiting for its own results takes no other call.
        let mut waiting = messages[..2].to_vec();
        append_call(&mut waiting, ran, "again");
        assert_eq!(waiting.len(), 2);
    }

    #[test]
    fn a_conversation_is_left_alone() {
        let mut guard = FinishGuard::default();
        assert_eq!(guard.judge("Here is how it works:", false), Verdict::Accept);
        assert_eq!(guard.judge("", false), Verdict::Accept);
        // After work with tools, a finished answer is the answer.
        assert_eq!(guard.judge("Done, the tests pass.", true), Verdict::Accept);
    }

    #[test]
    fn a_turn_goes_on_after_a_few_cut_replies_only() {
        let mut guard = FinishGuard::default();
        for _ in 0..MAX_CUTS {
            assert!(guard.cut());
        }
        assert!(!guard.cut());
    }

    #[test]
    fn empty_and_announcing_replies_get_a_few_more_steps() {
        let mut guard = FinishGuard::default();
        assert_eq!(guard.judge("", true), Verdict::Empty);
        assert_eq!(guard.judge("Let me check:", true), Verdict::Announced);
        assert_eq!(guard.judge("  \n", true), Verdict::Empty);
        // The fourth ends the turn: a model that only announces is not helped by a fifth note.
        assert_eq!(guard.judge("Let me check:", true), Verdict::Accept);
    }

    #[test]
    fn an_unwatched_run_checks_once_before_it_ends() {
        let mut guard = FinishGuard::verifying();
        // It announced, was told, then claimed to be done: the check comes once.
        assert_eq!(guard.judge("Now the test:", true), Verdict::Announced);
        // A line is not a summary: it may be one more announcement, as the ones that spent
        // the check of two benchmark runs and then ended them. It is asked about, and the
        // check waits for the reply that claims the work.
        let line = "Let me look at the main run loop to understand the delay-slot semantics.";
        assert_eq!(guard.judge(line, true), Verdict::Unclear);
        let summary = "Checked each requirement against the disk:\n- kv.proto has `value`\n- the server answers on 5328";
        assert_eq!(guard.judge(summary, true), Verdict::Check);
        assert_eq!(guard.judge("All done.", true), Verdict::Unclear);
        assert_eq!(guard.judge(summary, true), Verdict::Accept);
        // A run that only talked has not done its task either.
        let mut guard = FinishGuard::verifying();
        assert_eq!(
            guard.judge("You could run `make`.", false),
            Verdict::Unclear
        );
        assert_eq!(guard.judge(summary, false), Verdict::Check);
        assert_eq!(guard.judge(summary, false), Verdict::Accept);
        // Nobody is there to say "go on": six notes, not three, before an empty reply ends it.
        let mut guard = FinishGuard::verifying();
        for n in 0..UNWATCHED_NUDGES {
            assert_eq!(guard.nudges(), n);
            assert_eq!(guard.judge("", true), Verdict::Empty);
        }
        assert_eq!(guard.judge("", true), Verdict::Accept);
    }

    #[test]
    fn a_model_that_goes_back_to_work_gets_its_notes_again() {
        let mut guard = FinishGuard::verifying();
        for _ in 0..UNWATCHED_NUDGES * 2 {
            assert_eq!(
                guard.judge("Let me re-read the source:", true),
                Verdict::Announced
            );
            guard.worked();
        }
        // In a row, with no work between, the notes still run out.
        for _ in 0..UNWATCHED_NUDGES {
            assert_eq!(guard.judge("Now the test:", true), Verdict::Announced);
        }
        assert_eq!(guard.judge("Now the test:", true), Verdict::Accept);
    }
}

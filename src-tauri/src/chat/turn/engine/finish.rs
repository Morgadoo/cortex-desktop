//! What a turn does with a reply that calls no tool (change `harness-uplift-1`): the decision is
//! the kernel's ([`cortex_kernel::finish`]); here is what the model is told, and how it reaches
//! the next request.
//!
//! - An empty reply, or one that only announces its next step, gets a note with the next
//!   request and is not kept as the answer. The note is not saved: once the model goes on, the
//!   history reads as if it had made the call at once.
//! - In a run nobody watches, the first reply that claims the work is done is answered with one
//!   check, saved in the conversation so it stays in view while the model works through it:
//!   the task again, what to hold against it, and the state of git.

use super::steps::TurnSteps;
use super::*;
use cortex_kernel::finish::Verdict;

/// Characters of the task repeated in the check; a longer one is pointed at instead.
const TASK_CHARS: usize = 8_000;

const EMPTY: &str = "[Note from the app, not from the user] Your last reply was empty: no text \
    and no tool call, so nothing happened. The work is not finished. Go on now: call the next \
    tool. Only if everything asked is done and checked, reply with your final summary instead.";

const ANNOUNCED: &str = "[Note from the app, not from the user] Your last reply announced a \
    step but called no tool, so nothing ran. Make that tool call now. Only if everything asked \
    is done and checked, reply with your final summary instead.";

/// What the check asks, before the task's own text.
const CHECK: &str = "[Automatic check before this run ends. Nobody has read your reply yet.]\n\
    Go through the task below once more, one requirement at a time, and compare each with what \
    is on disk and running now:\n\
    - every file, name, path, field, format and value must be exactly as the task writes it; \
    where the task's wording and your own judgement differ, the task wins;\n\
    - every part the task lists must be there, also the parts you took for optional;\n\
    - what you built must have been run or tested since your last change to it;\n\
    - what the task wants left running must be running now, and what it wants committed must \
    be committed.\n";

const CHECK_END: &str = "If anything is missing, different or untested, fix it now with the \
    tools and check again. When everything holds, reply with the final summary.";

/// The check a run nobody watches gets before it ends: what to confirm, the state of git in
/// `workdir`, and `task` again (the request this turn answers).
pub(super) fn check_note(task: &str, workdir: Option<&std::path::Path>) -> String {
    let mut note = String::from(CHECK);
    if let Some(changes) = workdir.and_then(crate::chat::code::uncommitted) {
        note.push_str(&match changes {
            0 => "Git: nothing is uncommitted.\n".to_string(),
            n => format!("Git: {n} changed or new file(s) are not committed.\n"),
        });
    }
    note.push_str(CHECK_END);
    if task.chars().count() <= TASK_CHARS {
        note.push_str(&format!("\n\nThe task:\n{}", task.trim()));
    } else {
        note.push_str("\n\nThe task is the first message of this conversation; read it again.");
    }
    note
}

impl TurnSteps<'_> {
    /// Attempts per model call when the failure is transient: more where nobody is there to
    /// press Continue.
    pub(super) fn max_attempts(&self) -> u32 {
        match self.request.unwatched {
            Some(_) => UNWATCHED_ATTEMPTS,
            None => MAX_ATTEMPTS,
        }
    }

    /// Reads the reply just made, which called no tool, and has the turn go on when it is not
    /// the answer: with a note for the next request, or with the check added to the
    /// conversation. `replied`: the reply was saved as the conversation's last message (an
    /// empty one may leave none). Only where work is done with tools and can stop halfway, a
    /// coding session or a run nobody watches; a chat's reply is its answer, and so is the
    /// `last` step's.
    pub(super) fn judge_reply(&mut self, last: bool, replied: bool) {
        let works = self.conversation.workdir.is_some() || self.request.unwatched.is_some();
        if last || !works {
            return;
        }
        let text = match self.conversation.messages.last() {
            Some(message) if replied => context::message_text(message),
            _ => String::new(),
        };
        let verdict = self.finish.judge(&text, self.used_tools);
        let note = match verdict {
            Verdict::Accept => return,
            Verdict::Empty => {
                // An empty assistant message is not kept: some providers refuse one.
                if replied {
                    self.conversation.messages.pop();
                    let len = self.conversation.messages.len();
                    self.conversation.thought.retain(|(i, _)| *i < len);
                    self.conversation.times.retain(|(i, _)| *i < len);
                }
                EMPTY
            }
            Verdict::Announced => ANNOUNCED,
            Verdict::Check => {
                let task = store::last_prompt(&self.conversation)
                    .and_then(|i| self.conversation.messages.get(i))
                    .map(context::message_text)
                    .unwrap_or_default();
                let workdir = self.conversation.workdir.clone();
                let check = check_note(&task, workdir.as_deref().map(std::path::Path::new));
                self.conversation.messages.push(Message::user(check));
                self.go_on = true;
                info!("chat turn: the run checks its work before it ends");
                return;
            }
        };
        info!("chat turn: a reply with no tool call was not the answer ({verdict:?})");
        self.note = Some(note.to_string());
        self.go_on = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_check_repeats_the_task_and_says_what_git_holds() {
        let dir = tempfile::tempdir().unwrap();
        let note = check_note(
            "Create /app/kv.proto with a `value` field.",
            Some(dir.path()),
        );
        assert!(note.starts_with("[Automatic check"));
        assert!(note.contains("exactly as the task writes it"));
        assert!(note.ends_with("The task:\nCreate /app/kv.proto with a `value` field."));
        assert!(!note.contains("Git:"), "not a repository: {note}");
        let git = |args: &[&str]| {
            assert!(std::process::Command::new("git")
                .arg("-C")
                .arg(dir.path())
                .args(args)
                .status()
                .unwrap()
                .success())
        };
        git(&["init", "-q"]);
        assert!(check_note("t", Some(dir.path())).contains("Git: nothing is uncommitted."));
        std::fs::write(dir.path().join("a.txt"), "a").unwrap();
        assert!(check_note("t", Some(dir.path()))
            .contains("Git: 1 changed or new file(s) are not committed."));
        // A very long task is pointed at, not repeated.
        let long = "x".repeat(TASK_CHARS + 1);
        assert!(check_note(&long, None).ends_with("read it again."));
    }
}

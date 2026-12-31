//! A second reading of the task against the changes, before a run nobody watches ends (change
//! `harness-uplift-1`).
//!
//! The benchmark attempts that came closest and still failed had run their tests, checked
//! every requirement in their own words and committed: 59 %, 86 % and 99 % of the hidden
//! tests. What they missed was a detail of the task's text that the model, deep in a long
//! context, no longer read as written. A developer asks a colleague to look at the diff; here
//! the same model reads only the task and the diff, with nothing of the work in its context,
//! and lists what the diff leaves out. The list joins the check as hints to verify, not as
//! orders.

use super::steps::TurnSteps;
use super::*;

/// Characters of the diff the reviewer reads; a longer one is cut at its end.
const DIFF_CHARS: usize = 80_000;
/// Characters of the task the reviewer reads.
const TASK_CHARS: usize = 20_000;
/// Characters of the reviewer's list kept.
const FINDINGS_CHARS: usize = 3_000;

/// What the reviewer is asked.
fn prompt(task: &str, diff: &str, new_files: &[String]) -> String {
    let mut text = String::from(
        "You are reviewing a change against the task it was made for. You see only the task \
         and the diff. List each thing the task asks for that the diff does not do, or does \
         differently from the task's wording: a name, signature, default, format, message, \
         file, option or edge case the task states. One line each, quoting the task's words, \
         ten lines at most, the most certain first. Do not suggest improvements the task does \
         not ask for, and do not comment on style. If you find nothing, reply with the single \
         word NONE.\n\n## Task\n",
    );
    text.push_str(&cut(task.trim(), TASK_CHARS));
    text.push_str("\n\n## Diff\n");
    text.push_str(&cut(diff, DIFF_CHARS));
    if !new_files.is_empty() {
        text.push_str("\n\n## New files not shown in the diff\n");
        text.push_str(&new_files.join("\n"));
    }
    text
}

/// `text`, or its first `max` characters with a note that it goes on.
fn cut(text: &str, max: usize) -> String {
    match text.char_indices().nth(max) {
        Some((at, _)) => format!("{}\n[… cut here; the rest is not shown]", &text[..at]),
        None => text.to_string(),
    }
}

/// The reviewer's reply as the lines added to the check; `None` when it found nothing.
fn findings(reply: &str) -> Option<String> {
    let reply = reply.trim();
    if reply.is_empty() || reply.eq_ignore_ascii_case("none") || reply.starts_with("NONE") {
        return None;
    }
    Some(format!(
        "\n\nA second reading of the task against your changes, by a reviewer who saw only the \
         task and the diff, lists these possible gaps. It may be wrong: hold each against the \
         task's text, fix the ones that are real, and leave the rest.\n{}",
        cut(reply, FINDINGS_CHARS)
    ))
}

/// Starting commit for the optional review and the empty-diff check.
pub(super) fn base(
    request: &TurnRequest,
    conversation: &Conversation,
    scope: &crate::tools::session_scope::SessionScope,
) -> Option<String> {
    if request.approval == ApprovalMode::Plan
        || request.approval.unattended()
        || request.system.is_some()
        || request.is_without(WITHOUT_DONE_CHECK)
        || !scope.roots.iter().any(|root| root.shell)
    {
        return None;
    }
    let workdir = conversation.workdir.as_deref()?;
    crate::chat::code::head(std::path::Path::new(workdir))
}

impl TurnSteps<'_> {
    /// Holds the reply just made, which called no tool, against the request where the turn made an
    /// app or left its plan open ([`TurnSteps::hold_against_request`]). Where that asks for no
    /// more work, reads it as an answer ([`TurnSteps::judge_reply`]) and checks what it says with
    /// a program ([`TurnSteps::prove_answer`]), and where that added the check, the changes against the task ([`TurnSteps::review`]).
    pub(super) async fn judge_and_review(&mut self, last: bool, replied: bool) {
        if !last {
            self.hold_against_request().await;
        }
        if self.go_on {
            return;
        }
        self.judge_reply(last, replied);
        if !self.go_on {
            self.prove_answer().await;
        }
        self.review().await;
    }

    /// Once the check was added to the conversation: has the model read the task against the
    /// changes made since the run began, and adds what it lists to the check. Nothing happens
    /// where the folder is not a git repository, nothing changed, or the call fails.
    pub(super) async fn review(&mut self) {
        let checking =
            self.conversation.messages.last().is_some_and(|message| {
                context::message_text(message).starts_with(store::APP_CHECK)
            });
        // Past three quarters of the run's time the findings could no longer be acted on.
        if !checking || self.late() || !self.request.review || self.request.unwatched.is_none() {
            return;
        }
        let Some(base) = self.base.as_deref() else {
            return;
        };
        let Some(workdir) = self.conversation.workdir.clone() else {
            return;
        };
        let dir = std::path::Path::new(&workdir);
        let Some(diff) = crate::chat::code::diff_since(dir, base).filter(|d| !d.trim().is_empty())
        else {
            return;
        };
        let new_files: Vec<String> = crate::chat::code::uncommitted(dir)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|line| line.strip_prefix("?? ").map(str::to_string))
            .collect();
        let task = store::last_prompt(&self.conversation)
            .and_then(|i| self.conversation.messages.get(i))
            .map(context::message_text)
            .unwrap_or_default();
        let call = rig_core::completion::CompletionRequest::new(Message::user(prompt(
            &task, &diff, &new_files,
        )));
        crate::chat::connect::record_egress(
            &self.config_dir,
            "review",
            self.id,
            Some(self.run),
            &self.request.model,
            &call,
            Vec::new(),
        );
        // Streamed: the reviewer thinks for a minute or more before its list, and a connection
        // silent that long is dropped on the way (seen: 49 reviews ended in a 504 after 90 s).
        let model = &self.model;
        let streamed = async {
            let mut stream = model.stream(call).ok()?;
            while stream.next().await.is_some() {}
            stream.finish().await.ok()
        };
        let reply = tokio::select! {
            _ = cancelled(&mut self.cancel) => return,
            reply = streamed => reply,
        };
        let found = match reply {
            Some(response) => findings(&response.text()),
            None => {
                warn!("chat turn: the review could not run");
                None
            }
        };
        let Some(found) = found else {
            return;
        };
        info!("chat turn: the review listed possible gaps");
        if let Some(check) = self.conversation.messages.pop() {
            let text = context::message_text(&check) + &found;
            self.conversation.messages.push(Message::user(text));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reviewer_sees_the_task_and_the_diff_and_none_adds_nothing() {
        let asked = prompt("Add `--dry-run`.", "+ flag", &["docs/new.md".into()]);
        assert!(asked.contains("## Task\nAdd `--dry-run`.\n\n## Diff\n+ flag"));
        assert!(asked.ends_with("## New files not shown in the diff\ndocs/new.md"));
        assert!(cut(&"x".repeat(10), 4).starts_with("xxxx\n[… cut here"));
        assert_eq!(findings(" NONE \n"), None);
        assert_eq!(findings("none"), None);
        assert_eq!(findings(""), None);
        let found = findings("- \"exit code 2\": the diff exits with 1").unwrap();
        assert!(found.contains("It may be wrong"));
        assert!(found.ends_with("the diff exits with 1"));
    }
}

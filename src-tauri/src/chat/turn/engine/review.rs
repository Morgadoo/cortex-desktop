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
/// How the check starts ([`super::finish`]): the review joins that message only.
const CHECK_START: &str = "[Automatic check";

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

/// The commit the review will compare with: where `request` is a run nobody watches that asked
/// for the review, in a git repository, and checks its work before it ends.
pub(super) fn base(request: &TurnRequest, conversation: &Conversation) -> Option<String> {
    request.unwatched?;
    if !request.review || request.is_without(WITHOUT_DONE_CHECK) {
        return None;
    }
    let workdir = conversation.workdir.as_deref()?;
    crate::chat::code::head(std::path::Path::new(workdir))
}

impl TurnSteps<'_> {
    /// Reads the reply just made, which called no tool ([`TurnSteps::judge_reply`]), and where
    /// that added the check, the changes against the task ([`TurnSteps::review`]).
    pub(super) async fn judge_and_review(&mut self, last: bool, replied: bool) {
        self.judge_reply(last, replied);
        self.review().await;
    }

    /// Once the check was added to the conversation: has the model read the task against the
    /// changes made since the run began, and adds what it lists to the check. Nothing happens
    /// where the folder is not a git repository, nothing changed, or the call fails.
    pub(super) async fn review(&mut self) {
        let checking = self
            .conversation
            .messages
            .last()
            .is_some_and(|message| context::message_text(message).starts_with(CHECK_START));
        // Past three quarters of the run's time the findings could no longer be acted on.
        if !checking || self.late() {
            return;
        }
        let Some(base) = self.base.take() else {
            return;
        };
        let Some(workdir) = self.conversation.workdir.clone() else {
            return;
        };
        let dir = std::path::Path::new(&workdir);
        let Some(diff) = crate::chat::code::diff_since(dir, &base).filter(|d| !d.trim().is_empty())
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
            let mut stream = model.stream(call).map_err(|e| e.to_string())?;
            while stream.next().await.is_some() {}
            stream.finish().await.map_err(|e| e.to_string())
        };
        let reply: Result<_, String> = tokio::select! {
            _ = cancelled(&mut self.cancel) => return,
            reply = streamed => reply,
        };
        let found = match reply {
            Ok(response) => findings(&response.text()),
            Err(e) => {
                warn!("chat turn: the review could not run ({e})");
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

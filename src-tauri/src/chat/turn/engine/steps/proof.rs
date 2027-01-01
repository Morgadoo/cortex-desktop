//! An answer questioned with evidence before it is handed over (change `one-prompt-loop`).
//!
//! A person who hands over work goes back over it: what was I asked, what will they rely on,
//! which of it did I only work out in my head? A model does not do so by itself, and telling it to
//! at the start of the chat changes nothing. Here the same model gets the request, what the turn
//! saw and the answer, in a short talk of its own with `run_code` as its only tool. It checks
//! what can be worked out with a program and names the words that are wrong, with the words that
//! show it. The app makes the corrections whose evidence it finds ([`changes`]) and leaves the
//! rest of the answer as it was.
//!
//! It is for answers with something to prove: figures, or code that runs. A plain question ends as
//! before. The person sees that it happens, and what it corrected.

use std::time::Duration;

use rig_core::completion::message::{AssistantContent, UserContent};
use tokio::time::Instant;

use super::aside::filled;
use super::*;
use crate::support::text::clip;

mod changes;
use changes::{Change, Seen};

const QUESTION: &str = include_str!("proof/question.txt");
const SYSTEM: &str = "You check an answer that is about to be handed over.";
/// What an answer has to prove before it is worth a check: figures, or lines of code.
const FIGURES: usize = 8;
const CODE_LINES: usize = 5;
/// The whole check, one reply of it, and one program.
const CHECK: Duration = Duration::from_secs(120);
const REPLY: Duration = Duration::from_secs(90);
const PROGRAM_SECS: u64 = 20;
/// Replies of the model: a program, one more where the first fails, and what it found, twice.
const REPLIES: usize = 5;
const REPLY_TOKENS: u64 = 16_000;
/// Characters shown of the request, of the answer, of the chat before it, of each result, of all
/// results together, and of what a program printed.
const ASKED: usize = 24_000;
const ANSWER: usize = 24_000;
const EARLIER: usize = 6_000;
const RESULT: usize = 10_000;
const RESULTS: usize = 40_000;
const PRINTED: usize = 10_000;
/// Corrections named in the chat, and how much of each side.
const NAMED: usize = 3;
const NAMED_CHARS: usize = 90;

impl TurnSteps<'_> {
    /// Before a chat's turn ends with an answer that has something to prove: has it checked, and
    /// makes the corrections that were shown.
    pub(in crate::chat::turn::engine) async fn prove_answer(&mut self) {
        let Some(talk) = self.to_prove() else {
            return;
        };
        self.host.emit(ChatEvent::ToolPending {
            conversation_id: self.id.into(),
            name: "answer_check".into(),
            lines: 0,
        });
        let Some((text, made)) = self.talk_it_over(&talk).await else {
            return;
        };
        info!(
            "chat turn: the answer was checked: {} corrected",
            made.len()
        );
        if made.is_empty() || !self.replace_answer(&talk.answer, &text) {
            return;
        }
        let short = |text: &str| {
            let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
            let cut = clip(&text, NAMED_CHARS);
            if cut.len() < text.len() {
                cut + "…"
            } else {
                cut
            }
        };
        let named = made.iter().take(NAMED);
        let mut named = Vec::from_iter(
            named.map(|change| format!("“{}” → “{}”", short(&change.find), short(&change.with))),
        );
        if made.len() > NAMED {
            named.push(format!("+{}", made.len() - NAMED));
        }
        // In English: the page knows the line by these words, and shows it in its own language.
        let said = format!(
            "Cortex checked this answer before the end and corrected: {}",
            named.join("; ")
        );
        limits::note(self.host, self.id, &mut self.conversation, said);
    }

    /// What is checked; `None` when the answer has nothing to prove, or nothing can prove it here.
    fn to_prove(&self) -> Option<Talk> {
        let messages = &self.conversation.messages;
        let last = messages.last()?;
        if !matches!(last, Message::Assistant(_)) {
            return None;
        }
        let answer = context::message_text(last);
        let (figures, lines) = changes::provable(&answer);
        let ordinary = self.conversation.workdir.is_none()
            && self.request.unwatched.is_none()
            // Elsewhere a program asks first, and nobody is asked about a check.
            && (self.request.approval == ApprovalMode::Auto
                || self.request.approval != ApprovalMode::Plan
                    && sandbox::always_allowed(&self.config_dir));
        // An app is opened and used instead.
        if !ordinary
            || (figures < FIGURES && lines < CODE_LINES)
            || self.pages.has_app()
            || answer.chars().count() > ANSWER
            || self.budget.spent(self.conversation.usage.charged())
            || self.host.chat_state().has_steering(self.id)
            || !sandbox::isolated(&bench(self.host), &self.config_dir)
        {
            return None;
        }
        let run_code = self.offered.iter().find(|t| t.name == sandbox::RUN_CODE)?;
        let at = store::last_prompt(&self.conversation)?;
        let asked = messages.get(at)?;
        // What a picture shows is in nothing that can be looked up.
        let pictured = matches!(asked, Message::User { content }
            if content.iter().any(|part| matches!(part, UserContent::Image(_))));
        if pictured {
            return None;
        }
        let earlier = messages.get(..at)?.iter().rev().take(4).rev();
        let earlier = Vec::from_iter(earlier.map(context::message_text)).join("\n\n");
        Some(Talk {
            asked: clip(context::message_text(asked).trim(), ASKED),
            earlier: clip(earlier.trim(), EARLIER),
            seen: results(messages.get(at..)?),
            answer,
            tool: run_code.definition()?,
        })
    }

    /// The check itself: the answer as it should read, and what was corrected in it. `None` when
    /// the model could not be asked, was stopped, ran out of time or made no sense.
    async fn talk_it_over(&mut self, talk: &Talk) -> Option<(String, Vec<Change>)> {
        let until = Instant::now() + CHECK;
        let mut said = vec![Message::user(self.hidden(&talk.question()))];
        let (mut printed, mut programs) = (String::new(), String::new());
        let mut asked_again = false;
        for turn in 1..=REPLIES {
            let (prompt, history) = said.split_last()?;
            let mut call = CompletionRequest::new(prompt.clone())
                .messages(history.iter().cloned())
                .preamble(SYSTEM)
                .max_tokens(REPLY_TOKENS);
            if turn < REPLIES {
                call = call.tools(vec![talk.tool.clone()]);
            }
            // Checking takes no more thought than this, however long the work took.
            if self.reasoning && self.request.speed != Speed::Fast {
                let effort = providers::effort_for(&self.model_ref, Effort::Medium);
                call.options.reasoning = effort.map(Into::into);
            }
            if self.budget.spent(self.conversation.usage.charged())
                || self.host.chat_state().has_steering(self.id)
            {
                return None;
            }
            let left = until.saturating_duration_since(Instant::now());
            let response = self.ask_aside(call, left.min(REPLY)).await?;
            let (message, calls) = reply_of(&response, self.filter, &self.redactions);
            // The service gets back what it wrote, with what the filter hid still hidden.
            said.push(response.message()?);
            if !calls.is_empty() {
                let results = self
                    .run_programs(calls, until, &mut printed, &mut programs)
                    .await?;
                said.push(Message::tool_results(results));
                continue;
            }
            let wanted = changes::read(&context::message_text(&message?))?;
            let read = [&talk.asked, &talk.earlier, &talk.seen].map(String::as_str);
            let seen = Seen::new(&read.join("\n"), &printed, &programs, &talk.answer);
            let (text, made, refused) = changes::made(&talk.answer, &wanted, &seen);
            // One that is left out can leave the answer in two minds: it is asked for once more.
            if refused.is_empty() || asked_again || turn + 1 >= REPLIES {
                return Some((text, made));
            }
            asked_again = true;
            let lines = refused
                .iter()
                .map(|(change, why)| format!("- {}: {why}", clip(&change.find, NAMED_CHARS)));
            let again = format!(
                "These changes cannot be made:\n{}\n\nReply with the whole list of changes again, \
                 those that can be made and these with what was wrong put right, or without them \
                 where nothing shows them.",
                Vec::from_iter(lines).join("\n")
            );
            said.push(Message::user(self.hidden(&again)));
        }
        None
    }

    /// Runs the programs of one reply, as the app's own calls: nobody is asked about them, and
    /// one that would need that does not run.
    async fn run_programs(
        &mut self,
        calls: Vec<ToolCall>,
        until: Instant,
        printed: &mut String,
        programs: &mut String,
    ) -> Option<Vec<rig_core::completion::message::ToolResult>> {
        let mut results = Vec::with_capacity(calls.len());
        for mut call in calls {
            let arguments = &mut call.function.arguments;
            if call.function.name.as_str() != sandbox::RUN_CODE {
                let text = "Only `run_code` can be called here.";
                results.push(call.result(vec![ToolResultContent::text(text)]));
                continue;
            }
            let code = arguments.get("code").and_then(Value::as_str);
            programs.push_str(code.unwrap_or_default());
            programs.push('\n');
            arguments.insert("timeout_seconds".into(), PROGRAM_SECS.into());
            let ran = self.run_batch(std::slice::from_ref(&call), true);
            let outcome = tokio::time::timeout_at(until, ran).await.ok()?.pop()??;
            let text = clip(report(&outcome.text)?, PRINTED);
            printed.push_str(&text);
            printed.push('\n');
            let mut result = call.result(vec![ToolResultContent::text(self.hidden(&text))]);
            result.is_error = outcome.is_error;
            results.push(result);
        }
        (!*self.cancel.borrow()).then_some(results)
    }

    /// `text` as it may leave: through the filter where that is on.
    fn hidden(&mut self, text: &str) -> String {
        match self.filter {
            true => self.redactions.redact(text),
            false => text.to_string(),
        }
    }

    /// Puts `text` in the place of the turn's `answer`, in the chat and on the page.
    fn replace_answer(&mut self, answer: &str, text: &str) -> bool {
        let Some(Message::Assistant(reply)) = self.conversation.messages.last_mut() else {
            return false;
        };
        let mut texts = reply.content.iter_mut().filter_map(|part| match part {
            AssistantContent::Text(part) => Some(&mut part.text),
            _ => None,
        });
        // An answer in several pieces is left as it is.
        let (Some(only), None) = (texts.next(), texts.next()) else {
            return false;
        };
        if only.as_str() != answer {
            return false;
        }
        *only = text.to_string();
        self.host.emit(ChatEvent::Withdrawn {
            conversation_id: self.id.into(),
            text: answer.encode_utf16().count() as u32,
            reasoning: 0,
        });
        self.host.emit(ChatEvent::Text {
            conversation_id: self.id.into(),
            text: text.to_string(),
        });
        true
    }
}

/// What one check is about.
struct Talk {
    asked: String,
    earlier: String,
    seen: String,
    answer: String,
    tool: rig_core::completion::ToolDefinition,
}

impl Talk {
    fn question(&self) -> String {
        let or_nothing = |text: &str| match text.is_empty() {
            true => "Nothing.".to_string(),
            false => text.to_string(),
        };
        filled(
            QUESTION,
            &[
                ("{earlier}", &or_nothing(&self.earlier)),
                ("{asked}", &self.asked),
                ("{seen}", &or_nothing(&self.seen)),
                ("{answer}", &self.answer),
            ],
        )
    }
}

/// What a program printed and how it ended. Anything else says that it was not run, and then
/// nothing can be shown. After the report of one that was stopped comes a line that says so.
fn report(text: &str) -> Option<String> {
    let end = text.rfind('}')? + 1;
    let plain = cortex_kernel::view::plain(text.get(..end)?)?;
    Some(plain + text.get(end..)?)
}

/// What the tools gave in `messages`, the newest results first to be kept, in their order.
fn results(messages: &[Message]) -> String {
    let parts = messages.iter().filter_map(|message| match message {
        Message::User { content } => Some(content),
        _ => None,
    });
    let results = parts.flatten().filter_map(|part| match part {
        UserContent::ToolResult(result) => Some(result),
        _ => None,
    });
    let texts = results.map(|result| {
        let texts = result.content.iter().filter_map(|part| match part {
            ToolResultContent::Text(text) => Some(text.text.as_str()),
            _ => None,
        });
        let text = Vec::from_iter(texts).join("\n");
        clip(cortex_kernel::view::plain(&text).unwrap_or(text), RESULT)
    });
    let mut kept = std::collections::VecDeque::new();
    let mut room = RESULTS;
    for text in Vec::from_iter(texts).into_iter().rev() {
        let size = text.chars().count();
        if size > room {
            break;
        }
        room -= size;
        kept.push_front(text);
    }
    Vec::from(kept).join("\n\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_report_of_a_program_that_was_stopped_is_read_and_a_refusal_is_not() {
        let ran = r#"{ "exit_code": null, "timed_out": true, "stdout": "a {1}", "stderr": "" }"#;
        let stopped = format!("{ran}\n\nThe run was stopped after 20 seconds.");
        let read = report(&stopped).unwrap();
        assert!(
            read.contains("a {1}") && read.contains("stopped after 20"),
            "{read}"
        );
        for refused in ["This code was not run: its sandbox is gone.", "", "}{"] {
            assert_eq!(report(refused), None);
        }
    }
}

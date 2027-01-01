//! An answer that is a tool call written as text (change `harness-final-answer-and-trials`).
//!
//! A request that offers no tools carries the earlier calls as text, and a model copies their form.
//! The window hides such text, so the person was left with nothing. The reply is taken back and the
//! model asked once more; when that fails too, the chat ends with what can be said without it.

use std::time::Duration;

use rig_core::completion::message::AssistantContent;

use super::super::retry::units;
use super::super::verification::{writes_a_call, written_call};
use super::*;

/// How long the model has to answer once more.
const AGAIN: Duration = Duration::from_secs(120);
const NOT_RUN: &str =
    "Your last reply was a tool call written as text: nothing ran, and the user cannot read it.";
const CALL_OR_ANSWER: &str =
    "Make the call with the tool itself, or give your final answer in plain words.";
const ANSWER: &str = "No tool runs any more in this turn. Write the final answer now, in plain words and in the \
    user's language: what is done, how to use it, and in one line what you know to be missing or to fail.";

impl TurnSteps<'_> {
    /// Takes back the reply just made when it is a written call. `true`: the turn goes on, and the
    /// model may make the call. On the `last` request, or when it wrote one again, another answer
    /// stands in its place. `sent` is the request it answered. A reply that was `cut` goes on from
    /// there, while the turn can.
    pub(super) async fn takes_back_call(
        &mut self,
        last: bool,
        cut: bool,
        sent: &CompletionRequest,
    ) -> bool {
        self.evidence.no_answer = false;
        if cut && !last {
            return false;
        }
        let tools: Vec<String> = self.offered.iter().map(|t| t.name.clone()).collect();
        if !writes_a_call(&self.conversation, &tools) {
            return false;
        }
        warn!("chat turn: the reply was a tool call written as text");
        let asked = std::mem::replace(&mut self.evidence.asked_again, true);
        self.withdraw_words();
        if !last && !asked {
            self.drop_reply();
            self.tell(format!("{NOT_RUN} {CALL_OR_ANSWER}"));
            self.go_on = true;
            return true;
        }
        let mut answer = None;
        if !asked {
            answer = self.answer_once_more(sent).await;
        }
        self.evidence.no_answer = answer.is_none();
        let text = answer.unwrap_or_else(|| self.without_answer());
        if let Some(Message::Assistant(reply)) = self.conversation.messages.last_mut() {
            reply.content.push(AssistantContent::text(&text));
        }
        let conversation_id = self.id.into();
        self.host.emit(ChatEvent::Text {
            conversation_id,
            text,
        });
        false
    }

    /// Takes the words of the last reply off the chat and the window, and leaves its thinking.
    fn withdraw_words(&mut self) {
        let mut text = 0;
        if let Some(Message::Assistant(reply)) = self.conversation.messages.last_mut() {
            reply.content.retain(|part| {
                let AssistantContent::Text(words) = part else {
                    return true;
                };
                text += units(&words.text);
                false
            });
        }
        self.host.emit(ChatEvent::Withdrawn {
            conversation_id: self.id.into(),
            text,
            reasoning: 0,
        });
    }

    /// The answer to the same request with a note after it; `None` when it is no better.
    async fn answer_once_more(&mut self, sent: &CompletionRequest) -> Option<String> {
        if self.budget.out_of_money(self.conversation.usage.charged()) {
            return None;
        }
        // As before every request: the settings may have changed since `sent`.
        if !crate::chat::connect::may_take_over(&self.config_dir, &self.model_ref) {
            return None;
        }
        let mut call = sent.clone();
        filter_from_now(
            &self.config_dir,
            &self.model_ref,
            &mut call,
            &mut self.redactions,
            &mut self.filter,
        );
        let note = cortex_kernel::finish::note(&format!("{NOT_RUN} {ANSWER}"));
        call.chat_history.push(Arc::new(Message::user(note)));
        let strict = self.host.chat_state().part::<super::super::roles::Strict>();
        let call = strict.ordered(call, &self.model_ref);
        let response = self.ask_aside(call, AGAIN).await?;
        let (message, _) = reply_of(&response, self.filter, &self.redactions);
        let text = context::message_text(&message?);
        (!text.trim().is_empty() && !written_call(&text)).then_some(text)
    }

    /// What the chat ends with instead: what this turn saved, that the summary is missing, and the
    /// last answer the model gave before the engine had it go on.
    fn without_answer(&self) -> String {
        let ui_text = crate::chat::ui_language::shown_text(&self.config_dir);
        let saved = self.pages.saved.join(", ");
        let mut text = match saved.is_empty() {
            true => ui_text("The final summary is missing, but what the steps above did is kept."),
            false => ui_text("The final summary is missing, but this is saved in the chat: {0}.")
                .replace("{0}", &saved),
        };
        let from = store::last_prompt(&self.conversation).unwrap_or_default();
        let draft = self
            .conversation
            .drafts
            .iter()
            .rev()
            .find(|(at, _)| *at > from);
        let before = draft.and_then(|(at, _)| self.conversation.messages.get(*at));
        if let Some(before) = before.map(context::message_text) {
            let told = ui_text("This is the last answer, written before the last changes:");
            text = format!("{text} {told}\n\n{before}");
        }
        text
    }
}

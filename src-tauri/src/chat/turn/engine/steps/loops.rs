//! Turn-level delivery of kernel nudges and resumable stops.
use super::*;
use cortex_kernel::stuck::{Signal, Verdict};

impl TurnSteps<'_> {
    /// What a reply with no tool call is; `cut` when the model's output limit ended it.
    pub(super) fn answer(&mut self, last: bool, cut: bool, replied: bool) -> Reply {
        if cut && self.go_on_after_cut(last, replied) {
            return Reply::Answered;
        }
        let chat = &mut self.conversation;
        // The turn got its answer, even an empty one.
        chat.unanswered = None;
        let announcement = chat.messages.last().is_some_and(|m| {
            matches!(m, Message::Assistant(_))
                && super::super::verification::announcement(&context::message_text(m))
        });
        let verdict = self.stuck.answer(announcement);
        if last || !announcement {
            return Reply::Answered;
        }
        // A single announcement in ordinary chat keeps its unverified finish.
        if chat.code_task_id.is_none()
            && chat.workdir.is_none()
            && !self.request.approval.unattended()
            && !self.host.chat_state().has_steering(self.id)
        {
            return Reply::Answered;
        }
        let prompt = match verdict {
            Verdict::Stop(signal) => {
                self.limit = Some(store::TurnLimit::Loop);
                stopped_stuck(&self.config_dir, chat, signal);
                return Reply::Answered;
            }
            Verdict::Nudge(text) => {
                trace_nudge(&self.config_dir, chat);
                text
            }
            Verdict::Fine => "Go on with the step you announced.".into(),
        };
        self.note = Some(prompt);
        Reply::Announced
    }
}

fn trace_nudge(dir: &std::path::Path, chat: &Conversation) {
    if !chat.temporary {
        crate::chat::traces::signal(
            dir,
            &chat.id,
            chat.messages.len().checked_sub(1),
            "loop_nudge",
        );
    }
}

pub(super) fn guard_call(
    guard: &mut cortex_kernel::stuck::StuckGuard,
    dir: &std::path::Path,
    chat: &Conversation,
    call: &ToolCall,
    outcome: &tools::Outcome,
    changed: Option<bool>,
    nudge: &mut Option<String>,
) -> Option<Signal> {
    let args = Value::Object(call.function.arguments.clone());
    match guard.record(
        call.function.name.as_str(),
        &args,
        &outcome.text,
        outcome.is_error,
        changed,
    ) {
        Verdict::Fine => None,
        Verdict::Nudge(text) => {
            trace_nudge(dir, chat);
            *nudge = Some(text);
            None
        }
        Verdict::Stop(signal) => Some(signal),
    }
}

pub(super) fn stopped_stuck(
    config_dir: &std::path::Path,
    conversation: &mut Conversation,
    signal: Signal,
) {
    let ui_text = crate::chat::ui::ui_language::shown_text(config_dir);
    #[rustfmt::skip]
    let text = match signal {
        Signal::Repeat => ui_text("I stopped: I repeated the same action 6 times in a row."),
        Signal::Cycle => ui_text("I stopped: I repeated the same sequence for 18 steps with the same results."),
        Signal::Idle => ui_text("I stopped: 80 steps without changing a file, starting a new command or reading anything new."),
        Signal::Announcement => ui_text("I stopped: I announced work 4 times in a row without using a tool."),
    };
    conversation.messages.push(Message::assistant(text));
    conversation
        .times
        .push((conversation.messages.len() - 1, Utc::now()));
}

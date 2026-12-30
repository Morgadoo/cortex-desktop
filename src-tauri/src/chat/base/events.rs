//! What a turn streams to the window: the [`ChatEvent`]s on `chat://event`, and how they are sent.
//!
//! In the bottom layer, so that anything that runs part of a turn (a coding agent, a recorder)
//! can report progress without depending on the engine.

use log::warn;
use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager};

use crate::chat::{ChatState, EVENT};

/// Where a sub-agent's run stands, as the page and the delegating model see it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub enum RunStatus {
    Running,
    Done,
    Failed,
}

/// Why the model is asked again, as far as the person waiting can tell the cases apart. The
/// provider's own error stays in the log.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub enum RetryReason {
    /// Nothing answered: no connection, a dropped one, or silence.
    Unreachable,
    /// The service answered that it has too much to do: a rate limit, or overload.
    Busy,
    /// The service answered with a failure of its own.
    Failing,
    /// Whatever failed, the model is on this computer: there is no service to speak of.
    OnThisComputer,
}

impl RetryReason {
    /// The retry in words, where there is no room for the page's own notice: a sub-agent's row,
    /// the terminal. The first sentences are the page's (`chat/retry-notice.ts`). Once the
    /// quick attempts are over, `since` is when the service went away and `until` when the next
    /// try comes, in epoch milliseconds.
    pub(crate) fn words(
        self,
        ui_text: &dyn Fn(&str) -> String,
        attempt: u32,
        attempts: u32,
        since: Option<i64>,
        until: i64,
    ) -> String {
        let why = match self {
            Self::Unreachable => ui_text("The model’s service isn’t answering."),
            Self::Busy => ui_text("The model’s service is busy."),
            Self::Failing => ui_text("The model’s service had a problem."),
            Self::OnThisComputer => ui_text(cortex_kernel::provider_error::HERE_QUIET),
        };
        if let Some(since) = since {
            let at = |ms: i64| {
                chrono::DateTime::from_timestamp_millis(ms)
                    .unwrap_or_default()
                    .with_timezone(&chrono::Local)
                    .format("%H:%M")
                    .to_string()
            };
            let next = ui_text("No answer since {0}. Next try at {1}.")
                .replace("{0}", &at(since))
                .replace("{1}", &at(until));
            return format!("{why} {next}");
        }
        let again = ui_text("Trying again ({0} of {1})…")
            .replace("{0}", &attempt.to_string())
            .replace("{1}", &attempts.to_string());
        format!("{why} {again}")
    }
}

/// What the page sees of a turn, on [`crate::chat::EVENT`].
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum ChatEvent {
    #[serde(rename_all = "camelCase")]
    Started { conversation_id: String },
    /// The request is durable. A later error can resume this conversation. What the turn adds to
    /// the saved chat begins at message `from`: the window draws that from these events.
    #[serde(rename_all = "camelCase")]
    Submitted {
        conversation_id: String,
        from: usize,
    },
    /// The user's guidance, sent while the turn ran, has joined the conversation.
    #[serde(rename_all = "camelCase")]
    Steered {
        conversation_id: String,
        text: String,
    },
    #[serde(rename_all = "camelCase")]
    Text {
        conversation_id: String,
        text: String,
    },
    #[serde(rename_all = "camelCase")]
    Reasoning {
        conversation_id: String,
        text: String,
    },
    /// The model is writing a call to `name`; its arguments are still arriving. Sent again as the
    /// text in them grows: `lines` is how many it has so far, one when that is not known.
    #[serde(rename_all = "camelCase")]
    ToolPending {
        conversation_id: String,
        name: String,
        lines: u32,
    },
    #[serde(rename_all = "camelCase")]
    ToolStart {
        conversation_id: String,
        call_id: String,
        name: String,
        #[cfg_attr(feature = "typescript", ts(type = "Record<string, unknown>"))]
        arguments: Value,
    },
    #[serde(rename_all = "camelCase")]
    ToolEnd {
        conversation_id: String,
        call_id: String,
        output: String,
        is_error: bool,
        #[serde(skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "typescript", ts(optional))]
        widget: Option<crate::chat::store::WidgetRecord>,
    },
    /// The model asked the user something; answer with `chat_answer`.
    #[serde(rename_all = "camelCase")]
    Question {
        conversation_id: String,
        call_id: String,
        question: String,
        options: Vec<String>,
    },
    #[serde(rename_all = "camelCase")]
    Title {
        conversation_id: String,
        title: String,
    },
    /// The project's notebook changed in the background (R4.3), after the card of the chat
    /// `conversation_id` did: an open Notebook tab and the chat's "Using:" line read it again.
    #[serde(rename_all = "camelCase")]
    Notebook {
        conversation_id: String,
        project_id: String,
    },
    /// The project's decision log changed (R4.4): a proposal arrived, or the person decided,
    /// replaced or withdrew one. An open Decisions tab and the chats' "Using:" line read it again.
    #[serde(rename_all = "camelCase")]
    Decisions {
        conversation_id: String,
        project_id: String,
    },
    /// A task list changed (R4.9): a task was added, ticked, proposed, reviewed or reminded of,
    /// or the next step or the project's state changed. `project_id` is empty for the person's
    /// own list. An open Tasks tab, the Projects page and the chat's task cards read it again.
    #[serde(rename_all = "camelCase")]
    Tasks {
        conversation_id: String,
        project_id: String,
    },
    /// A sub-agent of a `delegate` call started, moved on, or finished.
    #[serde(rename_all = "camelCase")]
    Subagent {
        conversation_id: String,
        call_id: String,
        index: usize,
        title: String,
        status: RunStatus,
        activity: String,
    },
    /// Tokens and cost so far, and how full the model's window is.
    #[serde(rename_all = "camelCase")]
    Usage {
        conversation_id: String,
        usage: cortex_kernel::context::UsageTotals,
        #[cfg_attr(feature = "typescript", ts(type = "number"))]
        context_window: u64,
    },
    /// A restore point of the chat's folder takes long to save, or is over.
    #[serde(rename_all = "camelCase")]
    SavingPoint {
        conversation_id: String,
        saving: bool,
    },
    /// Earlier turns are being summarized to make room.
    #[serde(rename_all = "camelCase")]
    Compacting { conversation_id: String },
    #[serde(rename_all = "camelCase")]
    Compacted {
        conversation_id: String,
        upto: usize,
    },
    /// The model call failed before the reply began and is made again at `until`. It stands
    /// until [`ChatEvent::RetryEnded`], or the end of the turn.
    #[serde(rename_all = "camelCase")]
    Retrying {
        conversation_id: String,
        reason: RetryReason,
        // The attempt that comes next (2 is the first retry), of `attempts` in all; 0 in the
        // long wait, which has no number of attempts.
        attempt: u32,
        attempts: u32,
        // Epoch milliseconds, so a window that opens during the wait does not start it over.
        #[cfg_attr(feature = "typescript", ts(type = "number"))]
        until: i64,
        // Since when the service has been away, in epoch milliseconds, in the long wait of a turn
        // with work done (change `long-outage`).
        #[serde(skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "typescript", ts(optional, type = "number"))]
        since: Option<i64>,
    },
    /// A call broke off after it had streamed: its last `text` and `reasoning` UTF-16 units are
    /// taken back, since the next call starts the reply over.
    #[serde(rename_all = "camelCase")]
    Withdrawn {
        conversation_id: String,
        text: u32,
        reasoning: u32,
    },
    /// The service answers again, or the backup model takes over.
    #[serde(rename_all = "camelCase")]
    RetryEnded { conversation_id: String },
    #[serde(rename_all = "camelCase")]
    Done {
        conversation_id: String,
        cancelled: bool,
    },
    /// Something the user should know, such as a switch to the backup model.
    #[serde(rename_all = "camelCase")]
    Notice {
        conversation_id: String,
        text: String,
    },
    #[serde(rename_all = "camelCase")]
    Error {
        conversation_id: String,
        message: String,
        // The models the turn called and gave up on; empty when it failed before calling one.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        failed: Vec<String>,
    },
}

/// Sends `event` to the window, and keeps it for a window that opens while the turn runs.
pub(in crate::chat) fn emit(app: &AppHandle, event: ChatEvent) {
    if let (Some(state), Ok(value)) = (app.try_state::<ChatState>(), serde_json::to_value(&event)) {
        state.record(&value);
    }
    if let Err(e) = app.emit(EVENT, event) {
        warn!("could not emit chat event: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::RunStatus;

    #[test]
    fn run_statuses_keep_their_wire_names() {
        for (status, name) in [
            (RunStatus::Running, "running"),
            (RunStatus::Done, "done"),
            (RunStatus::Failed, "failed"),
        ] {
            assert_eq!(serde_json::to_value(status).unwrap(), name);
        }
    }
}

//! Folding the earlier steps of one long turn into a note, at a moment the model chooses
//! (change `harness-uplift-1`).
//!
//! A conversation is summarized between the user's messages (see [`super::compaction`]); a
//! task run in one turn has a single message, so nothing was ever summarized and every step
//! sent all the steps before it again: a run of 300 steps reached 900,000 tokens a request.
//! Now, past a share of the window, the model is told once that it can fold: it calls
//! `fold_context` when the step it is on is done, with what it wants kept, and the steps
//! before the newest few become a note written for the work (what is done, the files, what
//! was found out, what is left). If it does not, the app folds a little later by itself. The
//! task's own text always stays, whole.

use super::*;
use futures::future::BoxFuture;

pub(in crate::chat::turn::engine) const FOLD_CONTEXT: &str = "fold_context";

/// The share of the room at which the model is told it can fold, unless the turn says another.
/// Measured on DeepSWE with a weak model: at 60 % the runs cost least and solved fewer tasks
/// (18 of 32 against 21 of 32 with no fold); at 75 % they solved as many (11 of 16) for two
/// thirds of the cost.
const OFFER_AT: f64 = 0.75;
/// How much later the app folds by itself.
const FORCE_AFTER: f64 = 0.2;
/// The app folds by itself at this share at the latest.
const FORCE_MAX: f64 = 0.95;
/// Below this share a fold frees too little to be worth its summary.
const LEAST: f64 = 0.3;
/// The share of the room the newest steps keep, whole.
const KEEP: f64 = 0.15;
/// Folds that may fail in one turn before no more are tried.
const MAX_FAILURES: u8 = 3;
/// The room a fold reckons with, however large the window: every step sends it again.
const ROOM_MAX: u64 = 200_000;

pub(in crate::chat::turn::engine) fn fold_context_tool() -> ChatTool {
    ChatTool {
        name: FOLD_CONTEXT.into(),
        description: "Fold the steps so far into a note, to make room in your context during a \
            long task. Call it when the app says the context is filling, at a moment between two \
            parts of the work: after a test run, or before you start the next part. The steps \
            before your last few are replaced by a summary of the work; the task's text, the \
            files on disk and your last steps stay as they are. Put in `notes` what you must not \
            lose: what is done, what is left, what you found out."
            .into(),
        parameters: serde_json::json!({
            "type": "object",
            "properties": { "notes": { "type": "string", "description": "What to keep, in your own words" } }
        }),
        connector_id: None,
        tool_name: FOLD_CONTEXT.into(),
        read_only: true,
    }
}

/// The room a fold measures against.
fn room(window: u64) -> f64 {
    window.clamp(1, ROOM_MAX) as f64
}

/// The share at which this turn offers the fold, and the one at which the app folds itself.
fn marks(request: &TurnRequest) -> (f64, f64) {
    let offer = request
        .fold_at
        .map_or(OFFER_AT, |p| f64::from(p.clamp(20, 90)) / 100.0);
    (offer, (offer + FORCE_AFTER).min(FORCE_MAX))
}

/// What the model asked to keep, when its last step called `fold_context`.
fn asked(messages: &[Message]) -> Option<String> {
    let Message::Assistant(last) = messages
        .iter()
        .rev()
        .find(|m| matches!(m, Message::Assistant(_)))?
    else {
        return None;
    };
    last.content.iter().find_map(|c| match c {
        rig_core::completion::message::AssistantContent::ToolCall(call)
            if call.function.name == FOLD_CONTEXT =>
        {
            Some(
                call.function
                    .arguments
                    .get("notes")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
            )
        }
        _ => None,
    })
}

/// Whether the steps of the running turn are folded now, and then where and with which notes
/// of the model: when it asked and there is enough to fold, or when it did not and the
/// context passed the mark at which the app folds by itself.
pub(super) fn due(
    conversation: &Conversation,
    measured: u64,
    window: u64,
    request: &TurnRequest,
    failures: u8,
) -> Option<(usize, String)> {
    if request.is_without(WITHOUT_FOLD) || failures >= MAX_FAILURES {
        return None;
    }
    let full = measured as f64 / room(window);
    let notes = asked(&conversation.messages);
    let go = match notes {
        Some(_) => full > LEAST,
        None => full > marks(request).1,
    };
    if !go {
        return None;
    }
    let covered = conversation.summary.as_ref().map_or(0, |s| s.upto);
    let keep = (room(window) * KEEP) as u64;
    let point = context::fold_point(&conversation.messages, covered, keep)?;
    info!(
        "chat turn: folding up to message {point} at {:.0}% ({})",
        full * 100.0,
        if notes.is_some() {
            "the model chose the moment"
        } else {
            "by the app"
        }
    );
    Some((point, notes.unwrap_or_default()))
}

/// The tokens past which the app folds a turn of the window by itself, if there is what to fold.
pub(super) fn by_itself_past(messages: &[Message], covered: usize, window: u64) -> Option<u64> {
    let mark = room(window) * marks(&TurnRequest::default()).1;
    context::fold_point(messages, covered, (room(window) * KEEP) as u64).map(|_| mark as u64)
}

/// `fold_context`: the fold itself is made before the next step (see [`due`]); this says so.
#[allow(unused_variables)]
pub(super) fn on_fold_context<'a>(
    r: &'a Runner<'a>,
    call: &'a ToolCall,
    arguments: Value,
) -> BoxFuture<'a, tools::Outcome> {
    Box::pin(async move {
        let window = r.window;
        let used =
            store::load_conversation(r.config_dir, r.id).map_or(0, |c| c.usage.context_tokens);
        let full = used as f64 / room(window);
        if r.request.is_without(WITHOUT_FOLD) || full <= LEAST {
            return tools::Outcome::ok(format!(
                "The context is {:.0}% full: there is too little to fold yet. Go on with the work.",
                full * 100.0
            ));
        }
        tools::Outcome::ok(
            "The steps before your last few are folded into a note before your next step; your \
             notes are kept beside it. Go on with the work.",
        )
    })
}

/// Where a turn stands with its summaries.
#[derive(Debug, Default)]
pub(in crate::chat::turn::engine) struct Summaries {
    /// The summary between messages failed: it is not tried again in this turn.
    pub failed: bool,
    /// What the summary covered when the model was last told it can fold.
    pub fold_offered: Option<usize>,
    /// Folds that failed in this turn; after a few no more are tried.
    pub fold_failures: u8,
}

impl super::steps::TurnSteps<'_> {
    /// What the next request is told after a step: the run's time, and that it can fold.
    pub(super) fn remind(&mut self) {
        self.remind_of_time();
        self.offer_fold();
    }

    /// After a step: once the context passed the turn's mark, the next request tells the
    /// model that it can fold when the step it is on is done. Said once for each fold.
    pub(super) fn offer_fold(&mut self) {
        if self.request.is_without(WITHOUT_FOLD) {
            return;
        }
        let covered = self.conversation.summary.as_ref().map_or(0, |s| s.upto);
        if self.summaries.fold_offered == Some(covered) {
            return;
        }
        let (offer, force) = marks(self.request);
        let full = self.conversation.usage.context_tokens as f64 / room(self.window);
        if full <= offer || full > force {
            return;
        }
        self.summaries.fold_offered = Some(covered);
        info!("chat turn: offered the fold at {:.0}%", full * 100.0);
        let note = format!(
            "Your context is {:.0}% full. When the step \
             you are on is done (after a test run, or before you start the next part), call \
             `fold_context` and put in `notes` what you must not lose: what is done, what is \
             left, what you found out. The steps before your last few then become a summary; \
             the task's text and the files stay as they are. At {:.0}% the app folds by itself, \
             wherever you are.",
            full * 100.0,
            force * 100.0
        );
        self.tell(note);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rig_core::completion::message::{AssistantContent, AssistantMessage, CallId, ToolName};

    /// A conversation of one turn with `steps` steps of `chars` characters each.
    fn long_turn(steps: usize, chars: usize) -> Conversation {
        let mut c = Conversation::new("chat-1".into(), None, Some("mock/main".into()));
        c.messages.push(Message::user("Build the parser."));
        for i in 0..steps {
            c.messages
                .push(step(&format!("c{i}"), "fs_read", serde_json::json!({})));
            c.messages.push(Message::tool_result(
                CallId::from_wire(format!("c{i}")),
                ToolName::new("fs_read").unwrap(),
                "x".repeat(chars),
            ));
        }
        c
    }

    fn step(id: &str, tool: &str, arguments: Value) -> Message {
        Message::Assistant(AssistantMessage::new(vec![AssistantContent::tool_call(
            id,
            ToolName::new(tool).unwrap(),
            arguments,
        )]))
    }

    fn asked_for(percent: Option<u8>) -> TurnRequest {
        TurnRequest {
            fold_at: percent,
            ..TurnRequest::default()
        }
    }

    #[test]
    fn the_app_folds_by_itself_only_well_past_the_offer() {
        let c = long_turn(60, 8_000);
        let request = asked_for(None);
        // A 128k window: offered at 75%, folded by the app past 95%.
        assert_eq!(
            due(&c, 110_000, 128_000, &request, 0),
            None,
            "86%: the model's to choose"
        );
        let (point, notes) = due(&c, 125_000, 128_000, &request, 0).expect("98%: the app folds");
        assert!(point > 4 && notes.is_empty());
        // The turn's own mark moves both.
        assert!(due(&c, 90_000, 128_000, &asked_for(Some(45)), 0).is_some());
        // A run that leaves the fold out never folds.
        let mut without = asked_for(None);
        without.without = vec![WITHOUT_FOLD.to_string()];
        assert_eq!(due(&c, 127_000, 128_000, &without, 0), None);
        // Nor does a turn whose folds keep failing.
        assert_eq!(due(&c, 127_000, 128_000, &request, MAX_FAILURES), None);
    }

    #[test]
    fn the_model_chooses_the_moment_and_its_notes_are_kept() {
        let mut c = long_turn(60, 8_000);
        let notes = serde_json::json!({ "notes": "parser done; the writer is left" });
        c.messages.push(step("f1", FOLD_CONTEXT, notes));
        let request = asked_for(None);
        let (point, notes) = due(&c, 60_000, 128_000, &request, 0).expect("47%: it asked");
        assert!(matches!(c.messages[point], Message::Assistant(_)));
        assert_eq!(notes, "parser done; the writer is left");
        // Asked with next to nothing in the context: nothing is folded.
        assert_eq!(due(&c, 20_000, 128_000, &request, 0), None);
        // The window's size does not make the room endless.
        assert!(
            due(&c, 70_000, 2_000_000, &request, 0).is_some(),
            "35% of 200k"
        );
    }
}

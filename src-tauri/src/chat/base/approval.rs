//! Asking the user to approve a tool call: the card on the page, the wait for an answer, and
//! the audit entry. In the bottom layer, so anything that runs a call asks the same way; turns,
//! the engine's and an external agent's alike, ask through their host (`turn/host.rs`).

use std::time::Duration;

use cortex_kernel::approval::RiskLevel;
use cortex_kernel::tool::ChatTool;
use cortex_tools::exposure::ApprovalReason;
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter};

use crate::tools::approvals;
use crate::tools::registry::ApprovalDecision;

/// How long a call waits for the user to approve it.
const APPROVAL_WAIT: Duration = Duration::from_secs(15 * 60);

/// Why a card asks, for the page to say: Auto's or the code gate's note, what asks in every mode,
/// the Decisor's raised level, and what the untrusted-content gate would ask about the call,
/// since the user's yes on this card answers that gate too.
#[derive(Debug, Clone, Default)]
pub(crate) struct Why {
    pub note: Option<String>,
    /// Why it asks in every mode beyond the kernel's `risk`: the app's own data, or sending and
    /// paying when the user asked for that.
    pub always: Option<&'static str>,
    pub decisor: Option<RiskLevel>,
    pub untrusted: Option<ApprovalReason>,
    /// The agent the chat runs as, by name, for the activity log.
    pub agent: Option<String>,
}

impl Why {
    pub(crate) fn note(note: Option<&str>) -> Self {
        Why {
            note: note.map(str::to_string),
            ..Why::default()
        }
    }

    /// One English line, for hosts with no card (the terminal, tests).
    pub(crate) fn summary(&self) -> Option<String> {
        let mut parts: Vec<String> = Vec::new();
        if let Some(why) = self.always {
            parts.push(why.into());
        }
        if let Some(level) = self.decisor {
            parts.push(level.sentence().into());
        }
        parts.extend(self.note.clone());
        if let Some(untrusted) = &self.untrusted {
            parts.push(format!(
                "this conversation has read content from {}",
                untrusted.sources.join(", ")
            ));
        }
        (!parts.is_empty()).then(|| parts.join("; "))
    }

    /// The card's main reason: what is hard to undo first, then the Decisor's, then the note.
    fn reason(&self, tool: &ChatTool, input: &Value) -> Option<Value> {
        let risky = cortex_kernel::approval::risk(tool, input).or(self.always);
        if let Some(why) = risky {
            return Some(json!({ "kind": "risky", "sources": [], "detail": why }));
        }
        if let Some(level) = self.decisor {
            return Some(json!({
                "kind": "decisor",
                "sources": [],
                "level": level.name(),
                "detail": level.sentence(),
            }));
        }
        self.note
            .as_ref()
            .map(|why| json!({ "kind": "auto", "sources": [], "detail": why }))
    }
}

/// Asks the page to approve a call, with the payload the registry's own gate uses, so one
/// approval card serves both, and `why` it asks, shown on the card. `conversation` is the
/// conversation whose turn asks: the card is drawn in that chat only, and only its view may
/// answer (`PendingApprovals::respond`).
pub(crate) async fn request_approval_why(
    app: &AppHandle,
    tool: &ChatTool,
    input: &Value,
    why: &Why,
    conversation: Option<&str>,
) -> ApprovalDecision {
    let reason = why.reason(tool, input);
    let untrusted = why
        .untrusted
        .as_ref()
        .map(|r| json!({ "kind": r.kind, "sources": r.sources }));
    let approvals = tauri::Manager::state::<approvals::PendingApprovals>(app);
    let (request_id, rx) = approvals.register(conversation);
    let _ = app.emit(
        "tool:approval_request",
        json!({
            "request_id": request_id,
            "conversation_id": conversation,
            "connector_id": tool.connector_id,
            "tool_name": tool.tool_name,
            "input": input,
            "reason": reason,
            "untrusted": untrusted,
        }),
    );
    let config_dir = crate::settings::get_config_dir(app).ok();
    // The linked messenger hears of it too, when the person asked for that (R6.21).
    let remote = remote(app);
    remote.offer(conversation, || {
        super::remote_approval::Card::of(
            config_dir.as_deref(),
            &request_id,
            tool,
            input,
            why,
            conversation,
        )
    });
    let asked = std::time::Instant::now();
    let (decision, timed_out) = match tokio::time::timeout(APPROVAL_WAIT, rx).await {
        Ok(Ok(decision)) => (decision, false),
        // No answer in time (or the card went away): the call does not run, and nobody refused.
        _ => {
            approvals.cancel(&request_id);
            let _ = app.emit(
                "tool:approval_resolved",
                json!({ "request_id": request_id, "approved": false }),
            );
            (ApprovalDecision::Deny, true)
        }
    };
    let who = settled(app, &remote, &request_id, decision, timed_out);
    if let Some(dir) = config_dir {
        crate::chat::audit::record(
            &dir,
            decided(
                tool,
                input,
                why,
                conversation,
                decision,
                who,
                asked.elapsed(),
            ),
        );
    }
    decision
}

/// The app's [`Remote`](super::remote_approval::Remote), where cards are offered to the linked
/// messenger.
pub(crate) fn remote(app: &AppHandle) -> std::sync::Arc<super::remote_approval::Remote> {
    tauri::Manager::state::<crate::chat::ChatState>(app).part::<super::remote_approval::Remote>()
}

/// Settles request `request_id` with the messenger and says who decided. A decision from the
/// messenger closes the app's card, which nobody pressed.
pub(crate) fn settled(
    app: &AppHandle,
    remote: &super::remote_approval::Remote,
    request_id: &str,
    decision: ApprovalDecision,
    timed_out: bool,
) -> Who {
    match remote.settle(request_id, decision, timed_out) {
        Some(messenger) => {
            let _ = app.emit(
                "tool:approval_resolved",
                json!({ "request_id": request_id, "approved": decision != ApprovalDecision::Deny }),
            );
            Who::Messenger(messenger)
        }
        None if timed_out => Who::Clock,
        None => Who::Person,
    }
}

/// Who settled a card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Who {
    /// The person, on the app's card.
    Person,
    /// Nobody answered in time.
    Clock,
    /// The person, from the linked messenger.
    Messenger(super::remote_approval::Messenger),
}

/// The activity log's entry for a card's answer: who decided (the person, on the card or from
/// the messenger, or the clock), what, for which agent, and how long it waited. The arguments are masked with the call's vault
/// secrets here; the log masks anything shaped like a key.
pub(crate) fn decided(
    tool: &ChatTool,
    input: &Value,
    why: &Why,
    conversation: Option<&str>,
    decision: ApprovalDecision,
    who: Who,
    waited: Duration,
) -> crate::chat::audit::Entry {
    use crate::chat::audit::{Channel, Decider, Entry, Kind, Outcome};
    let timed_out = who == Who::Clock;
    let (channel, by) = match who {
        Who::Person => (Some(Channel::App), None),
        Who::Clock => (None, None),
        Who::Messenger(m) => (Some(m.channel), Some(m.chat)),
    };
    let outcome = match decision {
        _ if timed_out => Outcome::TimedOut,
        ApprovalDecision::Deny => Outcome::Denied,
        ApprovalDecision::Once => Outcome::Approved,
        ApprovalDecision::Always => Outcome::ApprovedAlways,
    };
    Entry {
        agent: why.agent.clone(),
        arguments: crate::chat::vault::mask(&input.to_string(), &crate::chat::vault::current()),
        detail: why.summary().unwrap_or_default(),
        decider: Some(if timed_out {
            Decider::Timeout
        } else {
            Decider::User
        }),
        channel,
        by,
        millis: waited.as_millis() as u64,
        ..Entry::new(
            Kind::Approval,
            outcome,
            conversation.unwrap_or_default(),
            &tool.name,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::audit::{Channel, Decider, Kind, Outcome};

    fn tool() -> ChatTool {
        ChatTool {
            name: "mail__send".into(),
            description: String::new(),
            parameters: Value::Null,
            connector_id: Some("mail".into()),
            tool_name: "send".into(),
            read_only: false,
        }
    }

    #[test]
    fn a_timeout_is_recorded_as_timed_out_never_as_denied() {
        let why = Why {
            agent: Some("Researcher".into()),
            ..Why::default()
        };
        let input = json!({ "to": "a@b.c" });
        let e = decided(
            &tool(),
            &input,
            &why,
            Some("c1"),
            ApprovalDecision::Deny,
            Who::Clock,
            APPROVAL_WAIT,
        );
        assert_eq!(e.kind, Kind::Approval);
        assert_eq!(e.outcome, Outcome::TimedOut);
        assert_eq!(e.decider, Some(Decider::Timeout));
        assert_eq!(e.agent.as_deref(), Some("Researcher"));
        assert_eq!(e.conversation, "c1");

        let e = decided(
            &tool(),
            &input,
            &why,
            Some("c1"),
            ApprovalDecision::Deny,
            Who::Person,
            Duration::from_secs(3),
        );
        assert_eq!(
            (e.outcome, e.decider),
            (Outcome::Denied, Some(Decider::User))
        );
        let e = decided(
            &tool(),
            &input,
            &why,
            None,
            ApprovalDecision::Always,
            Who::Person,
            Duration::ZERO,
        );
        assert_eq!(e.outcome, Outcome::ApprovedAlways);
        assert_eq!((e.channel, e.by), (Some(Channel::App), None));
    }

    #[test]
    fn a_decision_from_the_messenger_records_its_channel_and_chat() {
        let messenger = crate::chat::remote_approval::Messenger {
            channel: Channel::Telegram,
            chat: "4242".into(),
        };
        let e = decided(
            &tool(),
            &json!({}),
            &Why::default(),
            Some("c1"),
            ApprovalDecision::Once,
            Who::Messenger(messenger),
            Duration::from_secs(40),
        );
        assert_eq!(e.outcome, Outcome::Approved);
        assert_eq!(e.decider, Some(Decider::User));
        assert_eq!(e.channel, Some(Channel::Telegram));
        assert_eq!(e.by.as_deref(), Some("4242"));
        // As stored and exported.
        let stored = serde_json::to_value(&e).unwrap();
        assert_eq!(stored["channel"], "telegram");
        let csv = crate::chat::audit::to_csv(&[e]);
        assert!(
            csv.lines().nth(1).unwrap().ends_with(",telegram,4242"),
            "{csv}"
        );
        // The timeout has no channel.
        let e = decided(
            &tool(),
            &json!({}),
            &Why::default(),
            None,
            ApprovalDecision::Deny,
            Who::Clock,
            APPROVAL_WAIT,
        );
        assert_eq!(e.channel, None);
    }
}

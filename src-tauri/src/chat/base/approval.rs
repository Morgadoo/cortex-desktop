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
    let decision = match tokio::time::timeout(APPROVAL_WAIT, rx).await {
        Ok(Ok(decision)) => decision,
        _ => {
            approvals.cancel(&request_id);
            let _ = app.emit(
                "tool:approval_resolved",
                json!({ "request_id": request_id, "approved": false }),
            );
            ApprovalDecision::Deny
        }
    };
    if let Ok(dir) = crate::settings::get_config_dir(app) {
        crate::chat::audit::record(
            &dir,
            crate::chat::audit::Entry {
                at: chrono::Utc::now(),
                kind: "approval".into(),
                conversation: conversation.unwrap_or_default().to_string(),
                agent: None,
                tool: tool.name.clone(),
                arguments: crate::chat::audit::short(&input.to_string()),
                outcome: match decision {
                    ApprovalDecision::Deny => "denied",
                    ApprovalDecision::Once => "approved",
                    ApprovalDecision::Always => "approved always",
                }
                .into(),
                detail: why.summary().unwrap_or_default(),
                millis: 0,
            },
        );
    }
    decision
}

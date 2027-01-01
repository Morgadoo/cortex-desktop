use super::connectors::bash;
use super::exposure::ApprovalReason;
use super::registry::{ApprovalDecision, ApprovalGate};
use crate::reporting::approval_failure;
use async_trait::async_trait;
use log::info;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::oneshot;

/// Approval requests waiting for the user's answer, by request id. Held in Tauri's managed state;
/// switching accounts denies everything pending.
#[derive(Default)]
pub struct PendingApprovals {
    waiting: Mutex<HashMap<String, Waiter>>,
    sequence: AtomicU64,
}

/// A request waiting: where its answer goes, and the conversation whose turn asked (none for a
/// call outside any conversation). Only that conversation's view may answer it.
struct Waiter {
    tx: oneshot::Sender<ApprovalDecision>,
    conversation: Option<String>,
}

/// What became of an answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// The waiting call has it.
    Delivered,
    /// Nothing waits for that id any more (answered, timed out, or never asked).
    Unknown,
    /// The answer came from another conversation's view: refused, and the request still waits.
    WrongConversation,
}

impl PendingApprovals {
    fn waiting(&self) -> std::sync::MutexGuard<'_, HashMap<String, Waiter>> {
        self.waiting
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// A new request's id, and where its answer arrives. `conversation` is the conversation whose
    /// turn asks, if any; a worker's request is for the chat it works for, which has the view.
    pub fn register(
        &self,
        conversation: Option<&str>,
    ) -> (String, oneshot::Receiver<ApprovalDecision>) {
        let id = format!(
            "approval-{}",
            self.sequence.fetch_add(1, Ordering::SeqCst) + 1
        );
        let (tx, rx) = oneshot::channel();
        self.waiting().insert(
            id.clone(),
            Waiter {
                tx,
                conversation: conversation.map(|id| crate::chat::store::owner_chat(id).into()),
            },
        );
        (id, rx)
    }

    /// The user's answer to request `request_id`, given in the view of `conversation`. It reaches
    /// the call only when that is the request's own conversation: a card drawn in the wrong chat
    /// must not decide for another one, so a mismatch leaves the request waiting.
    pub fn respond(
        &self,
        request_id: &str,
        conversation: Option<&str>,
        decision: ApprovalDecision,
    ) -> Answer {
        let mut waiting = self.waiting();
        let Some(waiter) = waiting.get(request_id) else {
            return Answer::Unknown;
        };
        if waiter.conversation.as_deref() != conversation {
            return Answer::WrongConversation;
        }
        if let Some(waiter) = waiting.remove(request_id) {
            let _ = waiter.tx.send(decision);
        }
        Answer::Delivered
    }

    /// Stops waiting for `request_id`: the waiter sees a denial.
    pub fn cancel(&self, request_id: &str) {
        self.waiting().remove(request_id);
    }

    /// Denies every request still waiting.
    pub fn cancel_all(&self) {
        let mut waiting = self.waiting();
        if waiting.is_empty() {
            return;
        }
        info!("denying {} pending approval(s)", waiting.len());
        waiting.clear();
    }
}

pub struct InteractiveApprovalGate {
    app_handle: AppHandle,
}

impl InteractiveApprovalGate {
    pub fn new(app_handle: AppHandle) -> Self {
        Self { app_handle }
    }
}

#[async_trait]
impl ApprovalGate for InteractiveApprovalGate {
    async fn request(
        &self,
        connector_id: &str,
        tool_name: &str,
        input: &Value,
        reason: Option<&ApprovalReason>,
        conversation: Option<&str>,
        confidential: bool,
    ) -> ApprovalDecision {
        let approvals = self.app_handle.state::<PendingApprovals>();
        let config_dir = crate::settings::get_config_dir(&self.app_handle).ok();
        // A worker's conversation has no view, so its card is in the chat it works for.
        let agent = (config_dir.as_deref()).and_then(|dir| agent_of(dir, conversation));
        let conversation = conversation.map(crate::chat::store::owner_chat);
        let (request_id, rx) = approvals.register(conversation);
        let tool = chat_tool(connector_id, tool_name);
        let why = crate::chat::approval::Why {
            reasons: bash::on_this_computer(connector_id, tool_name, input)
                .then_some(cortex_kernel::approval::OUTSIDE_SANDBOX)
                .into_iter()
                .collect(),
            untrusted: reason.cloned(),
            gate: reason.is_some(),
            // What the chat read asks each time, so "Always allow" would keep nothing.
            once_only: reason.is_some(),
            confidential,
            agent,
            ..Default::default()
        };
        if self
            .app_handle
            .emit(
                "tool:approval_request",
                serde_json::json!({
                    "request_id": request_id,
                    "conversation_id": conversation,
                    "connector_id": connector_id,
                    "tool_name": tool_name,
                    "input": super::hidden_text::reveal(input),
                    "reason": reason,
                    "also": why.reasons,
                    "once_only": why.once_only,
                    "agent": why.agent,
                    // The Activity list approves only what is not irreversible (R6.18).
                    "irreversible": crate::chat::remote_approval::irreversible(&tool, input, &why),
                }),
            )
            .is_err()
        {
            approval_failure("Approval request emission failed");
        }

        // The linked messenger hears of it too, when the person asked for that (R6.21).
        let remote = crate::chat::approval::remote(&self.app_handle);
        let (card, receipt) = crate::chat::approval::Receipt::prepare(
            config_dir.as_deref(),
            &request_id,
            &tool,
            input,
            &why,
            conversation,
        );
        let chat = self.app_handle.state::<crate::chat::ChatState>();
        let runs = chat.part::<crate::chat::scheduled_runs::ScheduledRuns>();
        let card = card.asked_in(&runs, conversation, input, &why);
        remote.offer(conversation, || card);
        let asked = std::time::Instant::now();
        // The asking chat's code task needs the user while the card is open ("Precisa de ti"),
        // as for the cards its turn's host shows; the guard ends the wait however this ends.
        let _waiting =
            conversation.map(|id| crate::chat::task_slots::UserWait::begin(&self.app_handle, id));
        // As long as the chat's own cards wait: the user may be working in another task.
        let wait = crate::chat::approval::APPROVAL_WAIT;
        let (decision, timed_out) = match tokio::time::timeout(wait, rx).await {
            Ok(Ok(decision)) => (decision, false),
            _ => {
                approvals.cancel(&request_id);
                if self
                    .app_handle
                    .emit(
                        "tool:approval_resolved",
                        serde_json::json!({ "request_id": request_id, "approved": false }),
                    )
                    .is_err()
                {
                    approval_failure("Approval resolution emission failed");
                }
                (ApprovalDecision::Deny, true)
            }
        };
        let who = crate::chat::approval::settled(
            &self.app_handle,
            &remote,
            &request_id,
            decision,
            timed_out,
        );
        // The connectors' card in the activity log, as the chat's card is: who decided, the
        // agent the chat runs as, and why the card asked.
        if let Some(dir) = config_dir {
            receipt.record(&dir, decision, who, asked.elapsed());
        }
        decision
    }
}

/// The name of the agent `conversation` runs as, if any.
fn agent_of(dir: &std::path::Path, conversation: Option<&str>) -> Option<String> {
    conversation
        .and_then(|id| crate::chat::store::load_conversation(dir, id).ok())
        .and_then(|c| c.agent_id)
        .map(|id| crate::chat::agents::find(dir, &id).map_or(id, |a| a.name))
}

/// A connector's tool as the chat names it, for the card's record.
fn chat_tool(connector_id: &str, tool_name: &str) -> cortex_kernel::tool::ChatTool {
    cortex_kernel::tool::ChatTool {
        name: format!("{connector_id}__{tool_name}"),
        description: String::new(),
        parameters: Value::Null,
        connector_id: Some(connector_id.to_string()),
        tool_name: tool_name.to_string(),
        read_only: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn respond_wakes_the_registered_waiter() {
        let approvals = PendingApprovals::default();
        let (request_id, rx) = approvals.register(Some("c1"));
        assert_eq!(
            approvals.respond(&request_id, Some("c1"), ApprovalDecision::Always),
            Answer::Delivered
        );
        assert_eq!(rx.blocking_recv(), Ok(ApprovalDecision::Always));
    }

    #[test]
    fn cancelling_all_denies_every_waiter() {
        let approvals = PendingApprovals::default();
        let (_, first_rx) = approvals.register(Some("c1"));
        let (_, second_rx) = approvals.register(None);
        approvals.cancel_all();
        assert!(first_rx.blocking_recv().is_err());
        assert!(second_rx.blocking_recv().is_err());
        assert!(approvals.waiting().is_empty());
    }

    #[test]
    fn cancel_drops_the_registered_waiter() {
        let approvals = PendingApprovals::default();
        let (request_id, rx) = approvals.register(None);
        approvals.cancel(&request_id);
        assert!(rx.blocking_recv().is_err());
        assert_eq!(
            approvals.respond(&request_id, None, ApprovalDecision::Once),
            Answer::Unknown
        );
    }

    #[test]
    fn request_ids_are_unique() {
        let approvals = PendingApprovals::default();
        assert_ne!(approvals.register(None).0, approvals.register(None).0);
    }

    #[test]
    fn an_answer_from_another_conversation_is_refused_and_the_request_still_waits() {
        let approvals = PendingApprovals::default();
        let (request_id, mut rx) = approvals.register(Some("task-a"));
        // Task B's view answers task A's request: refused, nothing reaches task A's call.
        assert_eq!(
            approvals.respond(&request_id, Some("task-b"), ApprovalDecision::Once),
            Answer::WrongConversation
        );
        assert_eq!(
            rx.try_recv(),
            Err(oneshot::error::TryRecvError::Empty),
            "the mismatched answer must not decide"
        );
        // A view of no conversation cannot answer it either.
        assert_eq!(
            approvals.respond(&request_id, None, ApprovalDecision::Always),
            Answer::WrongConversation
        );
        // Task A's own view still can.
        assert_eq!(
            approvals.respond(&request_id, Some("task-a"), ApprovalDecision::Deny),
            Answer::Delivered
        );
        assert_eq!(rx.blocking_recv(), Ok(ApprovalDecision::Deny));
    }

    #[test]
    fn the_request_of_a_worker_is_answered_in_the_chat_it_works_for() {
        let approvals = PendingApprovals::default();
        let (request_id, rx) = approvals.register(Some("task-a-worker-00c0ffee"));
        assert_eq!(
            approvals.respond(&request_id, Some("task-b"), ApprovalDecision::Once),
            Answer::WrongConversation
        );
        assert_eq!(
            approvals.respond(&request_id, Some("task-a"), ApprovalDecision::Once),
            Answer::Delivered
        );
        assert_eq!(rx.blocking_recv(), Ok(ApprovalDecision::Once));
    }

    #[test]
    fn a_request_of_no_conversation_is_answered_only_without_one() {
        let approvals = PendingApprovals::default();
        let (request_id, rx) = approvals.register(None);
        assert_eq!(
            approvals.respond(&request_id, Some("c1"), ApprovalDecision::Once),
            Answer::WrongConversation
        );
        assert_eq!(
            approvals.respond(&request_id, None, ApprovalDecision::Once),
            Answer::Delivered
        );
        assert_eq!(rx.blocking_recv(), Ok(ApprovalDecision::Once));
    }
}

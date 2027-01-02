//! Asking the user to approve a tool call: the card on the page, the wait for an answer, and
//! the audit entry. In the bottom layer, so anything that runs a call asks the same way; turns,
//! the engine's and an external agent's alike, ask through their host (`turn/host.rs`).
//!
//! A scheduled run that pauses for approval (R6.19, `scheduled_runs.rs`) waits as long as its
//! task allows instead of 15 minutes, shows as paused meanwhile, and ends if nobody answers.

use std::time::Duration;

use cortex_kernel::approval::{RiskLevel, OUTSIDE_SANDBOX};
use cortex_kernel::tool::ChatTool;
use cortex_tools::exposure::ApprovalReason;
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter};

use super::remote_approval::Card;
use crate::chat::scheduled_runs::{self, ScheduledRuns};
use crate::chat::ChatState;
use crate::tools::approvals;
use crate::tools::registry::ApprovalDecision;

/// How long a call waits for the user to approve it. The connectors' gate
/// (`tools/approvals.rs`) waits as long, so a card left open while the user works in another
/// task is never refused for them after two minutes.
pub(crate) const APPROVAL_WAIT: Duration = Duration::from_secs(15 * 60);

/// Why a card asks, for the page to say: Auto's or the code gate's note, what asks in every mode,
/// the Decisor's raised level, and what the untrusted-content gate would ask about the call,
/// since the user's yes on this card answers that gate too.
#[derive(Debug, Clone, Default)]
pub(crate) struct Why {
    /// The turn has already read confidential content, even if its chat hasn't been saved yet.
    pub confidential: bool,
    /// Why it asks, the rule's reason first: fixed words that the page translates, never a
    /// model's own.
    pub reasons: Vec<&'static str>,
    /// Nothing can take back what a yes lets happen, or it opens what the app protects: the
    /// messenger and the Activity list leave the answer to the app.
    pub lasting: bool,
    pub decisor: Option<RiskLevel>,
    pub untrusted: Option<ApprovalReason>,
    /// That gate is what asks: the chat's mode lets the call run.
    pub gate: bool,
    /// The agent the chat runs as, by name, for the activity log.
    pub agent: Option<String>,
    /// An isolated command of the chat's folder: one yes covers the next ones (change
    /// `code-run-in-worktree`), and the card says so.
    pub task: bool,
    /// Any yes lets the chat edit files and run commands on this computer without isolation,
    /// and the card says so (change `automatic-scope`).
    pub chat: bool,
    /// The websites that "Always allow" would let the chat use; none for any other card.
    pub sites: Vec<String>,
    /// The addresses that the command pushes to, without credentials; none where Cortex cannot
    /// tell, and `None` for what does not push (change `push-card-says-where`).
    pub pushes: Option<Vec<String>>,
    /// The call asks every time, so the card offers no "Always allow": nothing could keep it (a
    /// code task's background command on this computer; change `sandboxed-background`, D5).
    pub once_only: bool,
}

/// What the card says of an isolated command, in English for a host with no card.
pub(crate) const TASK_SANDBOX: &str =
    "it runs isolated: only the folder of this chat can change and \
    there is no network; allowing it lets the next isolated commands run without asking";

/// What a host with no card says of the question about working without isolation.
pub(crate) const WITHOUT_ISOLATION: &str =
    "allowing it lets this chat change files and run commands on this computer without asking again";

/// What a host with no card says of a call whose yes cannot be kept ([`Why::once_only`]).
pub(crate) const ONCE_ONLY: &str = "it asks every time";

impl Why {
    /// The same, asked by `agent` where nothing says who asks yet.
    pub(crate) fn asked_by(&self, agent: Option<String>) -> Why {
        Why {
            agent: self.agent.clone().or(agent),
            ..self.clone()
        }
    }

    /// Whether the card's yes lets something run on this computer, not isolated: this command, or
    /// the chat's next ones.
    pub(crate) fn on_computer(&self) -> bool {
        self.chat || self.reasons.contains(&OUTSIDE_SANDBOX)
    }

    /// One English line, for hosts with no card (the terminal, tests).
    pub(crate) fn summary(&self) -> Option<String> {
        let mut parts: Vec<String> = Vec::new();
        parts.extend(self.reasons.iter().map(|why| (*why).to_string()));
        if let Some(level) = self.decisor {
            parts.push(level.sentence().into());
        }
        if self.task {
            parts.push(TASK_SANDBOX.into());
        }
        if self.chat {
            parts.push(WITHOUT_ISOLATION.into());
        }
        parts.extend(self.pushes.as_ref().map(|to| match to.is_empty() {
            true => "Cortex cannot tell where it sends the work".into(),
            false => format!(
                "it pushes to {}",
                to.join(", ").replace('\t', "large files: ")
            ),
        }));
        if self.once_only {
            parts.push(ONCE_ONLY.into());
        }
        parts.extend(self.read_line());
        (!parts.is_empty()).then(|| parts.join("; "))
    }

    /// The card's main reason: the first of [`Why::reasons`], else the Decisor's, else the
    /// task's sandbox, else what the chat has read.
    fn main_reason(&self) -> Option<Value> {
        if let Some(why) = self.reasons.first() {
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
        if self.task {
            return Some(json!({ "kind": "task", "sources": [] }));
        }
        self.gate.then(|| self.read_before())?
    }

    /// What the chat read before the call, for a host with no card. As on the card, its own
    /// commands and a connection added by hand are named only where nothing else asks.
    fn read_line(&self) -> Option<String> {
        let read = self.untrusted.as_ref()?;
        if read.kind == "hidden_text" {
            return Some("what it sends has characters that cannot be seen".into());
        }
        let outside = [
            ("web", "web pages"),
            ("mail", "mail"),
            ("service", "a connected service"),
        ];
        let named: Vec<_> = outside
            .iter()
            .filter(|(from, _)| read.sources.contains(from))
            .map(|(_, name)| *name)
            .collect();
        if !named.is_empty() {
            let named = named.join(" and ");
            return Some(format!("this conversation has read content from {named}"));
        }
        let own = match read.sources.contains(&"connector") {
            true => "this conversation can use a connection that was added by hand",
            false => "this conversation has read what its commands printed",
        };
        self.gate.then(|| own.into())
    }

    /// What the untrusted-content gate asks about, for the page.
    fn read_before(&self) -> Option<Value> {
        let reason = self.untrusted.as_ref()?;
        Some(json!({ "kind": reason.kind, "sources": reason.sources }))
    }
}

/// What the window's card shows of a call. That a command runs on this computer is said whatever
/// the main reason is: by it, or beside it.
pub(crate) fn shown(tool: &ChatTool, input: &Value, why: &Why) -> Value {
    json!({
        "connector_id": tool.connector_id,
        "tool_name": tool.tool_name,
        "input": input,
        "reason": why.main_reason(),
        // Beside the main reason, and not twice where it is that.
        "untrusted": why.read_before().filter(|_| !why.gate),
        // The page's Activity list approves only what is not irreversible (R6.18), by the
        // same rule as the messenger.
        "irreversible": super::remote_approval::irreversible(tool, input, why),
        "once_only": why.once_only,
        "also": why.reasons.get(1..).unwrap_or_default(),
        "chat": why.chat,
        "sites": why.sites,
        "pushes": why.pushes,
        // Not always the agent of the chat that shows the card: another can work for it.
        "agent": why.agent,
    })
}

/// An outer cancellation or deadline can drop an approval wait before it returns a decision.
/// In that case retire the card everywhere without recording a refusal or a timeout.
struct PendingCard<'a, F: FnOnce()> {
    approvals: &'a approvals::PendingApprovals,
    remote: &'a super::remote_approval::Remote,
    request_id: &'a str,
    paused: Option<(&'a ScheduledRuns, &'a str)>,
    on_cancel: Option<F>,
}

impl<F: FnOnce()> PendingCard<'_, F> {
    async fn wait(
        mut self,
        state: &ChatState,
        rx: tokio::sync::oneshot::Receiver<ApprovalDecision>,
        tool: &str,
    ) -> (ApprovalDecision, bool) {
        let result = match self.paused {
            Some((runs, chat)) => wait_paused(state, runs, chat, self.request_id, tool, rx).await,
            None => answer(rx, APPROVAL_WAIT).await,
        };
        // The caller handles both answers and ordinary timeouts, including the audit entry.
        self.on_cancel = None;
        result
    }
}

impl<F: FnOnce()> Drop for PendingCard<'_, F> {
    fn drop(&mut self) {
        let Some(close) = self.on_cancel.take() else {
            return;
        };
        self.approvals.cancel(self.request_id);
        self.remote
            .settle(self.request_id, ApprovalDecision::Deny, true);
        if let Some((runs, chat)) = self.paused {
            runs.resume(chat, self.request_id, false, None);
        }
        close();
    }
}

/// Asks the page to approve a call, with the payload the registry's own gate uses, so one
/// approval card serves both, and `why` it asks, shown on the card. `conversation` is the
/// conversation whose turn asks: the card is drawn in that chat only, and only its view may
/// answer (`PendingApprovals::respond`).
pub(crate) async fn request_approval(
    app: &AppHandle,
    tool: &ChatTool,
    input: &Value,
    why: &Why,
    conversation: Option<&str>,
) -> ApprovalDecision {
    let mut card = shown(tool, input, why);
    let approvals = tauri::Manager::state::<approvals::PendingApprovals>(app);
    let (request_id, rx) = approvals.register(conversation);
    card["request_id"] = json!(request_id);
    card["conversation_id"] = json!(conversation);
    let _ = app.emit("tool:approval_request", card);
    let config_dir = crate::settings::get_config_dir(app).ok();
    // The linked messenger hears of it too, when the person asked for that (R6.21).
    let remote = remote(app);
    let (card, receipt) = Receipt::prepare(
        config_dir.as_deref(),
        &request_id,
        tool,
        input,
        why,
        conversation,
    );
    let chat = tauri::Manager::state::<crate::chat::ChatState>(app);
    let runs = chat.part::<ScheduledRuns>();
    let card = card.asked_in(&runs, conversation, input, why);
    remote.offer(conversation, || card);
    let asked = std::time::Instant::now();
    let paused = conversation.filter(|c| runs.pauses(c).is_some());
    let close_card = || {
        let _ = app.emit(
            "tool:approval_resolved",
            json!({ "request_id": request_id, "approved": false }),
        );
    };
    let card = PendingCard {
        approvals: &approvals,
        remote: &remote,
        request_id: &request_id,
        paused: paused.map(|c| (runs.as_ref(), c)),
        on_cancel: Some(|| {
            close_card();
            if paused.is_some() {
                let _ = app.emit(scheduled_runs::CHANGED, ());
            }
        }),
    };
    if paused.is_some() {
        let _ = app.emit(scheduled_runs::CHANGED, ());
    }
    let (decision, timed_out) = card.wait(&chat, rx, &tool.name).await;
    if paused.is_some() {
        let _ = app.emit(scheduled_runs::CHANGED, ());
    }
    if timed_out {
        // No answer in time (or the card went away): the call does not run, and nobody refused.
        approvals.cancel(&request_id);
        close_card();
    }
    let who = settled(app, &remote, &request_id, decision, timed_out);
    if let Some(dir) = config_dir {
        receipt.record(&dir, decision, who, asked.elapsed());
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
    App,
    Terminal,
    /// The person, on the app's card.
    Person,
    /// Nobody answered in time.
    Clock,
    /// The person, from the linked messenger.
    Messenger(super::remote_approval::Messenger),
}

/// The card's answer within `wait`, and whether the wait ran out (or the card went away).
async fn answer(
    rx: tokio::sync::oneshot::Receiver<ApprovalDecision>,
    wait: Duration,
) -> (ApprovalDecision, bool) {
    match tokio::time::timeout(wait, rx).await {
        Ok(Ok(decision)) => (decision, false),
        _ => (ApprovalDecision::Deny, true),
    }
}

/// A scheduled run's card (R6.19): the run in `conversation` shows as paused, with the card's
/// `request_id` so it can be answered from elsewhere, for as long as its task's wait; then it
/// resumes with the answer, or is marked timed out. Returns the answer and whether it timed out.
pub(crate) async fn wait_paused(
    state: &ChatState,
    runs: &ScheduledRuns,
    conversation: &str,
    request_id: &str,
    tool: &str,
    rx: tokio::sync::oneshot::Receiver<ApprovalDecision>,
) -> (ApprovalDecision, bool) {
    let turn = state.turn_sender(conversation);
    let wait = runs.pauses(conversation).map_or(APPROVAL_WAIT, |p| p.wait);
    runs.pause(conversation, request_id, tool, chrono::Utc::now(), wait);
    let answered = answer(rx, wait).await;
    runs.resume(conversation, request_id, answered.1, turn.as_ref());
    answered
}

/// Both window and live-run approvals must retain the card's confidentiality through settlement.
pub(crate) struct Receipt<'a> {
    tool: &'a ChatTool,
    input: &'a Value,
    why: Why,
    conversation: Option<&'a str>,
}

impl<'a> Receipt<'a> {
    pub(crate) fn prepare(
        dir: Option<&std::path::Path>,
        request_id: &str,
        tool: &'a ChatTool,
        input: &'a Value,
        why: &Why,
        conversation: Option<&'a str>,
    ) -> (Card, Self) {
        let card = Card::of(dir, request_id, tool, input, why, conversation);
        let mut why = why.clone();
        why.confidential = card.confidential;
        let receipt = Self {
            tool,
            input,
            why,
            conversation,
        };
        (card, receipt)
    }

    pub(crate) fn record(
        self,
        dir: &std::path::Path,
        decision: ApprovalDecision,
        who: Who,
        waited: Duration,
    ) {
        use crate::chat::audit;
        let entry = decided(
            self.tool,
            self.input,
            &self.why,
            self.conversation,
            decision,
            who,
            waited,
        );
        if self.why.confidential {
            let explanation = self.why.summary().unwrap_or_default();
            audit::record_confidential_tool(dir, entry, self.input, &explanation);
        } else {
            audit::record(dir, entry);
        }
    }
}

/// The activity log's entry for a card's answer: who decided (the person, on the card or from
/// the messenger, or the clock), what, for which agent, and how long it waited. Confidential
/// fields stay empty until the audit writer constructs their hashes in [`Receipt::record`].
fn decided(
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
        Who::Person | Who::App => (Some(Channel::App), None),
        Who::Terminal => (Some(Channel::Terminal), None),
        Who::Clock => (None, None),
        Who::Messenger(m) => (Some(m.channel), Some(m.chat)),
    };
    let outcome = match decision {
        _ if timed_out => Outcome::TimedOut,
        ApprovalDecision::Deny => Outcome::Denied,
        ApprovalDecision::Once => Outcome::Approved,
        ApprovalDecision::Always => Outcome::ApprovedAlways,
    };
    let mut entry = Entry {
        agent: why.agent.clone(),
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
    };
    if !why.confidential {
        entry.arguments =
            crate::chat::vault::mask(&input.to_string(), &crate::chat::vault::current());
        entry.detail = why.summary().unwrap_or_default();
    }
    entry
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

    /// What the chat read is the reason of a card that nothing else asks for, and is said beside
    /// the reason of any other, once either way. In both, only what other people write is named
    /// where another reason stands.
    #[test]
    fn what_the_chat_read_is_said_once_and_in_everyday_words() {
        let read = |sources: &[&'static str], gate: bool| Why {
            reasons: if gate {
                vec![]
            } else {
                vec!["it deletes folders"]
            },
            untrusted: Some(ApprovalReason {
                kind: "untrusted_write",
                sources: sources.to_vec(),
                destination: None,
            }),
            gate,
            ..Why::default()
        };
        let card = |why: &Why| shown(&tool(), &json!({}), why);
        let asks = card(&read(&["mail"], true));
        assert_eq!(asks["reason"]["kind"], "untrusted_write");
        assert_eq!(asks["reason"]["sources"], json!(["mail"]));
        assert_eq!(asks["untrusted"], Value::Null);
        let beside = card(&read(&["mail"], false));
        assert_eq!(beside["reason"]["detail"], "it deletes folders");
        assert_eq!(beside["untrusted"]["sources"], json!(["mail"]));

        let said = |sources: &[&'static str], gate| read(sources, gate).summary().unwrap();
        assert_eq!(
            said(&["web", "mail", "shell"], false),
            "it deletes folders; this conversation has read content from web pages and mail"
        );
        assert_eq!(said(&["shell", "connector"], false), "it deletes folders");
        assert_eq!(
            said(&["shell"], true),
            "this conversation has read what its commands printed"
        );
        assert_eq!(
            said(&["shell", "connector"], true),
            "this conversation can use a connection that was added by hand"
        );
    }

    #[test]
    fn confidential_approval_explanations_are_withheld_on_denial_and_timeout() {
        use crate::chat::audit;
        let dir = tempfile::tempdir().unwrap();
        let tool = ChatTool {
            name: "knowledge_search".into(),
            tool_name: "knowledge_search".into(),
            ..tool()
        };
        let input = json!({"query": "synthetic private question"});
        for (confidential, who, outcome) in [
            (true, Who::Person, Outcome::Denied),
            (true, Who::Clock, Outcome::TimedOut),
            (false, Who::Person, Outcome::Denied),
        ] {
            let why = Why {
                confidential,
                reasons: vec!["synthetic private explanation"],
                ..Why::default()
            };
            let (card, receipt) = Receipt::prepare(
                Some(dir.path()),
                "request",
                &tool,
                &input,
                &why,
                Some("chat"),
            );
            assert_eq!(card.confidential, confidential);
            receipt.record(dir.path(), ApprovalDecision::Deny, who, Duration::ZERO);
            let entry = audit::entries(dir.path(), None).pop().unwrap();
            assert_eq!(entry.outcome, outcome);
            if confidential {
                assert!(entry.arguments.contains(&audit::sha256(input.to_string())));
                assert!(entry
                    .detail
                    .contains(&audit::sha256("synthetic private explanation")));
                assert!(!audit::to_jsonl(dir.path(), None).contains("synthetic private"));
            } else {
                assert!(entry.arguments.contains("synthetic private question"));
                assert_eq!(entry.detail, "synthetic private explanation");
            }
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

    fn paused_run(wait: Duration) -> ScheduledRuns {
        let runs = ScheduledRuns::default();
        assert!(runs.begin(scheduled_runs::ScheduledRun {
            task_id: "t1".into(),
            title: "Brief".into(),
            wait: Some(wait),
            keep_awake: false,
        }));
        runs.attach("t1", "c1");
        runs
    }

    /// R6.19: a scheduled run's card pauses the run, lists it with its request, and the answer
    /// (given through the approvals, as the messenger of R6.21 does) lets it continue.
    #[tokio::test]
    async fn a_paused_run_continues_once_approved() {
        let runs = std::sync::Arc::new(paused_run(Duration::from_secs(3600)));
        let pending = std::sync::Arc::new(approvals::PendingApprovals::default());
        let (request_id, rx) = pending.register(Some("c1"));
        let waiting = {
            let (runs, request_id) = (runs.clone(), request_id.clone());
            tokio::spawn(async move {
                wait_paused(
                    &ChatState::default(),
                    &runs,
                    "c1",
                    &request_id,
                    "filesystem__write",
                    rx,
                )
                .await
            })
        };
        // The run shows as paused, with what to answer.
        let paused = loop {
            let paused = runs.paused();
            if !paused.is_empty() {
                break paused;
            }
            tokio::task::yield_now().await;
        };
        assert_eq!(paused[0].request_id, request_id);
        assert_eq!(paused[0].tool, "filesystem__write");
        assert_eq!(
            pending.respond(&paused[0].request_id, Some("c1"), ApprovalDecision::Once),
            approvals::Answer::Delivered
        );
        assert_eq!(waiting.await.unwrap(), (ApprovalDecision::Once, false));
        assert!(runs.paused().is_empty(), "resumed");
        assert!(runs.is_running("t1"), "the run goes on");
        assert_eq!(runs.end("t1"), scheduled_runs::Ended::Finished);
    }

    /// A messenger that drops what it is told.
    struct Quiet;
    impl super::super::remote_approval::Courier for Quiet {
        fn offer(&self, _: super::super::remote_approval::Card) {}
        fn settle(&self, _: &str, _: super::super::remote_approval::Settled) {}
    }

    fn offer_card(id: &str) -> super::super::remote_approval::Remote {
        use super::super::remote_approval::{Card, Remote};
        let remote = Remote::default();
        remote.set_courier(Some(std::sync::Arc::new(Quiet)));
        let why = Why::default();
        remote.offer(Some("c1"), || {
            Card::of(None, id, &tool(), &Value::Null, &why, Some("c1"))
        });
        remote
    }

    #[tokio::test]
    async fn dropping_an_approval_wait_retires_the_app_and_messenger_cards() {
        use super::super::remote_approval::Reply;
        for scheduled in [false, true] {
            let runs = paused_run(APPROVAL_WAIT);
            let pending = approvals::PendingApprovals::default();
            let (id, rx) = pending.register(Some("c1"));
            let remote = offer_card(&id);
            let (approve, _) = remote.issue(&id, "7").unwrap();
            let mut closed = 0;
            let card = PendingCard {
                approvals: &pending,
                remote: &remote,
                request_id: &id,
                paused: scheduled.then_some((&runs, "c1")),
                on_cancel: Some(|| closed += 1),
            };
            // Poll the real wait once before the outer cancellation wins and drops it.
            let state = ChatState::default();
            tokio::select! {
                biased;
                _ = card.wait(&state, rx, "write") => panic!("no decision was sent"),
                () = std::future::ready(()) => {}
            }
            assert_eq!(closed, 1);
            assert_eq!(
                pending.respond(&id, Some("c1"), ApprovalDecision::Always),
                approvals::Answer::Unknown
            );
            assert_eq!(
                remote.answer(&pending, &approve, "7", Channel::Telegram),
                Reply::NotWaiting
            );
            assert!(remote.issue(&id, "7").is_none());
            assert!(runs.paused().is_empty());
            assert_eq!(runs.end("t1"), scheduled_runs::Ended::Finished);
        }
    }

    #[tokio::test]
    async fn completed_approval_waits_leave_settlement_to_the_caller() {
        for timed_out in [false, true] {
            let runs = paused_run(Duration::ZERO);
            let pending = approvals::PendingApprovals::default();
            let (id, rx) = pending.register(Some("c1"));
            let remote = offer_card(&id);
            let card = PendingCard {
                approvals: &pending,
                remote: &remote,
                request_id: &id,
                paused: timed_out.then_some((&runs, "c1")),
                on_cancel: Some(|| panic!("a completed wait must not close the card twice")),
            };
            if !timed_out {
                assert_eq!(
                    pending.respond(&id, Some("c1"), ApprovalDecision::Once),
                    approvals::Answer::Delivered
                );
            }
            let expected = if timed_out {
                ApprovalDecision::Deny
            } else {
                ApprovalDecision::Once
            };
            assert_eq!(
                card.wait(&ChatState::default(), rx, "write").await,
                (expected, timed_out)
            );
            assert!(remote.issue(&id, "7").is_some());
            pending.cancel(&id);
            remote.settle(&id, expected, timed_out);
        }
    }

    /// R6.19 with R6.21: a paused run's card is offered to the linked messenger like any other,
    /// and Approve pressed there lets the run continue.
    #[tokio::test]
    async fn a_paused_run_continues_when_approved_from_the_messenger() {
        use super::super::remote_approval::{Card, Remote, Reply};
        let runs = std::sync::Arc::new(paused_run(Duration::from_secs(3600)));
        let pending = approvals::PendingApprovals::default();
        let remote = Remote::default();
        remote.set_courier(Some(std::sync::Arc::new(Quiet)));
        let (request_id, rx) = pending.register(Some("c1"));
        remote.offer(Some("c1"), || Card {
            request_id: request_id.clone(),
            agent: None,
            task: Some("Daily summary".into()),
            action: "schedule_task".into(),
            confidential: false,
            computer: None,
            irreversible: false,
            reasons: Vec::new(),
            isolated: false,
            more_in_app: false,
            notes: Vec::new(),
            pushes: None,
            unsaid: false,
            asked: None,
        });
        let waiting = {
            let (runs, request_id) = (runs.clone(), request_id.clone());
            tokio::spawn(async move {
                wait_paused(
                    &ChatState::default(),
                    &runs,
                    "c1",
                    &request_id,
                    "schedule_task",
                    rx,
                )
                .await
            })
        };
        while runs.paused().is_empty() {
            tokio::task::yield_now().await;
        }
        let (approve, _refuse) = remote.issue(&request_id, "7").expect("still waiting");
        assert_eq!(
            remote.answer(&pending, &approve, "7", Channel::Telegram),
            Reply::Decided { approve: true }
        );
        assert_eq!(waiting.await.unwrap(), (ApprovalDecision::Once, false));
        assert!(runs.paused().is_empty(), "resumed");
        assert!(remote
            .settle(&request_id, ApprovalDecision::Once, false)
            .is_some());
        assert_eq!(runs.end("t1"), scheduled_runs::Ended::Finished);
    }

    #[tokio::test]
    async fn stale_timeout_leaves_the_new_card_and_its_turn_running() {
        let state = ChatState::default();
        let turn = state.begin("c1").unwrap();
        let runs = paused_run(APPROVAL_WAIT);
        let (tx, rx) = tokio::sync::oneshot::channel();
        let waiting = wait_paused(&state, &runs, "c1", "old", "write", rx);
        tokio::pin!(waiting);
        tokio::select! {
            biased;
            _ = &mut waiting => panic!("the first card should still be waiting"),
            () = std::future::ready(()) => {}
        }
        runs.pause("c1", "new", "write", chrono::Utc::now(), APPROVAL_WAIT);
        drop(tx); // A disappearing card follows the same timeout path.
        assert_eq!(waiting.await, (ApprovalDecision::Deny, true));
        assert!(!*turn.borrow());
        assert_eq!(runs.paused()[0].request_id, "new");
        assert_eq!(runs.end("t1"), scheduled_runs::Ended::Finished);
    }

    #[tokio::test]
    async fn timeout_cannot_cancel_a_replacement_turn_in_the_same_chat() {
        let state = ChatState::default();
        let original = state.begin("c1").unwrap();
        let runs = paused_run(APPROVAL_WAIT);
        let (tx, rx) = tokio::sync::oneshot::channel();
        let waiting = wait_paused(&state, &runs, "c1", "old", "write", rx);
        tokio::pin!(waiting);
        tokio::select! {
            biased;
            _ = &mut waiting => panic!("the first card should still be waiting"),
            () = std::future::ready(()) => {}
        }
        state.finish("c1");
        let replacement = state.begin("c1").unwrap();
        drop(tx);
        assert_eq!(waiting.await, (ApprovalDecision::Deny, true));
        assert!(*original.borrow());
        assert!(!*replacement.borrow());
        assert_eq!(runs.end("t1"), scheduled_runs::Ended::TimedOut);
    }

    /// R6.19: nobody answers within the task's wait: the run ends as timed out.
    #[tokio::test]
    async fn a_paused_run_ends_timed_out_without_an_answer() {
        let runs = paused_run(Duration::from_millis(30));
        let pending = approvals::PendingApprovals::default();
        let (request_id, rx) = pending.register(Some("c1"));
        let started = std::time::Instant::now();
        let state = ChatState::default();
        let turn = state.begin("c1").unwrap();
        let answer = wait_paused(&state, &runs, "c1", &request_id, "filesystem__write", rx).await;
        assert!(*turn.borrow());
        assert_eq!(answer, (ApprovalDecision::Deny, true));
        assert!(
            started.elapsed() < APPROVAL_WAIT,
            "the task's wait, not the card's"
        );
        assert!(runs.paused().is_empty());
        assert_eq!(runs.end("t1"), scheduled_runs::Ended::TimedOut);
    }
}

//! A `computer` call on an agent's own machine (R6.4), and what its network refused meanwhile
//! (R6.12): `start_machine` starts the machine under the limit of two, anything else runs on its
//! screen, never the person's. Before a chat's first action, the machine's disk gets a restore
//! point if its setting asks for one (R6.13). After an action, each domain the machine's proxy refused since
//! the last one is put to the person on the chat's approval card, and the model is told in one
//! sentence what was blocked and what the person decided.
//!
//! Only the person approves a domain: the card is asked directly, never through the approval
//! mode, the Decisor or a chat's "Always allow", so Autonomous mode cannot approve one.
//!
//! The domains refused since the last action are asked about on one card (change
//! `agent-computer-ux`): a page often pulls several sites at once, and three cards in a row
//! taught people to press "Allow" without reading. A run with nobody to answer never waits on
//! the card: the sites are skipped for the rest of the run and noted for its report
//! ([`Net::skip`](crate::chat::machines::proxy::Net::skip)), unless the agent's advanced
//! `wait_for_sites` switch is on and its schedule pauses for approval.

use serde_json::{json, Value};

use crate::chat::error::ChatError;
use crate::chat::host::Host;
use crate::chat::machines::lifecycle::Manager;
use crate::chat::machines::DomainAction;
use crate::chat::tools::ChatTool;
use crate::tools::registry::ApprovalDecision;

/// The connector and tool the domain card is drawn for (`approvals.ts` words it).
pub(crate) const DOMAIN_CONNECTOR: &str = "machine";
pub(crate) const DOMAIN_TOOL: &str = "allow_domain";

/// One `computer` call on `agent`'s machine: `start_machine` starts it (under the limit of two),
/// anything else runs on its screen. Never the person's screen, whatever happens.
pub(super) async fn on_machine(
    host: &dyn Host,
    agent: &str,
    conversation_id: &str,
    input: &Value,
    nobody: bool,
) -> Result<String, ChatError> {
    use crate::chat::machines::{image::MachineImage, screen};
    use crate::chat::machines::{MachineStart, MachineState, Machines};
    let config_dir = host.config_dir()?;
    let state = host.chat_state();
    let (machines, image) = (state.part::<Machines>(), state.part::<MachineImage>());
    let manager = Manager::podman(&machines, &image, &config_dir);
    if input.get("action").and_then(Value::as_str) != Some(screen::START) {
        crate::chat::machines::control::forward_to(&machines, host.app());
        crate::chat::machines::proxy::forward_to(&machines.net, host.app());
        // A machine that ran before the app started gets its proxy back before it acts.
        crate::chat::agents::machine::ensure_network(&config_dir, &manager, agent, true);
        // The disk as it is before this chat's first action can be gone back to (R6.13).
        let first = cortex_machines::snapshots::Moment::FirstAction;
        crate::chat::agents::restore_points::automatic(
            &config_dir,
            &manager,
            agent,
            first,
            conversation_id,
        )
        .await;
        let screens = state.part::<crate::chat::computer::Screens>();
        let done = screen::run(&manager, agent, &screens, conversation_id, input).await;
        let asks = Asks {
            agent,
            conversation: conversation_id,
            nobody,
        };
        let notes = blocked(host, &config_dir, &manager, &asks).await;
        return with_notes(done, &notes);
    }
    let started =
        crate::chat::agents::machine::start_as(&config_dir, &manager, agent, &mut |_| {}, true)
            .await?;
    match started {
        MachineStart::Done {
            state: MachineState::Running,
        } => Ok("The machine is running. Take a screenshot to see it.".into()),
        MachineStart::Done {
            state: MachineState::Error { message },
        } => Err(ChatError::Invalid(format!(
            "The machine did not start: {message}"
        ))),
        MachineStart::Done { state } => Err(ChatError::Invalid(format!(
            "The machine did not start (it is {state:?})."
        ))),
        MachineStart::Refused { running } => Err(ChatError::Invalid(format!(
            "Two machines already run ({}), the most at once. Tell the user, who can stop one \
             from its agent's page.",
            running.join(", ")
        ))),
    }
}

/// The action's result with the network's sentences after it.
pub(super) fn with_notes(
    done: Result<String, ChatError>,
    notes: &str,
) -> Result<String, ChatError> {
    if notes.is_empty() {
        return done;
    }
    match done {
        Ok(text) => Ok(format!("{text} {notes}")),
        Err(e) => Err(ChatError::Invalid(format!("{e} {notes}"))),
    }
}

/// The card's tool: the domain, and every domain when several are asked about at once.
pub(crate) fn domain_tool() -> ChatTool {
    ChatTool {
        name: format!("{DOMAIN_CONNECTOR}__{DOMAIN_TOOL}"),
        description: "Let the agent's machine reach a domain that is not on its approved list."
            .into(),
        parameters: json!({ "type": "object", "properties": {
            "domain": { "type": "string" },
            "domains": { "type": "array", "items": { "type": "string" } }
        } }),
        connector_id: Some(DOMAIN_CONNECTOR.into()),
        tool_name: DOMAIN_TOOL.into(),
        read_only: false,
    }
}

/// Who the refused domains are asked about for: the agent, its chat, and whether anybody can
/// answer there.
pub(super) struct Asks<'a> {
    pub agent: &'a str,
    pub conversation: &'a str,
    pub nobody: bool,
}

/// The card's input for `domains`: the first as `domain`, which a one-domain card names, and
/// all of them when there are several.
pub(super) fn card_input(domains: &[String]) -> Value {
    match domains {
        [one] => json!({ "domain": one }),
        _ => json!({ "domain": domains.first(), "domains": domains }),
    }
}

/// Whether a run with nobody to answer waits on the card: only when the agent asks for it and
/// its schedule pauses for approval.
fn waits_when_nobody(host: &dyn Host, config_dir: &std::path::Path, asks: &Asks) -> bool {
    let wants = crate::chat::agents::find(config_dir, asks.agent)
        .and_then(|a| a.machine)
        .is_some_and(|m| m.wait_for_sites);
    wants && host.waits_for_approval(asks.conversation)
}

/// Asks the person once about the domains the machine was refused since the agent's last
/// action, or skips them in a run with nobody to answer, and says what happened, one sentence
/// per domain.
pub(super) async fn blocked(
    host: &dyn Host,
    config_dir: &std::path::Path,
    manager: &Manager<'_>,
    asks: &Asks<'_>,
) -> String {
    let net = &manager.machines.net;
    let agent = asks.agent;
    let pending = net.take_pending(agent);
    if pending.is_empty() {
        return String::new();
    }
    if asks.nobody && !waits_when_nobody(host, config_dir, asks) {
        for domain in &pending {
            net.refuse(agent, domain);
            net.skip(agent, asks.conversation, domain);
        }
        return pending
            .iter()
            .map(|d| skipped(d))
            .collect::<Vec<_>>()
            .join(" ");
    }
    let (tool, input, why) = (domain_tool(), card_input(&pending), Default::default());
    let said = cortex_tools::progress::waits(host.approve(&tool, &input, &why)).await;
    let mut notes = Vec::new();
    for domain in pending {
        let allowed = match said {
            ApprovalDecision::Once => net.allow_once(agent, &domain),
            ApprovalDecision::Always => {
                let change = DomainAction::Add;
                crate::chat::agents::machine::domain(config_dir, manager, agent, &domain, change)
                    .is_ok_and(|c| matches!(c, crate::chat::machines::DomainChange::Done { .. }))
            }
            ApprovalDecision::Deny => {
                net.refuse(agent, &domain);
                false
            }
        };
        notes.push(note(&domain, allowed));
    }
    notes.join(" ")
}

/// What the model is told about a domain skipped because nobody can approve it in this run.
pub(super) fn skipped(domain: &str) -> String {
    format!(
        "Your machine's network blocked {domain}: it is not on your approved domains, and nobody \
         can approve it during this run. Skip that site and go on without it; it is listed in the \
         run's report so the user can allow it for next time."
    )
}

/// What the model is told about one refused domain.
pub(super) fn note(domain: &str, allowed: bool) -> String {
    if allowed {
        format!(
            "Your machine's network blocked {domain}: it is not on your approved domains. The \
             user allowed it now: reload the page with ctrl+r (F5 does not work there) or open \
             the address again."
        )
    } else {
        format!(
            "Your machine's network blocked {domain}: it is not on your approved domains, and \
             the user did not allow it. Do not try that site again; if you cannot go on without \
             it, say so."
        )
    }
}

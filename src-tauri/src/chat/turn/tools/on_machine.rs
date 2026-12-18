//! A `computer` call on an agent's own machine (R6.4), and what its network refused meanwhile
//! (R6.12): `start_machine` starts the machine under the limit of two, anything else runs on its
//! screen, never the person's. Before a chat's first action, the machine's disk gets a restore
//! point if its setting asks for one (R6.13). After an action, each domain the machine's proxy refused since
//! the last one is put to the person on the chat's approval card, and the model is told in one
//! sentence what was blocked and what the person decided.
//!
//! Only the person approves a domain: the card is asked directly, never through the approval
//! mode, the Decisor or a chat's "Always allow", so Autonomous mode cannot approve one and an
//! unattended run (whose host has nobody to ask) leaves it blocked.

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
        let notes = blocked(host, &config_dir, &manager, agent).await;
        return with_notes(done, &notes);
    }
    match crate::chat::agents::machine::start(&config_dir, &manager, agent, &mut |_| {}).await? {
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

/// The card's tool: the domain is its only input.
pub(crate) fn domain_tool() -> ChatTool {
    ChatTool {
        name: format!("{DOMAIN_CONNECTOR}__{DOMAIN_TOOL}"),
        description: "Let the agent's machine reach a domain that is not on its approved list."
            .into(),
        parameters: json!({ "type": "object", "properties": { "domain": { "type": "string" } } }),
        connector_id: Some(DOMAIN_CONNECTOR.into()),
        tool_name: DOMAIN_TOOL.into(),
        read_only: false,
    }
}

/// Asks the person about each domain the machine was refused since the agent's last action, and
/// says what happened, one sentence per domain.
pub(super) async fn blocked(
    host: &dyn Host,
    config_dir: &std::path::Path,
    manager: &Manager<'_>,
    agent: &str,
) -> String {
    let net = &manager.machines.net;
    let mut notes = Vec::new();
    for domain in net.take_pending(agent) {
        let input = json!({ "domain": domain });
        let said = host.approve(&domain_tool(), &input, None).await;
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

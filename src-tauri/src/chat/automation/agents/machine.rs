//! An agent's machine (R6.3), seen from the agent: `Agent.machine` says it has one, and these
//! functions keep that field and the container in step. The container work is the toolkit's
//! [`Manager`]; here are the agent's side of it, the names in a refusal, the machine going with
//! the agent when the agent is deleted, and its network: the mode, the approved domains, and
//! the proxy that is given them while the machine runs (R6.12).

use std::path::Path;
use std::sync::Arc;

use cortex_machines::allowlist;
use cortex_machines::egress::MachineNetwork;

use super::{delete, find, load, Agent, AGENTS_FILE};
use crate::chat::error::ChatError;
use crate::chat::machines::image::ImageEvent;
use crate::chat::machines::lifecycle::{net_dir, Manager};
use crate::chat::machines::proxy::{Policy, Real};
use crate::chat::machines::{DomainAction, DomainChange, MachineConfig, MachineNetView};
use crate::chat::machines::{MachineStart, MachineState};

fn agent(config_dir: &Path, id: &str) -> Result<Agent, ChatError> {
    find(config_dir, id).ok_or_else(|| ChatError::Invalid("This agent no longer exists.".into()))
}

/// Records whether the agent has a machine, and its settings. The only writer of the field.
pub(crate) fn set_machine(
    config_dir: &Path,
    id: &str,
    machine: Option<MachineConfig>,
) -> Result<(), ChatError> {
    let mut agents = load(config_dir);
    let Some(agent) = agents.iter_mut().find(|a| a.id == id) else {
        return Err(ChatError::Invalid("This agent no longer exists.".into()));
    };
    agent.machine = machine;
    AGENTS_FILE.save(config_dir, &agents)?;
    Ok(())
}

pub(crate) async fn status(
    config_dir: &Path,
    manager: &Manager<'_>,
    id: &str,
) -> Result<MachineState, ChatError> {
    let agent = agent(config_dir, id)?;
    let state = manager.status(id, agent.machine.as_ref()).await;
    if state == MachineState::Running {
        // A machine that ran before the app started gets its proxy back.
        ensure_network(config_dir, manager, id, true);
    }
    Ok(state)
}

/// Gives the agent a machine: builds the image if it is missing (its steps go to `on_event`),
/// then makes the container. When nothing could be made, the agent is left without one.
pub(crate) async fn create(
    config_dir: &Path,
    manager: &Manager<'_>,
    id: &str,
    on_event: &mut (dyn FnMut(ImageEvent) + Send),
) -> Result<MachineState, ChatError> {
    let config = agent(config_dir, id)?.machine.unwrap_or_default();
    // Recorded first, so the page shows "building" while the image builds.
    set_machine(config_dir, id, Some(config.clone()))?;
    let state = manager.create(id, &config, on_event).await;
    if matches!(
        state,
        MachineState::Unavailable | MachineState::Error { .. }
    ) {
        set_machine(config_dir, id, None)?;
    }
    Ok(state)
}

/// Starts the agent's machine; a refusal names the agents whose machines run (a machine whose
/// agent is gone by its container's name).
pub(crate) async fn start(
    config_dir: &Path,
    manager: &Manager<'_>,
    id: &str,
    on_event: &mut (dyn FnMut(ImageEvent) + Send),
) -> Result<MachineStart, ChatError> {
    start_as(config_dir, manager, id, on_event, false).await
}

/// [`start`], asked by the agent itself (`by_agent`) or by the person.
pub(crate) async fn start_as(
    config_dir: &Path,
    manager: &Manager<'_>,
    id: &str,
    on_event: &mut (dyn FnMut(ImageEvent) + Send),
    by_agent: bool,
) -> Result<MachineStart, ChatError> {
    let Some(config) = agent(config_dir, id)?.machine else {
        return Err(ChatError::Invalid("This agent has no machine.".into()));
    };
    Ok(
        match manager.start_as(id, &config, on_event, by_agent).await {
            MachineStart::Refused { running } => MachineStart::Refused {
                running: names(config_dir, manager, &running),
            },
            done => {
                if done
                    == (MachineStart::Done {
                        state: MachineState::Running,
                    })
                {
                    ensure_network(config_dir, manager, id, true);
                }
                done
            }
        },
    )
}

/// The agents' names for these agent ids, in the same order.
fn names(config_dir: &Path, manager: &Manager<'_>, ids: &[String]) -> Vec<String> {
    let agents = load(config_dir);
    ids.iter()
        .map(|id| {
            agents
                .iter()
                .find(|a| &a.id == id)
                .map_or_else(|| manager.owner(id).container(), |a| a.name.clone())
        })
        .collect()
}

pub(crate) async fn stop(
    config_dir: &Path,
    manager: &Manager<'_>,
    id: &str,
) -> Result<MachineState, ChatError> {
    agent(config_dir, id)?;
    Ok(manager.stop(id).await)
}

/// Removes the machine, its container and its home, and the agent has none.
pub(crate) async fn destroy(
    config_dir: &Path,
    manager: &Manager<'_>,
    id: &str,
) -> Result<MachineState, ChatError> {
    agent(config_dir, id)?;
    let ending = manager.remove(id).await?;
    set_machine(config_dir, id, None)?;
    // Only now: while the agent still had a machine on record, it could make it again.
    ending.done();
    Ok(MachineState::None)
}

pub(super) fn machine_of(config_dir: &Path, id: &str) -> Result<MachineConfig, ChatError> {
    agent(config_dir, id)?
        .machine
        .ok_or_else(|| ChatError::Invalid("This agent has no machine.".into()))
}

/// Sets how the machine reaches the network. Leaving or entering "none" changes the container,
/// so it applies at the next start (turning it off also stops the proxy now); the rest applies
/// to the next request.
pub(crate) fn set_network(
    config_dir: &Path,
    manager: &Manager<'_>,
    id: &str,
    mode: MachineNetwork,
) -> Result<(), ChatError> {
    let mut config = machine_of(config_dir, id)?;
    config.network = mode;
    set_machine(config_dir, id, Some(config))?;
    ensure_network(config_dir, manager, id, false);
    Ok(())
}

/// Gives the agent's running machine its proxy with the agent's mode and list, or the running
/// proxy the new ones. With `start` false, only a proxy that already runs is updated.
pub(crate) fn ensure_network(config_dir: &Path, manager: &Manager<'_>, id: &str, start: bool) {
    let net = &manager.machines.net;
    let Some(agent) = find(config_dir, id) else {
        return;
    };
    let Some(config) = agent.machine else {
        net.close(id);
        return;
    };
    let policy = Policy {
        mode: config.network,
        domains: config.domains,
        name: agent.name,
    };
    let world = Arc::new(Real {
        config_dir: config_dir.to_path_buf(),
    });
    let dir = net_dir(&manager.net_root, id);
    // A machine that nobody may act on gets no new way out: its stop closed the last one, and may
    // have failed. Known until the proxy is there, so a stop asked meanwhile closes this one too.
    manager.machines.controls.while_known(id, |paused| {
        net.update(id, policy, dir, world, start && !paused);
    });
}

/// The machine's network as the page shows it.
pub(crate) fn network_view(
    config_dir: &Path,
    manager: &Manager<'_>,
    id: &str,
) -> Result<MachineNetView, ChatError> {
    let config = machine_of(config_dir, id)?;
    let seen = manager.machines.net.seen(id);
    Ok(MachineNetView {
        mode: config.network,
        domains: config.domains,
        blocked: seen.blocked,
        allowed_once: seen.once,
        wait_for_sites: config.wait_for_sites,
    })
}

/// Whether the agent's runs with nobody there wait on the card for a blocked site (change
/// `agent-computer-ux`), instead of skipping it for the report.
pub(crate) fn set_wait_for_sites(config_dir: &Path, id: &str, on: bool) -> Result<(), ChatError> {
    let mut config = machine_of(config_dir, id)?;
    config.wait_for_sites = on;
    set_machine(config_dir, id, Some(config))
}

/// Adds a domain to the agent's list, removes it, or allows it until the machine stops. What the
/// person typed is put in its written form first; an international name becomes `xn--`.
pub(crate) fn domain(
    config_dir: &Path,
    manager: &Manager<'_>,
    id: &str,
    raw: &str,
    action: DomainAction,
) -> Result<DomainChange, ChatError> {
    let mut config = machine_of(config_dir, id)?;
    let ascii = ascii(raw);
    let refused = |reason| Ok(DomainChange::Refused { reason });
    let written = match action {
        DomainAction::Add => match allowlist::add(&config.domains, &ascii) {
            Err(reason) => return refused(reason),
            Ok((written, list)) => {
                config.domains = list;
                written
            }
        },
        DomainAction::Remove | DomainAction::Once => match allowlist::entry(&ascii) {
            Err(reason) => return refused(reason),
            Ok(written) => written,
        },
    };
    let net = &manager.machines.net;
    match action {
        DomainAction::Add => {
            set_machine(config_dir, id, Some(config))?;
            net.forget_blocked(id, &written);
            ensure_network(config_dir, manager, id, false);
        }
        DomainAction::Remove => {
            config.domains.retain(|d| d != &written);
            set_machine(config_dir, id, Some(config))?;
            ensure_network(config_dir, manager, id, false);
        }
        DomainAction::Once => {
            // A wildcard is for the list, where the person sees it; once is one host.
            if written.starts_with("*.") {
                return refused(allowlist::EntryError::Invalid);
            }
            if !net.allow_once(id, &written) {
                return Err(ChatError::Invalid(
                    "The machine is not running, so there is nothing to allow now.".into(),
                ));
            }
        }
    }
    Ok(DomainChange::Done { domain: written })
}

/// A name in its ASCII form: an international domain (`bücher.de`) becomes `xn--bcher-kva.de`.
/// Anything else is left for [`allowlist::entry`] to judge.
fn ascii(raw: &str) -> String {
    let text = raw.trim();
    if text.is_ascii() {
        return text.to_string();
    }
    let lower = text.to_lowercase();
    let rest = ["https://", "http://"]
        .iter()
        .find_map(|s| lower.strip_prefix(s))
        .unwrap_or(&lower);
    let name = &rest[..rest.find(['/', '?', '#', ':']).unwrap_or(rest.len())];
    let (wild, name) = match name.strip_prefix("*.") {
        Some(name) => ("*.", name),
        None => ("", name),
    };
    match url::Host::parse(name) {
        Ok(url::Host::Domain(domain)) => format!("{wild}{domain}"),
        _ => text.to_string(),
    }
}

/// Deletes the agent and its machine (and, unless `keep_tasks`, its scheduled tasks). When
/// Podman answers but the machine cannot be removed, the agent stays, so nothing is left
/// running without an owner; when Podman cannot be reached at all, nothing can be removed and
/// the agent goes (its machine's labels let it be found later).
pub(crate) async fn delete_with_machine(
    config_dir: &Path,
    manager: &Manager<'_>,
    id: &str,
    keep_tasks: bool,
) -> Result<Vec<Agent>, ChatError> {
    let has_machine = find(config_dir, id).is_some_and(|a| a.machine.is_some());
    if !has_machine || !manager.runner.reachable() {
        // What runs where Podman cannot be reached has no way out through the app.
        let _ending = manager.let_nobody_act(id);
        return delete(config_dir, id, keep_tasks);
    }
    let ending = manager.remove(id).await.map_err(|e| {
        ChatError::Invalid(format!(
            "Its machine could not be removed, so the agent was kept: {e}"
        ))
    })?;
    let left = delete(config_dir, id, keep_tasks)?;
    ending.done();
    Ok(left)
}

#[cfg(test)]
mod tests;

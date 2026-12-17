//! An agent's machine (R6.3), seen from the agent: `Agent.machine` says it has one, and these
//! functions keep that field and the container in step. The container work is the toolkit's
//! [`Manager`]; here are the agent's side of it, the names in a refusal, and the machine going
//! with the agent when the agent is deleted.

use std::path::Path;

use super::{delete, find, load, Agent, AGENTS_FILE};
use crate::chat::error::ChatError;
use crate::chat::machines::image::ImageEvent;
use crate::chat::machines::lifecycle::{container_name, Manager};
use crate::chat::machines::{MachineConfig, MachineStart, MachineState};

fn agent(config_dir: &Path, id: &str) -> Result<Agent, ChatError> {
    find(config_dir, id).ok_or_else(|| ChatError::Invalid("This agent no longer exists.".into()))
}

/// Records whether the agent has a machine, and its settings. The only writer of the field.
pub(in crate::chat::automation) fn set_machine(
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
    Ok(manager.status(id, agent.machine.as_ref()).await)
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
    let Some(config) = agent(config_dir, id)?.machine else {
        return Err(ChatError::Invalid("This agent has no machine.".into()));
    };
    Ok(match manager.start(id, &config, on_event).await {
        MachineStart::Refused { running } => MachineStart::Refused {
            running: names(config_dir, &running),
        },
        done => done,
    })
}

/// The agents' names for these agent ids, in the same order.
fn names(config_dir: &Path, ids: &[String]) -> Vec<String> {
    let agents = load(config_dir);
    ids.iter()
        .map(|id| {
            agents
                .iter()
                .find(|a| &a.id == id)
                .map_or_else(|| container_name(id), |a| a.name.clone())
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
    manager.destroy(id).await?;
    set_machine(config_dir, id, None)?;
    Ok(MachineState::None)
}

/// Lets the machine reach the internet, or not. Applies the next time it starts.
pub(crate) fn set_network(config_dir: &Path, id: &str, on: bool) -> Result<(), ChatError> {
    let Some(mut config) = agent(config_dir, id)?.machine else {
        return Err(ChatError::Invalid("This agent has no machine.".into()));
    };
    config.network = on;
    set_machine(config_dir, id, Some(config))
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
    if has_machine && manager.runner.reachable() {
        manager.destroy(id).await.map_err(|e| {
            ChatError::Invalid(format!(
                "Its machine could not be removed, so the agent was kept: {e}"
            ))
        })?;
    }
    delete(config_dir, id, keep_tasks)
}

#[cfg(test)]
mod tests;

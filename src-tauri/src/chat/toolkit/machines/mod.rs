//! The agents' machines (roadmap R6, report 07 §6.9): a container per agent with a screen the
//! agent drives and the person watches. Finding the engine is `cortex_machines`'s; this folder is
//! the part that runs it: the machines' image ([`image`]), their life cycle ([`lifecycle`]), the
//! screen an agent drives inside its machine ([`screen`]), the live view of that screen the
//! person watches ([`stream`]) and who holds the machine, the agent or the person ([`control`]).

pub mod control;
pub mod image;
pub mod lifecycle;
pub mod screen;
pub mod stream;

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

/// An agent's machine settings (`Agent.machine`): present when the agent has a machine.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct MachineConfig {
    /// The machine may reach the internet. Off for a new machine (decision C8: in R6 a machine
    /// starts without network); applies the next time it starts.
    #[serde(default)]
    pub network: bool,
}

/// Where an agent's machine stands, as its page shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "state")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum MachineState {
    /// The agent has no machine.
    None,
    /// Podman cannot be reached (not installed, or not Linux).
    Unavailable,
    /// Its image is being built before the machine can be made.
    Building,
    Stopped,
    Running,
    Error {
        message: String,
    },
}

/// What starting a machine did: started (or failed, in `state`), or refused because the limit
/// of running machines is reached, naming the agents whose machines run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "outcome")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum MachineStart {
    Done { state: MachineState },
    Refused { running: Vec<String> },
}

/// The machines while the app runs (`state.part::<Machines>()`): one change at a time, so two
/// starts cannot both pass the limit, and which agents wait for the image. What the machines are
/// is never kept here: Podman's labels say it (see [`lifecycle`]).
#[derive(Default)]
pub struct Machines {
    changing: tokio::sync::Mutex<()>,
    building: std::sync::Mutex<HashSet<String>>,
    /// The live screens open now (R6.5).
    streams: stream::Streams,
    /// Who holds each machine (R6.6).
    controls: control::Controls,
}

impl Machines {
    fn is_building(&self, agent: &str) -> bool {
        self.building
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .contains(agent)
    }

    fn set_building(&self, agent: &str, on: bool) {
        let mut set = self.building.lock().unwrap_or_else(|e| e.into_inner());
        if on {
            set.insert(agent.to_string());
        } else {
            set.remove(agent);
        }
    }
}

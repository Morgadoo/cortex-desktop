//! The agents' machines (roadmap R6, report 07 §6.9): a container per agent with a screen the
//! agent drives and the person watches. Finding the engine is `cortex_machines`'s; this folder is
//! the part that runs it: the machines' image ([`image`]), their life cycle ([`lifecycle`]), the
//! screen an agent drives inside its machine ([`screen`]), the live view of that screen the
//! person watches ([`stream`]), who holds the machine, the agent or the person ([`control`]),
//! the proxy that is a machine's only way out ([`proxy`], R6.12), and the restore points of its
//! disk ([`snapshots`], R6.13).

pub mod control;
pub mod image;
pub mod lifecycle;
pub mod proxy;
pub mod screen;
pub mod snapshots;
pub mod stream;

use std::collections::HashSet;

use cortex_machines::egress::MachineNetwork;
use serde::{Deserialize, Deserializer, Serialize};

pub(crate) const HOST_TOOLS_UNAVAILABLE: &str = "Web and Files are unavailable because they run on your computer. The agent can use its own browser and files through its screen.";

/// Web and Files have no guest implementation. Match the entire connector namespace,
/// including future actions, as well as the separate built-ins (R6.27b).
pub(crate) fn host_only_tool(name: &str) -> bool {
    use crate::chat::{tool_names, webpage};
    matches!(
        name,
        tool_names::WEB_SEARCH
            | tool_names::VIDEO_EVIDENCE
            | tool_names::READ_DOCUMENT
            | webpage::BROWSER_VIEW
            | webpage::BROWSER_ACT
    ) || name.starts_with("browser__")
        || name.starts_with("filesystem__")
}

/// An agent's machine settings (`Agent.machine`): present when the agent has a machine.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct MachineConfig {
    /// How the machine reaches the network, always through the app's proxy (R6.12). A new
    /// machine has approved domains only, and none yet (decision C8). "none" cuts the network
    /// at once; leaving it applies the next time the machine starts; the rest at the next
    /// request.
    #[serde(default, deserialize_with = "network_mode")]
    #[schemars(with = "String")]
    pub network: MachineNetwork,
    /// The approved domains, each `example.com` or `*.example.com` (`cortex_machines::allowlist`).
    #[serde(default)]
    pub domains: Vec<String>,
    /// When the app makes restore points of the machine's disk by itself, and how many it
    /// keeps (R6.13).
    #[serde(default)]
    #[schemars(with = "serde_json::Value")]
    pub restore: cortex_machines::snapshots::RestoreSettings,
    /// In a run with nobody to answer whose schedule pauses for approval, wait on the card when
    /// a site is blocked instead of skipping it (change `agent-computer-ux`; advanced, off).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub wait_for_sites: bool,
}

/// Reads the mode, and R6.3's switch as it was stored (`true`: approved domains, so still none
/// reachable; `false`: no network). Anything else reads as no network. No migration: the
/// project has no users yet, and this only keeps an old file readable.
fn network_mode<'de, D: Deserializer<'de>>(d: D) -> Result<MachineNetwork, D::Error> {
    Ok(match serde_json::Value::deserialize(d)? {
        serde_json::Value::Bool(true) => MachineNetwork::Approved,
        other => serde_json::from_value(other).unwrap_or(MachineNetwork::None),
    })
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

/// An agent machine's network as its page shows it (R6.12).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct MachineNetView {
    pub mode: MachineNetwork,
    /// The approved domains.
    pub domains: Vec<String>,
    /// Refused recently while the machine runs, newest first.
    pub blocked: Vec<String>,
    /// Allowed until the machine stops.
    pub allowed_once: Vec<String>,
    /// Whether a run with nobody there waits on the card for a blocked site
    /// ([`MachineConfig::wait_for_sites`]).
    pub wait_for_sites: bool,
}

/// A change to an agent's approved domains.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum DomainAction {
    /// Onto the list ("Permitir sempre", "Adicionar", a preset).
    Add,
    /// Off the list.
    Remove,
    /// Until the machine stops ("Permitir uma vez").
    Once,
}

/// What a change to the list did: the domain in its written form, or why it was refused.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "outcome")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum DomainChange {
    Done {
        domain: String,
    },
    Refused {
        reason: cortex_machines::allowlist::EntryError,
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
    pub(crate) changing: tokio::sync::Mutex<()>,
    building: std::sync::Mutex<HashSet<String>>,
    /// The live screens open now (R6.5).
    streams: stream::Streams,
    /// Who holds each machine (R6.6).
    pub(crate) controls: control::Controls,
    /// Each running machine's proxy (R6.12).
    pub(crate) net: proxy::Net,
    /// The chats whose first action already got its restore point (R6.13).
    pub(crate) pointed: snapshots::Chats,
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

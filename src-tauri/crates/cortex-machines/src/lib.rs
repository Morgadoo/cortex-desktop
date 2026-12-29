//! The machines agents work in (roadmap R6, report 07 §6.9). Like `cortex-kernel`, it needs no
//! window: what can be decided without one lives here, and the app crate runs it.
//!
//! Today it finds the container engine, Podman or Docker, for the Ligação "Podman / Docker" and
//! the agent workbench: [`detect`] looks (its socket, its command line, the host's command line
//! from inside a Flatpak or toolbox), [`parse`] reads what they print, and [`status`] turns that
//! into one state and one next step. [`task_shell`] builds the isolated command line a code
//! task's shell commands run with (R6.9), and [`rfb`] holds the rules of the agent's live screen
//! (R6.5): who may open it and which viewer bytes may reach the machine. [`policy`] decides who
//! holds an agent's machine, the agent or the person, and the review pause (R6.6). [`egress`] and
//! [`allowlist`] are the rules of a machine's only way out, the app's proxy, and of the domains
//! the person approved for it (R6.12). [`snapshots`] holds the rules of a machine's restore
//! points: their names and labels, retention, and the space a copy needs (R6.13).

pub mod allowlist;
pub mod detect;
pub mod egress;
pub mod parse;
pub mod policy;
pub mod rfb;
pub mod snapshots;
pub mod status;
pub mod task_shell;
#[cfg(any(test, feature = "test-utils"))]
pub mod testing;

use serde::{Deserialize, Serialize};

/// A container engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum Engine {
    Podman,
    Docker,
}

impl Engine {
    /// Its command.
    pub fn program(self) -> &'static str {
        match self {
            Engine::Podman => "podman",
            Engine::Docker => "docker",
        }
    }
}

/// How the engine was reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum Via {
    /// Its API socket.
    Socket,
    /// Its command, here.
    Cli,
    /// The host's command, from inside a Flatpak, toolbox or distrobox.
    Host,
}

/// Which engine to use when both are there: the setting "Motor de contentores".
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum Preference {
    /// Podman first (rootless by default, what the workbench and the machines use), then Docker.
    #[default]
    Auto,
    Podman,
    Docker,
}

impl Preference {
    /// The engines to look for, in order.
    pub fn engines(self) -> &'static [Engine] {
        match self {
            Preference::Auto => &[Engine::Podman, Engine::Docker],
            Preference::Podman => &[Engine::Podman],
            Preference::Docker => &[Engine::Docker],
        }
    }
}

/// Detects the engine with this process's environment and says what the Ligação shows.
/// Blocks for up to a few seconds per place asked: run it off the async runtime.
pub fn check(preference: Preference) -> status::ContainersStatus {
    let env = detect::Env::current();
    let outcomes = detect::detect(&env, preference);
    status::summarize(&outcomes, preference, detect::Os::current(), env.flatpak)
}

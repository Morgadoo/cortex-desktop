//! Work that runs without a prompt: agents and their organisation, the agent market, scheduled tasks and what their runs leave, workflows, skills and plugins, the artifact lifecycle, evals, and polling code tasks' pull requests.
//!
//! Each module is re-exported from `chat`, so it is also reachable as `crate::chat::<module>`.

pub mod agent_market;
pub mod agents;
pub mod evals;
pub mod history;
pub mod learning;
pub mod lifecycle;
pub mod org;
pub mod plugins;
pub mod pr_watch;
pub mod run_results;
pub mod skill_catalog;
pub mod skill_manifest;
pub mod skills;
pub mod tasks;
pub mod workflows;

// Version history with the stores that keep versions (cortex_store::versions, history).
#[cfg(test)]
mod versions_tests;

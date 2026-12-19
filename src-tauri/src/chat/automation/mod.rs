//! Work that runs without a prompt: agents and their organisation, scheduled tasks and what their runs leave, workflows, skills, the artifact lifecycle, evals, polling code tasks' pull requests, and the registry of runs that other processes follow.
//!
//! Each module is re-exported from `chat`, so it is also reachable as `crate::chat::<module>`.

pub(crate) mod activity_days;
pub mod agents;
pub mod evals;
pub mod history;
pub mod learning;
#[cfg(feature = "self-improvement")]
pub mod lifecycle;
pub mod live_runs;
pub mod org;
pub mod pr_watch;
pub mod run_results;
pub mod skill_manifest;
pub mod skills;
pub mod tasks;
pub mod workflows;

// Version history with the stores that keep versions (cortex_store::versions, history).
#[cfg(test)]
mod versions_tests;

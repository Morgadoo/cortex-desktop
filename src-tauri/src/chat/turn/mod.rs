//! One turn of the assistant: the engine and its tool handlers, the host seam, tool dispatch and built-ins, deferred tools, sub-agents, code tasks' turns under their limit, hooks, the session's scope, the privacy filter, context, the prompt and traces.
//!
//! Each module is re-exported from `chat`, so it is also reachable as `crate::chat::<module>`.

pub(crate) mod app_calls;
mod approval_risk;
pub mod builtins;
pub mod context;
pub(super) mod deferred;
pub mod engine;
pub mod external_turn;
pub mod headless_host;
pub mod hooks;
pub mod host;
pub mod prompt;
pub(super) mod scope;
pub(crate) mod shared_budget;
pub(crate) mod state_cache;
pub mod subagents;
pub mod task_slots;
pub mod tools;

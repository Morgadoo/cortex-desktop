//! The models a turn can use: providers and their catalogues, profiles, routing, the Decisor, the built-in runtime, coding-agent back ends, and the arena.
//!
//! Each module is re-exported from `chat`, so it is also reachable as `crate::chat::<module>`.

pub mod acp;
pub mod agent_cli;
pub mod agent_process;
pub mod arena;
pub mod artifact_gate;
pub mod batched_qwen2;
pub mod connect;
pub mod decisor;
pub mod key_check;
pub mod local_models;
pub mod privacy;
pub mod profiles;
pub mod providers;
pub mod router;

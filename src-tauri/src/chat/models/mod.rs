//! The models a turn can use: providers and their catalogues, profiles, routing, the Decisor, the built-in runtime, and coding-agent back ends.
//!
//! Each module is re-exported from `chat`, so it is also reachable as `crate::chat::<module>`.

pub mod acp;
pub mod acp_registry;
pub mod agent_cli;
pub mod agent_process;
pub mod artifact_gate;
pub mod connect;
pub mod decisor;
pub mod egress;
pub mod image_reader;
pub mod key_check;
pub mod last_calls;
pub mod local_models;
pub(crate) mod own_server;
pub mod pricing;
pub mod privacy;
pub mod profiles;
pub mod providers;
pub mod router;

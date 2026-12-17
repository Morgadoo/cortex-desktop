//! The agents' machines (roadmap R6, report 07 §6.9): a container per agent with a screen the
//! agent drives and the person watches. Finding the engine is `cortex_machines`'s; this folder is
//! the part that runs it. Today it holds the machines' image ([`image`]); creating and running
//! machines comes with R6.3.

pub mod image;

//! Candle's chat engine, compiled only with the `local-models` feature (R8.7): where
//! `llama-server` cannot be had, the older chat models (Qwen 2.5, Qwen 3, SmolLM2) run in-process
//! on the processor, behind a small OpenAI-compatible endpoint on 127.0.0.1, with a short brief
//! and no tools. The canon keeps candle only for Whisper, so the default build leaves this out and
//! a built-in chat model there needs `llama-server`.

use super::*;
use serde_json::{json, Value};
use std::sync::Arc;

mod batched_qwen2;
mod endpoint;
mod generation;

pub(in crate::chat) use endpoint::brief;
pub(in crate::chat::models) use endpoint::endpoint;
pub(in crate::chat::models) use generation::{unload, CONTEXT};

/// What candle's chat engine has running: the weights in memory and the requests for them.
#[derive(Default)]
pub(super) struct CandleChat {
    /// The chat model in memory; fair, so requests take turns in arrival order.
    loaded: parking_lot::FairMutex<Option<generation::Loaded>>,
    /// Requests waiting for the runtime's thread, and the signal that one arrived.
    pending: (
        Mutex<std::collections::VecDeque<generation::Job>>,
        std::sync::Condvar,
    ),
    /// Requests waiting for or using the processor.
    queued: std::sync::atomic::AtomicUsize,
}

#[cfg(test)]
mod tests;

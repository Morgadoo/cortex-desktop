//! Context management: the `cortex-kernel` crate's `context` module, and the size of the context
//! of this computer's own models, which that crate does not know.

pub use cortex_kernel::context::*;

use crate::chat::local_models;

/// The tokens one request to `reference` may hold. The catalogue of services does not list the
/// built-in models and answers 128,000 for them, so a chat was only summarised long after their
/// server had begun to refuse it.
pub fn context_window(reference: &str) -> u64 {
    if local_models::is_built_in(reference) {
        local_models::built_in_window()
    } else {
        crate::chat::providers::listed_window(reference).unwrap_or(DEFAULT_WINDOW)
    }
}

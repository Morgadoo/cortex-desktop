//! Whether a tool call has begun: every gate let it through. Who stops a call can then say whether
//! it may have done something.

use std::future::Future;
use std::sync::{Arc, OnceLock};

tokio::task_local! {
    static CALL: Progress;
}

/// How far one call got. It outlives the call, which Stop drops.
#[derive(Clone, Default)]
pub struct Progress(Arc<OnceLock<()>>);

impl Progress {
    /// Runs `call` as the one this follows.
    pub async fn of<F: Future>(&self, call: F) -> F::Output {
        CALL.scope(self.clone(), call).await
    }

    pub fn begun(&self) -> bool {
        self.0.get().is_some()
    }
}

/// The call of this task passed its last gate: from here on it may act.
pub fn begins() {
    let _ = CALL.try_with(|call| call.0.set(()));
}

//! Reading ahead (R5.20): the chat model's server reads what the person's message will start
//! with while they write it. Reading the instructions and tools is what a first answer waits for,
//! up to minutes on a processor; the server keeps what it read, so the message then costs only
//! its own words.
//!
//! It is the least of the server's work: anything else asked of the model ends it first
//! ([`give_way`]), and it never takes another model's place.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Mutex;

use rig_core::completion::CompletionRequest;

use super::*;
use crate::chat::error::ChatError;

/// Memory that must stay free after a model is loaded for this, in MB.
const SPARE_MB: u64 = 2_048;

#[derive(Default)]
pub(super) struct Ahead(Mutex<State>);

#[derive(Default)]
struct State {
    /// Counts the times something else asked for the model.
    asked: u64,
    reading: Option<tokio::task::AbortHandle>,
    /// The key of the server that read them, new at each start, and the requests it read.
    server: String,
    read: Vec<u64>,
}

impl Ahead {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn give_way(&self) {
        let mut state = self.state();
        state.asked += 1;
        if let Some(reading) = state.reading.take() {
            // Closes the connection: the server stops, and keeps the part it has read.
            reading.abort();
        }
    }

    /// Runs `read` on its own, unless something else asked for the model since `asked`, or
    /// `server` was already given this `request`.
    fn start(
        &self,
        asked: u64,
        server: &str,
        request: u64,
        read: impl std::future::Future<Output = ()> + Send + 'static,
    ) -> Option<tokio::task::JoinHandle<()>> {
        let mut state = self.state();
        if state.asked != asked {
            return None;
        }
        if state.server != server {
            state.server = server.to_string();
            state.read.clear();
        }
        if state.read.contains(&request) {
            return None;
        }
        state.read.push(request);
        let task = tokio::spawn(read);
        if let Some(before) = state.reading.replace(task.abort_handle()) {
            before.abort();
        }
        Some(task)
    }
}

/// Something else is about to ask the chat model: reading ahead ends now.
pub(crate) fn give_way() {
    LOCAL_MODELS.ahead.give_way();
}

/// Whether the model `reference` may read ahead now: a chat model on this computer that no turn
/// is using, and either loaded or with room to load it beside whatever else is.
pub(in crate::chat) fn may_read_ahead(reference: &str) -> bool {
    let Some((id, root)) = is_built_in(reference)
        .then(|| reference.split_once('/').map(|(_, id)| id))
        .flatten()
        .zip(root().ok())
    else {
        return false;
    };
    if LOCAL_MODELS.gpu.pinned(gpu::Owner::Chat) || !installed(&root, id) {
        return false;
    }
    if LOCAL_MODELS.sidecar.serving().is_some_and(|(m, _)| m == id) {
        return true;
    }
    let Some(e) = entry(id) else { return false };
    let projector = std::fs::metadata(root.join(id).join("mmproj.gguf"));
    let needs = u64::from(e.size_mb) + projector.map_or(0, |f| f.len() / 1_000_000);
    // Never downloads the server either.
    runtime::locate(&root).is_some()
        && LOCAL_MODELS.gpu.idle()
        && device::detect::free_ram_mb().is_some_and(|free| u64::from(free) >= needs + SPARE_MB)
}

/// Has the server of `reference` read `call`, loading the model if needed, and returns when it
/// has or when it had to give way. Nothing of the reply is kept.
pub(in crate::chat) async fn read_ahead(
    reference: &str,
    call: CompletionRequest,
) -> Result<(), ChatError> {
    let asked = LOCAL_MODELS.ahead.state().asked;
    let mut hasher = DefaultHasher::new();
    serde_json::to_string(&call)
        .map_err(ChatError::internal)?
        .hash(&mut hasher);
    let request = hasher.finish();
    let model = server::connect_quietly(reference).await?;
    let Some((_, endpoint)) = LOCAL_MODELS.sidecar.serving() else {
        return Ok(());
    };
    let reading = LOCAL_MODELS
        .ahead
        .start(asked, &endpoint.key, request, async move {
            let started = std::time::Instant::now();
            match model.call(call).await {
                Ok(_) => log::info!("read ahead in {:.1} s", started.elapsed().as_secs_f64()),
                Err(e) => log::debug!("could not read ahead: {e}"),
            }
        });
    if let Some(reading) = reading {
        // An abort is the usual end.
        let _ = reading.await;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    /// A read that never ends by itself, counted when it starts and when it is dropped.
    struct Reads {
        begun: Arc<AtomicUsize>,
        dropped: Arc<AtomicUsize>,
    }

    impl Reads {
        fn new() -> Self {
            Reads {
                begun: Default::default(),
                dropped: Default::default(),
            }
        }

        fn endless(&self) -> impl std::future::Future<Output = ()> + Send + 'static {
            struct Dropped(Arc<AtomicUsize>);
            impl Drop for Dropped {
                fn drop(&mut self) {
                    self.0.fetch_add(1, Ordering::SeqCst);
                }
            }
            let (begun, dropped) = (self.begun.clone(), Dropped(self.dropped.clone()));
            async move {
                let _dropped = dropped;
                begun.fetch_add(1, Ordering::SeqCst);
                std::future::pending::<()>().await
            }
        }

        fn counts(&self) -> (usize, usize) {
            (
                self.begun.load(Ordering::SeqCst),
                self.dropped.load(Ordering::SeqCst),
            )
        }
    }

    #[tokio::test]
    async fn a_real_request_ends_the_reading_at_once() {
        let (ahead, reads) = (Ahead::default(), Reads::new());
        let asked = ahead.state().asked;
        let reading = ahead.start(asked, "key", 1, reads.endless()).unwrap();
        tokio::task::yield_now().await;
        assert_eq!(reads.counts(), (1, 0));
        ahead.give_way();
        assert!(reading.await.unwrap_err().is_cancelled());
        assert_eq!(reads.counts(), (1, 1));
    }

    #[tokio::test]
    async fn a_message_sent_while_the_model_loads_leaves_nothing_to_read() {
        let (ahead, reads) = (Ahead::default(), Reads::new());
        let asked = ahead.state().asked;
        // The message came while the model was loading for the read.
        ahead.give_way();
        assert!(ahead.start(asked, "key", 1, reads.endless()).is_none());
        assert_eq!(reads.counts().0, 0);
    }

    #[tokio::test]
    async fn the_same_request_is_read_once_per_server_start() {
        let (ahead, reads) = (Ahead::default(), Reads::new());
        let start = |server: &str, request| {
            let asked = ahead.state().asked;
            ahead.start(asked, server, request, async {}).is_some()
        };
        assert!(start("key", 1));
        assert!(!start("key", 1));
        // Also after it gave way: the message that ended it read the rest.
        ahead.give_way();
        assert!(!start("key", 1));
        assert!(start("key", 2));
        assert!(!start("key", 1));
        assert!(start("another start", 1));
        drop(reads);
    }

    #[tokio::test]
    async fn a_new_request_replaces_the_one_being_read() {
        let (ahead, reads) = (Ahead::default(), Reads::new());
        let asked = ahead.state().asked;
        let first = ahead.start(asked, "key", 1, reads.endless()).unwrap();
        let _second = ahead.start(asked, "key", 2, reads.endless()).unwrap();
        assert!(first.await.unwrap_err().is_cancelled());
    }

    #[test]
    fn only_a_model_here_may_read_ahead() {
        assert!(!may_read_ahead("openai/gpt-5.5"));
        assert!(!may_read_ahead("ollama/qwen3"));
        // Not downloaded.
        assert!(!may_read_ahead("local/qwen3.5-9b"));
    }
}

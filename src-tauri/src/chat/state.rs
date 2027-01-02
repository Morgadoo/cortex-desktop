//! Turns in flight and questions waiting for the user: the state the chat commands share.

use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use tokio::sync::{oneshot, watch};

/// Turns in flight and questions waiting for the user, shared by the commands.
#[derive(Default)]
pub struct ChatState {
    /// Conversation id → the sender that stops its running turn.
    running: Mutex<HashMap<String, watch::Sender<bool>>>,
    /// `ask_user` call id → where the user's answer goes.
    questions: Mutex<HashMap<String, oneshot::Sender<String>>>,
    /// Conversation id → messages sent while its turn was running, and whether the person wrote each.
    steering: Mutex<HashMap<String, Vec<(String, bool)>>>,
    /// Conversation id → what its running turn has streamed so far, so a window that opens (or
    /// reloads) during the turn shows it all, not only what comes next.
    replay: Mutex<HashMap<String, Vec<serde_json::Value>>>,
    /// Agent-to-agent messages in flight, so a loop of agents messaging each other stops.
    message_depth: AtomicUsize,
    /// Tools' vectors by embedding model and text, for finding tools by meaning.
    tool_vectors: Mutex<HashMap<String, Vec<f32>>>,
    /// Library id → held while it is synced: two syncs at once delete texts that the other names.
    syncs: Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
    /// What other modules keep while the app runs, one value per type: see [`ChatState::part`].
    parts: Mutex<HashMap<TypeId, Arc<dyn Any + Send + Sync>>>,
}

impl ChatState {
    /// Starts one agent-to-agent message; `None` when `limit` are already in flight. The depth is
    /// given back when the returned guard drops.
    pub(super) fn enter_message(&self, limit: usize) -> Option<MessageDepth<'_>> {
        if self.message_depth.fetch_add(1, Ordering::SeqCst) >= limit {
            self.message_depth.fetch_sub(1, Ordering::SeqCst);
            return None;
        }
        Some(MessageDepth(&self.message_depth))
    }

    /// Tools' vectors by embedding model and text, so each tool is embedded once.
    pub(crate) fn tool_vectors(&self) -> &Mutex<HashMap<String, Vec<f32>>> {
        &self.tool_vectors
    }

    pub(crate) async fn syncing(&self, id: &str) -> tokio::sync::OwnedMutexGuard<()> {
        let one = Arc::clone(Self::lock(&self.syncs).entry(id.into()).or_default());
        one.lock_owned().await
    }

    /// The state a module keeps while the app runs (its running commands, a cache), made on first
    /// use. Each module names its own type, so the value belongs to this `ChatState` (the app's,
    /// or a test's) rather than to the process, and nothing outside the module can reach it.
    pub(crate) fn part<T: Default + Send + Sync + 'static>(&self) -> Arc<T> {
        let part = Self::lock(&self.parts)
            .entry(TypeId::of::<T>())
            .or_insert_with(|| Arc::new(T::default()))
            .clone();
        part.downcast::<T>()
            .unwrap_or_else(|_| unreachable!("parts are keyed by their type"))
    }

    fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
        mutex
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Registers a turn for `conversation`; `None` when one is already running.
    pub(crate) fn begin(&self, conversation: &str) -> Option<watch::Receiver<bool>> {
        let mut running = Self::lock(&self.running);
        if running.contains_key(conversation) {
            return None;
        }
        let (tx, rx) = watch::channel(false);
        running.insert(conversation.to_string(), tx);
        Some(rx)
    }

    /// Runs `change` unless `conversation` is answering; `None` then. No turn starts meanwhile, so
    /// `change` only does a file's reads and writes.
    pub(super) fn unless_running<T>(
        &self,
        conversation: &str,
        change: impl FnOnce() -> T,
    ) -> Option<T> {
        let running = Self::lock(&self.running);
        (!running.contains_key(conversation)).then(change)
    }

    /// Ends the turn of `conversation`. Guidance it did not take goes with it: the window still
    /// has it, and must be the one to send it, not a later turn.
    pub(crate) fn finish(&self, conversation: &str) {
        let mut running = Self::lock(&self.running);
        running.remove(conversation);
        Self::lock(&self.steering).remove(conversation);
    }

    /// Keep a cancellation target across a wait even if another turn takes over the chat.
    pub(super) fn turn_sender(&self, conversation: &str) -> Option<watch::Sender<bool>> {
        Self::lock(&self.running).get(conversation).cloned()
    }

    pub(crate) fn cancel(&self, conversation: &str) -> bool {
        match Self::lock(&self.running).get(conversation) {
            Some(tx) => tx.send(true).is_ok(),
            None => false,
        }
    }

    /// Queues guidance for a running turn; false when nothing is running.
    pub(crate) fn steer(&self, conversation: &str, text: String, own: bool) -> bool {
        // Held until the text is in, so that the end of the turn cannot come in between.
        let running = Self::lock(&self.running);
        if !running.contains_key(conversation) {
            return false;
        }
        Self::lock(&self.steering)
            .entry(conversation.to_string())
            .or_default()
            .push((text, own));
        true
    }

    /// The guidance waiting for a turn, removed from the queue.
    pub(super) fn take_steering(&self, conversation: &str) -> Vec<(String, bool)> {
        Self::lock(&self.steering)
            .remove(conversation)
            .unwrap_or_default()
    }

    pub(super) fn has_steering(&self, conversation: &str) -> bool {
        Self::lock(&self.steering)
            .get(conversation)
            .is_some_and(|v| !v.is_empty())
    }

    pub(super) fn running_chats(&self) -> Vec<String> {
        Self::lock(&self.running).keys().cloned().collect()
    }

    pub(super) fn is_running(&self, conversation: &str) -> bool {
        Self::lock(&self.running).contains_key(conversation)
    }

    /// Keeps a streamed event for replay: a new turn starts afresh, an ended one is forgotten,
    /// and text pieces in a row are joined so the buffer stays small.
    pub(crate) fn record(&self, event: &serde_json::Value) {
        let Some(id) = event
            .get("conversationId")
            .and_then(serde_json::Value::as_str)
        else {
            return;
        };
        let kind = event
            .get("type")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default();
        let mut replay = Self::lock(&self.replay);
        match kind {
            "started" => {
                replay.insert(id.to_string(), vec![event.clone()]);
            }
            "done" | "error" => {
                replay.remove(id);
            }
            "title" | "usage" | "notebook" => {}
            _ => {
                let events = replay.entry(id.to_string()).or_default();
                // Only how much of the call there is now, not each step on the way.
                if kind == "toolPending" && events.last().is_some_and(|last| last["type"] == kind) {
                    events.pop();
                }
                if let (Some(last), Some(text)) = (
                    events.last_mut(),
                    event.get("text").and_then(serde_json::Value::as_str),
                ) {
                    if last.get("type").and_then(serde_json::Value::as_str) == Some(kind)
                        && matches!(kind, "text" | "reasoning")
                    {
                        let joined = format!(
                            "{}{text}",
                            last.get("text")
                                .and_then(serde_json::Value::as_str)
                                .unwrap_or_default()
                        );
                        last["text"] = serde_json::Value::String(joined);
                        return;
                    }
                }
                if events.len() < 5_000 {
                    events.push(event.clone());
                }
            }
        }
    }

    /// What a running turn has streamed so far.
    pub(crate) fn replay(&self, conversation: &str) -> Vec<serde_json::Value> {
        if !self.is_running(conversation) {
            return Vec::new();
        }
        Self::lock(&self.replay)
            .get(conversation)
            .cloned()
            .unwrap_or_default()
    }

    pub(crate) fn ask(&self, call_id: &str) -> oneshot::Receiver<String> {
        let (tx, rx) = oneshot::channel();
        Self::lock(&self.questions).insert(call_id.to_string(), tx);
        rx
    }

    pub(crate) fn answer(&self, call_id: &str, answer: String) -> bool {
        match Self::lock(&self.questions).remove(call_id) {
            Some(tx) => tx.send(answer).is_ok(),
            None => false,
        }
    }

    pub(super) fn forget_question(&self, call_id: &str) {
        Self::lock(&self.questions).remove(call_id);
    }
}

/// One agent-to-agent message in flight; see [`ChatState::enter_message`].
pub struct MessageDepth<'a>(&'a AtomicUsize);

impl Drop for MessageDepth<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_part_is_made_once_and_kept() {
        #[derive(Default)]
        struct Counter(std::sync::atomic::AtomicUsize);
        let state = ChatState::default();
        state
            .part::<Counter>()
            .0
            .fetch_add(2, std::sync::atomic::Ordering::SeqCst);
        assert_eq!(
            state
                .part::<Counter>()
                .0
                .load(std::sync::atomic::Ordering::SeqCst),
            2
        );
        // Another state has its own.
        assert_eq!(
            ChatState::default()
                .part::<Counter>()
                .0
                .load(std::sync::atomic::Ordering::SeqCst),
            0
        );
    }

    #[test]
    fn a_running_turn_can_be_replayed() {
        use serde_json::json;
        let state = ChatState::default();
        let _rx = state.begin("c").unwrap();
        state.record(&json!({"type": "started", "conversationId": "c"}));
        state.record(&json!({"type": "text", "conversationId": "c", "text": "Hel"}));
        state.record(&json!({"type": "text", "conversationId": "c", "text": "lo"}));
        state.record(&json!({"type": "toolCall", "conversationId": "c", "name": "web_search"}));
        state.record(&json!({"type": "text", "conversationId": "c", "text": "!"}));
        let r = state.replay("c");
        assert_eq!(r.len(), 4);
        assert_eq!(r[1]["text"], "Hello");
        state.record(&json!({"type": "done", "conversationId": "c"}));
        assert!(state.replay("c").is_empty());
        assert!(state.replay("other").is_empty());
    }

    #[test]
    fn a_growing_call_is_replayed_once() {
        use serde_json::json;
        let state = ChatState::default();
        let _rx = state.begin("c").unwrap();
        state.record(&json!({"type": "started", "conversationId": "c"}));
        for lines in 0..3 {
            state.record(&json!({"type": "toolPending", "conversationId": "c", "name": "canvas", "lines": lines}));
        }
        let r = state.replay("c");
        assert_eq!(r.len(), 2);
        assert_eq!(r[1]["lines"], 2, "how much there is now");
    }

    #[test]
    fn guidance_waits_for_a_running_turn() {
        let state = ChatState::default();
        assert!(
            !state.steer("c", "ignored".into(), true),
            "nothing is running"
        );
        let _rx = state.begin("c").unwrap();
        assert!(state.steer("c", "focus on the EU".into(), true));
        assert!(state.steer("c", "and keep it short".into(), false));
        assert!(state.has_steering("c"));
        assert_eq!(
            state.take_steering("c"),
            [
                ("focus on the EU".into(), true),
                ("and keep it short".into(), false)
            ]
        );
        assert!(!state.has_steering("c"));
        // What a turn did not take is the window's to send again, never a later turn's.
        assert!(state.steer("c", "too late".into(), true));
        state.finish("c");
        let _rx = state.begin("c").unwrap();
        assert!(state.take_steering("c").is_empty());
    }

    use super::*;

    #[test]
    fn one_turn_per_conversation() {
        let state = ChatState::default();
        let rx = state.begin("a").expect("first turn starts");
        assert!(state.begin("a").is_none());
        assert!(state.begin("b").is_some());
        assert!(state.cancel("a"));
        assert!(*rx.borrow());
        state.finish("a");
        assert!(!state.is_running("a"));
        assert!(state.begin("a").is_some());
    }

    #[test]
    fn answers_reach_the_waiting_question() {
        let state = ChatState::default();
        let mut rx = state.ask("call-1");
        assert!(state.answer("call-1", "yes".into()));
        assert_eq!(rx.try_recv().unwrap(), "yes");
        assert!(!state.answer("call-1", "again".into()));
    }
}

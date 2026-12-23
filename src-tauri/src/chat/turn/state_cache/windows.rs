//! The context of the models on servers the person connected, as each server said it
//! (`models/own_server.rs`), kept between turns.
//!
//! No server says when it started, so "asked once per start" is an approximation: a size is asked
//! again after a call to the model failed, after a reply reported more than it, after a while
//! without use (Ollama unloads a model then), or once its address changed. Until the server says
//! something else the last size stands: one that has just unloaded its model says nothing.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::TurnState;
use crate::chat::models::own_server::OwnServer;

/// How long a size is trusted without use: Ollama's default for unloading a model.
const UNUSED: Duration = Duration::from_secs(5 * 60);
/// Times a server is asked before its silence is taken as an answer: before the first message
/// it may not have loaded the model yet, after the first reply it has.
const ASKS: u8 = 2;

struct Known {
    server: OwnServer,
    size: Option<u64>,
    /// Asks since the server last said a size, or `ASKS` once it did.
    asked: u8,
    used: Instant,
}

/// What each model's server said, by reference.
#[derive(Default)]
pub(super) struct OwnWindows(Mutex<HashMap<String, Known>>);

impl OwnWindows {
    fn map(&self) -> std::sync::MutexGuard<'_, HashMap<String, Known>> {
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Whether `server` must be asked now; using a size keeps it.
    fn due(&self, reference: &str, server: &OwnServer) -> bool {
        let mut map = self.map();
        let Some(known) = map.get_mut(reference).filter(|k| k.server == *server) else {
            map.remove(reference);
            return true;
        };
        if known.used.elapsed() > UNUSED {
            known.asked = 0;
        }
        known.used = Instant::now();
        known.asked < ASKS
    }

    fn keep(&self, reference: &str, server: OwnServer, said: Option<u64>) {
        let mut map = self.map();
        let known = map.entry(reference.to_string()).or_insert_with(|| Known {
            server,
            size: None,
            asked: 0,
            used: Instant::now(),
        });
        known.asked = if said.is_some() {
            ASKS
        } else {
            known.asked + 1
        };
        known.size = said.or(known.size);
    }
}

impl super::TurnStateCache {
    /// [`Self::at`] for a turn on `model`, once a person's own server has said
    /// its size.
    pub(crate) async fn for_turn<'a>(&'a self, dir: &'a Path, model: &str) -> TurnState<'a> {
        let state = self.at(dir);
        state.learn_window(model).await;
        state
    }

    /// The size of `reference` may no longer be true: its server is asked again when next used.
    pub(crate) fn doubt_window(&self, reference: &str) {
        if let Some(known) = self.own_windows.map().get_mut(reference) {
            known.asked = 0;
        }
    }
}

impl TurnState<'_> {
    /// Asks the person's own server for the context of `reference`, unless it is known already
    /// or it is no such server.
    pub(crate) async fn learn_window(&self, reference: &str) {
        let Some(server) = OwnServer::of(&self.providers(), reference) else {
            return;
        };
        let windows = &self.cache.own_windows;
        if windows.due(reference, &server) {
            let said = server.loaded_context(self.dir).await;
            windows.keep(reference, server, said);
        }
    }

    /// What the person's own server said of `reference`, if it did.
    pub(crate) fn own_window(&self, reference: &str) -> Option<u64> {
        let said = {
            let map = self.cache.own_windows.map();
            let known = map.get(reference)?;
            (known.server.clone(), known.size?)
        };
        // An address changed in Settings leaves the old server's answer behind.
        let now = OwnServer::of(&self.providers(), reference);
        (now.as_ref() == Some(&said.0)).then_some(said.1)
    }
}

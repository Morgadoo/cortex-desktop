//! What a request finds in the chat's own folder is saved before its tools change it, so that the
//! person can go back (change `code-folder-restore-point`). A code task's worktree has its own
//! restore points ([`super::restore_point`]).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use tokio::sync::watch;

use super::restore_point::turn_number;
use super::{agents, turn_scope, Conversation, Host, TurnRequest, TurnState, Unwatched};
use crate::chat::events::ChatEvent;
use crate::chat::folder_points::Request;
use crate::chat::scope::scope_for;
use crate::chat::ChatState;
use crate::tools::session_scope::{RootOrigin, Runtime, Saves, ScopedRoot, SessionScope};

/// The requests that save now, by chat.
#[derive(Default)]
struct Requests(Mutex<HashMap<String, Arc<Request>>>);

/// The scope of a request, with who saves the folders in it.
pub(super) fn scope(
    host: &Arc<dyn Host>,
    state: &TurnState,
    request: &TurnRequest,
    conversation: &Conversation,
    agent: &Option<agents::Agent>,
    cancel: &watch::Receiver<bool>,
) -> SessionScope {
    let scope = turn_scope(host, state, conversation, agent.as_ref());
    saved(host, request, conversation, cancel, scope)
}

/// The folders where Cortex keeps what is its own.
pub(super) fn cortex_folders(config_dir: &Path) -> Vec<PathBuf> {
    let mut own = vec![config_dir.to_path_buf()];
    own.extend(crate::reporting::early_local_data_dir());
    own.extend(dirs::cache_dir().map(|dir| dir.join(crate::settings::APP_ID)));
    own
}

/// `scope`, with who saves the folders in it. A worker's has its chat's already. Nothing is saved
/// before something is about to change.
pub(super) fn saved(
    host: &Arc<dyn Host>,
    request: &TurnRequest,
    conversation: &Conversation,
    cancel: &watch::Receiver<bool>,
    mut scope: SessionScope,
) -> SessionScope {
    let own = |root: &ScopedRoot| root.write && root.origin != RootOrigin::Worktree;
    // A disposable container and what is in it go together.
    if request.unwatched == Some(Unwatched::Container)
        || scope.saves.is_some()
        || !scope.roots.iter().any(own)
    {
        return scope;
    }
    let Ok(config_dir) = host.config_dir() else {
        return scope;
    };
    let cortex = cortex_folders(&config_dir);
    let cancel = cancel.clone();
    let (window, chat) = (host.clone(), conversation.id.clone());
    let request = Request::new(
        config_dir,
        cortex,
        conversation.id.clone(),
        turn_number(conversation).max(1),
        Default::default(),
        Box::new(move || *cancel.borrow()),
    );
    let saving = Arc::new(request.telling(Box::new(move |saving| {
        window.emit(ChatEvent::SavingPoint {
            conversation_id: chat.clone(),
            saving,
        });
    })));
    let requests = host.chat_state().part::<Requests>();
    let mut requests = requests.0.lock().unwrap_or_else(PoisonError::into_inner);
    requests.insert(conversation.id.clone(), saving.clone());
    scope.saves = Some(Saves(saving));
    scope
}

/// Saves the chat's own folder for a reply that another agent writes there itself, so nothing
/// says when it changes a file.
pub(in crate::chat::turn) async fn all(
    host: &Arc<dyn Host>,
    request: &TurnRequest,
    conversation: &Conversation,
    cancel: &watch::Receiver<bool>,
) {
    let folders = host.code_folders();
    let none = Vec::new();
    let scope = scope_for(conversation, None, None, &folders, Runtime::Sandbox, none);
    let scope = saved(host, request, conversation, cancel, scope);
    crate::tools::connectors::bash::save_before(&scope).await;
}

/// The request that runs in `chat` goes on without a restore point of commands. `false` when
/// none saves there.
pub(in crate::chat) fn go_without(state: &ChatState, chat: &str) -> bool {
    let requests = state.part::<Requests>();
    let requests = requests.0.lock().unwrap_or_else(PoisonError::into_inner);
    requests.get(chat).inspect(|saving| saving.skip()).is_some()
}

/// Writes down what the request of `chat` left, however it ended, before the chat can start
/// another.
pub(super) async fn ended(host: &Arc<dyn Host>, chat: &str) {
    let requests = host.chat_state().part::<Requests>();
    let saving = {
        let mut requests = requests.0.lock().unwrap_or_else(PoisonError::into_inner);
        requests.remove(chat)
    };
    let Some(saving) = saving else {
        return;
    };
    if let Err(e) = tokio::task::spawn_blocking(move || saving.end()).await {
        log::warn!("what a request left was not written down: {e}");
    }
}

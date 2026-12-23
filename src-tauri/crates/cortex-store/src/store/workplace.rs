//! Where a chat works, read before each tool call, and which chat a worker works for.

use std::path::Path;

use serde::Deserialize;

use super::{conversation_path, read_json, valid_id, Conversation};

/// What a chat's own file says about the folders, agent and routine it works with.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Workplace {
    pub workdir: Option<String>,
    /// Folders the user added to the chat.
    pub folders: Vec<String>,
    pub agent_id: Option<String>,
    /// The scheduled task that started it.
    pub task_id: Option<String>,
}

impl From<&Conversation> for Workplace {
    fn from(chat: &Conversation) -> Self {
        Self {
            workdir: chat.workdir.clone(),
            folders: chat.folders.clone(),
            agent_id: chat.agent_id.clone(),
            task_id: chat.task_id.clone(),
        }
    }
}

/// Where chat `id` works, from its current file and without building its messages, since every
/// tool call reads it again. `None` when the chat is gone or unreadable.
pub fn load_workplace(config_dir: &Path, id: &str) -> Option<Workplace> {
    read_json(&conversation_path(config_dir, id).ok()?)
}

/// What a worker's id puts between its parent chat's id and its own random part.
const WORKER: &str = "-worker-";

/// The id of a temporary conversation a `delegate` worker of chat `parent` runs in:
/// `<parent>-worker-<8 hex>`, so what it makes can be traced to its chat ([`owner_chat`]). It is
/// always a [`valid_id`]: a parent too long to carry the suffix gives `worker-<32 hex>`.
pub fn worker_id(parent: &str) -> String {
    let random = format!("{:032x}", rand::random::<u128>());
    let id = format!("{parent}{WORKER}{}", &random[..8]);
    if valid_id(&id) {
        id
    } else {
        format!("worker-{random}")
    }
}

/// The chat conversation `id` works for: the parent chat of a `delegate` worker, or `id` itself.
pub fn owner_chat(id: &str) -> &str {
    match id.rsplit_once(WORKER) {
        Some((parent, suffix))
            if !parent.is_empty()
                && suffix.len() == 8
                && suffix.bytes().all(|b| b.is_ascii_hexdigit()) =>
        {
            parent
        }
        _ => id,
    }
}

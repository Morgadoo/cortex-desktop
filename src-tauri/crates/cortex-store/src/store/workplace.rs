//! Where a chat works, read before each tool call.

use std::path::Path;

use serde::Deserialize;

use super::{conversation_path, read_json, Conversation};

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

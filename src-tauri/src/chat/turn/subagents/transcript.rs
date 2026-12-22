//! What each worker did, kept beside the chat for the person to read.

use serde::{Deserialize, Serialize};
use std::path::Path;

/// One step of a worker, kept so the user can read what it did (Vibe's subagent history).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    /// `call` for a tool call and its result, `text` for what the worker wrote.
    pub kind: String,
    pub tool: String,
    pub input: String,
    pub output: String,
    pub is_error: bool,
}

/// Characters of each tool result kept in a transcript.
pub(super) const STEP_OUTPUT_CHARS: usize = 2_000;

pub(super) fn transcript_path(
    config_dir: &Path,
    call_id: &str,
    index: usize,
) -> Option<std::path::PathBuf> {
    let safe = !call_id.is_empty()
        && call_id.len() <= 200
        && call_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    safe.then(|| {
        crate::chat::store::chat_dir(config_dir)
            .join("subagents")
            .join(format!("{call_id}-{index}.json"))
    })
}

pub(super) fn save_transcript(config_dir: &Path, call_id: &str, index: usize, steps: &[Step]) {
    if let Some(path) = transcript_path(config_dir, call_id, index) {
        if let Err(e) = crate::chat::store::write_json(&path, &steps) {
            log::warn!("could not keep a worker's transcript: {e}");
        }
    }
}

/// What a worker did, step by step; empty when it was not kept.
pub(crate) fn transcript(config_dir: &Path, call_id: &str, index: usize) -> Vec<Step> {
    transcript_path(config_dir, call_id, index)
        .and_then(|p| crate::chat::at_rest::read_to_string(p).ok())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

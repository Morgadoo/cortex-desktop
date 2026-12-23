//! What the stored vectors are (report 05 §9 phase 3: "guardar a dimensão no índice"): the
//! embedding model that made them and their width, in `chat/index/vectors.json`.
//!
//! Vectors of two models, or of two widths, mean nothing side by side. When the model or the
//! width changes, every stored vector (libraries' caches, projects' caches, what was sent to
//! Qdrant) is deleted before the new pair is written, and searches embed again. Each cache file
//! also carries the width, and readers check it, so a file written by a search that raced a
//! rebuild is re-embedded, never ranked.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::chat::error::ChatError;
use crate::chat::libraries;
use crate::chat::store::{chat_dir, read_json, write_json};

/// The model and width of every vector stored.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Space {
    pub model: String,
    pub dimension: usize,
}

fn path(config_dir: &Path) -> PathBuf {
    chat_dir(config_dir).join("index").join("vectors.json")
}

pub(crate) fn current(config_dir: &Path) -> Option<Space> {
    read_json(&path(config_dir))
}

/// The width of `model`'s stored vectors, when they are `model`'s.
pub(in crate::chat::grounding) fn dimension_of(config_dir: &Path, model: &str) -> Option<usize> {
    current(config_dir)
        .filter(|s| s.model == model && s.dimension > 0)
        .map(|s| s.dimension)
}

/// Makes `model` at `dimension` the stored vectors' space. When it was another (or none), every
/// stored vector is deleted first; returns whether that happened.
pub(in crate::chat) fn settle(
    config_dir: &Path,
    model: &str,
    dimension: usize,
) -> Result<bool, ChatError> {
    let wanted = Space {
        model: model.to_string(),
        dimension,
    };
    if current(config_dir).as_ref() == Some(&wanted) {
        return Ok(false);
    }
    // With the data locked, the stored space cannot be read and looks like none: delete nothing.
    crate::chat::at_rest::with_stored_bytes(&path(config_dir), &[], |_| Ok(()))
        .map_err(ChatError::internal)?;
    log::info!("the vector index is now {model} at {dimension} dimensions: rebuilding");
    clear(config_dir);
    write_json(&path(config_dir), &wanted)
        .map_err(String::from)
        .map_err(ChatError::Invalid)?;
    Ok(true)
}

/// Deletes every stored vector. What cannot be deleted is left: its width no longer matches,
/// so it is not read.
fn clear(config_dir: &Path) {
    for library in libraries::list(config_dir) {
        let Ok(dir) = libraries::docs_dir(config_dir, &library.id) else {
            continue;
        };
        let Ok(files) = std::fs::read_dir(&dir) else {
            continue;
        };
        for file in files.flatten() {
            if file.file_name().to_string_lossy().ends_with(".vec.json") {
                let _ = std::fs::remove_file(file.path());
            }
        }
    }
    let _ = std::fs::remove_dir_all(super::super::project_search::vectors_dir(config_dir));
    // Qdrant's copy is re-sent from the caches; its collection is made again at the new width.
    let _ = std::fs::remove_file(super::qdrant::marker_path(config_dir));
}

/// The one width of `vectors`, or an error when they are empty or ragged.
pub(in crate::chat::grounding) fn width(vectors: &[Vec<f32>]) -> Result<usize, ChatError> {
    let first = vectors.first().map_or(0, Vec::len);
    if first == 0 || vectors.iter().any(|v| v.len() != first) {
        return Err(ChatError::Invalid(
            "The embedding server returned vectors of different widths.".into(),
        ));
    }
    Ok(first)
}

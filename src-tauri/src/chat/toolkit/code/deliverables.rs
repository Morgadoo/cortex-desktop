//! A code task's deliverables (R3.11, report 09 §10): the artifacts made in its chats, and
//! "Copy to repository", which writes one of them into the task's worktree as a file.
//!
//! The repository's own files are not artifacts (git is their truth); a deliverable becomes one
//! only when the person copies it in. The copy is the person's action alone (no tool of the
//! model reaches it) and stays inside the worktree: the path is checked as text first, then each
//! folder on the way is looked at without following links, and `.git` is never written.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{load_task, TaskState};
use crate::chat::error::ChatError;
use crate::chat::gallery::GalleryItem;
use crate::support::folder::{is_link, Folder};

/// Characters of the proposed file name, before its extension.
const NAME_CHARS: usize = 60;
/// The folder a copy is proposed in.
const PROPOSED_FOLDER: &str = "docs";

/// Why a copy was refused; the page says each in the person's language.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum Refusal {
    /// Empty, or a name or character some system forbids.
    Invalid,
    /// Absolute, or climbing out with `..`.
    Outside,
    /// A symbolic link on the way or at the file.
    Link,
    /// Inside `.git`.
    Git,
    /// A file where a folder is needed, or a folder where the file goes.
    Folder,
    /// The artifact is not one file (a multi-file app).
    NoFile,
    /// The artifact was not made in a task, or its task is archived or gone.
    TaskGone,
}

/// What a copy did.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum CopyOutcome {
    /// Written; `path` is relative to the worktree, with forward slashes.
    Copied {
        path: String,
    },
    /// A file is there and replacing was not asked: nothing written.
    Exists {
        path: String,
    },
    Refused {
        reason: Refusal,
    },
}

/// The artifacts made in `conversation_id`'s code task (in any of its chats), newest change
/// first; none for a chat outside a task.
pub(in crate::chat) fn deliverables(config_dir: &Path, conversation_id: &str) -> Vec<GalleryItem> {
    let Some(task_id) = crate::chat::store::load_conversation(config_dir, conversation_id)
        .ok()
        .and_then(|c| c.code_task_id)
    else {
        return Vec::new();
    };
    crate::chat::gallery::list(config_dir)
        .into_iter()
        .filter(|i| i.task.as_ref().is_some_and(|t| t.id == task_id))
        .collect()
}

/// The path proposed for artifact `id` in a repository: `docs/<title>.<extension>`.
pub(in crate::chat) fn proposed_path(config_dir: &Path, id: &str) -> Result<String, ChatError> {
    let canvas = crate::chat::canvas::load(config_dir, id)?;
    let (extension, _) = crate::chat::canvas::repo_file(config_dir, id)?
        .ok_or_else(|| ChatError::Invalid("This artifact is not one file.".into()))?;
    let name = crate::support::names::slug(&canvas.title, NAME_CHARS);
    let name = if name.is_empty() { "artifact" } else { &name };
    Ok(format!("{PROPOSED_FOLDER}/{name}.{extension}"))
}

/// Names Windows keeps for devices, with or without an extension.
fn reserved(part: &str) -> bool {
    let stem = part.split('.').next().unwrap_or(part).to_ascii_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.as_bytes()[3].is_ascii_digit()
            && stem.as_bytes()[3] != b'0')
}

/// `path`'s parts when it is a plain relative path inside a folder: not empty, not absolute, no
/// `.` or `..`, no `.git` in any letter case, nothing Windows forbids. The same rules on every
/// system, so what is accepted on Linux is a valid name on Windows too. `\` separates, as on
/// Windows.
pub(in crate::chat) fn safe_relative(path: &str) -> Result<Vec<String>, Refusal> {
    let path = path.trim();
    if path.is_empty() {
        return Err(Refusal::Invalid);
    }
    let bytes = path.as_bytes();
    let drive = bytes.len() >= 2 && bytes[1] == b':' && bytes[0].is_ascii_alphabetic();
    if path.starts_with(['/', '\\']) || drive {
        return Err(Refusal::Outside);
    }
    let parts: Vec<&str> = path.split(['/', '\\']).collect();
    if parts.contains(&"..") {
        return Err(Refusal::Outside);
    }
    if parts.iter().any(|p| p.eq_ignore_ascii_case(".git")) {
        return Err(Refusal::Git);
    }
    for part in &parts {
        let forbidden = part
            .chars()
            .any(|c| c.is_control() || "<>:\"|?*".contains(c));
        if part.is_empty()
            || *part == "."
            || forbidden
            || part.ends_with(['.', ' '])
            || reserved(part)
        {
            return Err(Refusal::Invalid);
        }
    }
    Ok(parts.into_iter().map(String::from).collect())
}

/// Writes `bytes` at `path` inside `worktree` (canonical), as [`write_confined`] does, and logs
/// the copy.
pub(in crate::chat) fn write_inside(
    worktree: &Path,
    path: &str,
    bytes: &[u8],
    replace: bool,
) -> Result<CopyOutcome, ChatError> {
    let outcome = write_confined(worktree, path, bytes, replace)?;
    if let CopyOutcome::Copied { path } = &outcome {
        log::info!("copied an artifact into a task's worktree at {path}");
    }
    Ok(outcome)
}

/// Writes `bytes` at `path` inside `root` (canonical): checked as text ([`safe_relative`]), then
/// its folders made without following links, then the file written unless it is a link, a
/// folder, or a file that exists while `replace` is false. The file looked at is the one written,
/// also when the folder changes meanwhile ([`Folder`]). Also the plain-text copy of a project's
/// artifacts (R4.6) writes through it.
pub(in crate::chat) fn write_confined(
    root: &Path,
    path: &str,
    bytes: &[u8],
    replace: bool,
) -> Result<CopyOutcome, ChatError> {
    let parts = match safe_relative(path) {
        Ok(parts) => parts,
        Err(reason) => return Ok(CopyOutcome::Refused { reason }),
    };
    let rel = parts.join("/");
    let refused = |reason| Ok(CopyOutcome::Refused { reason });
    let (name, folders) = parts.split_last().expect("a path has a part");
    let (file, folders): (PathBuf, PathBuf) = (parts.iter().collect(), folders.iter().collect());
    let root = Folder::open(root).map_err(ChatError::internal)?;
    let dir = match root.make_folders(&folders) {
        Ok(dir) => dir,
        Err(e) if is_link(&e) => return refused(Refusal::Link),
        Err(_) => return refused(Refusal::Folder),
    };
    let written = match root.hold(&file) {
        Ok(there) if !there.is_file() => return refused(Refusal::Folder),
        Ok(_) if !replace => return Ok(CopyOutcome::Exists { path: rel }),
        Ok(there) => there.rewrite(bytes),
        Err(e) if is_link(&e) => return refused(Refusal::Link),
        Err(e) if e.kind() == ErrorKind::NotFound => dir.create(name.as_ref(), bytes),
        Err(e) => Err(e),
    };
    match written {
        Ok(()) => Ok(CopyOutcome::Copied { path: rel }),
        // Something put there since the look above.
        Err(e) if e.kind() == ErrorKind::AlreadyExists => Ok(CopyOutcome::Exists { path: rel }),
        Err(e) => Err(ChatError::internal(e)),
    }
}

/// "Copy to repository": artifact `id`'s file ([`crate::chat::canvas::repo_file`]) written at
/// `path` in the worktree of the active task the artifact was made in.
pub(in crate::chat) fn copy_to_worktree(
    config_dir: &Path,
    id: &str,
    path: &str,
    replace: bool,
) -> Result<CopyOutcome, ChatError> {
    let gone = || {
        Ok(CopyOutcome::Refused {
            reason: Refusal::TaskGone,
        })
    };
    let Some(task_id) = crate::chat::canvas::code_task_of(config_dir, id)? else {
        return gone();
    };
    let Some(task) = load_task(config_dir, &task_id)
        .ok()
        .filter(|t| t.state == TaskState::Active)
    else {
        return gone();
    };
    let Ok(worktree) = Path::new(&task.worktree).canonicalize() else {
        return gone();
    };
    if !worktree.is_dir() {
        return gone();
    }
    let Some((_, bytes)) = crate::chat::canvas::repo_file(config_dir, id)? else {
        return Ok(CopyOutcome::Refused {
            reason: Refusal::NoFile,
        });
    };
    write_inside(&worktree, path, &bytes, replace)
}

#[cfg(test)]
mod tests;

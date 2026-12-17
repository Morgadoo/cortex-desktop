//! "Save in a folder of my choice" (R4.6, report 09 §6.3 and §14 R4): a plain-text copy of a
//! project's artifacts in a folder the person picks, so the work can be read outside Cortex and
//! kept in git while the store itself stays sealed (decision B5).
//!
//! ```text
//! <chosen folder>/<title slug>-<last 8 hex of the id>/artifact.json   the envelope, plain JSON
//! <chosen folder>/<title slug>-<last 8 hex of the id>/source/…        the head's files
//! <chosen folder>/<title slug>-<last 8 hex of the id>/assets/…
//! <chosen folder>/<title slug>-<last 8 hex of the id>/exports/…       DOCX, PDF… (R2.15)
//! ```
//!
//! The setting is per computer (`chat/project-folders.json`, sealed, never synced: a path means
//! nothing on another computer). Only the person turns it on, from the project page, after a
//! confirmation and the system picker; no tool of the model reaches this module. The copy goes
//! one way and is written after each store write of the toolkit ([`copy_artifact`]); a failure is
//! logged and never fails the save.
//!
//! Every file goes through `code::write_confined` (R3.11's checks): the path as text (no `..`,
//! nothing absolute, nothing in `.git`, no name Windows forbids), each folder on the way without
//! following links, no link at the file. Nothing here ever deletes a file: turning the copy off,
//! deleting an artifact or the project leave what was copied (design D3).

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use chrono::{DateTime, Utc};
use cortex_artifacts::{Envelope, TypeGroup, Uuid7};
use serde::{Deserialize, Serialize};

use crate::chat::artifacts::ArtifactStore;
use crate::chat::code::{write_confined, CopyOutcome};
use crate::chat::error::ChatError;
use crate::support::settings_file::SettingsFile;

/// The manifest's name in each copied artifact's folder, as in a store.
const MANIFEST: &str = "artifact.json";

/// Where one project's copy goes on this computer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct ProjectFolder {
    /// The chosen folder, canonical.
    pub path: String,
    #[cfg_attr(feature = "typescript", ts(type = "string"))]
    pub since: DateTime<Utc>,
}

/// The folders of this computer's projects, by project id.
type Folders = BTreeMap<String, ProjectFolder>;

const FOLDERS: SettingsFile<Folders> = SettingsFile::sealed("chat/project-folders.json");

/// Why a folder was not taken; the page says each in the person's language.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum FolderRefusal {
    /// Not there, or not a folder.
    NotFolder,
    /// Inside Cortex's own data folder, where plain files would sit beside the sealed store.
    InsideData,
    /// Inside a `.git` folder.
    Git,
    /// The project does not exist.
    NoProject,
}

/// What choosing a folder did.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum FolderChoice {
    /// The copy is on: `copied` artifacts written, `failed` not (logged).
    Chosen {
        path: String,
        copied: usize,
        failed: usize,
    },
    /// The person closed the picker.
    Cancelled,
    Refused {
        reason: FolderRefusal,
    },
}

/// The folder of project `project_id` on this computer, if its copy is on.
pub(crate) fn folder(config_dir: &Path, project_id: &str) -> Option<ProjectFolder> {
    FOLDERS.load(config_dir).remove(project_id)
}

/// The projects whose copy is on, for the gallery's delete question.
pub(crate) fn projects_with_folder(config_dir: &Path) -> Vec<String> {
    FOLDERS.load(config_dir).into_keys().collect()
}

/// Turns project `project_id`'s copy on in `chosen`, then copies every artifact of the project.
pub(crate) fn choose(
    config_dir: &Path,
    project_id: &str,
    chosen: &Path,
) -> Result<FolderChoice, ChatError> {
    let refused = |reason| Ok(FolderChoice::Refused { reason });
    if !crate::chat::store::load_projects(config_dir)
        .iter()
        .any(|p| p.id == project_id)
    {
        return refused(FolderRefusal::NoProject);
    }
    let Ok(root) = chosen.canonicalize() else {
        return refused(FolderRefusal::NotFolder);
    };
    if !root.is_dir() {
        return refused(FolderRefusal::NotFolder);
    }
    if root
        .components()
        .any(|c| c.as_os_str().eq_ignore_ascii_case(".git"))
    {
        return refused(FolderRefusal::Git);
    }
    let data = config_dir
        .canonicalize()
        .unwrap_or_else(|_| config_dir.to_path_buf());
    if root.starts_with(&data) {
        return refused(FolderRefusal::InsideData);
    }
    let path = root.to_string_lossy().into_owned();
    let mut folders = FOLDERS.load(config_dir);
    folders.insert(
        project_id.to_string(),
        ProjectFolder {
            path: path.clone(),
            since: Utc::now(),
        },
    );
    FOLDERS.save(config_dir, &folders)?;
    log::info!("a project's plain-text copy was turned on");
    let (copied, failed) = copy_project(config_dir, project_id);
    Ok(FolderChoice::Chosen {
        path,
        copied,
        failed,
    })
}

/// Turns project `project_id`'s copy off. The files already copied stay where they are.
pub(crate) fn stop(config_dir: &Path, project_id: &str) -> Result<(), ChatError> {
    let mut folders = FOLDERS.load(config_dir);
    if folders.remove(project_id).is_some() {
        FOLDERS.save(config_dir, &folders)?;
        log::info!("a project's plain-text copy was turned off");
    }
    Ok(())
}

/// The project each chat is in now, by chat id, from the sidebar's index.
pub(crate) fn chat_projects(config_dir: &Path) -> HashMap<String, String> {
    crate::chat::store::list_conversations(config_dir)
        .into_iter()
        .filter_map(|c| c.project_id.map(|p| (c.id, p)))
        .collect()
}

/// The project an artifact belongs to (design D1): the one its envelope names (linked to it),
/// else the one it was made in, else the one its chat is in now (an artifact made before R4.6,
/// whose origin names none).
pub(crate) fn project_of(envelope: &Envelope, chats: &HashMap<String, String>) -> Option<String> {
    let origin = envelope.provenance.origin.as_ref();
    envelope
        .project_id
        .as_ref()
        .or_else(|| origin.and_then(|o| o.project_id.as_ref()))
        .map(ToString::to_string)
        .or_else(|| {
            origin
                .and_then(|o| o.chat_id.as_ref())
                .and_then(|c| chats.get(c.as_str()).cloned())
        })
}

/// Copies every artifact of project `project_id` to its folder; how many were copied and how
/// many failed. None when the copy is off.
pub(crate) fn copy_project(config_dir: &Path, project_id: &str) -> (usize, usize) {
    let Some(folder) = folder(config_dir, project_id) else {
        return (0, 0);
    };
    let store = ArtifactStore::local(config_dir);
    let chats = chat_projects(config_dir);
    let (mut copied, mut failed) = (0, 0);
    for envelope in store.list() {
        if !copied_type(&envelope) || project_of(&envelope, &chats).as_deref() != Some(project_id) {
            continue;
        }
        match write_artifact(&store, Path::new(&folder.path), &envelope) {
            Ok(()) => copied += 1,
            Err(e) => {
                log::warn!(
                    "artifact {} not copied to its project's folder: {e}",
                    envelope.id
                );
                failed += 1;
            }
        }
    }
    (copied, failed)
}

/// After a store write: copies the artifact to its project's folder when that project's copy is
/// on. Never fails the write that called it; a failure is logged.
pub(crate) fn copy_artifact(config_dir: &Path, envelope: &Envelope) {
    if !copied_type(envelope) {
        return;
    }
    let folders = FOLDERS.load(config_dir);
    if folders.is_empty() {
        return;
    }
    let Some(project) = project_of(envelope, &chat_projects(config_dir)) else {
        return;
    };
    let Some(folder) = folders.get(&project) else {
        return;
    };
    let store = ArtifactStore::local(config_dir);
    if let Err(e) = write_artifact(&store, Path::new(&folder.path), envelope) {
        log::warn!(
            "artifact {} not copied to its project's folder: {e}",
            envelope.id
        );
    }
}

/// Only what a person makes is copied: internal types belong to their own places. A confidential
/// or restricted artifact is not copied either (R5.10): the folder is plain text that file tools,
/// coding agents and any model given the folder can read.
fn copied_type(envelope: &Envelope) -> bool {
    envelope.artifact_type.group() == TypeGroup::User && !envelope.classification.stays_here()
}

/// The artifact's folder name in the copy: the one already there for this id (a title change
/// keeps it), else `<title slug>-<last 8 hex>`, or the 8 hex alone for a title with no letters.
fn folder_name(root: &Path, envelope: &Envelope) -> String {
    existing_folder(root, &envelope.id).unwrap_or_else(|| {
        let slug = cortex_artifacts::title_slug(&envelope.title);
        let suffix = envelope.id.last8();
        if slug.is_empty() {
            suffix
        } else {
            format!("{slug}-{suffix}")
        }
    })
}

/// A real folder (not a link) under `root` named for `id` whose manifest names `id`.
fn existing_folder(root: &Path, id: &Uuid7) -> Option<String> {
    let suffix = id.last8();
    std::fs::read_dir(root).ok()?.flatten().find_map(|entry| {
        let name = entry.file_name().to_string_lossy().into_owned();
        let named = name == suffix || name.ends_with(&format!("-{suffix}"));
        let real = std::fs::symlink_metadata(entry.path()).is_ok_and(|m| m.is_dir());
        let ours = || {
            std::fs::read_to_string(entry.path().join(MANIFEST))
                .ok()
                .and_then(|text| Envelope::from_json(&text).ok())
                .is_some_and(|e| e.id == *id)
        };
        (named && real && ours()).then_some(name)
    })
}

/// Writes the artifact's manifest, head files and exports in its folder under `root`.
fn write_artifact(
    store: &ArtifactStore,
    root: &Path,
    envelope: &Envelope,
) -> Result<(), ChatError> {
    // The chosen folder is checked again: it may have been removed or replaced by a link.
    let real = std::fs::symlink_metadata(root).is_ok_and(|m| m.is_dir());
    if !real {
        return Err(ChatError::Invalid(
            "the project's folder is no longer there".into(),
        ));
    }
    let head = envelope
        .head_version()
        .ok_or_else(|| ChatError::internal("an artifact without a head version"))?;
    let dir = folder_name(root, envelope);
    let mut files: Vec<(String, Vec<u8>)> = store
        .files(head)?
        .into_iter()
        .map(|(path, bytes)| (path.as_str().to_string(), bytes))
        .collect();
    for export in envelope.exports.iter().flatten() {
        match store.export_bytes(envelope, export) {
            Ok(Some(bytes)) => files.push((export.path.as_str().to_string(), bytes)),
            Ok(None) => {}
            Err(e) => log::warn!("an export of artifact {} not copied: {e}", envelope.id),
        }
    }
    files.push((MANIFEST.into(), envelope.to_json().into_bytes()));
    let mut refused = 0;
    for (path, bytes) in &files {
        match write_confined(root, &format!("{dir}/{path}"), bytes, true)? {
            CopyOutcome::Copied { .. } => {}
            CopyOutcome::Refused { reason } => {
                log::warn!("a file of artifact {} refused: {reason:?}", envelope.id);
                refused += 1;
            }
            CopyOutcome::Exists { .. } => refused += 1,
        }
    }
    if refused > 0 {
        return Err(ChatError::Invalid(format!("{refused} files were refused")));
    }
    Ok(())
}

/// The folder an artifact's copy is in, for tests and the window: `None` when it was not copied.
#[cfg(test)]
pub(crate) fn copied_folder(root: &Path, envelope: &Envelope) -> Option<std::path::PathBuf> {
    existing_folder(root, &envelope.id).map(|name| root.join(name))
}

#[cfg(test)]
mod tests;

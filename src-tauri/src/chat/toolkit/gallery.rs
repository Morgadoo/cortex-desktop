//! The Artefactos gallery's side of the store (R2.12, report 09 §9.2): one summary per artifact
//! a person makes, for the Library's Artifacts tab, and deleting one at the person's request.
//!
//! A summary is read from the manifest, the head's tree (its size) and, for text types, the
//! head's source file (a short excerpt for the card and the search). An artifact made in a code
//! task's chat carries the task and its repository (R3.11), named from the Código pillar's own
//! files, so the card can say "Task X · repo" and the gallery can filter by them. Internal types (skills,
//! memories…) belong to their own Library tabs and are not listed. Only the gallery's Delete,
//! after the person confirms it, reaches [`delete`]; no tool of the model does.

use std::collections::HashMap;
use std::path::Path;

use cortex_artifacts::{ArtifactType, Envelope, Timestamp, TypeGroup, Uuid7};
use serde::Serialize;

use crate::chat::artifacts::ArtifactStore;
use crate::chat::error::ChatError;
use crate::support::error::StoreError;

/// Source files read for an excerpt at most; a larger one shows no excerpt.
const EXCERPT_FILE_BYTES: u64 = 256 * 1024;
/// Characters of the excerpt.
const EXCERPT_CHARS: usize = 240;

/// One artifact as its gallery card shows it.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct GalleryItem {
    pub id: String,
    pub artifact_type: ArtifactType,
    pub title: String,
    /// The chat it was made in, when it was made in one.
    pub chat_id: Option<String>,
    /// The project it belongs to, when its origin names one.
    pub project_id: Option<String>,
    pub created: Timestamp,
    pub modified: Timestamp,
    pub versions: usize,
    /// The current version's size, all files together.
    #[cfg_attr(feature = "typescript", ts(type = "number"))]
    pub bytes: u64,
    /// The first characters of a text artifact's current source, as plain text; empty for apps,
    /// images and large files.
    pub excerpt: String,
    /// The code task it was made in, when its origin names one.
    pub task: Option<TaskOrigin>,
}

/// The code task an artifact was made in, as the gallery and the task's deliverables show it.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct TaskOrigin {
    pub id: String,
    pub repo_id: Option<String>,
    /// `None` when the task no longer exists.
    pub title: Option<String>,
    /// `None` when the repository is no longer listed.
    pub repo_name: Option<String>,
    /// The task's own chat, while the task is active: where its Changes panel opens.
    pub chat_id: Option<String>,
    /// The task's worktree, while the task is active.
    pub worktree: Option<String>,
    /// Whether "Copy to repository" is offered: the task is active and the artifact is one file.
    pub copyable: bool,
}

/// The Código pillar's repositories and tasks, read once per listing.
struct Tasks {
    repos: HashMap<String, crate::chat::code::Repo>,
    tasks: HashMap<String, crate::chat::code::CodeTask>,
}

impl Tasks {
    fn read(config_dir: &Path) -> Self {
        Self {
            repos: crate::chat::code::list_repos(config_dir)
                .into_iter()
                .map(|r| (r.id.clone(), r))
                .collect(),
            tasks: crate::chat::code::list_tasks(config_dir, None)
                .into_iter()
                .map(|t| (t.id.clone(), t))
                .collect(),
        }
    }

    /// The task of `envelope`'s origin; `files` is the head's number of files.
    fn origin(&self, envelope: &Envelope, files: usize) -> Option<TaskOrigin> {
        let origin = envelope.provenance.origin.as_ref()?;
        let id = origin.code_task_id.as_ref()?.to_string();
        let task = self.tasks.get(&id);
        // The task's own record wins: a manifest may predate `repoId`.
        let repo_id = task
            .map(|t| t.repo_id.clone())
            .or_else(|| origin.repo_id.as_ref().map(ToString::to_string));
        let active = task.filter(|t| t.state == crate::chat::code::TaskState::Active);
        Some(TaskOrigin {
            title: task.map(|t| t.title.clone()),
            repo_name: repo_id
                .as_ref()
                .and_then(|r| self.repos.get(r))
                .map(|r| r.name.clone()),
            chat_id: active.and_then(|t| t.conversations.first().cloned()),
            worktree: active.map(|t| t.worktree.clone()),
            copyable: active.is_some() && one_file(envelope.artifact_type, files),
            repo_id,
            id,
        })
    }
}

/// Whether an artifact of this type with `files` files is one file to copy into a repository: a
/// multi-file app is not (design D5 of `task-artifacts`).
pub(crate) fn one_file(artifact_type: ArtifactType, files: usize) -> bool {
    match artifact_type {
        ArtifactType::App => files == 1,
        _ => crate::chat::canvas::kind_of(artifact_type).is_some(),
    }
}

/// Whether the gallery lists an artifact of this type: the types a person makes.
fn listed(artifact_type: ArtifactType) -> bool {
    artifact_type.group() == TypeGroup::User
}

/// Types whose source is text worth an excerpt. An app's source is HTML, which says little.
fn has_excerpt(artifact_type: ArtifactType) -> bool {
    matches!(
        artifact_type,
        ArtifactType::Document
            | ArtifactType::Slides
            | ArtifactType::Sheet
            | ArtifactType::Diagram
            | ArtifactType::Code
            | ArtifactType::Page
            | ArtifactType::Data
    )
}

/// Text as one plain line: a leading front matter block (a Marp deck's) dropped, Markdown marks
/// removed, runs of space folded, cut at `EXCERPT_CHARS` characters.
fn excerpt_of(text: &str) -> String {
    let body = text
        .strip_prefix("---\n")
        .and_then(|rest| rest.split_once("\n---").map(|(_, after)| after))
        .unwrap_or(text);
    let plain: String = without_markup(body)
        .chars()
        .map(|c| if "#*_`>|".contains(c) { ' ' } else { c })
        .collect();
    let folded = plain
        .split_whitespace()
        .filter(|w| !w.chars().all(|c| c == '-'))
        .collect::<Vec<_>>()
        .join(" ");
    folded.chars().take(EXCERPT_CHARS).collect()
}

/// `text` without HTML comments (a deck's speaker notes) and with links and images as their text:
/// `[label](url)` reads "label".
fn without_markup(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix("<!--") {
            rest = after.split_once("-->").map_or("", |(_, tail)| tail);
        } else if let Some(after) = rest.strip_prefix("](") {
            rest = after.split_once(')').map_or("", |(_, tail)| tail);
        } else if rest.starts_with("![") || rest.starts_with('[') {
            rest = &rest[if rest.starts_with('!') { 2 } else { 1 }..];
        } else {
            let c = rest.chars().next().unwrap_or_default();
            out.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}

fn excerpt(store: &ArtifactStore, envelope: &Envelope) -> String {
    let Some(head) = envelope.head_version() else {
        return String::new();
    };
    if !has_excerpt(envelope.artifact_type) {
        return String::new();
    }
    let source = envelope.source.path.as_str();
    let small = store.tree(head).is_ok_and(|t| {
        t.files()
            .iter()
            .any(|f| f.path.as_str() == source && f.size <= EXCERPT_FILE_BYTES)
    });
    if !small {
        return String::new();
    }
    match store.file(head, source) {
        Ok(Some(bytes)) => excerpt_of(&String::from_utf8_lossy(&bytes)),
        Ok(None) => String::new(),
        Err(e) => {
            log::warn!("no excerpt for an artifact: {e}");
            String::new()
        }
    }
}

fn item(store: &ArtifactStore, tasks: &Tasks, envelope: &Envelope) -> GalleryItem {
    let origin = envelope.provenance.origin.as_ref();
    let tree = envelope
        .head_version()
        .and_then(|head| store.tree(head).ok());
    let bytes = tree
        .as_ref()
        .map(|t| t.files().iter().map(|f| f.size).sum())
        .unwrap_or(0);
    let files = tree.as_ref().map_or(0, |t| t.files().len());
    GalleryItem {
        id: envelope.id.to_string(),
        artifact_type: envelope.artifact_type,
        title: envelope.title.clone(),
        chat_id: origin
            .and_then(|o| o.chat_id.as_ref())
            .map(|c| c.to_string()),
        project_id: origin
            .and_then(|o| o.project_id.as_ref())
            .map(|p| p.to_string()),
        created: envelope.created_at.clone(),
        modified: envelope.modified_at.clone(),
        versions: envelope.versions.len(),
        bytes,
        excerpt: excerpt(store, envelope),
        task: tasks.origin(envelope, files),
    }
}

/// Every artifact a person makes, newest change first.
pub(crate) fn list(config_dir: &Path) -> Vec<GalleryItem> {
    let store = ArtifactStore::local(config_dir);
    let tasks = Tasks::read(config_dir);
    let mut out: Vec<GalleryItem> = store
        .list()
        .iter()
        .filter(|e| listed(e.artifact_type))
        .map(|e| item(&store, &tasks, e))
        .collect();
    out.sort_by(|a, b| {
        b.modified
            .at()
            .cmp(&a.modified.at())
            .then_with(|| a.title.cmp(&b.title))
    });
    out
}

fn no_artifact(id: &str) -> ChatError {
    ChatError::Invalid(format!("no artifact `{id}`"))
}

/// Deletes artifact `id`, every version and the content no other artifact uses, after the
/// person confirmed it in the gallery. Internal types are not deleted from here.
pub(crate) fn delete(config_dir: &Path, id: &str) -> Result<(), ChatError> {
    let uuid: Uuid7 = id.parse().map_err(|_| no_artifact(id))?;
    let store = ArtifactStore::local(config_dir);
    let envelope = match store.load(&uuid) {
        Ok(e) if listed(e.artifact_type) => e,
        Ok(_) | Err(StoreError::NotFound { .. }) => return Err(no_artifact(id)),
        Err(e) => return Err(e.into()),
    };
    store.delete(&uuid)?;
    crate::chat::traces::untrack(config_dir, envelope.artifact_type.as_str(), id);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_gallery_lists_what_people_make_newest_first() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let plan = crate::chat::canvas::write(
            d,
            "c1",
            None,
            Some("Plan"),
            "# Plan\n\nThe **first** steps.",
            "assistant",
        )
        .unwrap();
        crate::chat::canvas::create_image(d, "c2", "Fox", "png", b"png".to_vec()).unwrap();
        // Edited last, so listed first.
        std::thread::sleep(std::time::Duration::from_millis(20));
        crate::chat::canvas::write(d, "c1", Some(&plan.id), None, "# Plan\n\nv2", "user").unwrap();
        let items = list(d);
        let titles: Vec<&str> = items.iter().map(|i| i.title.as_str()).collect();
        assert_eq!(titles, ["Plan", "Fox"]);
        let doc = &items[0];
        assert_eq!(doc.artifact_type, ArtifactType::Document);
        assert_eq!(doc.chat_id.as_deref(), Some("c1"));
        assert_eq!((doc.versions, doc.bytes), (2, 10));
        assert_eq!(doc.excerpt, "Plan v2");
        let image = &items[1];
        assert_eq!(image.artifact_type, ArtifactType::Image);
        assert_eq!(image.excerpt, "", "an image has no excerpt");
    }

    #[test]
    fn excerpts_are_plain_text() {
        assert_eq!(
            excerpt_of("---\nmarp: true\n---\n\n# Title\n\n- one\n- *two*\n\n---\n\n## Next"),
            "Title one two Next"
        );
        assert_eq!(excerpt_of("a,b\n1,2"), "a,b 1,2");
        assert_eq!(
            excerpt_of("Bring [sandwiches](https://x.pt/a) <!-- note -->and ![a map](m.png)."),
            "Bring sandwiches and a map."
        );
        assert_eq!(
            excerpt_of(&"word ".repeat(200)).chars().count(),
            EXCERPT_CHARS
        );
    }

    #[test]
    fn deleting_removes_it_from_the_gallery_and_the_store() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let keep =
            crate::chat::canvas::write(d, "c1", None, Some("Keep"), "kept", "assistant").unwrap();
        let gone =
            crate::chat::canvas::write(d, "c1", None, Some("Draft"), "draft", "assistant").unwrap();
        delete(d, &gone.id).unwrap();
        let ids: Vec<String> = list(d).into_iter().map(|i| i.id).collect();
        assert_eq!(ids, std::slice::from_ref(&keep.id));
        assert!(crate::chat::canvas::load(d, &gone.id).is_err());
        assert!(crate::chat::canvas::load(d, &keep.id).is_ok());
        assert!(delete(d, &gone.id).is_err(), "deleted twice");
        assert!(delete(d, "not-an-id").is_err());
    }
}

//! The Artefactos gallery's side of the store (R2.12, report 09 §9.2): one summary per artifact
//! a person makes, for the Library's Artifacts tab, and deleting one at the person's request.
//!
//! A summary is read from the manifest, the head's tree (its size) and, for text types, the
//! head's source file (a short excerpt for the card and the search). An artifact made in a code
//! task's chat carries the task and its repository (R3.11), named from the Código pillar's own
//! files, so the card can say "Task X · repo" and the gallery can filter by them; one imported
//! from a file (R4.7) carries the file's name, and one a run of an agent made, the run (R6.8).
//! Internal types (memories…) belong to their own Library tabs and are not listed; skills are
//! (R8.25), for the window's Skills filter only, with the file or link they were imported from,
//! and are deleted from Competências, not here. Only the gallery's Delete, after the person
//! confirms it, reaches [`delete`]; no tool of the model does.
//!
//! The cards' miniatures (`gallery-previews`) are drawn by the window from [`preview_sources`]:
//! the start of each head's source, read and decrypted here, in memory, for the cards on screen.
//! Nothing is written: a miniature is never kept on disk, sealed or not (design D2).

use std::collections::{BTreeMap, HashMap};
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
    /// The project it belongs to (R4.6, design D1 of `project-files-artifacts`): the one its
    /// envelope names, else the one it was made in, else the one its chat is in now.
    pub project_id: Option<String>,
    /// Whether its project keeps a plain-text copy on this computer (R4.6), which deleting the
    /// artifact leaves in place.
    pub copied: bool,
    pub created: Timestamp,
    pub modified: Timestamp,
    /// When the artifact panel last opened it, if it ever did.
    pub opened: Option<Timestamp>,
    pub versions: usize,
    /// The current version's size, all files together.
    #[cfg_attr(feature = "typescript", ts(type = "number"))]
    pub bytes: u64,
    /// The first characters of a text artifact's current source, as plain text; empty for apps,
    /// images and large files.
    pub excerpt: String,
    /// The code task it was made in, when its origin names one.
    pub task: Option<TaskOrigin>,
    /// The name of the file it was imported from (R4.7), when it was imported.
    pub imported: Option<String>,
    /// Which models may read it (R5.10).
    pub classification: cortex_artifacts::Classification,
    /// The agent run that made it (R6.8), as its origin recorded it.
    pub agent_run: Option<cortex_artifacts::AgentRun>,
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

/// What a listing reads once: the Código pillar's repositories and tasks, each chat's project,
/// and the projects whose plain-text copy is on.
struct Tasks {
    repos: HashMap<String, crate::chat::code::Repo>,
    tasks: HashMap<String, crate::chat::code::CodeTask>,
    chats: HashMap<String, String>,
    copied: Vec<String>,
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
            chats: crate::chat::project_folder::chat_projects(config_dir),
            copied: crate::chat::project_folder::projects_with_folder(config_dir),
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

/// Whether the gallery reads an artifact of this type: the ones it lists, and skills, which the
/// window shows only under its Skills filter (R8.25, design D4 of `skills-manifest`).
fn shown(artifact_type: ArtifactType) -> bool {
    listed(artifact_type) || artifact_type == ArtifactType::Skill
}

/// Whether the page of a project shows an artifact of this type, where it is classified.
fn of_a_project(artifact_type: ArtifactType) -> bool {
    use ArtifactType::{Decision, ProjectNotebook, TaskList};
    matches!(artifact_type, ProjectNotebook | Decision | TaskList)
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
            | ArtifactType::Skill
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

/// The file an artifact was imported from, by the name its provenance keeps (`upload:<name>`);
/// for a skill, also the link it was imported from (R8.25).
fn imported_from(envelope: &Envelope) -> Option<String> {
    let skill = envelope.artifact_type == ArtifactType::Skill;
    envelope
        .provenance
        .sources
        .iter()
        .flatten()
        .find_map(|s| match s.kind {
            cortex_artifacts::SourceKind::File => s.reference.strip_prefix("upload:"),
            cortex_artifacts::SourceKind::Web if skill => Some(s.reference.as_str()),
            _ => None,
        })
        .map(String::from)
}

fn item(
    store: &ArtifactStore,
    tasks: &Tasks,
    opened: &BTreeMap<String, Timestamp>,
    envelope: &Envelope,
) -> GalleryItem {
    let origin = envelope.provenance.origin.as_ref();
    let tree = envelope
        .head_version()
        .and_then(|head| store.tree(head).ok());
    let bytes = tree
        .as_ref()
        .map(|t| t.files().iter().map(|f| f.size).sum())
        .unwrap_or(0);
    let files = tree.as_ref().map_or(0, |t| t.files().len());
    let project_id = crate::chat::project_folder::project_of(envelope, &tasks.chats);
    GalleryItem {
        id: envelope.id.to_string(),
        artifact_type: envelope.artifact_type,
        title: envelope.title.clone(),
        chat_id: origin
            .and_then(|o| o.chat_id.as_ref())
            .map(|c| c.to_string()),
        copied: project_id
            .as_ref()
            .is_some_and(|p| tasks.copied.contains(p)),
        project_id,
        created: envelope.created_at.clone(),
        modified: envelope.modified_at.clone(),
        opened: opened.get(&envelope.id.to_string()).cloned(),
        versions: envelope.versions.len(),
        bytes,
        excerpt: excerpt(store, envelope),
        task: tasks.origin(envelope, files),
        imported: imported_from(envelope),
        classification: envelope.classification,
        agent_run: origin.and_then(|o| o.agent_run.clone()),
    }
}

/// Every artifact a person makes, newest change first.
pub(crate) fn list(config_dir: &Path) -> Vec<GalleryItem> {
    list_where(config_dir, listed)
}

/// [`list`] with the skills too, for the gallery's Skills filter (R8.25).
pub(crate) fn list_with_skills(config_dir: &Path) -> Vec<GalleryItem> {
    list_where(config_dir, shown)
}

fn list_where(config_dir: &Path, keep: fn(ArtifactType) -> bool) -> Vec<GalleryItem> {
    let store = ArtifactStore::local(config_dir);
    let tasks = Tasks::read(config_dir);
    let opened = store.opened();
    let mut out: Vec<GalleryItem> = store
        .list()
        .iter()
        .filter(|e| keep(e.artifact_type))
        .map(|e| item(&store, &tasks, &opened, e))
        .collect();
    out.sort_by(|a, b| {
        b.modified
            .at()
            .cmp(&a.modified.at())
            .then_with(|| a.title.cmp(&b.title))
    });
    out
}

/// What a card's miniature is drawn from (design D3 of `gallery-previews`).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct PreviewSource {
    pub id: String,
    /// The start of the head's source, for the text types; `None` for apps, images, other types
    /// and a source that could not be read.
    pub text: Option<String>,
    /// An app whose page shows something without scripts, so its static snapshot is worth
    /// showing; `false` for every other type.
    pub snapshot: bool,
}

/// Ids answered by one call at most: about two screens of cards.
pub(crate) const PREVIEWS_PER_CALL: usize = 48;
/// A source larger than this gives no miniature text (its card shows the type's icon).
const PREVIEW_FILE_BYTES: u64 = 4 * 1024 * 1024;

/// Time that one call spends on calculating sheets; after it, miniatures show their formulas.
const CALCULATING: std::time::Duration = std::time::Duration::from_secs(2);

/// How much of a type's source its miniature needs: a page's start, a sheet's first rows, a few
/// lines of code; a whole deck or diagram, which their renderers need to draw anything.
fn preview_cap(artifact_type: ArtifactType) -> Option<usize> {
    match artifact_type {
        ArtifactType::Document => Some(8 * 1024),
        ArtifactType::Slides | ArtifactType::Diagram => Some(64 * 1024),
        ArtifactType::Sheet => Some(16 * 1024),
        ArtifactType::Code => Some(4 * 1024),
        // An app's page is read whole to decide on a snapshot, then not sent.
        ArtifactType::App => Some(PREVIEW_FILE_BYTES as usize),
        _ => None,
    }
}

/// `text` cut to at most `cap` bytes, at the last line end before it when there is one, and
/// always at a character boundary.
fn cut_at_line(text: &str, cap: usize) -> &str {
    if text.len() <= cap {
        return text;
    }
    let mut end = cap;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let head = &text[..end];
    head.rfind('\n').map_or(head, |nl| &head[..nl])
}

fn preview_source(
    store: &ArtifactStore,
    envelope: &Envelope,
    calculating: &mut std::time::Duration,
) -> PreviewSource {
    let id = envelope.id.to_string();
    let empty = PreviewSource {
        id: id.clone(),
        text: None,
        snapshot: false,
    };
    let (Some(cap), Some(head)) = (preview_cap(envelope.artifact_type), envelope.head_version())
    else {
        return empty;
    };
    let source = envelope.source.path.as_str();
    let small = store.tree(head).is_ok_and(|t| {
        t.files()
            .iter()
            .any(|f| f.path.as_str() == source && f.size <= PREVIEW_FILE_BYTES)
    });
    let text = match store.file(head, source) {
        Ok(Some(bytes)) if small => String::from_utf8_lossy(&bytes).into_owned(),
        Ok(_) => return empty,
        Err(e) => {
            log::warn!("no miniature for an artifact: {e}");
            return empty;
        }
    };
    if envelope.artifact_type == ArtifactType::App {
        let page = crate::chat::canvas::app_html(&text);
        return PreviewSource {
            snapshot: crate::chat::canvas::worth_snapshot(&page),
            ..empty
        };
    }
    // Calculated whole, before it is cut: a total reads rows that the miniature leaves out.
    let text = if envelope.artifact_type == ArtifactType::Sheet && *calculating < CALCULATING {
        let begun = std::time::Instant::now();
        let shown = crate::chat::sheets::with_values(&text);
        *calculating += begun.elapsed();
        shown.unwrap_or(text)
    } else {
        text
    };
    PreviewSource {
        text: Some(cut_at_line(&text, cap).to_string()),
        ..empty
    }
}

/// What the miniatures of artifacts `ids` are drawn from, in the order asked, at most
/// [`PREVIEWS_PER_CALL`]; an id that names no listed artifact is left out. Reads only.
pub(crate) fn preview_sources(config_dir: &Path, ids: &[String]) -> Vec<PreviewSource> {
    let store = ArtifactStore::local(config_dir);
    let mut calculating = std::time::Duration::ZERO;
    ids.iter()
        .take(PREVIEWS_PER_CALL)
        .filter_map(|id| {
            let uuid: Uuid7 = id.parse().ok()?;
            let envelope = store.load(&uuid).ok().filter(|e| shown(e.artifact_type))?;
            Some(preview_source(&store, &envelope, &mut calculating))
        })
        .collect()
}

/// Records that the artifact panel opened artifact `id` now, for the gallery's time line.
pub(crate) fn mark_opened(config_dir: &Path, id: &str) -> Result<(), ChatError> {
    let uuid: Uuid7 = id.parse().map_err(|_| no_artifact(id))?;
    match ArtifactStore::local(config_dir).mark_opened(&uuid) {
        Err(StoreError::NotFound { .. }) => Err(no_artifact(id)),
        other => Ok(other?),
    }
}

fn no_artifact(id: &str) -> ChatError {
    ChatError::Invalid(format!("no artifact `{id}`"))
}

/// Deletes artifact `id`, every version and the content no other artifact uses, after the
/// person confirmed it in the gallery. Internal types, skills too, are not deleted from here. A plain-text
/// copy in its project's folder (R4.6) stays: Cortex does not delete the person's files.
/// Sets which models may read artifact `id` (R5.10), from its menu in the panel or the gallery.
/// The manifest changes; the versions do not.
pub(crate) fn set_classification(
    config_dir: &Path,
    id: &str,
    classification: cortex_artifacts::Classification,
) -> Result<(), ChatError> {
    let uuid: Uuid7 = id.parse().map_err(|_| no_artifact(id))?;
    let store = ArtifactStore::local(config_dir);
    match store.load(&uuid) {
        Ok(e) if shown(e.artifact_type) || of_a_project(e.artifact_type) => {}
        Ok(_) | Err(StoreError::NotFound { .. }) => return Err(no_artifact(id)),
        Err(e) => return Err(e.into()),
    }
    store.set_classification(&uuid, classification)?;
    Ok(())
}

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

    fn make(d: &Path, kind: &str, title: &str, content: &str) -> String {
        crate::chat::canvas::write_kind(
            d,
            "c1",
            None,
            Some(title),
            content,
            "assistant",
            Some(kind),
        )
        .unwrap()
        .id
    }

    /// Every file under `d` with its size and modification time.
    fn files_on_disk(d: &Path) -> Vec<(std::path::PathBuf, u64, std::time::SystemTime)> {
        let mut out: Vec<_> = walkdir::WalkDir::new(d)
            .into_iter()
            .flatten()
            .filter(|e| e.file_type().is_file())
            .map(|e| {
                let m = e.metadata().unwrap();
                (e.into_path(), m.len(), m.modified().unwrap())
            })
            .collect();
        out.sort();
        out
    }

    #[test]
    fn each_type_gives_what_its_miniature_needs() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let doc = make(d, "document", "Plan", "# Plan\n\nThe **first** steps.");
        let deck = make(
            d,
            "slides",
            "Deck",
            "---\nmarp: true\n---\n\n# Q3 plan\n\n---\n\n# Next",
        );
        let diagram = make(d, "diagram", "Flow", "flowchart LR\n  A[Plan] --> B[Go]");
        let sheet = make(d, "sheet", "Budget", "item,cost\nrent,800");
        let code = make(d, "code", "Hello", "print('hi')");
        let app = make(
            d,
            "app",
            "Timer",
            "<h1>Kitchen timer</h1><script>start()</script>",
        );
        let built = make(
            d,
            "app",
            "Built",
            "<div id=app></div><script>render()</script>",
        );
        let image = crate::chat::canvas::create_image(d, "c2", "Fox", "png", b"png".to_vec())
            .unwrap()
            .id;
        let ids = [&doc, &deck, &diagram, &sheet, &code, &app, &built, &image]
            .map(|s| s.to_string())
            .to_vec();
        let mut asked = ids.clone();
        asked.push("not-an-id".into());
        asked.push(Uuid7::new().to_string());
        let sources = preview_sources(d, &asked);
        assert_eq!(
            sources.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
            ids.iter().map(String::as_str).collect::<Vec<_>>(),
            "in the order asked, unknown ids left out"
        );
        let total = make(d, "sheet", "Total", "item,cost\nrent,800\nall,=SUM(B2:B2)");
        let shown = preview_sources(d, std::slice::from_ref(&total))
            .remove(0)
            .text;
        assert_eq!(shown.as_deref(), Some("item,cost\nrent,800\nall,800"));
        let text = |i: usize| sources[i].text.as_deref();
        assert_eq!(text(0), Some("# Plan\n\nThe **first** steps."));
        assert!(text(1).unwrap().contains("# Q3 plan"), "the deck, whole");
        assert!(text(2).unwrap().starts_with("flowchart LR"));
        assert_eq!(text(3), Some("item,cost\nrent,800"));
        assert_eq!(text(4), Some("print('hi')"));
        assert_eq!(
            (text(5), sources[5].snapshot),
            (None, true),
            "an app with a page"
        );
        assert_eq!(
            (text(6), sources[6].snapshot),
            (None, false),
            "an app its script builds"
        );
        assert_eq!(
            (text(7), sources[7].snapshot),
            (None, false),
            "an image is served as itself"
        );
        assert!(sources[..5].iter().all(|s| !s.snapshot));
    }

    #[test]
    fn miniature_sources_are_cut_at_a_line() {
        assert_eq!(cut_at_line("short", 100), "short");
        assert_eq!(cut_at_line("one\ntwo\nthree", 9), "one\ntwo");
        assert_eq!(cut_at_line("ãããã", 3), "ã", "at a character boundary");
        let dir = tempfile::tempdir().unwrap();
        let long = "a line of the document\n".repeat(2000);
        let id = make(dir.path(), "document", "Long", &long);
        let text = preview_sources(dir.path(), &[id]).remove(0).text.unwrap();
        assert!(
            text.len() <= 8 * 1024 && text.ends_with("document"),
            "{}",
            text.len()
        );
        let many: Vec<String> = (0..60).map(|_| Uuid7::new().to_string()).collect();
        assert!(preview_sources(dir.path(), &many).is_empty());
    }

    #[test]
    fn miniatures_and_listing_write_nothing_to_disk() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let id = make(
            d,
            "document",
            "Merger plan",
            "# Merger plan\n\nThe merger closes on Friday.",
        );
        let before = files_on_disk(d);
        let sources = preview_sources(d, std::slice::from_ref(&id));
        assert!(sources[0]
            .text
            .as_deref()
            .unwrap()
            .contains("merger closes"));
        list(d);
        assert_eq!(
            files_on_disk(d),
            before,
            "reading miniatures writes no file"
        );
        // Opening writes one file, of ids and times only.
        mark_opened(d, &id).unwrap();
        let opened = std::fs::read_to_string(ArtifactStore::local(d).root().join("opened.json"))
            .unwrap_or_default();
        assert!(!opened.contains("merger") && !opened.contains("Merger"));
        assert!(list(d)[0].opened.is_some());
        assert!(mark_opened(d, &Uuid7::new().to_string()).is_err());
        assert!(mark_opened(d, "nope").is_err());
    }

    /// Design D11: a gallery of 100 artifacts lists, and a screen of miniatures reads, quickly.
    #[test]
    fn previews_for_a_hundred_artifacts_are_quick() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let kinds = ["document", "slides", "diagram", "sheet", "code", "app"];
        let ids: Vec<String> = (0..100)
            .map(|i| {
                let kind = kinds[i % kinds.len()];
                let body = match kind {
                    "sheet" => "a,b\n1,2\n".repeat(50),
                    "diagram" => "flowchart LR\n  A --> B\n".into(),
                    "app" => "<h1>An app page</h1><p>with text</p>".into(),
                    _ => format!("# Title {i}\n\n{}", "Some text of the body. ".repeat(200)),
                };
                make(d, kind, &format!("Artifact {i}"), &body)
            })
            .collect();
        let started = std::time::Instant::now();
        let items = list(d);
        let listed = started.elapsed();
        let started = std::time::Instant::now();
        let sources = preview_sources(d, &ids[..12]);
        let screen = started.elapsed();
        assert_eq!((items.len(), sources.len()), (100, 12));
        eprintln!("100 artifacts listed in {listed:?}; 12 miniature sources in {screen:?}");
        // Generous bounds for a loaded CI machine; on a desktop both are a few milliseconds.
        assert!(listed.as_millis() < 3000 && screen.as_millis() < 1000);
    }

    #[test]
    fn skills_are_listed_with_their_origin_and_deleted_only_from_their_tab() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let link = "https://example.com/skills/report/SKILL.md";
        crate::chat::skills::save_from(
            d,
            "weekly-report",
            "Use when writing the weekly report.",
            "Gather the numbers, then write.",
            &crate::chat::skills::SkillSource::Link(link.into()),
        )
        .unwrap();
        assert!(list(d).is_empty(), "the other views do not list skills");
        let items = list_with_skills(d);
        let skill = items
            .iter()
            .find(|i| i.artifact_type == ArtifactType::Skill)
            .expect("the skill is listed for the Skills filter");
        assert_eq!(skill.title, "weekly-report");
        assert_eq!(skill.imported.as_deref(), Some(link));
        assert!(
            skill.excerpt.contains("Gather the numbers"),
            "{}",
            skill.excerpt
        );
        set_classification(d, &skill.id, cortex_artifacts::Classification::Confidential).unwrap();
        assert_eq!(
            crate::chat::skill_manifest::classifications(d)
                .get("weekly-report")
                .copied()
                .unwrap_or_default(),
            cortex_artifacts::Classification::Confidential
        );
        assert!(delete(d, &skill.id).is_err());
        assert_eq!(list_with_skills(d).len(), 1);
    }
}

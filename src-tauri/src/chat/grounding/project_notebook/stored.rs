//! A project's notebook as an artifact (design D1 of `project-notebook`): one `project-notebook`
//! artifact in the app's store, whose origin is the project, with `source/notebook.md` and the
//! record of the sections Cortex wrote (`assets/notebook.json`) in every version. The store keeps
//! every version and seals them (R2.11), so the history needs nothing of its own.

mod vault;
pub(crate) use vault::{changed_by, has_pages, import_edits, managed_paths, pages};

use chrono::{DateTime, Utc};
use cortex_artifacts::{
    Actor, AiGenerated, ArtifactType, AuthorId, ContentPath, Encoding, Envelope, LocalId,
    MediaType, ModelId, Origin, PrincipalKind, Saved, Slug, Source,
};
use serde::Serialize;
use std::path::Path;

use super::{Notebook, NotebookText, Record};
use crate::chat::artifacts::{ArtifactStore, ContentFile, Create, Save};
use crate::chat::error::ChatError;
use crate::chat::store::Project;

const SOURCE: &str = "source/notebook.md";
const RECORD: &str = "assets/notebook.json";
/// Who Cortex's versions are by.
const CORTEX: &str = "agent:cortex-notebook";

/// Who saves a version.
#[derive(Debug, Clone, PartialEq)]
pub enum Author {
    /// Cortex's consolidation; the model that wrote it, when one did.
    Cortex { model: Option<String> },
    /// The person, editing or restoring.
    Person,
}

impl Author {
    fn actor(&self) -> Actor {
        match self {
            Author::Person => Actor::local_user(),
            Author::Cortex { model } => Actor {
                id: AuthorId::try_from(CORTEX).expect("a valid agent id"),
                model: model
                    .as_deref()
                    .and_then(|m| ModelId::try_from(format!("model:{m}").as_str()).ok()),
                on_behalf_of: None,
            },
        }
    }
}

/// A notebook's head as the app reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct Head {
    pub envelope: Envelope,
    pub markdown: String,
    pub record: Record,
}

impl Head {
    pub(crate) fn text(&self) -> NotebookText {
        NotebookText {
            markdown: self.markdown.clone(),
            record: self.record.clone(),
            updated_at: self.envelope.modified_at.at(),
        }
    }
}

/// One version, as the notebook's history shows it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(
    feature = "typescript",
    derive(ts_rs::TS),
    ts(export, rename = "NotebookVersion")
)]
pub struct VersionView {
    /// 1 for the first.
    pub number: usize,
    pub by_cortex: bool,
    #[cfg_attr(feature = "typescript", ts(type = "string"))]
    pub at: DateTime<Utc>,
    pub message: Option<String>,
}

/// A notebook as the Caderno tab shows it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(
    feature = "typescript",
    derive(ts_rs::TS),
    ts(export, rename = "NotebookView")
)]
pub struct View {
    pub markdown: String,
    /// Newest last, as the store keeps them.
    pub versions: Vec<VersionView>,
    /// The headings of the sections that are the person's.
    pub yours: Vec<String>,
    #[cfg_attr(feature = "typescript", ts(type = "string"))]
    pub updated_at: DateTime<Utc>,
}

/// Whether `envelope` is the notebook of `project`.
pub(crate) fn is_notebook_of(envelope: &Envelope, project: &str) -> bool {
    envelope.artifact_type == ArtifactType::ProjectNotebook
        && envelope
            .provenance
            .origin
            .as_ref()
            .and_then(|o| o.project_id.as_ref())
            .is_some_and(|p| p.as_str() == project)
}

/// The notebook of `project` among `envelopes`: the oldest, should two first saves have raced.
pub(crate) fn pick(
    envelopes: impl IntoIterator<Item = Envelope>,
    project: &str,
) -> Option<Envelope> {
    envelopes
        .into_iter()
        .filter(|e| is_notebook_of(e, project))
        .min_by(|a, b| a.created_at.at().cmp(&b.created_at.at()))
}

/// The notebook of `project`, when it has one.
pub(crate) fn find(store: &ArtifactStore, project: &str) -> Option<Envelope> {
    pick(store.list(), project)
}

/// An artifact that is there and whose manifest cannot be read.
pub(crate) struct Unread {
    pub(crate) id: String,
    /// What is left of the manifest's text; `None` when not even that can be opened.
    pub(crate) says: Option<String>,
}

impl Unread {
    /// Whether what is left still says it is the `kind` of `project`, or says nothing: it may be.
    pub(crate) fn is(&self, kind: ArtifactType, project: &str) -> bool {
        self.says.is_none() || (self.names(kind.as_str()) && self.names(project))
    }

    /// Whether what is left still holds `value`.
    pub(crate) fn names(&self, value: &str) -> bool {
        let value = format!("\"{value}\"");
        (self.says.as_ref()).is_some_and(|says| says.contains(&value))
    }
}

/// The artifacts whose manifest cannot be read, without the ones `known` to be fine.
pub(crate) fn unread(store: &ArtifactStore, known: impl Fn(&Path) -> bool) -> Vec<Unread> {
    (store.manifests().into_iter())
        .filter(|manifest| !known(manifest) && store.envelope_at(manifest).is_err())
        .filter_map(|manifest| {
            Some(Unread {
                id: manifest
                    .parent()?
                    .file_name()?
                    .to_string_lossy()
                    .into_owned(),
                says: crate::chat::at_rest::read(&manifest)
                    .ok()
                    .map(|bytes| String::from_utf8_lossy(&bytes).into_owned()),
            })
        })
        .collect()
}

/// `found`, the `kind` of `project`; an error when there is none because the project's is there and
/// cannot be read, so that nobody writes a second one or takes it for a new project.
pub(crate) fn whole(
    store: &ArtifactStore,
    kind: ArtifactType,
    project: &str,
    found: Option<Envelope>,
) -> Result<Option<Envelope>, ChatError> {
    if found.is_none() && unread(store, |_| false).iter().any(|u| u.is(kind, project)) {
        let why = "What this project keeps cannot be read, so it was left as it is.";
        return Err(ChatError::Invalid(why.into()));
    }
    Ok(found)
}

fn find_whole(store: &ArtifactStore, project: &str) -> Result<Option<Envelope>, ChatError> {
    let found = find(store, project);
    whole(store, ArtifactType::ProjectNotebook, project, found)
}

/// The text and record of `envelope`'s head.
pub(crate) fn head(store: &ArtifactStore, envelope: &Envelope) -> Result<Head, ChatError> {
    let version = envelope
        .head_version()
        .ok_or_else(|| ChatError::Invalid("The notebook has no version.".into()))?;
    let markdown = store
        .file(version, SOURCE)?
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default();
    let mut record = store
        .file(version, RECORD)?
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    Ok(Head {
        envelope: envelope.clone(),
        markdown: vault::live(store, envelope, markdown, &mut record)?,
        record,
    })
}

/// The head of `project`'s notebook, when it has one.
pub(crate) fn load(store: &ArtifactStore, project: &str) -> Result<Option<Head>, ChatError> {
    find_whole(store, project)?
        .map(|e| head(store, &e))
        .transpose()
}

/// A draft must not replace a change made outside the window.
pub(crate) fn check_expected(
    store: &ArtifactStore,
    project: &str,
    expected: Option<&str>,
) -> Result<(), ChatError> {
    let actual = load(store, project)?;
    if actual.as_ref().map(|h| h.markdown.as_str()) != expected {
        return Err(vault::conflict());
    }
    Ok(())
}

fn files(markdown: &str, record: &Record) -> Result<(Source, Vec<ContentFile>), ChatError> {
    let media = |m: &str| MediaType::try_from(m).map_err(ChatError::internal);
    let path = |p: &str| ContentPath::try_from(p).map_err(ChatError::internal);
    let source = Source {
        path: SOURCE.try_into().map_err(ChatError::internal)?,
        format: Slug::try_from("markdown").map_err(ChatError::internal)?,
        media_type: media("text/markdown")?,
        encoding: Some(Encoding::Utf8),
    };
    let files = vec![
        ContentFile {
            path: path(SOURCE)?,
            media_type: media("text/markdown")?,
            bytes: markdown.as_bytes().to_vec(),
        },
        ContentFile {
            path: path(RECORD)?,
            media_type: media("application/json")?,
            bytes: serde_json::to_vec_pretty(record).map_err(ChatError::internal)?,
        },
    ];
    Ok((source, files))
}

/// Saves `markdown` and `record` as `project`'s notebook by `author`: the first save creates the
/// artifact. Returns the new head, or `None` when nothing changed.
pub(crate) fn save(
    store: &ArtifactStore,
    project: &Project,
    markdown: &str,
    record: &Record,
    author: Author,
    message: &str,
) -> Result<Option<Envelope>, ChatError> {
    let _grant = vault::lock(store, &project.id);
    let existing = find_whole(store, &project.id)?;
    let prepared = vault::prepare(store, existing.as_ref())?;
    let (source, files) = files(markdown, record)?;
    let saved = match existing {
        Some(existing) => {
            let (envelope, saved) = store.save(
                &existing.id,
                Save {
                    source,
                    files,
                    author: author.actor(),
                    message: Some(message.to_string()),
                    title: Some(project.name.clone()).filter(|n| !n.trim().is_empty()),
                },
            )?;
            matches!(saved, Saved::Added(_)).then_some(envelope)
        }
        None => {
            let origin = Origin {
                project_id: Some(
                    LocalId::try_from(project.id.as_str()).map_err(ChatError::internal)?,
                ),
                ..Origin::default()
            };
            let ai_generated = match author {
                Author::Person => AiGenerated::None,
                Author::Cortex { .. } => AiGenerated::Generated,
            };
            let envelope = store.create(Create {
                artifact_type: ArtifactType::ProjectNotebook,
                title: if project.name.trim().is_empty() {
                    "Notebook".into()
                } else {
                    project.name.clone()
                },
                source,
                files,
                author: author.actor(),
                ai_generated,
                origin: Some(origin),
                // Kept by Cortex for the project, not made by the person: the envelope's default.
                classification: cortex_artifacts::Classification::default(),
            })?;
            Some(envelope)
        }
    };
    if let Some(envelope) = &saved {
        vault::finish(store, envelope, markdown, prepared)?;
    } else if prepared.is_some() {
        // A restore can match the sealed head but differ from the live pages.
        if let Some(envelope) = find(store, &project.id) {
            vault::finish(store, &envelope, markdown, prepared)?;
        }
    }
    Ok(saved)
}

/// The person's save of the whole notebook: the new text with the head's record, so whose each
/// section is reads from the text (design D3).
pub(crate) fn save_by_person(
    store: &ArtifactStore,
    project: &Project,
    markdown: &str,
) -> Result<Option<Envelope>, ChatError> {
    let mut record = Record::default();
    if let Some(head) = load(store, &project.id)? {
        record = head.record;
        record.trace(&head.markdown, markdown);
    }
    save(store, project, markdown, &record, Author::Person, "Edited")
}

/// The history, oldest first.
pub(crate) fn versions(envelope: &Envelope) -> Vec<VersionView> {
    envelope
        .versions
        .iter()
        .enumerate()
        .map(|(i, v)| VersionView {
            number: i + 1,
            by_cortex: v.author.id.kind() != PrincipalKind::User,
            at: v.created.at(),
            message: v.message.clone(),
        })
        .collect()
}

/// The notebook as the tab shows it.
pub(crate) fn view(head: &Head) -> View {
    View {
        markdown: head.markdown.clone(),
        versions: versions(&head.envelope),
        yours: super::yours(&head.markdown, &head.record),
        updated_at: head.envelope.modified_at.at(),
    }
}

pub(crate) fn version_files(
    store: &ArtifactStore,
    envelope: &Envelope,
    number: usize,
) -> Result<(String, Record), ChatError> {
    let version = number
        .checked_sub(1)
        .and_then(|i| envelope.versions.get(i))
        .ok_or_else(|| ChatError::Invalid(format!("The notebook has no version {number}.")))?;
    let markdown = store
        .file(version, SOURCE)?
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default();
    let record = store
        .file(version, RECORD)?
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    Ok((markdown, record))
}

/// The text of version `number` (1 for the first).
pub(crate) fn version_text(
    store: &ArtifactStore,
    envelope: &Envelope,
    number: usize,
) -> Result<String, ChatError> {
    version_files(store, envelope, number).map(|(m, _)| m)
}

/// Makes version `number` current again as a new version by the person, with its record: the
/// sections that were Cortex's then are Cortex's again. Every version is kept.
pub(crate) fn restore(
    store: &ArtifactStore,
    project: &Project,
    number: usize,
) -> Result<Option<Envelope>, ChatError> {
    let envelope = find(store, &project.id)
        .ok_or_else(|| ChatError::Invalid("This project has no notebook.".into()))?;
    let (markdown, record) = version_files(store, &envelope, number)?;
    save(
        store,
        project,
        &markdown,
        &record,
        Author::Person,
        &format!("Restored version {number}"),
    )
}

/// Deletes `project`'s notebook and every version of it, when it has one.
pub(crate) fn delete(store: &ArtifactStore, project: &str) -> Result<(), ChatError> {
    for envelope in store
        .list()
        .into_iter()
        .filter(|e| is_notebook_of(e, project))
    {
        store.delete(&envelope.id)?;
    }
    Ok(())
}

/// Whether `markdown` has anything in it besides blank lines.
pub(crate) fn has_content(markdown: &str) -> bool {
    let notebook = Notebook::parse(markdown);
    !notebook.preamble.is_empty() || !notebook.sections.is_empty()
}

#[cfg(test)]
mod tests;

//! Versions of a canvas as files: restoring one as a new version (the panel's Undo and Restore),
//! saving a generated image as an image artifact, creating one the person made without the
//! assistant (an imported file, a template), and reading a version's entry file to export or
//! serve it. Each works on the files in the store, so binary content round-trips unchanged.

use std::path::Path;

use cortex_artifacts::{AiGenerated, LocalId, Origin};

use super::{actor, canvas_of, envelope, no_canvas, stored, Canvas, Depth};
use crate::chat::artifacts::{ArtifactStore, ContentFile, Create, Original, Save};
use crate::chat::error::ChatError;

/// Makes version `number` (1 for the first) current again by saving its files as a new version
/// by `author`: the person, with the review's "Undo" and the history's "Restore", or the assistant,
/// when its own change broke an app. Every version is kept, the one it replaces included. Restoring the current version adds nothing.
pub(in crate::chat) fn restore(
    config_dir: &Path,
    id: &str,
    number: usize,
    author: &str,
) -> Result<Canvas, ChatError> {
    let store = ArtifactStore::local(config_dir);
    let existing = envelope(&store, id)?;
    let version = number
        .checked_sub(1)
        .and_then(|i| existing.versions.get(i))
        .ok_or_else(|| ChatError::Invalid(format!("This canvas has no version {number}.")))?;
    let files: Vec<ContentFile> = store
        .files(version)?
        .into_iter()
        .map(|(path, bytes)| ContentFile {
            media_type: stored::media_type(path.as_str()),
            path,
            bytes,
        })
        .collect();
    // The entry file of that version: the current one when it is still there, else its first.
    let mut source = existing.source.clone();
    if !files
        .iter()
        .any(|f| f.path.as_str() == source.path.as_str())
    {
        let first = files
            .iter()
            .find(|f| f.path.as_str().starts_with("source/"))
            .ok_or_else(|| no_canvas(id))?;
        source.path = first
            .path
            .as_str()
            .try_into()
            .map_err(ChatError::internal)?;
        source.media_type = first.media_type.clone();
    }
    let save = Save {
        source,
        files,
        author: actor(author),
        message: Some(format!("Restored version {number}")),
        title: None,
    };
    let (envelope, _) = store.save(&existing.id, save)?;
    crate::chat::project_folder::copy_artifact(config_dir, &envelope);
    canvas_of(&store, &envelope, Depth::All).ok_or_else(|| no_canvas(id))?
}

/// Saves a generated image as a new image artifact of the conversation, titled `title`. The
/// image's bytes are its only file; `extension` is the one `generate_image` gave it.
pub(in crate::chat) fn create_image(
    config_dir: &Path,
    conversation_id: &str,
    title: &str,
    extension: &str,
    bytes: Vec<u8>,
) -> Result<Canvas, ChatError> {
    let media = stored::image_media_type(extension)
        .ok_or_else(|| ChatError::Invalid(format!("`{extension}` is not an image format.")))?;
    let path = format!("source/image.{extension}");
    let media_type = stored::media_type(&path);
    let source = cortex_artifacts::Source {
        path: path.as_str().try_into().map_err(ChatError::internal)?,
        format: cortex_artifacts::Slug::try_from(extension).map_err(ChatError::internal)?,
        media_type: cortex_artifacts::MediaType::try_from(media).map_err(ChatError::internal)?,
        encoding: None,
    };
    let origin = super::origin_of(config_dir, conversation_id)?;
    let title = crate::support::text::clip(title.trim(), 80);
    let store = ArtifactStore::local(config_dir);
    let envelope = store.create(Create {
        artifact_type: cortex_artifacts::ArtifactType::Image,
        title: if title.is_empty() {
            "Image".into()
        } else {
            title
        },
        files: vec![ContentFile {
            path: source.path.clone().into(),
            media_type,
            bytes,
        }],
        source,
        author: actor("assistant"),
        ai_generated: AiGenerated::Generated,
        origin: Some(origin),
        classification: crate::chat::privacy::new_artifacts(config_dir),
    })?;
    crate::chat::traces::track(config_dir, "image", &envelope.id.to_string());
    crate::chat::project_folder::copy_artifact(config_dir, &envelope);
    let id = envelope.id.to_string();
    canvas_of(&store, &envelope, Depth::Head).ok_or_else(|| no_canvas(&id))?
}

/// Who an artifact the person made belongs to: a chat (it then rides in that chat's prompt), a
/// project (made from the Library scoped to it, R4.8: it shows in the project's part of the
/// Library), or neither.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::chat) enum Owner<'a> {
    None,
    Chat(&'a str),
    Project(&'a str),
}

impl<'a> Owner<'a> {
    /// The owner a command names: the chat when it gives one, else the project, else none.
    pub(in crate::chat) fn of(chat: Option<&'a str>, project: Option<&'a str>) -> Self {
        match (chat, project) {
            (Some(c), _) => Owner::Chat(c),
            (None, Some(p)) => Owner::Project(p),
            (None, None) => Owner::None,
        }
    }

    /// The origin it gives the artifact. A project must exist: an unknown id is refused rather
    /// than filed under a project no one can open.
    fn origin(self, config_dir: &Path) -> Result<Option<Origin>, ChatError> {
        match self {
            Owner::None => Ok(None),
            Owner::Chat(chat) => super::origin_of(config_dir, chat).map(Some),
            Owner::Project(project) => {
                if !crate::chat::store::load_projects(config_dir)
                    .iter()
                    .any(|p| p.id == project)
                {
                    return Err(ChatError::Invalid(format!(
                        "There is no project `{project}`."
                    )));
                }
                let project_id = LocalId::try_from(project)
                    .map_err(|_| ChatError::Invalid(format!("invalid project id `{project}`")))?;
                Ok(Some(Origin {
                    project_id: Some(project_id),
                    ..Origin::default()
                }))
            }
        }
    }
}

/// Creates a document, presentation or sheet the person made without the assistant: an
/// imported file, kept as `original`, or a template, owned by `owner`; either way the person can
/// edit it.
pub(in crate::chat) fn create_by_person(
    config_dir: &Path,
    owner: Owner<'_>,
    kind: &str,
    title: &str,
    content: &str,
    original: Option<Original>,
) -> Result<Canvas, ChatError> {
    if !matches!(kind, "document" | "slides" | "sheet") {
        return Err(ChatError::Invalid(format!(
            "`{kind}` is not made from a file or a template."
        )));
    }
    let artifact_type = stored::type_of(kind);
    let (source, files) = stored::content_files(kind, content, None)?;
    let origin = owner.origin(config_dir)?;
    let title = crate::support::text::clip(title.trim(), 120);
    let new = Create {
        artifact_type,
        title: if title.is_empty() {
            "Untitled".into()
        } else {
            title
        },
        source,
        files,
        author: actor("user"),
        ai_generated: AiGenerated::None,
        origin,
        classification: crate::chat::privacy::new_artifacts(config_dir),
    };
    let store = ArtifactStore::local(config_dir);
    let envelope = match original {
        Some(original) => store.create_with_original(new, original)?,
        None => store.create(new)?,
    };
    crate::chat::traces::track(config_dir, kind, &envelope.id.to_string());
    crate::chat::project_folder::copy_artifact(config_dir, &envelope);
    let id = envelope.id.to_string();
    canvas_of(&store, &envelope, Depth::All).ok_or_else(|| no_canvas(&id))?
}

/// A document or presentation made from a built-in template (R4.7): the window writes the
/// template in the person's language; no chat, no model.
pub(in crate::chat) fn create_from_template(
    config_dir: &Path,
    owner: Owner<'_>,
    artifact_type: cortex_artifacts::ArtifactType,
    title: &str,
    content: &str,
) -> Result<Canvas, ChatError> {
    match artifact_type {
        cortex_artifacts::ArtifactType::Document | cortex_artifacts::ArtifactType::Slides => {
            let kind = super::kind_of(artifact_type).unwrap_or("document");
            create_by_person(config_dir, owner, kind, title, content, None)
        }
        other => Err(ChatError::Invalid(format!(
            "There are no templates for `{}`.",
            other.as_str()
        ))),
    }
}

/// The entry file of version `number` (the current one when `None`): its name and bytes. For
/// exporting and serving types whose content is a file of its own (images, diagrams, code).
pub(in crate::chat) fn version_file(
    config_dir: &Path,
    id: &str,
    number: Option<usize>,
) -> Result<(String, Vec<u8>), ChatError> {
    let store = ArtifactStore::local(config_dir);
    let envelope = envelope(&store, id)?;
    let version = match number {
        Some(n) => n.checked_sub(1).and_then(|i| envelope.versions.get(i)),
        None => envelope.versions.iter().find(|v| v.id == envelope.head),
    }
    .ok_or_else(|| {
        ChatError::Invalid(format!(
            "This canvas has no version {}.",
            number.unwrap_or(0)
        ))
    })?;
    let files = store.files(version)?;
    let (path, bytes) = files
        .iter()
        .find(|(p, _)| p.as_str() == envelope.source.path.as_str())
        .or_else(|| files.first())
        .cloned()
        .ok_or_else(|| no_canvas(id))?;
    let name = path
        .as_str()
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .to_string();
    Ok((name, bytes))
}

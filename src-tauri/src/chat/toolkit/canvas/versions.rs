//! Versions of a canvas as files: restoring one as a new version (the panel's Undo and Restore),
//! saving a generated image as an image artifact, and reading a version's entry file to export or
//! serve it. Each works on the files in the store, so binary content round-trips unchanged.

use std::path::Path;

use cortex_artifacts::{AiGenerated, LocalId, Origin};

use super::{actor, canvas_of, envelope, no_canvas, stored, Canvas, Depth};
use crate::chat::artifacts::{ArtifactStore, ContentFile, Create, Save};
use crate::chat::error::ChatError;

/// Makes version `number` (1 for the first) current again by saving its files as a new version
/// by the person: the review's "Undo" and the history's "Restore". Every version is kept, the one
/// it replaces included. Restoring the current version adds nothing.
pub(in crate::chat) fn restore(
    config_dir: &Path,
    id: &str,
    number: usize,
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
        author: actor("user"),
        message: Some(format!("Restored version {number}")),
        title: None,
    };
    let (envelope, _) = store.save(&existing.id, save)?;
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
    let chat_id = LocalId::try_from(conversation_id)
        .map_err(|_| ChatError::Invalid(format!("invalid conversation id `{conversation_id}`")))?;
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
        origin: Some(Origin {
            chat_id: Some(chat_id),
            ..Origin::default()
        }),
    })?;
    crate::chat::traces::track(config_dir, "image", &envelope.id.to_string());
    let id = envelope.id.to_string();
    canvas_of(&store, &envelope, Depth::Head).ok_or_else(|| no_canvas(&id))?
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

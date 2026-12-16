//! A canvas as an artifact: which envelope type and files each kind of canvas is stored as, and
//! how an artifact's versions are read back into the canvas the window and the model see.

use cortex_artifacts::{
    Actor, ArtifactType, AuthorId, ContentPath, Encoding, Envelope, MediaType, PrincipalKind, Slug,
    Source, UserId,
};

use super::{app_files, entry, mime, AppFile, Bundle, Canvas, Version};
use crate::chat::artifacts::{ArtifactStore, ContentFile};
use crate::chat::error::ChatError;

/// How much of a canvas's history is read. A canvas keeps every version (decision C3), so lists
/// read only the current text; older versions keep their author and time with empty content.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Depth {
    Head,
    All,
}

/// The kind a canvas has for an artifact type; other types are not canvases.
pub(in crate::chat) fn kind_of(artifact_type: ArtifactType) -> Option<&'static str> {
    match artifact_type {
        ArtifactType::Document => Some("document"),
        ArtifactType::Sheet => Some("sheet"),
        ArtifactType::App => Some("app"),
        _ => None,
    }
}

pub(super) fn type_of(kind: &str) -> ArtifactType {
    match kind {
        "app" => ArtifactType::App,
        "sheet" => ArtifactType::Sheet,
        _ => ArtifactType::Document,
    }
}

/// The chat assistant, which is not a named Agente, acting for the person.
fn assistant() -> Actor {
    Actor {
        id: AuthorId::try_from("agent:assistant").expect("a valid agent id"),
        model: None,
        on_behalf_of: Some(UserId::try_from("user:local").expect("a valid user id")),
    }
}

pub(super) fn actor(author: &str) -> Actor {
    if author == "user" {
        Actor::local_user()
    } else {
        assistant()
    }
}

fn author_of(actor: &Actor) -> String {
    match actor.id.kind() {
        PrincipalKind::User => "user",
        _ => "assistant",
    }
    .into()
}

/// A media type the envelope accepts, from a file name (`mime` without its parameters).
fn media_type(path: &str) -> MediaType {
    // `mime` serves Markdown to the app frame as plain text; the manifest names what it is.
    let essence = if path.ends_with(".md") {
        "text/markdown"
    } else {
        mime(path).split(';').next().unwrap_or_default()
    };
    MediaType::try_from(essence)
        .or_else(|_| MediaType::try_from("application/octet-stream"))
        .expect("a valid media type")
}

fn text_source(path: &str, format: &str) -> Result<Source, ChatError> {
    Ok(Source {
        path: path.try_into().map_err(ChatError::internal)?,
        format: Slug::try_from(format).map_err(ChatError::internal)?,
        media_type: media_type(path),
        encoding: Some(Encoding::Utf8),
    })
}

/// A canvas's content as the files of an artifact version: a document is `source/document.md`,
/// a sheet `source/sheet.csv`, a one-file app `source/index.html`, and a multi-file app each of
/// its files under `source/`, with its entry page as the source.
pub(super) fn content_files(
    kind: &str,
    content: &str,
) -> Result<(Source, Vec<ContentFile>), ChatError> {
    let file = |path: String, text: &str| -> Result<ContentFile, ChatError> {
        Ok(ContentFile {
            media_type: media_type(&path),
            path: ContentPath::try_from(path.as_str()).map_err(|_| {
                ChatError::Invalid(format!(
                    "`{}` is not a usable file path; use relative paths like css/app.css.",
                    path.trim_start_matches("source/")
                ))
            })?,
            bytes: text.as_bytes().to_vec(),
        })
    };
    let one = |path: &str, format: &str| -> Result<(Source, Vec<ContentFile>), ChatError> {
        Ok((
            text_source(path, format)?,
            vec![file(path.into(), content)?],
        ))
    };
    match (kind, app_files(content)) {
        ("sheet", _) => one("source/sheet.csv", "csv"),
        ("app", Some(files)) => {
            let entry = entry(&files).map_or("index.html", |f| f.path.as_str());
            let source = text_source(&format!("source/{entry}"), "html")?;
            let files = files
                .iter()
                .map(|f| file(format!("source/{}", f.path), &f.content))
                .collect::<Result<_, _>>()?;
            Ok((source, files))
        }
        ("app", None) => one("source/index.html", "html"),
        _ => one("source/document.md", "markdown"),
    }
}

/// A version's files back as a canvas's content: the inverse of [`content_files`]. A multi-file
/// app lists its entry page first, so `entry` finds the same page as before it was saved.
fn content_of(kind: &str, source: &str, files: Vec<(ContentPath, Vec<u8>)>) -> String {
    let text = |bytes: Vec<u8>| String::from_utf8_lossy(&bytes).into_owned();
    let one_file =
        files.len() == 1 && (kind != "app" || files[0].0.as_str() == "source/index.html");
    if kind != "app" || one_file {
        return files
            .into_iter()
            .next()
            .map(|(_, b)| text(b))
            .unwrap_or_default();
    }
    let mut files: Vec<AppFile> = files
        .into_iter()
        .map(|(path, bytes)| AppFile {
            path: path
                .as_str()
                .strip_prefix("source/")
                .unwrap_or(path.as_str())
                .to_string(),
            content: text(bytes),
        })
        .collect();
    let entry = source.strip_prefix("source/").unwrap_or(source);
    files.sort_by_key(|f| f.path != entry);
    serde_json::to_string(&Bundle { files }).unwrap_or_default()
}

/// The canvas an artifact is, read to `depth`; `None` when it is not a canvas.
pub(super) fn canvas_of(
    store: &ArtifactStore,
    envelope: &Envelope,
    depth: Depth,
) -> Option<Result<Canvas, ChatError>> {
    let kind = kind_of(envelope.artifact_type)?;
    let versions = envelope.versions.iter().map(|v| {
        let content = if depth == Depth::All || v.id == envelope.head {
            content_of(kind, envelope.source.path.as_str(), store.files(v)?)
        } else {
            String::new()
        };
        Ok(Version {
            content,
            author: author_of(&v.author),
            at: v.created.at(),
        })
    });
    Some(versions.collect::<Result<_, ChatError>>().map(|versions| {
        Canvas {
            id: envelope.id.to_string(),
            conversation_id: envelope
                .provenance
                .origin
                .as_ref()
                .and_then(|o| o.chat_id.as_ref())
                .map(|c| c.to_string())
                .unwrap_or_default(),
            title: envelope.title.clone(),
            kind: kind.into(),
            versions,
        }
    }))
}

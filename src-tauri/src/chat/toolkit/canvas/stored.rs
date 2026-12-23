//! A canvas as an artifact: which envelope type and files each kind of canvas is stored as, and
//! how an artifact's versions are read back into the canvas the window and the model see.
//!
//! Besides documents, sheets and apps, diagrams (Mermaid), presentations (Marp Markdown), code
//! files and generated images are canvases too, so every artifact the side panel opens has the
//! same shape. An image's content is its file name, never its bytes: the window loads the bytes
//! from the app protocol.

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
        ArtifactType::Diagram => Some("diagram"),
        ArtifactType::Slides => Some("slides"),
        ArtifactType::Code => Some("code"),
        ArtifactType::Image => Some("image"),
        _ => None,
    }
}

pub(in crate::chat) fn type_of(kind: &str) -> ArtifactType {
    match kind {
        "app" => ArtifactType::App,
        "sheet" => ArtifactType::Sheet,
        "diagram" => ArtifactType::Diagram,
        "slides" => ArtifactType::Slides,
        "code" => ArtifactType::Code,
        "image" => ArtifactType::Image,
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

/// The file extension a code file in `language` gets; unknown languages are plain text.
pub(super) fn code_extension(language: &str) -> &'static str {
    match language.trim().to_ascii_lowercase().as_str() {
        "python" | "py" => "py",
        "rust" | "rs" => "rs",
        "typescript" | "ts" => "ts",
        "javascript" | "js" => "js",
        "tsx" => "tsx",
        "jsx" => "jsx",
        "html" => "html",
        "css" => "css",
        "json" => "json",
        "yaml" | "yml" => "yaml",
        "toml" => "toml",
        "sql" => "sql",
        "bash" | "sh" | "shell" => "sh",
        "go" => "go",
        "java" => "java",
        "kotlin" => "kt",
        "swift" => "swift",
        "c" => "c",
        "cpp" | "c++" => "cpp",
        "csharp" | "c#" | "cs" => "cs",
        "ruby" | "rb" => "rb",
        "php" => "php",
        "r" => "r",
        "lua" => "lua",
        "markdown" | "md" => "md",
        "xml" => "xml",
        _ => "txt",
    }
}

/// A code file's language as the manifest's format: the name the model gave, as a slug, or
/// `text` when it gave none or one that is not a slug.
fn code_format(language: Option<&str>) -> String {
    language
        .map(|l| match l.trim().to_ascii_lowercase().as_str() {
            "c++" => "cpp".to_string(),
            "c#" => "csharp".to_string(),
            other => other.to_string(),
        })
        .filter(|l| Slug::try_from(l.as_str()).is_ok())
        .unwrap_or_else(|| "text".into())
}

/// The language of a stored code file: its format, unless that is the `text` fallback.
pub(super) fn language_of(envelope: &Envelope) -> String {
    if envelope.artifact_type != ArtifactType::Code || envelope.source.format.as_str() == "text" {
        return String::new();
    }
    envelope.source.format.as_str().to_string()
}

/// The image formats `generate_image` writes, by extension.
pub(super) fn image_media_type(extension: &str) -> Option<&'static str> {
    match extension {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "webp" => Some("image/webp"),
        "gif" => Some("image/gif"),
        _ => None,
    }
}

/// A media type the envelope accepts, from a file name (`mime` without its parameters).
pub(super) fn media_type(path: &str) -> MediaType {
    let extension = path.rsplit('.').next().unwrap_or_default();
    // `mime` serves Markdown to the app frame as plain text; the manifest names what it is.
    let essence = if path.ends_with(".md") {
        "text/markdown"
    } else if path.ends_with(".mmd") {
        "text/vnd.mermaid"
    } else if let Some(image) = image_media_type(extension) {
        image
    } else if path.starts_with("source/code.") && mime(path).starts_with("application/octet") {
        "text/plain"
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
/// a sheet `source/sheet.csv`, a diagram `source/diagram.mmd`, a presentation (Marp Markdown)
/// `source/slides.md`, a code file `source/code.<extension of its language>`, a one-file app
/// `source/index.html`, and a multi-file app each of its files under `source/`, with its entry
/// page as the source. Images are not text and are saved by [`super::create_image`].
pub(in crate::chat) fn content_files(
    kind: &str,
    content: &str,
    language: Option<&str>,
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
        ("diagram", _) => one("source/diagram.mmd", "mermaid"),
        ("slides", _) => one("source/slides.md", "marp"),
        ("code", _) => {
            let format = code_format(language);
            let path = format!("source/code.{}", code_extension(&format));
            one(&path, &format)
        }
        ("image", _) => Err(ChatError::Invalid(
            "An image is not changed as text; make a new one with generate_image.".into(),
        )),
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
    if kind == "image" {
        return source.rsplit('/').next().unwrap_or(source).to_string();
    }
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

/// The text of an app as its version `number` (1-based) left it; `None` when there is no such
/// version.
pub(super) fn version_text(
    store: &ArtifactStore,
    envelope: &Envelope,
    number: usize,
) -> Option<Result<String, ChatError>> {
    let version = envelope.versions.get(number.checked_sub(1)?)?;
    let kind = kind_of(envelope.artifact_type)?;
    let source = envelope.source.path.as_str();
    Some(
        store
            .files(version)
            .map(|files| content_of(kind, source, files))
            .map_err(ChatError::from),
    )
}

/// The canvas an artifact is, read to `depth`; `None` when it is not a canvas.
pub(super) fn canvas_of(
    store: &ArtifactStore,
    envelope: &Envelope,
    depth: Depth,
) -> Option<Result<Canvas, ChatError>> {
    let kind = kind_of(envelope.artifact_type)?;
    let versions = envelope.versions.iter().map(|v| {
        let content = if kind == "image" {
            // The file name only: the bytes are served by the app protocol, not read here.
            content_of(kind, envelope.source.path.as_str(), Vec::new())
        } else if depth == Depth::All || v.id == envelope.head {
            content_of(kind, envelope.source.path.as_str(), store.files(v)?)
        } else {
            String::new()
        };
        Ok(Version {
            id: Some(v.id),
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
            language: language_of(envelope),
            versions,
            classification: envelope.classification,
        }
    }))
}

//! Canvases: documents the assistant writes and the user edits beside the conversation.
//!
//! A canvas belongs to one conversation and keeps every version, so either side can change it
//! and earlier drafts stay recoverable. Canvases are artifacts: each is kept in the artifact
//! store (`chat/artifact-store`) with its envelope and content-addressed versions, with no limit
//! on their number; canvases saved before the store (`chat/canvases/`) are not read.
//!
//! The model creates and rewrites canvases with the `canvas` tool; the current text of each
//! rides in the system prompt, so it sees the user's own edits on the next turn. To change part
//! of an existing canvas the model sends targeted edits instead of the whole text
//! ([`canvas_edits`]); either way a call saves one version.

use crate::chat::error::ChatError;
use std::path::Path;

use chrono::{DateTime, Utc};
use cortex_artifacts::{AiGenerated, Envelope, LocalId, Origin, Uuid7};
use serde::{Deserialize, Serialize};

use crate::chat::artifacts::{ArtifactStore, Create, Save};
use crate::chat::toolkit::canvas_edits::{self, Edit};
use crate::support::error::StoreError;

pub(in crate::chat) mod app_connections;
pub(in crate::chat) mod app_model;
mod frames;
mod snapshot;
mod stored;
mod versions;
pub(crate) use frames::serve_library;
pub use frames::LIB_PREFIX;
#[cfg(test)]
use frames::{DIAGRAM_CSP, DIAGRAM_HTML, EDITOR_CSP, EDITOR_HTML, LIBRARIES};
pub(in crate::chat) use snapshot::worth_snapshot;
use stored::{actor, canvas_of, language_of, Depth};
pub(in crate::chat) use stored::{content_files, kind_of, type_of};
pub(in crate::chat) use versions::{
    create_by_person, create_from_template, create_image, restore, version_file, Owner,
};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Version {
    /// Persistent manifest identity, independent of the current head. Older canvas responses
    /// did not carry it; never invent an identity while deserializing one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<Uuid7>,
    pub content: String,
    /// `assistant` or `user`.
    pub author: String,
    pub at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Canvas {
    pub id: String,
    pub conversation_id: String,
    pub title: String,
    /// `document` (Markdown), `app` (a self-contained HTML page run in a sandbox), `sheet`
    /// (a table, as CSV), `diagram` (Mermaid), `code` (one source file) or `image` (whose
    /// versions' content is the file name; the bytes are served by the app protocol).
    #[serde(default = "document_kind")]
    pub kind: String,
    /// A code file's language (`python`); empty for other kinds and for plain text.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub language: String,
    pub versions: Vec<Version>,
    /// Which models may read it (R5.10): the artifact's `classification`.
    #[serde(default)]
    pub classification: cortex_artifacts::Classification,
}

impl Canvas {
    pub fn content(&self) -> &str {
        self.versions.last().map_or("", |v| v.content.as_str())
    }
}

fn document_kind() -> String {
    "document".into()
}

/// What may run inside an app: inline code, its own files, and the libraries built into Cortex
/// (`/_vendor/chart.js`, `/_vendor/d3.js`). The app has no access to the chat's IPC; the iframe
/// sandbox gives it a unique origin.
///
/// It has no network at all: no remote host appears in any directive, so a script, style or font
/// from a CDN is refused as well as `fetch`, XHR, WebSocket, `EventSource` and `sendBeacon`
/// (`connect-src 'none'`), and images and media come only from the app's own files, `data:` and
/// `blob:`. Nothing leaves without the person having configured it, and apps work offline.
pub const APP_CSP: &str = "default-src 'none'; \
    script-src cortexapp: http://cortexapp.localhost 'unsafe-inline' 'unsafe-eval'; \
    style-src cortexapp: http://cortexapp.localhost 'unsafe-inline'; \
    font-src cortexapp: http://cortexapp.localhost data:; \
    img-src cortexapp: http://cortexapp.localhost data: blob:; \
    media-src cortexapp: http://cortexapp.localhost data: blob:; \
    connect-src 'none'; form-action 'none'; base-uri 'none'; frame-src 'none'; worker-src blob:";

// The app runs in a sandboxed frame with an opaque origin, where 'self' matches nothing; its
// own files are allowed by the app scheme instead.

/// A mini app made of several files (Vibe's apps with a file list): kept in the canvas as JSON
/// `{"appFiles": [{"path": "index.html", "content": "…"}, …]}`. One-file apps stay HTML.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AppFile {
    pub path: String,
    pub content: String,
}

#[derive(Serialize, Deserialize)]
struct Bundle {
    #[serde(rename = "appFiles")]
    files: Vec<AppFile>,
}

/// The files of a multi-file app, or `None` for a one-file app.
pub(in crate::chat) fn app_files(content: &str) -> Option<Vec<AppFile>> {
    let trimmed = content.trim_start();
    if !trimmed.starts_with('{') {
        return None;
    }
    serde_json::from_str::<Bundle>(trimmed)
        .ok()
        .map(|b| b.files)
        .filter(|f| !f.is_empty())
}

/// Stores files as an app's content, checking their paths: relative, no `..`, at most 40 files.
pub(crate) fn bundle(files: &[AppFile]) -> Result<String, ChatError> {
    if files.is_empty() || files.len() > 40 {
        return Err(ChatError::Invalid("An app has 1 to 40 files.".into()));
    }
    for f in files {
        let p = f.path.trim();
        if p.is_empty()
            || p.starts_with('/')
            || p.contains('\\')
            || p.split('/')
                .any(|s| s == ".." || s.is_empty() || s.starts_with('.'))
        {
            return Err(ChatError::Invalid(format!(
                "`{}` is not a usable file path; use relative paths like css/app.css.",
                f.path
            )));
        }
    }
    if !files.iter().any(|f| f.path.ends_with(".html")) {
        return Err(ChatError::Invalid(
            "An app needs an HTML file, usually index.html.".into(),
        ));
    }
    serde_json::to_string(&Bundle {
        files: files.to_vec(),
    })
    .map_err(ChatError::internal)
}

/// The page an app opens on: `index.html`, else its first HTML file.
fn entry(files: &[AppFile]) -> Option<&AppFile> {
    files
        .iter()
        .find(|f| f.path == "index.html")
        .or_else(|| files.iter().find(|f| f.path.ends_with(".html")))
}

fn mime(path: &str) -> &'static str {
    match path
        .rsplit('.')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "html" | "htm" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "json" => "application/json",
        "svg" => "image/svg+xml",
        "txt" | "md" => "text/plain; charset=utf-8",
        "csv" => "text/csv; charset=utf-8",
        _ => "application/octet-stream",
    }
}

/// An app's files as a ZIP archive, to download.
pub(in crate::chat) fn app_zip(content: &str) -> Result<Vec<u8>, ChatError> {
    let files = app_files(content).unwrap_or_else(|| {
        vec![AppFile {
            path: "index.html".into(),
            content: app_html(content),
        }]
    });
    let mut out = Vec::new();
    {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(&mut out));
        for f in &files {
            zip.start_file(f.path.as_str(), zip::write::SimpleFileOptions::default())
                .map_err(ChatError::internal)?;
            std::io::Write::write_all(&mut zip, f.content.as_bytes())
                .map_err(ChatError::internal)?;
        }
        zip.finish().map_err(ChatError::internal)?;
    }
    Ok(out)
}

/// The current version of canvas `id` as the one file its export writes by default, with that
/// file's extension: the stored file of a diagram (Mermaid), code file or image; Markdown for a
/// document or presentation; the first sheet as CSV; the page of a one-file app. `None` for a
/// multi-file app, which is no one file. Export and "Copy to repository" (R3.11) both use it.
pub(in crate::chat) fn repo_file(
    config_dir: &Path,
    id: &str,
) -> Result<Option<(String, Vec<u8>)>, ChatError> {
    let canvas = load_to(config_dir, id, Depth::Head)?;
    Ok(match canvas.kind.as_str() {
        "diagram" | "code" | "image" => {
            let (name, bytes) = version_file(config_dir, id, None)?;
            let extension = name.rsplit_once('.').map_or("txt", |(_, e)| e).to_string();
            Some((extension, bytes))
        }
        "sheet" => {
            let sheets = crate::chat::sheets::split_sheets(canvas.content(), &canvas.title);
            let csv = sheets.first().map(|(_, c)| c.clone()).unwrap_or_default();
            Some(("csv".into(), csv.into_bytes()))
        }
        "app" if app_files(canvas.content()).is_some() => None,
        "app" => Some(("html".into(), app_html(canvas.content()).into_bytes())),
        _ => Some(("md".into(), canvas.content().as_bytes().to_vec())),
    })
}

/// An app's HTML: its content, unwrapped from a ```html fence if the model added one.
pub(in crate::chat) fn app_html(content: &str) -> String {
    let trimmed = content.trim();
    let inner = trimmed
        .strip_prefix("```html")
        .or_else(|| trimmed.strip_prefix("```"))
        .and_then(|rest| rest.trim_end().strip_suffix("```"))
        .map_or(trimmed, str::trim);
    if inner.to_ascii_lowercase().contains("<html")
        || inner.to_ascii_lowercase().starts_with("<!doctype")
    {
        inner.to_string()
    } else {
        format!("<!doctype html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"></head><body>{inner}</body></html>")
    }
}

/// The page of an app's own window: the app in the same sandboxed frame as inside Cortex, so it
/// gets no more access in a window than it has in a chat: it may capture the mouse after a click,
/// and `hint`, the translated way out, stands above the frame of an app that does. No
/// `allow-popups`: a new window could carry data to an outside address.
pub(in crate::chat::toolkit) fn window_html(
    id: &str,
    title: &str,
    hint: Option<&str>,
    windows: bool,
) -> String {
    let base = if windows {
        "http://cortexapp.localhost"
    } else {
        "cortexapp://localhost"
    };
    let escape = |text: &str| {
        text.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    };
    let title = escape(title);
    let hint = hint
        .map(|text| format!("<p>{}</p>", escape(text)))
        .unwrap_or_default();
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>{title}</title><style>html,body{{margin:0;height:100%;background:#fff}}body{{display:flex;flex-direction:column}}p{{margin:0;padding:4px 12px;font:13px system-ui,sans-serif;color:#555}}iframe{{border:0;width:100%;flex:1;min-height:0;display:block}}</style></head>\
         <body>{hint}<iframe sandbox=\"allow-scripts allow-forms allow-modals allow-pointer-lock\" src=\"{base}/{id}/\"></iframe></body></html>"
    )
}

/// The same line `app-view.ts` shows beside an app that captures the mouse, in the interface's
/// language.
fn mouse_hint(config_dir: &Path, content: &str) -> Option<String> {
    content.contains("requestPointerLock").then(|| {
        crate::chat::ui_language::shown_text(config_dir)("Press Esc to get your mouse back.")
    })
}

/// The policy of an app window's page: only the app's frame.
const WINDOW_CSP: &str =
    "default-src 'none'; style-src 'unsafe-inline'; frame-src cortexapp: http://cortexapp.localhost";

/// Serves `cortexapp://localhost/<canvas id>` to the sandboxed preview frame, and
/// `cortexapp://localhost/window/<canvas id>` to an app's own window.
pub(crate) fn serve(config_dir: &Path, path: &str) -> tauri::http::Response<Vec<u8>> {
    let builder = tauri::http::Response::builder();
    if let Some(id) = path.trim_start_matches('/').strip_prefix("window/") {
        let id = id.split(['?', '/', '#']).next().unwrap_or_default();
        return match load(config_dir, id) {
            Ok(canvas) if canvas.kind == "app" => builder
                .status(200)
                .header("Content-Type", "text/html; charset=utf-8")
                .header("Content-Security-Policy", WINDOW_CSP)
                .header("Cache-Control", "no-store")
                .body(
                    window_html(
                        &canvas.id,
                        &canvas.title,
                        mouse_hint(config_dir, canvas.content()).as_deref(),
                        cfg!(windows),
                    )
                    .into_bytes(),
                )
                .unwrap_or_default(),
            _ => builder
                .status(404)
                .header("Content-Type", "text/plain")
                .body(b"No such app".to_vec())
                .unwrap_or_default(),
        };
    }
    // An app's static snapshot, for its gallery card: no script, no network.
    if let Some(rest) = path.trim_start_matches('/').strip_prefix("snapshot/") {
        return snapshot::serve(config_dir, rest);
    }
    let id = path
        .trim_start_matches('/')
        .split(['?', '/', '#'])
        .next()
        .unwrap_or_default();
    // Diagrams and the document editor, drawn in the same sandbox as mini apps, offline.
    if let Some(page) = frames::serve_page(id) {
        return page;
    }
    // `/<id>/` is the app's page; `/<id>/<file>` one of its files.
    let file = path
        .trim_start_matches('/')
        .split_once('/')
        .map(|(_, rest)| rest.split(['?', '#']).next().unwrap_or_default())
        .unwrap_or_default();
    match load_to(config_dir, id, Depth::Head) {
        // An image: `/<id>/` is the current version, `/<id>/<n>` version n.
        Ok(canvas) if canvas.kind == "image" => {
            let number = if file.is_empty() {
                None
            } else {
                match file.parse::<usize>() {
                    Ok(n) => Some(n),
                    Err(_) => {
                        return builder
                            .status(404)
                            .header("Content-Type", "text/plain")
                            .body(b"No such version".to_vec())
                            .unwrap_or_default()
                    }
                }
            };
            match version_file(config_dir, id, number) {
                Ok((name, bytes)) => builder
                    .status(200)
                    .header(
                        "Content-Type",
                        stored::image_media_type(name.rsplit('.').next().unwrap_or_default())
                            .unwrap_or("application/octet-stream"),
                    )
                    .header("Content-Security-Policy", "default-src 'none'")
                    .header("Cache-Control", "no-store")
                    .body(bytes)
                    .unwrap_or_default(),
                Err(_) => builder
                    .status(404)
                    .header("Content-Type", "text/plain")
                    .body(b"No such version".to_vec())
                    .unwrap_or_default(),
            }
        }
        Ok(canvas) if canvas.kind == "app" => {
            let (body, kind) = match app_files(canvas.content()) {
                Some(files) => {
                    let found = if file.is_empty() {
                        entry(&files)
                    } else {
                        files.iter().find(|f| f.path == file)
                    };
                    match found {
                        Some(f) if mime(&f.path).starts_with("text/html") => (
                            frames::offline_libraries(&f.content).into_bytes(),
                            mime(&f.path),
                        ),
                        Some(f) => (f.content.clone().into_bytes(), mime(&f.path)),
                        None => {
                            return builder
                                .status(404)
                                .header("Content-Type", "text/plain")
                                .body(b"No such file in this app".to_vec())
                                .unwrap_or_default()
                        }
                    }
                }
                None if file.is_empty() || file == "index.html" => (
                    frames::offline_libraries(&app_html(canvas.content())).into_bytes(),
                    "text/html; charset=utf-8",
                ),
                None => {
                    return builder
                        .status(404)
                        .header("Content-Type", "text/plain")
                        .body(b"No such file in this app".to_vec())
                        .unwrap_or_default()
                }
            };
            builder
                .status(200)
                .header("Content-Type", kind)
                .header("Content-Security-Policy", APP_CSP)
                .header("Cache-Control", "no-store")
                .body(body)
                .unwrap_or_default()
        }
        _ => builder
            .status(404)
            .header("Content-Type", "text/plain")
            .body(b"No such app".to_vec())
            .unwrap_or_default(),
    }
}

/// Every app canvas, newest first. The Library's gallery (`toolkit/gallery.rs`) lists apps now;
/// this stays for the canvas tests.
#[cfg(test)]
pub(in crate::chat) fn list_apps(config_dir: &Path) -> Vec<Canvas> {
    list_all(config_dir)
        .into_iter()
        .filter(|c| c.kind == "app")
        .collect()
}

/// Every canvas, newest change first, with only the current version's text (see [`Depth`]).
pub(in crate::chat) fn list_all(config_dir: &Path) -> Vec<Canvas> {
    let mut out = canvases(config_dir, |_| true);
    out.sort_by_key(|c| std::cmp::Reverse(c.versions.last().map(|v| v.at)));
    out
}

/// Characters of each canvas shown to the model in the system prompt.
pub const PROMPT_CHARS: usize = 12_000;

/// The canvases that `keep` accepts, with their current text only. One that cannot be read is
/// logged and left out, so it does not hide the others.
fn canvases(config_dir: &Path, keep: impl Fn(&Envelope) -> bool) -> Vec<Canvas> {
    let store = ArtifactStore::local(config_dir);
    store
        .list()
        .iter()
        .filter(|e| keep(e))
        .filter_map(|e| canvas_of(&store, e, Depth::Head))
        .filter_map(|c| {
            c.map_err(|e| log::warn!("a canvas could not be read: {e}"))
                .ok()
        })
        .collect()
}

fn no_canvas(id: &str) -> ChatError {
    ChatError::Invalid(format!("no canvas `{id}`"))
}

/// The envelope of canvas `id`. Ids from before the artifact store (UUID v4) name nothing.
fn envelope(store: &ArtifactStore, id: &str) -> Result<Envelope, ChatError> {
    let uuid: Uuid7 = id.parse().map_err(|_| no_canvas(id))?;
    match store.load(&uuid) {
        Ok(e) if kind_of(e.artifact_type).is_some() => Ok(e),
        Ok(_) | Err(StoreError::NotFound { .. }) => Err(no_canvas(id)),
        Err(e) => Err(e.into()),
    }
}

fn load_to(config_dir: &Path, id: &str, depth: Depth) -> Result<Canvas, ChatError> {
    let store = ArtifactStore::local(config_dir);
    let envelope = envelope(&store, id)?;
    canvas_of(&store, &envelope, depth).ok_or_else(|| no_canvas(id))?
}

/// A canvas with every version's text.
pub(crate) fn load(config_dir: &Path, id: &str) -> Result<Canvas, ChatError> {
    load_to(config_dir, id, Depth::All)
}

/// A conversation's canvases, oldest first, with their current text. Turns get them through
/// the turn state cache (`TurnState::canvases_for`), which keeps each artifact between turns.
#[cfg(test)]
pub(in crate::chat) fn list_for(config_dir: &Path, conversation_id: &str) -> Vec<Canvas> {
    oldest_first(canvases(config_dir, |e| of_chat(e, conversation_id)))
}

/// Whether the artifact was made in `conversation_id`.
pub(in crate::chat) fn of_chat(envelope: &Envelope, conversation_id: &str) -> bool {
    envelope
        .provenance
        .origin
        .as_ref()
        .and_then(|o| o.chat_id.as_ref())
        .is_some_and(|c| c.as_str() == conversation_id)
}

/// The canvas an artifact is, with its current text only; `None` when it is not a canvas or
/// cannot be read (logged, as in [`list_for`]).
pub(in crate::chat) fn head_of(store: &ArtifactStore, envelope: &Envelope) -> Option<Canvas> {
    canvas_of(store, envelope, Depth::Head)?
        .map_err(|e| log::warn!("a canvas could not be read: {e}"))
        .ok()
}

/// `canvases` in the order a chat shows them: the first made first.
pub(in crate::chat) fn oldest_first(mut canvases: Vec<Canvas>) -> Vec<Canvas> {
    canvases.sort_by_key(|c| c.versions.first().map(|v| v.at));
    canvases
}

/// Writes a new version, creating the canvas when `id` is `None`.
pub fn write(
    config_dir: &Path,
    conversation_id: &str,
    id: Option<&str>,
    title: Option<&str>,
    content: &str,
    author: &str,
) -> Result<Canvas, ChatError> {
    write_kind(
        config_dir,
        conversation_id,
        id,
        title,
        content,
        author,
        None,
    )
}

/// [`write`], setting the kind of a new canvas (an existing one keeps its own). Content equal to
/// the current version's adds no version; every other change adds one, with no limit.
pub(in crate::chat) fn write_kind(
    config_dir: &Path,
    conversation_id: &str,
    id: Option<&str>,
    title: Option<&str>,
    content: &str,
    author: &str,
    kind: Option<&str>,
) -> Result<Canvas, ChatError> {
    write_code(
        config_dir,
        conversation_id,
        id,
        title,
        content,
        author,
        kind,
        None,
    )
}

/// [`write_kind`] with the language of a code file (`python`), which names its extension. An
/// existing code file keeps its language.
#[allow(clippy::too_many_arguments)]
pub(in crate::chat) fn write_code(
    config_dir: &Path,
    conversation_id: &str,
    id: Option<&str>,
    title: Option<&str>,
    content: &str,
    author: &str,
    kind: Option<&str>,
    language: Option<&str>,
) -> Result<Canvas, ChatError> {
    let store = ArtifactStore::local(config_dir);
    let title = title
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(|t| crate::support::text::clip(t, 120));
    let envelope = match id {
        Some(id) => {
            let existing = envelope(&store, id)?;
            let chat = existing
                .provenance
                .origin
                .as_ref()
                .and_then(|o| o.chat_id.as_ref());
            // An artifact of no chat (an imported file, a template) is the person's to edit
            // from the gallery, which names no conversation; no chat's model may change it.
            let same = chat.map_or(conversation_id.is_empty(), |c| {
                c.as_str() == conversation_id
            });
            if !same {
                return Err(ChatError::Invalid(
                    "That canvas belongs to another conversation.".into(),
                ));
            }
            let kind = kind_of(existing.artifact_type).unwrap_or("document");
            let language = language_of(&existing);
            let (source, files) = content_files(
                kind,
                content,
                Some(language.as_str()).filter(|l| !l.is_empty()),
            )?;
            let save = Save {
                source,
                files,
                author: actor(author),
                message: None,
                title,
            };
            store.save(&existing.id, save)?.0
        }
        None => {
            let artifact_type = type_of(kind.unwrap_or("document"));
            let kind = kind_of(artifact_type).unwrap_or("document");
            let (source, files) = content_files(kind, content, language)?;
            let title = title.unwrap_or_else(|| default_title(content));
            let origin = origin_of(config_dir, conversation_id)?;
            let envelope = store.create(Create {
                artifact_type,
                title,
                source,
                files,
                author: actor(author),
                ai_generated: if author == "user" {
                    AiGenerated::None
                } else {
                    AiGenerated::Generated
                },
                origin: Some(origin),
                classification: crate::chat::privacy::new_artifacts(config_dir),
            })?;
            crate::chat::traces::track(
                config_dir,
                artifact_type.as_str(),
                &envelope.id.to_string(),
            );
            envelope
        }
    };
    crate::chat::project_folder::copy_artifact(config_dir, &envelope);
    let id = envelope.id.to_string();
    canvas_of(&store, &envelope, Depth::All).ok_or_else(|| no_canvas(&id))?
}

/// Where a new artifact of `conversation_id` is born: that chat, the project the chat is in
/// (R4.6: an artifact made in a project's chat belongs to the project, report 09 §9.1) and, when
/// the chat works in a code task that still exists, the task and its repository (R3.11), so the
/// gallery, the project and the task can find it. A chat that cannot be read gives the chat
/// alone: the artifact is still made. A `delegate` worker's artifact is its parent chat's.
pub(in crate::chat) fn origin_of(
    config_dir: &Path,
    conversation_id: &str,
) -> Result<Origin, ChatError> {
    let conversation_id = crate::chat::store::owner_chat(conversation_id);
    let chat_id = LocalId::try_from(conversation_id)
        .map_err(|_| ChatError::Invalid(format!("invalid conversation id `{conversation_id}`")))?;
    let chat = crate::chat::store::load_conversation(config_dir, conversation_id).ok();
    let task = chat
        .as_ref()
        .and_then(|c| crate::chat::code::task_of(config_dir, c));
    let id = |s: &str| LocalId::try_from(s).ok();
    Ok(Origin {
        chat_id: Some(chat_id),
        project_id: chat
            .as_ref()
            .and_then(|c| c.project_id.as_deref().and_then(id)),
        code_task_id: task.as_ref().and_then(|t| id(&t.id)),
        repo_id: task.as_ref().and_then(|t| id(&t.repo_id)),
        ..Origin::default()
    })
}

/// The code task artifact `id` was made in, as its origin names it.
pub(in crate::chat) fn code_task_of(
    config_dir: &Path,
    id: &str,
) -> Result<Option<String>, ChatError> {
    let store = ArtifactStore::local(config_dir);
    Ok(envelope(&store, id)?
        .provenance
        .origin
        .and_then(|o| o.code_task_id)
        .map(|t| t.to_string()))
}

/// A new canvas's title when none is given: its first line of text, past a front matter block
/// (a Marp deck starts with one) and the rules between slides.
fn default_title(content: &str) -> String {
    let mut lines = content.lines().peekable();
    if lines.peek().is_some_and(|l| l.trim() == "---") {
        lines.next();
        for line in lines.by_ref() {
            if line.trim() == "---" {
                break;
            }
        }
    }
    lines
        .map(|l| l.trim_start_matches('#').trim())
        .find(|l| !l.is_empty() && l.chars().any(char::is_alphanumeric))
        .unwrap_or("Untitled")
        .chars()
        .take(80)
        .collect()
}

/// Applies the model's targeted edits to a canvas's latest version and saves the result as one
/// new version by the assistant. For a multi-file app the edits go to `file`, and the other files
/// are kept. All edits apply or none do: on any failure nothing is saved.
pub(in crate::chat) fn edit(
    config_dir: &Path,
    conversation_id: &str,
    id: &str,
    file: Option<&str>,
    edits: &[Edit],
) -> Result<Canvas, ChatError> {
    let canvas = load_to(config_dir, id, Depth::Head)?;
    if canvas.conversation_id != conversation_id {
        return Err(ChatError::Invalid(
            "That canvas belongs to another conversation.".into(),
        ));
    }
    let failed = |e: canvas_edits::EditError| ChatError::Invalid(e.to_string());
    let file = file.map(str::trim).filter(|f| !f.is_empty());
    let content = match (canvas.kind.as_str(), app_files(canvas.content())) {
        ("sheet", _) => canvas_edits::apply_sheet(canvas.content(), edits).map_err(failed)?,
        ("app", Some(mut files)) => {
            let names = || {
                files
                    .iter()
                    .map(|f| f.path.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            let Some(name) = file else {
                return Err(ChatError::Invalid(format!(
                    "This app has several files; give `file` with one of: {}.",
                    names()
                )));
            };
            let Some(at) = files.iter().position(|f| f.path == name) else {
                return Err(ChatError::Invalid(format!(
                    "This app has no file `{name}`; its files are {}.",
                    names()
                )));
            };
            files[at].content =
                canvas_edits::apply_text(&files[at].content, edits).map_err(failed)?;
            bundle(&files)?
        }
        _ => {
            if let Some(name) = file.filter(|f| *f != "index.html") {
                return Err(ChatError::Invalid(format!(
                    "This canvas is one file; leave out `file` (`{name}` is not one of its files)."
                )));
            }
            canvas_edits::apply_text(canvas.content(), edits).map_err(failed)?
        }
    };
    write_kind(
        config_dir,
        conversation_id,
        Some(id),
        None,
        &content,
        "assistant",
        None,
    )
}

/// `text` with each `data:` URL (an image embedded in a document, often from an imported file)
/// shortened to `data:…`: its bytes say nothing to the model and would fill the canvas's share
/// of the prompt. The model's targeted edits name the text around images, never their bytes.
fn without_data_urls(text: &str) -> String {
    let mut out = String::with_capacity(text.len().min(PROMPT_CHARS * 2));
    let mut rest = text;
    while let Some(at) = rest.find("](data:") {
        out.push_str(&rest[..at + 7]);
        let after = &rest[at + 7..];
        let end = after.find([')', ' ', '\n']).unwrap_or(after.len());
        out.push('…');
        rest = &after[end..];
    }
    out.push_str(rest);
    out
}

/// The canvases the model behind `gate` may read (R5.10): a confidential one only on a model
/// on this computer; the gate names the others in its sentence.
pub(crate) fn readable(
    mut canvases: Vec<Canvas>,
    gate: &crate::chat::artifact_gate::Gate,
) -> Vec<Canvas> {
    canvases.retain(|c| {
        gate.pass_artifact(&c.id, &c.title, c.classification, ())
            .is_some()
    });
    canvases
}

/// The system-prompt section listing a conversation's canvases with their current text.
pub(crate) fn prompt(canvases: &[Canvas]) -> Option<String> {
    if canvases.is_empty() {
        return None;
    }
    let mut out = String::from(
        "\n\nCanvases in this conversation (current text, including the user's own edits; change \
         one with `canvas`, its id and `edits` naming only the parts that change):",
    );
    for c in canvases {
        // An image's content is a file name: not text the model reads or edits.
        let content: String = if c.kind == "image" {
            "(image)".into()
        } else {
            crate::support::text::clip(without_data_urls(c.content()), PROMPT_CHARS)
        };
        out.push_str(&format!(
            "\n\n<canvas id=\"{}\" kind=\"{}\" title=\"{}\">\n{}\n</canvas>",
            c.id, c.kind, c.title, content
        ));
    }
    Some(out)
}

#[cfg(test)]
mod tests;

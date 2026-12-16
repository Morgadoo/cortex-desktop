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

use crate::chat::artifacts::{ArtifactStore, ContentFile, Create, Save};
use crate::chat::toolkit::canvas_edits::{self, Edit};
use crate::support::error::StoreError;

mod stored;
pub(in crate::chat) use stored::kind_of;
use stored::{actor, canvas_of, content_files, language_of, type_of, Depth};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Version {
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
}

impl Canvas {
    pub fn content(&self) -> &str {
        self.versions.last().map_or("", |v| v.content.as_str())
    }
}

fn document_kind() -> String {
    "document".into()
}

/// What may run inside an app: inline code, and libraries from the common CDNs only. The app has
/// no access to the chat's IPC; the iframe sandbox gives it a unique origin.
///
/// It has no outbound network either: `connect-src 'none'` closes `fetch`, XHR, WebSocket,
/// `EventSource` and `sendBeacon`, and images and media come only from the app's own files,
/// `data:` and `blob:`, so an image URL cannot carry data out. The script, style and font hosts
/// stay because the model is told to use them; they serve published packages, so a request to
/// them is not a channel anyone can read. Network access for apps waits for the app bridge.
pub const APP_CSP: &str = "default-src 'none'; \
    script-src cortexapp: http://cortexapp.localhost 'unsafe-inline' 'unsafe-eval' https://cdn.jsdelivr.net https://unpkg.com https://cdnjs.cloudflare.com; \
    style-src cortexapp: http://cortexapp.localhost 'unsafe-inline' https://cdn.jsdelivr.net https://unpkg.com https://cdnjs.cloudflare.com https://fonts.googleapis.com; \
    font-src cortexapp: http://cortexapp.localhost https://fonts.gstatic.com data:; \
    img-src cortexapp: http://cortexapp.localhost data: blob:; \
    media-src cortexapp: http://cortexapp.localhost data: blob:; \
    connect-src 'none'; form-action 'none'; base-uri 'none'; frame-src 'none'; worker-src blob:";

/// The diagram frame's policy: scripts only from the app (its inline script and the bundled
/// libraries), no network at all. `'unsafe-inline'` styles are for what Mermaid and Marp inject.
const DIAGRAM_CSP: &str = "default-src 'none'; \
    script-src cortexapp: http://cortexapp.localhost 'unsafe-inline'; \
    style-src 'unsafe-inline'; img-src data: blob:; font-src data:; \
    connect-src 'none'; form-action 'none'; base-uri 'none'";

/// The libraries the diagram frame loads, served at `cortexapp://localhost/_vendor/<name>` from the
/// app's embedded `vendor/<name>`. `scripts/build-webview.mjs` writes them; the names match.
const LIBRARIES: [&str; 2] = ["mermaid.js", "marp.js"];

/// The path prefix, under the app protocol, of the bundled libraries.
pub const LIB_PREFIX: &str = "/_vendor/";

/// Serves one bundled library to the diagram frame. `asset` looks up an embedded file and
/// returns its bytes. Only the names in [`LIBRARIES`] are looked up, so nothing from the request
/// reaches a file path. Tauri's resolver answers a missing file with `index.html` (and a MIME
/// type guessed from the name asked for), so a hit must start the way the build writes every
/// bundle: `var cortex<Name>=`, the global the frame reads.
pub(crate) fn serve_library(
    name: &str,
    asset: impl FnOnce(&str) -> Option<Vec<u8>>,
) -> tauri::http::Response<Vec<u8>> {
    let builder = tauri::http::Response::builder();
    let found = LIBRARIES
        .iter()
        .find(|known| **known == name)
        .and_then(|known| asset(&format!("vendor/{known}")))
        .filter(|bytes| bytes.starts_with(b"var cortex"));
    match found {
        Some(bytes) => builder
            .status(200)
            .header("Content-Type", "text/javascript; charset=utf-8")
            // Not cached: the same address serves a newer library after an update, and reading
            // it from the app's own files costs nothing.
            .header("Cache-Control", "no-store")
            .body(bytes)
            .unwrap_or_default(),
        None => builder
            .status(404)
            .header("Content-Type", "text/plain")
            .body(b"No such library".to_vec())
            .unwrap_or_default(),
    }
}

/// The address, under the app protocol, of the page that draws Mermaid diagrams.
pub const DIAGRAM_PAGE: &str = "_diagram";

/// Draws the Mermaid code (or Marp slides) in its URL's fragment with the libraries bundled in the
/// app, and tells the conversation its height. Runs sandboxed, with no access to the app and no
/// network. A library is a classic script added only when a frame draws something of its kind
/// (an ES module import would be a CORS request, which WebKitGTK refuses from the frame's opaque
/// origin); the address is a path from the root (the frame's own address is `/_diagram/`), so it
/// resolves on Windows' `http://cortexapp.localhost` too.
const DIAGRAM_HTML: &str = r#"<!doctype html><html><head><meta charset="utf-8">
<style>html,body{margin:0;background:transparent;font-family:system-ui,sans-serif}#out{display:flex;justify-content:center;padding:8px}#out svg{max-width:100%;height:auto}.err{color:#e5866d;font:12px ui-monospace,monospace;white-space:pre-wrap;padding:8px}</style>
</head><body><div id="out"></div>
<script type="module">
const params = new URLSearchParams(location.hash.slice(1));
const key = params.get('key') || '';
// Paint the card's colour, so the frame blends with the conversation in either theme.
const bg = params.get('bg') || '';
if (/^(#[0-9a-f]{3,8}|rgba?\([\d\s.,%]+\))$/i.test(bg)) document.documentElement.style.background = document.body.style.background = bg;
document.documentElement.style.colorScheme = params.get('theme') === 'light' ? 'light' : 'dark';
const out = document.getElementById('out');
// One of the app's bundled libraries, by the global its script sets; a script that fails while
// starting still fires `load`, so its error is what is reported.
let scriptError = '';
window.addEventListener('error', (e) => { scriptError = e.message || ''; });
const library = (file, global) => new Promise((resolve, reject) => {
  const script = document.createElement('script');
  script.src = '/_vendor/' + file;
  script.onload = () => window[global] ? resolve(window[global]) : reject(new Error(scriptError || 'the ' + file + ' library did not start'));
  script.onerror = () => reject(new Error('the ' + file + ' library did not load'));
  document.head.append(script);
});
const report = () => parent.postMessage({ diagramKey: key, height: Math.ceil(document.documentElement.scrollHeight) }, '*');
try {
  if (params.get('kind') === 'marp') {
    // A Marp deck: every slide, scaled to the card's width, one under the other.
    const { Marp } = await library('marp.js', 'cortexMarp');
    const { html, css } = new Marp({ html: false, math: false }).render(params.get('code') || '');
    const style = document.createElement('style');
    style.textContent = css + ' .marpit{width:100%} .marpit > svg{display:block;width:100%;height:auto;margin:0 0 10px;border-radius:6px;box-shadow:0 1px 4px rgba(0,0,0,.35)}';
    document.head.append(style);
    out.style.display = 'block';
    out.innerHTML = html;
  } else {
    const { mermaid } = await library('mermaid.js', 'cortexMermaid');
    mermaid.initialize({ startOnLoad: false, theme: params.get('theme') === 'light' ? 'default' : 'dark', securityLevel: 'strict' });
    const { svg } = await mermaid.render('diagram', params.get('code') || '');
    out.innerHTML = svg;
  }
} catch (e) {
  const div = document.createElement('div');
  div.className = 'err';
  div.textContent = 'This diagram could not be drawn: ' + (e && e.message ? e.message : String(e));
  out.replaceChildren(div);
}
report();
new ResizeObserver(report).observe(document.body);
// The page can ask for the drawn SVG, to save it as a file.
window.addEventListener('message', (e) => {
  if (!e.data || e.data.exportKey !== key) return;
  const svg = out.querySelector('svg');
  parent.postMessage({ diagramKey: key, svg: svg ? new XMLSerializer().serializeToString(svg) : null }, '*');
});
</script></body></html>"#;

// The app runs in a sandboxed frame with an opaque origin, where 'self' matches nothing; its
// own files are allowed by the app scheme instead.

/// A mini app made of several files (Vibe's apps with a file list): kept in the canvas as JSON
/// `{"lumoAppFiles": [{"path": "index.html", "content": "…"}, …]}`. One-file apps stay HTML.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AppFile {
    pub path: String,
    pub content: String,
}

#[derive(Serialize, Deserialize)]
struct Bundle {
    #[serde(rename = "lumoAppFiles")]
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
/// gets no more access in a window than it has in a chat. No `allow-popups`: a new window could
/// carry data to an outside address.
pub(in crate::chat::toolkit) fn window_html(id: &str, title: &str, windows: bool) -> String {
    let base = if windows {
        "http://cortexapp.localhost"
    } else {
        "cortexapp://localhost"
    };
    let title = title
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>{title}</title><style>html,body{{margin:0;height:100%;background:#fff}}iframe{{border:0;width:100%;height:100%;display:block}}</style></head>\
         <body><iframe sandbox=\"allow-scripts allow-forms allow-modals\" src=\"{base}/{id}/\"></iframe></body></html>"
    )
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
                .body(window_html(&canvas.id, &canvas.title, cfg!(windows)).into_bytes())
                .unwrap_or_default(),
            _ => builder
                .status(404)
                .header("Content-Type", "text/plain")
                .body(b"No such app".to_vec())
                .unwrap_or_default(),
        };
    }
    let id = path
        .trim_start_matches('/')
        .split(['?', '/', '#'])
        .next()
        .unwrap_or_default();
    if id == DIAGRAM_PAGE {
        // Mermaid diagrams from answers, drawn in the same sandbox as mini apps, offline.
        return builder
            .status(200)
            .header("Content-Type", "text/html; charset=utf-8")
            .header("Content-Security-Policy", DIAGRAM_CSP)
            .body(DIAGRAM_HTML.as_bytes().to_vec())
            .unwrap_or_default();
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
                    app_html(canvas.content()).into_bytes(),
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

/// Every app canvas, newest first.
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

/// A conversation's canvases, oldest first, with their current text.
pub(in crate::chat) fn list_for(config_dir: &Path, conversation_id: &str) -> Vec<Canvas> {
    let mut out = canvases(config_dir, |e| {
        e.provenance
            .origin
            .as_ref()
            .and_then(|o| o.chat_id.as_ref())
            .is_some_and(|c| c.as_str() == conversation_id)
    });
    out.sort_by_key(|c| c.versions.first().map(|v| v.at));
    out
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
            if chat.is_none_or(|c| c.as_str() != conversation_id) {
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
            let title = title.unwrap_or_else(|| {
                content
                    .lines()
                    .map(|l| l.trim_start_matches('#').trim())
                    .find(|l| !l.is_empty())
                    .unwrap_or("Untitled")
                    .chars()
                    .take(80)
                    .collect()
            });
            let chat_id = LocalId::try_from(conversation_id).map_err(|_| {
                ChatError::Invalid(format!("invalid conversation id `{conversation_id}`"))
            })?;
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
                origin: Some(Origin {
                    chat_id: Some(chat_id),
                    ..Origin::default()
                }),
            })?;
            crate::chat::traces::track(
                config_dir,
                artifact_type.as_str(),
                &envelope.id.to_string(),
            );
            envelope
        }
    };
    let id = envelope.id.to_string();
    canvas_of(&store, &envelope, Depth::All).ok_or_else(|| no_canvas(&id))?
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
            crate::support::text::clip(c.content(), PROMPT_CHARS)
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

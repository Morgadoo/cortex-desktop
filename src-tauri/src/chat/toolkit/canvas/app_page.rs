//! The pages and files of an app, as the app protocol serves them to its sandboxed frame.

use super::*;

/// What `file` of `app` is, in the version asked for, or the current one with `None`. An empty
/// `file` is the app's page.
pub(super) fn serve(
    config_dir: &Path,
    app: &Canvas,
    asked: Option<usize>,
    file: &str,
) -> tauri::http::Response<Vec<u8>> {
    let content = match asked {
        None => app.content().to_string(),
        Some(n) => match version(config_dir, &app.id, n) {
            Ok(content) => content,
            Err(e) => {
                log::warn!("an app's version could not be served: {e}");
                return missing("No such version");
            }
        },
    };
    let (body, kind) = match app_files(&content) {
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
                None => return missing("No such file in this app"),
            }
        }
        None if file.is_empty() || file == "index.html" => (
            frames::offline_libraries(&app_html(&content)).into_bytes(),
            "text/html; charset=utf-8",
        ),
        None => return missing("No such file in this app"),
    };
    tauri::http::Response::builder()
        .status(200)
        .header("Content-Type", kind)
        .header("Content-Security-Policy", APP_CSP)
        .header("Cache-Control", "no-store")
        .body(body)
        .unwrap_or_default()
}

fn missing(what: &str) -> tauri::http::Response<Vec<u8>> {
    tauri::http::Response::builder()
        .status(404)
        .header("Content-Type", "text/plain")
        .body(what.as_bytes().to_vec())
        .unwrap_or_default()
}

/// The text of an app's version `number`, which alone is read from the store.
fn version(config_dir: &Path, id: &str, number: usize) -> Result<String, ChatError> {
    let store = ArtifactStore::local(config_dir);
    let envelope = envelope(&store, id)?;
    stored::version_text(&store, &envelope, number)
        .ok_or_else(|| ChatError::Invalid(format!("This canvas has no version {number}.")))?
}

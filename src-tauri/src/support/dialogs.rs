//! The system's file dialogs, awaited: what the user chose, or `None` when they cancelled.
//!
//! The dialog plugin answers through a callback; each function here turns that into a value, so
//! a command reads `let Some(path) = dialogs::save_file(builder).await? else { … }`.

use tauri_plugin_dialog::{FileDialogBuilder, FilePath};
use tokio::sync::oneshot;

type Builder = FileDialogBuilder<tauri::Wry>;

async fn answer<T>(open: impl FnOnce(oneshot::Sender<T>)) -> Result<T, String> {
    let (tx, rx) = oneshot::channel();
    open(tx);
    rx.await.map_err(|e| e.to_string())
}

/// Where to save a file.
pub async fn save_file(dialog: Builder) -> Result<Option<FilePath>, String> {
    answer(|tx| {
        dialog.save_file(move |path| {
            let _ = tx.send(path);
        })
    })
    .await
}

/// One file to open.
pub async fn pick_file(dialog: Builder) -> Result<Option<FilePath>, String> {
    answer(|tx| {
        dialog.pick_file(move |path| {
            let _ = tx.send(path);
        })
    })
    .await
}

/// Files to open.
pub async fn pick_files(dialog: Builder) -> Result<Option<Vec<FilePath>>, String> {
    answer(|tx| {
        dialog.pick_files(move |paths| {
            let _ = tx.send(paths);
        })
    })
    .await
}

/// A folder.
pub async fn pick_folder(dialog: Builder) -> Result<Option<FilePath>, String> {
    answer(|tx| {
        dialog.pick_folder(move |path| {
            let _ = tx.send(path);
        })
    })
    .await
}

/// The folder or file a dialog returned, as the path it has on disk.
///
/// A dialog may answer with a `file://` URI, or (through some portals) with a path still
/// percent-encoded, where a folder named `Pasta Preços` reads `Pasta%20Pre%C3%A7os`. Stored like
/// that it names no folder. A path that exists is never touched, so a real `%` in a name is kept.
pub fn local_path(picked: FilePath) -> String {
    let text = match picked.into_path() {
        Ok(path) => path.to_string_lossy().into_owned(),
        Err(_) => return String::new(),
    };
    decoded_path(&text, |path| std::path::Path::new(path).exists())
}

fn decoded_path(text: &str, exists: impl Fn(&str) -> bool) -> String {
    if let Some(path) = text
        .starts_with("file://")
        .then(|| url::Url::parse(text).ok()?.to_file_path().ok())
        .flatten()
    {
        return path.to_string_lossy().into_owned();
    }
    if !text.contains('%') || exists(text) {
        return text.to_string();
    }
    match percent_decoded(text) {
        Some(decoded) if exists(&decoded) => decoded,
        _ => text.to_string(),
    }
}

/// `text` with each `%XX` as the byte it stands for; `None` when one is malformed or the result
/// is not UTF-8.
fn percent_decoded(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = std::str::from_utf8(bytes.get(i + 1..i + 3)?).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

#[cfg(test)]
mod tests {
    use super::decoded_path;

    const REAL: &str = "/home/ana/Pasta Preços";

    #[test]
    fn an_encoded_folder_is_stored_as_the_path_it_has_on_disk() {
        let exists = |path: &str| path == REAL;
        assert_eq!(decoded_path("/home/ana/Pasta%20Pre%C3%A7os", exists), REAL);
        assert_eq!(decoded_path(REAL, exists), REAL);
    }

    #[cfg(unix)]
    #[test]
    fn a_file_uri_becomes_its_path() {
        assert_eq!(
            decoded_path("file:///home/ana/Pasta%20Pre%C3%A7os", |_| false),
            REAL
        );
    }

    #[test]
    fn a_real_percent_sign_in_a_name_is_kept() {
        // The folder exists as written: nothing to decode, even though "%20" is in its name.
        assert_eq!(
            decoded_path("/data/100%20done", |path| path == "/data/100%20done"),
            "/data/100%20done"
        );
        // Not an encoding at all, and decoding names nothing that exists.
        assert_eq!(decoded_path("/data/50% off", |_| false), "/data/50% off");
        assert_eq!(decoded_path("/data/a%20b", |_| false), "/data/a%20b");
    }
}

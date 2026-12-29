//! A file an app offers through a download link (change `app-downloads`): the person picks where
//! it goes in the system's dialog, one at a time.

use std::sync::atomic::{AtomicBool, Ordering};

use base64::{engine::general_purpose::STANDARD, Engine as _};
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;

use crate::chat::error::ChatError;
use crate::chat::ChatState;

/// The largest file an app may offer; the interface has the same number.
pub(super) const LIMIT: usize = 25 * 1024 * 1024;
/// Names that run on a double click.
const RUNS: &[&str] = &[
    "desktop",
    "sh",
    "run",
    "appimage",
    "exe",
    "bat",
    "cmd",
    "com",
    "msi",
    "ps1",
    "vbs",
    "scr",
    "jar",
    "deb",
    "rpm",
    "flatpakref",
    "app",
    "dmg",
    "command",
];

/// Whether a save dialog for an app is open.
#[derive(Default)]
struct Asking(AtomicBool);

pub(crate) async fn save(app: &AppHandle, name: &str, data: &str) -> Result<bool, ChatError> {
    if data.len() > LIMIT.div_ceil(3) * 4 {
        return Err(ChatError::Invalid(
            "This file is too large to save from an app.".into(),
        ));
    }
    let bytes = STANDARD
        .decode(data)
        .map_err(|e| ChatError::Internal(e.to_string()))?;
    let asking = app.state::<ChatState>().part::<Asking>();
    if asking.0.swap(true, Ordering::SeqCst) {
        return Ok(false);
    }
    let dialog = app.dialog().file().set_file_name(file_name(name));
    let picked = crate::support::dialogs::save_file(app, dialog).await;
    asking.0.store(false, Ordering::SeqCst);
    let Some(path) = picked.map_err(ChatError::Internal)? else {
        return Ok(false);
    };
    let path = path
        .into_path()
        .map_err(|e| ChatError::Internal(e.to_string()))?;
    std::fs::write(path, bytes).map_err(|e| ChatError::Internal(e.to_string()))?;
    Ok(true)
}

/// The name the dialog suggests: a plain file name that hides nothing about what it is.
fn file_name(suggested: &str) -> String {
    let last = suggested.rsplit(['/', '\\']).next().unwrap_or_default();
    // Text-direction marks can make `gpj.exe` read as `exe.jpg`.
    let marks = |c: char| matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
    let kept: String = last
        .chars()
        .filter(|&c| !c.is_control() && !marks(c) && !":*?\"<>|".contains(c))
        .collect();
    let kept = kept
        .trim()
        .trim_start_matches('.')
        .trim()
        .trim_end_matches('.');
    let (stem, extension) = match kept.rsplit_once('.') {
        Some((stem, extension)) if extension.chars().count() <= 12 => (stem, extension),
        _ => (kept, ""),
    };
    let stem: String = stem.chars().take(137).collect();
    let mut name = match (stem.is_empty(), extension.is_empty()) {
        (true, _) => "download".to_string(),
        (false, true) => stem,
        (false, false) => format!("{stem}.{extension}"),
    };
    if RUNS.contains(&extension.to_lowercase().as_str()) {
        name.push_str(".txt");
    }
    name
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_suggested_name_has_no_folders_hidden_files_or_programs() {
        for (suggested, name) in [
            ("despesas-2026-12.csv", "despesas-2026-12.csv"),
            ("../../.bashrc", "bashrc"),
            ("C:\\x\\y.txt", "y.txt"),
            ("run.sh", "run.sh.txt"),
            ("Game.DESKTOP", "Game.DESKTOP.txt"),
            ("photo\u{202e}gpj.exe", "photogpj.exe.txt"),
            ("  ..  ", "download"),
            ("a\n<b>.csv", "ab.csv"),
            ("", "download"),
        ] {
            assert_eq!(file_name(suggested), name, "{suggested:?}");
        }
        assert_eq!(file_name(&format!("{}.csv", "n".repeat(400))).len(), 141);
    }
}

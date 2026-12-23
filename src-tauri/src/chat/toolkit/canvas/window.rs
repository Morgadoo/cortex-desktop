//! An app's own window: a page of Cortex that frames the app. It is told the app's id and the few
//! words it shows; which app a save is for comes from the window's label.

use std::path::Path;

use cortex_artifacts::Uuid7;

use crate::chat::error::ChatError;

use crate::app_windows::PREFIX as LABEL;

/// The window of app `id`: its label and the address of its page.
pub(in crate::chat) fn window_page(
    config_dir: &Path,
    id: &str,
    content: &str,
) -> Result<(String, String), ChatError> {
    let label =
        window_label(id).ok_or_else(|| ChatError::Invalid("There is no such app.".into()))?;
    let shown = crate::chat::ui_language::shown_text(config_dir);
    let mut query = url::form_urlencoded::Serializer::new(String::new());
    query.append_pair("id", id);
    if let Some(hint) = mouse_hint(config_dir, content) {
        query.append_pair("hint", &hint);
    }
    query
        .append_pair(
            "stale",
            &shown("This app was saved somewhere else, so this copy is not saving."),
        )
        .append_pair("full", &shown("This app has no room left to save."))
        .append_pair("reload", &shown("Reload"));
    Ok((label, format!("app-window.html?{}", query.finish())))
}

/// The label of the window of app `id`; none when `id` is no app's.
pub(in crate::chat) fn window_label(id: &str) -> Option<String> {
    let uuid: uuid::Uuid = id.parse().ok()?;
    Some(format!("{LABEL}{}", uuid.simple()))
}

/// The app a window shows, from its label; none for any other window.
pub(in crate::chat) fn window_app(label: &str) -> Option<String> {
    let id = uuid::Uuid::parse_str(label.strip_prefix(LABEL)?).ok()?;
    let id: Uuid7 = id.hyphenated().to_string().parse().ok()?;
    Some(id.to_string())
}

/// The same line `app-view.ts` shows beside an app that captures the mouse, in the interface's
/// language.
fn mouse_hint(config_dir: &Path, content: &str) -> Option<String> {
    content.contains("requestPointerLock").then(|| {
        crate::chat::ui_language::shown_text(config_dir)("Press Esc to get your mouse back.")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "01890a5d-ac96-774b-bcce-b302099a8057";

    #[test]
    fn a_window_is_named_after_its_app_and_no_other_name_gives_one() {
        let dir = tempfile::tempdir().unwrap();
        let (label, page) = window_page(dir.path(), ID, "<p>a tip calculator</p>").unwrap();
        assert_eq!(window_app(&label).as_deref(), Some(ID));
        assert!(page.starts_with(&format!("app-window.html?id={ID}&stale=")));
        assert!(!page.contains("hint="));
        for other in ["cortex-window", "app-", "app-nothing", "dictation"] {
            assert_eq!(window_app(other), None, "{other}");
        }
        assert!(window_page(dir.path(), "../x", "").is_err());
    }

    #[test]
    fn an_app_window_says_how_to_get_a_captured_mouse_back() {
        let dir = tempfile::tempdir().unwrap();
        crate::chat::ui_language::remember_shown(dir.path(), "pt");
        let hint = mouse_hint(dir.path(), "canvas.requestPointerLock()").unwrap();
        assert_ne!(hint, "Press Esc to get your mouse back.");
        assert!(hint.contains("Esc"), "{hint}");
        let (_, page) = window_page(dir.path(), ID, "canvas.requestPointerLock()").unwrap();
        assert!(page.contains("&hint="));
    }
}

//! Commands answer only the app's own pages.
//!
//! The protocol that serves app frames counts as local to Tauri, so a window that showed one of
//! its pages at the top would get that window's commands. Which page is at the top is noted when a
//! document is committed, before its scripts run: asking the webview at call time would give the
//! address of a navigation still under way.

use std::collections::HashMap;
use std::sync::Mutex;

use log::warn;
use tauri::{Manager, Url, Webview};

use crate::main_window;
use crate::webview::{loggable, on_frame_protocol};

#[derive(Default)]
struct Window {
    /// The address at the top when it is on the frame protocol, scheme and host only.
    on_frames: Option<String>,
    /// The first page of its own, to go back to.
    own: Option<Url>,
}

#[derive(Default)]
pub struct TopPages(Mutex<HashMap<String, Window>>);

/// Whether the window labelled `label` has the app's commands (`capabilities/chat.json`).
fn has_commands(label: &str) -> bool {
    label == main_window::LABEL || label.starts_with("cortex-chat-")
}

impl TopPages {
    /// Notes the page committed at the top of `label`; returns where to take the window back to.
    fn loaded(&self, label: &str, url: &Url) -> Option<Url> {
        let mut windows = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let window = windows.entry(label.to_string()).or_default();
        if on_frame_protocol(url) {
            window.on_frames = Some(loggable(url));
            return window.own.clone().filter(|_| has_commands(label));
        }
        window.on_frames = None;
        window.own.get_or_insert_with(|| url.clone());
        None
    }

    fn refusal(&self, label: &str) -> Option<String> {
        let windows = self.0.lock().unwrap_or_else(|e| e.into_inner());
        windows.get(label)?.on_frames.clone()
    }
}

/// A document was committed at the top of `webview`.
pub fn page_started(webview: &Webview, url: &Url) {
    let Some(back) = webview.state::<TopPages>().loaded(webview.label(), url) else {
        return;
    };
    warn!("taking a window back from {}", loggable(url));
    let webview = webview.clone();
    // Later, not from inside the load event.
    tauri::async_runtime::spawn(async move {
        if let Err(e) = webview.navigate(back) {
            warn!("could not take the window back: {e}");
        }
    });
}

/// Whether to turn `command` down because of the page `webview` shows.
pub fn refuses(webview: &Webview, command: &str) -> bool {
    let Some(from) = webview.state::<TopPages>().refusal(webview.label()) else {
        return false;
    };
    warn!("refused the command {command} from {from}");
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(address: &str) -> Url {
        address.parse().unwrap()
    }

    #[test]
    fn commands_answer_only_the_apps_own_pages() {
        let pages = TopPages::default();
        let own = url("tauri://localhost/index.html");
        assert_eq!(pages.refusal("cortex-window"), None);
        assert_eq!(pages.loaded("cortex-window", &own), None);
        assert_eq!(pages.refusal("cortex-window"), None);

        let frame = url("cortexapp://localhost/0199/?v=1");
        assert_eq!(pages.loaded("cortex-window", &frame), Some(own.clone()));
        assert_eq!(
            pages.refusal("cortex-window").as_deref(),
            Some("cortexapp://localhost")
        );
        // Still refused on a second such page, and answered again on its own.
        assert_eq!(pages.loaded("cortex-window", &frame), Some(own.clone()));
        assert_eq!(pages.loaded("cortex-window", &own), None);
        assert_eq!(pages.refusal("cortex-window"), None);
    }

    #[test]
    fn only_windows_with_commands_are_taken_back() {
        let capability: serde_json::Value =
            serde_json::from_str(include_str!("../capabilities/chat.json")).unwrap();
        let listed: Vec<&str> = capability["windows"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|w| w.as_str())
            .collect();
        assert_eq!(listed, [main_window::LABEL, "cortex-chat-*"]);
        assert!(has_commands(main_window::LABEL));
        assert!(has_commands("cortex-chat-0199"));
        for other in ["cortex-app-0199", "quick-ask", "dictation", "recorder"] {
            assert!(!has_commands(other), "{other}");
        }

        // An app's own window loads such a page on purpose: it stays there, without commands.
        let pages = TopPages::default();
        let frame = url("cortexapp://localhost/window/0199");
        assert_eq!(pages.loaded("cortex-app-0199", &frame), None);
        assert!(pages.refusal("cortex-app-0199").is_some());
    }
}

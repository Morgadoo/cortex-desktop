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
        for other in ["app-0199", "search", "dictation", "recorder"] {
            assert!(!has_commands(other), "{other}");
        }

        // An app's own window frames the app in a page of Cortex. With the app at the top instead,
        // its one command is refused.
        let pages = TopPages::default();
        let frame = url("cortexapp://localhost/window/0199");
        assert_eq!(pages.loaded("app-0199", &frame), None);
        assert!(pages.refusal("app-0199").is_some());
    }

    /// What the window labelled `label` may use, from the capability files.
    #[test]
    fn a_window_gets_only_the_capabilities_its_page_needs() {
        let files = [
            include_str!("../capabilities/app-window.json"),
            include_str!("../capabilities/chat.json"),
            include_str!("../capabilities/default.json"),
            include_str!("../capabilities/dictation.json"),
            include_str!("../capabilities/recorder.json"),
        ];
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/capabilities");
        assert_eq!(std::fs::read_dir(folder).unwrap().count(), files.len());

        let texts = |list: &serde_json::Value| -> Vec<String> {
            let list = list.as_array().unwrap().iter();
            list.map(|text| text.as_str().unwrap().to_string())
                .collect()
        };
        let capabilities: Vec<(Vec<String>, Vec<String>)> = files
            .iter()
            .map(|file| {
                let capability: serde_json::Value = serde_json::from_str(file).unwrap();
                assert!(capability.get("webviews").is_none());
                (
                    texts(&capability["windows"]),
                    texts(&capability["permissions"]),
                )
            })
            .collect();
        // Only a name, or a name with a `*` at its end, which is all `granted` reads.
        for pattern in capabilities.iter().flat_map(|(windows, _)| windows) {
            let name = pattern.strip_suffix('*').unwrap_or(pattern);
            assert!(
                !name.is_empty() && !name.contains(['*', '?', '[']),
                "{pattern}"
            );
        }
        let granted = |label: &str| -> Vec<&str> {
            let matches = |p: &String| match p.strip_suffix('*') {
                Some(start) => label.starts_with(start),
                None => label == p,
            };
            let given = capabilities
                .iter()
                .filter(|(windows, _)| windows.iter().any(matches));
            given
                .flat_map(|(_, permissions)| permissions)
                .map(String::as_str)
                .collect()
        };

        for own in [
            main_window::LABEL,
            "cortex-chat-0199",
            "search",
            crate::dictation::LABEL,
            crate::chat::recorder::PILL,
        ] {
            assert!(!granted(own).is_empty(), "{own}");
        }
        assert!(granted(crate::inapp_browser::LABEL).is_empty());
        // An app's window: to save what its app keeps and a file it offers where the person
        // picks, and nothing else.
        assert_eq!(granted("app-0199"), ["allow-app-window"]);
        let permissions = include_str!("../permissions/windows.toml");
        let (_, save) = permissions
            .split_once("identifier = \"allow-app-window\"")
            .unwrap();
        let commands = save.lines().find(|l| l.starts_with("commands.")).unwrap();
        assert_eq!(
            commands,
            "commands.allow = [\"chat_app_window_save\", \"chat_app_window_saved\", \"chat_app_window_download\"]"
        );
    }
}

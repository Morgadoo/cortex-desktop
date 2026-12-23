//! Closing an app's own window. What the app saved last may still be on its way to disk, so the
//! window leaves the screen at once and is destroyed when its page says all of it is written, or
//! after `LIMIT`: an app is code nobody checked, and gets no say past that.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use log::warn;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use tokio::sync::{watch, Notify};
use tokio::time::timeout;

/// The longest a closed window stays, hidden, for its saves.
pub const LIMIT: Duration = Duration::from_secs(2);

/// What every app window's label starts with (`chat/toolkit/canvas/window.rs`).
pub const PREFIX: &str = "app-";

/// Told to the pages when an app got a window of its own or lost it, so that they ask again.
const CHANGED: &str = "chat://app-window";

struct Pending {
    saved: Arc<Notify>,
    /// Being destroyed: too late to keep.
    leaving: bool,
    /// Dropped with the entry, which wakes whoever waits for the window to be gone or kept.
    gone: watch::Sender<()>,
}

/// One closing of one window.
struct Ticket {
    saved: Arc<Notify>,
    gone: watch::Receiver<()>,
}

#[derive(Default)]
pub struct Closing {
    windows: Mutex<HashMap<String, Pending>>,
    /// Held while a window is opened, so that two askings do not both make one.
    pub opening: tokio::sync::Mutex<()>,
    quitting: AtomicBool,
    quit_ready: AtomicBool,
}

impl Closing {
    fn windows(&self) -> MutexGuard<'_, HashMap<String, Pending>> {
        self.windows.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// None while the window is closing already, so asking twice does not restart the limit.
    fn begin(&self, label: &str) -> Option<Ticket> {
        let mut windows = self.windows();
        if windows.contains_key(label) {
            return None;
        }
        let saved = Arc::new(Notify::new());
        let (sender, gone) = watch::channel(());
        windows.insert(
            label.to_string(),
            Pending {
                saved: saved.clone(),
                leaving: false,
                gone: sender,
            },
        );
        Some(Ticket { saved, gone })
    }

    /// The window's page says all its app sent is written.
    pub fn saved(&self, label: &str) {
        if let Some(pending) = self.windows().get(label) {
            pending.saved.notify_one();
        }
    }

    /// The person opens the app again. A window still waiting for its saves is kept; for one
    /// already being destroyed, the receiver says when it is gone.
    pub fn reopen(&self, label: &str) -> Option<watch::Receiver<()>> {
        let mut windows = self.windows();
        match windows.get(label) {
            Some(pending) if pending.leaving => Some(pending.gone.subscribe()),
            _ => {
                windows.remove(label);
                None
            }
        }
    }

    pub fn destroyed(&self, label: &str) {
        self.windows().remove(label);
    }

    /// Closed by the person, so it no longer shows its app, though it may still be saving.
    pub fn is_closing(&self, label: &str) -> bool {
        self.windows().contains_key(label)
    }

    fn gone(&self, label: &str) -> Option<watch::Receiver<()>> {
        self.windows().get(label).map(|p| p.gone.subscribe())
    }

    /// Returns when the window of `label` is not closing any more: at once if it is not now.
    pub async fn settled(&self, label: &str) {
        if let Some(mut gone) = self.gone(label) {
            // Every closing ends within `LIMIT`; the second is for the window to be destroyed.
            let _ = timeout(LIMIT + Duration::from_secs(1), gone.changed()).await;
        }
    }

    /// Waits for the saves, at most `limit`; true if the window is then to be destroyed.
    async fn wait(&self, label: &str, mut ticket: Ticket, limit: Duration) -> bool {
        tokio::select! {
            () = ticket.saved.notified() => {}
            () = tokio::time::sleep(limit) => {}
            _ = ticket.gone.changed() => {}
        }
        match self.windows().get_mut(label) {
            Some(pending) if Arc::ptr_eq(&pending.saved, &ticket.saved) => {
                pending.leaving = true;
                true
            }
            _ => false,
        }
    }
}

pub fn changed(app: &AppHandle) {
    if let Err(e) = app.emit(CHANGED, ()) {
        warn!("could not say that an app's window changed: {e}");
    }
}

/// A window of any kind is gone; an app's window may go without being closed, by a crash.
pub fn destroyed(app: &AppHandle, label: &str) {
    app.state::<Closing>().destroyed(label);
    if label.starts_with(PREFIX) {
        changed(app);
    }
}

/// Takes an app window off the screen and destroys it once its app's saves are written.
pub fn close(window: &WebviewWindow) {
    let app = window.app_handle().clone();
    let Some(ticket) = app.state::<Closing>().begin(window.label()) else {
        return;
    };
    if let Err(e) = window.hide() {
        warn!("could not hide an app's window: {e}");
    }
    changed(&app);
    // A page that crashed or never loaded does not answer, and the limit closes it.
    let _ = window.eval("window.cortexClosing?.()");
    let window = window.clone();
    tauri::async_runtime::spawn(async move {
        let closing = app.state::<Closing>();
        if closing.wait(window.label(), ticket, LIMIT).await {
            if let Err(e) = window.destroy() {
                warn!("could not close an app's window: {e}");
                closing.destroyed(window.label());
            }
        }
    });
}

/// A web view whose process ended is blank for good, so its window goes: an app can take that
/// process down with it, by using up its memory for one.
#[cfg(target_os = "linux")]
pub fn close_when_crashed(window: &WebviewWindow) {
    use webkit2gtk::WebViewExt as _;
    let crashed = window.clone();
    if let Err(e) = window.with_webview(move |webview| {
        webview
            .inner()
            .connect_web_process_terminated(move |_, reason| {
                warn!("an app's window stopped working: {reason:?}");
                if let Err(e) = crashed.destroy() {
                    warn!("could not close it: {e}");
                }
            });
    }) {
        warn!("could not watch an app's window: {e}");
    }
}

/// Closes every app window the same way, before Cortex ends.
pub async fn close_all(app: &AppHandle) {
    let windows: Vec<_> = app
        .webview_windows()
        .into_iter()
        .filter(|(label, _)| label.starts_with(PREFIX))
        .collect();
    for (_, window) in &windows {
        close(window);
    }
    for (label, _) in &windows {
        app.state::<Closing>().settled(label).await;
    }
}

/// Holds a quit back while app windows save, then quits. A restart cannot be held: whoever asks
/// for one calls `close_all` first.
pub fn before_exit(app: &AppHandle, code: i32, api: &tauri::ExitRequestApi) {
    let closing = app.state::<Closing>();
    let open = app.webview_windows().keys().any(|l| l.starts_with(PREFIX));
    if code == tauri::RESTART_EXIT_CODE || !open || closing.quit_ready.load(Ordering::SeqCst) {
        return;
    }
    api.prevent_exit();
    if closing.quitting.swap(true, Ordering::SeqCst) {
        return;
    }
    crate::main_window::hide(app);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        close_all(&app).await;
        app.state::<Closing>()
            .quit_ready
            .store(true, Ordering::SeqCst);
        app.exit(code);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const APP: &str = "app-0199";
    const SHORT: Duration = Duration::from_millis(20);
    const LONG: Duration = Duration::from_secs(60);

    #[tokio::test]
    async fn a_window_goes_once_saved_or_at_the_limit() {
        let closing = Closing::default();
        let ticket = closing.begin(APP).unwrap();
        assert!(closing.begin(APP).is_none());
        assert!(closing.is_closing(APP));
        closing.saved(APP);
        assert!(closing.wait(APP, ticket, LONG).await);
        closing.destroyed(APP);
        assert!(!closing.is_closing(APP));

        // A page that never answers.
        let ticket = closing.begin(APP).unwrap();
        assert!(closing.wait(APP, ticket, SHORT).await);
        closing.destroyed(APP);
        closing.settled(APP).await;
    }

    #[tokio::test]
    async fn opening_the_app_again_keeps_a_window_still_saving() {
        let closing = Closing::default();
        let ticket = closing.begin(APP).unwrap();
        assert!(closing.reopen(APP).is_none());
        assert!(!closing.wait(APP, ticket, LONG).await);

        // Closed again: the first closing has nothing to say about this one.
        let first = closing.begin(APP).unwrap();
        closing.reopen(APP);
        let second = closing.begin(APP).unwrap();
        assert!(!closing.wait(APP, first, LONG).await);
        assert!(closing.wait(APP, second, SHORT).await);
    }

    #[tokio::test]
    async fn a_window_being_destroyed_is_waited_for() {
        let closing = Closing::default();
        let ticket = closing.begin(APP).unwrap();
        closing.saved(APP);
        assert!(closing.wait(APP, ticket, LONG).await);
        let mut gone = closing.reopen(APP).expect("too late to keep");
        closing.destroyed(APP);
        assert!(gone.changed().await.is_err());
        assert!(closing.reopen(APP).is_none());
    }

    /// A restart cannot be held at the exit, and a real update cannot be tried in a test, so this
    /// reads the sources: whoever asks for a restart closes the app windows first, or is one of
    /// the two that run with none to save.
    #[test]
    fn a_restart_closes_the_app_windows_first() {
        fn sources(
            folder: &std::path::Path,
            found: &mut Vec<(String, String)>,
            root: &std::path::Path,
        ) {
            for entry in std::fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    sources(&path, found, root);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    let name = path.strip_prefix(root).unwrap().to_string_lossy();
                    let text = std::fs::read_to_string(&path).unwrap();
                    found.push((name.replace('\\', "/"), text));
                }
            }
        }
        let root = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src"));
        let mut files = Vec::new();
        sources(root, &mut files, root);
        // Built here so that this file does not match itself.
        let restart = [".restart", "()"].concat();
        let mut asking: Vec<&str> = files
            .iter()
            .filter(|(_, text)| text.contains(&restart))
            .map(|(name, _)| name.as_str())
            .collect();
        asking.sort_unstable();
        // `app.rs` retries a reset at launch, before any window; `reset.rs` erases the data.
        let unlock = "chat/commands/settings_commands.rs";
        assert_eq!(asking, ["app.rs", unlock, "reset.rs", "updater.rs"]);
        // After an update, and once the key of locked data is back: from where the way to the
        // restart begins, the windows are closed.
        for (file, begins, closes) in [
            (
                "updater.rs",
                "Ok(()) =>",
                "app_windows::close_all(&handle).await;",
            ),
            (
                unlock,
                "if crate::chat::at_rest::key_is_back(",
                "app_windows::close_all(&app).await;",
            ),
        ] {
            let text = &files.iter().find(|(name, _)| name == file).unwrap().1;
            assert_eq!(text.matches(&restart).count(), 1, "{file}");
            let before = &text[..text.find(&restart).unwrap()];
            let way = &before[before.rfind(begins).unwrap()..];
            assert!(way.contains(closes), "{file}");
        }
    }
}

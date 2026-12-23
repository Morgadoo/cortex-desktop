//! Where the app's webviews may go: their own bundled pages, and links, which open outside.

use log::{error, info};
use tauri::{Manager, WebviewUrl};

/// The native chat page the main window opens on.
pub const APP_PAGE: &str = "index.html";

/// Where the main window starts.
pub fn app_page_url() -> WebviewUrl {
    WebviewUrl::App(APP_PAGE.into())
}

/// The optional build features the window can see, as `window.cortexFeatures`, so it offers only
/// what this build compiled (`media-extra`: video generation and animations; `local-models`:
/// candle's chat fallback and MiniLM; `self-improvement`: automatic learning).
pub(crate) fn features_script() -> String {
    let features: &[&str] = &[
        #[cfg(feature = "media-extra")]
        "media-extra",
        #[cfg(feature = "local-models")]
        "local-models",
        #[cfg(feature = "self-improvement")]
        "self-improvement",
    ];
    format!(
        "window.cortexFeatures = {}; window.cortexBlur = {};",
        serde_json::to_string(features).unwrap_or_else(|_| "[]".into()),
        backdrop_blur_renders()
    )
}

/// Whether this window's engine draws `backdrop-filter`, as `window.cortexBlur`: the glass
/// material blurs what is behind a surface only where it does (`theme/appearance.ts`).
///
/// WebKitGTK answers `CSS.supports('backdrop-filter', …)` with yes even when it draws no blur:
/// without accelerated compositing (no GPU render node, or compositing or the DMA-BUF renderer
/// turned off by its environment variables) the filter is skipped and a translucent surface
/// shows the text behind it sharp. Tested with WebKitGTK 2.54 under X11: blur drawn with the
/// DMA-BUF renderer, none with `WEBKIT_DISABLE_DMABUF_RENDERER=1`. macOS and Windows always draw it.
fn backdrop_blur_renders() -> bool {
    if !cfg!(target_os = "linux") {
        return true;
    }
    let set = |name: &str| std::env::var(name).is_ok_and(|v| !v.is_empty() && v != "0");
    let render_node = std::fs::read_dir("/dev/dri").is_ok_and(|entries| {
        entries
            .flatten()
            .any(|e| e.file_name().to_string_lossy().starts_with("renderD"))
    });
    blur_renders_on_linux(
        set("WEBKIT_DISABLE_DMABUF_RENDERER"),
        set("WEBKIT_DISABLE_COMPOSITING_MODE"),
        render_node,
    )
}

/// WebKitGTK composites, and so blurs, with a GPU render node and neither switch turned off.
fn blur_renders_on_linux(dmabuf_off: bool, compositing_off: bool, render_node: bool) -> bool {
    render_node && !dmabuf_off && !compositing_off
}

/// Whether `url` is on the protocol that serves app frames. Windows spells it as a `.localhost`
/// host, which elsewhere would be a loopback address.
pub(crate) fn on_frame_protocol(url: &url::Url) -> bool {
    url.scheme() == "cortexapp" || (cfg!(windows) && url.host_str() == Some("cortexapp.localhost"))
}

/// Whether `url` is one of the application's own bundled pages.
///
/// `tauri://localhost` on macOS, `http://tauri.localhost` on Windows, and a loopback dev server
/// under `tauri dev`. Loopback is accepted only in debug builds.
fn is_bundled_page(url: &url::Url, development: bool) -> bool {
    if url.scheme() == "tauri" || url.host_str() == Some("tauri.localhost") {
        return true;
    }
    // The app's own protocol serves the sandboxed frames: apps, diagrams and the files of code
    // runs. The handler sees their navigation too, so refusing it leaves them blank. It cannot
    // tell a frame from the window itself; no frame may move the window, as none has
    // `allow-top-navigation`, and `app_pages` answers no command from such a page at the top.
    if on_frame_protocol(url) {
        return true;
    }

    development
        && matches!(
            url.host_str(),
            Some("127.0.0.1") | Some("localhost") | Some("[::1]")
        )
}

#[derive(Debug, PartialEq)]
enum Navigation {
    Follow,
    Browser,
    Ignore,
}

fn classify(url: &url::Url) -> Navigation {
    if is_bundled_page(url, cfg!(debug_assertions)) {
        Navigation::Follow
    } else if matches!(url.scheme(), "http" | "https") {
        Navigation::Browser
    } else {
        Navigation::Ignore
    }
}

/// Decide whether a window may follow `url`, opening a web link outside it instead.
///
/// Registered as the windows' navigation handler.
pub fn handle_navigation(app_handle: &tauri::AppHandle, url: &url::Url) -> bool {
    if super::updater::is_required(app_handle) {
        return false;
    }
    match classify(url) {
        Navigation::Follow => true,
        Navigation::Browser => {
            if crate::inapp_browser::is_web(url) && crate::inapp_browser::prefs(app_handle).in_app {
                // Cortex's own browser, when chosen; the system browser is one menu item away.
                if let Err(e) = crate::inapp_browser::open(app_handle, url) {
                    error!("could not open Cortex's browser: {e}");
                    confirm_and_open(app_handle, url.clone());
                }
            } else {
                confirm_and_open(app_handle, url.clone());
            }
            false
        }
        Navigation::Ignore => {
            info!("refused {}", loggable(url));
            false
        }
    }
}

/// Scheme and host only: paths, queries and fragments can carry conversation content or keys.
pub(crate) fn loggable(url: &url::Url) -> String {
    match url.host_str() {
        Some(host) => format!("{}://{host}", url.scheme()),
        None => url.scheme().to_string(),
    }
}

fn open_in_browser(url: &url::Url) {
    info!("opening {} in the browser", loggable(url));
    // Detached, because the navigation handler runs on the UI thread and `open::that`
    // waits for the launcher to exit.
    if let Err(e) = open::that_detached(url.as_str()) {
        // Not the error's text: it can quote the whole URL, query included.
        error!(
            "could not open {} in the browser: {:?}",
            loggable(url),
            e.kind()
        );
    }
}

/// Whether a prompt to open a link is showing: one is shown at a time.
#[derive(Default)]
pub struct LinkPrompt(std::sync::Arc<std::sync::atomic::AtomicBool>);

/// Links can come from model output, so leaving Cortex is confirmed, naming the host. Only one
/// prompt is shown at a time; links followed while it is open are dropped.
fn confirm_and_open(app_handle: &tauri::AppHandle, url: url::Url) {
    use std::sync::atomic::Ordering;
    let Some(prompt) = app_handle.try_state::<LinkPrompt>() else {
        return;
    };
    let open = prompt.0.clone();
    if open.swap(true, Ordering::SeqCst) {
        info!("refused {} while a link prompt is open", loggable(&url));
        return;
    }
    // Owned by the callback, so the flag clears even if the dialog drops it without calling it.
    struct Reset(std::sync::Arc<std::sync::atomic::AtomicBool>);
    impl Drop for Reset {
        fn drop(&mut self) {
            self.0.store(false, Ordering::SeqCst);
        }
    }
    let reset = Reset(open);
    let host = url.host_str().unwrap_or_default().to_string();
    let mut shown: String = crate::support::text::clip(url.as_str(), 300);
    if shown.len() < url.as_str().len() {
        shown.push('…');
    }
    crate::dialog::branded::show(
        app_handle,
        "Open link in your browser?",
        format!("This link goes to {host}, outside Cortex.\n\n{shown}"),
        Some(("Open", "Cancel")),
        crate::dialog::branded::Layout::IconOnLeft,
        move |accepted| {
            drop(reset);
            if accepted {
                open_in_browser(&url);
            } else {
                info!("did not open {}", loggable(&url));
            }
        },
    );
}

/// Decide what to do with a `target="_blank"` link, which the webviews report as a request for a
/// new window rather than as a navigation.
///
/// Always denies: the only thing the response can grant is a popup webview the app has no use for
pub fn handle_new_window(
    app_handle: &tauri::AppHandle,
    url: &url::Url,
) -> tauri::webview::NewWindowResponse<tauri::Wry> {
    handle_navigation(app_handle, url);
    tauri::webview::NewWindowResponse::Deny
}

#[cfg(test)]
mod tests {
    use super::*;

    fn classify_str(url: &str) -> Navigation {
        classify(&url.parse().unwrap())
    }

    #[test]
    fn a_release_follows_the_apps_own_frames_and_no_loopback() {
        let follows = |address: &str| is_bundled_page(&address.parse().unwrap(), false);
        assert!(follows("cortexapp://localhost/0199/?v=1"));
        assert_eq!(
            follows("http://cortexapp.localhost/_diagram"),
            cfg!(windows)
        );
        for loopback in [
            "http://localhost:8000/",
            "http://127.0.0.1/",
            "http://[::1]/",
        ] {
            assert!(!follows(loopback), "{loopback}");
        }
    }

    #[test]
    fn blur_is_promised_only_where_webkitgtk_composites() {
        assert!(blur_renders_on_linux(false, false, true));
        assert!(
            !blur_renders_on_linux(true, false, true),
            "DMA-BUF renderer off"
        );
        assert!(!blur_renders_on_linux(false, true, true), "compositing off");
        assert!(
            !blur_renders_on_linux(false, false, false),
            "no GPU render node"
        );
        assert!(features_script().contains("window.cortexBlur = "));
    }

    #[test]
    fn the_window_sees_the_build_features() {
        let script = features_script();
        assert_eq!(
            script.contains("\"media-extra\""),
            cfg!(feature = "media-extra")
        );
        assert_eq!(
            script.contains("\"local-models\""),
            cfg!(feature = "local-models")
        );
        assert_eq!(
            script.contains("\"self-improvement\""),
            cfg!(feature = "self-improvement")
        );
        assert!(script.starts_with("window.cortexFeatures = ["));
    }

    #[test]
    fn bundled_pages_are_followed() {
        assert_eq!(
            classify_str("tauri://localhost/index.html"),
            Navigation::Follow
        );
        assert_eq!(
            classify_str("http://tauri.localhost/index.html"),
            Navigation::Follow
        );
        // `tauri dev` serves bundled pages over loopback rather than the asset protocol.
        let loopback = classify_str("http://127.0.0.1:1430/index.html");
        if cfg!(debug_assertions) {
            assert_eq!(loopback, Navigation::Follow);
        } else {
            assert_eq!(loopback, Navigation::Browser);
        }
    }

    #[test]
    fn web_links_leave_the_window() {
        for url in [
            "https://proton.me/",
            "https://www.example.org/chat",
            "https://example.com/a?b=c",
            "http://example.com/",
        ] {
            assert_eq!(classify_str(url), Navigation::Browser, "{url}");
        }
    }

    #[test]
    fn non_web_schemes_never_reach_the_browser() {
        assert_eq!(classify_str("file:///etc/passwd"), Navigation::Ignore);
        assert_eq!(
            classify_str("mailto:someone@example.com"),
            Navigation::Ignore
        );
        assert_eq!(classify_str("javascript:alert(1)"), Navigation::Ignore);
    }

    #[test]
    fn logged_urls_keep_only_scheme_and_host() {
        let url = |s: &str| s.parse::<url::Url>().unwrap();
        assert_eq!(
            loggable(&url("https://example.com/a/b?token=1#secret")),
            "https://example.com"
        );
        assert_eq!(loggable(&url("mailto:someone@example.com")), "mailto");
    }
}

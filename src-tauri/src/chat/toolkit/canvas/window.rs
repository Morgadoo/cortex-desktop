//! The page of an app's own window: the app's frame and, for one that captures the mouse, the
//! way out.

use std::path::Path;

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
pub(super) fn mouse_hint(config_dir: &Path, content: &str) -> Option<String> {
    content.contains("requestPointerLock").then(|| {
        crate::chat::ui_language::shown_text(config_dir)("Press Esc to get your mouse back.")
    })
}

/// The policy of an app window's page: only the app's frame.
pub(super) const WINDOW_CSP: &str =
    "default-src 'none'; style-src 'unsafe-inline'; frame-src cortexapp: http://cortexapp.localhost";

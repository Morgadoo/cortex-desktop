//! An app's static snapshot for its gallery card (design D4 of `gallery-previews`): the app's
//! page served at `cortexapp://localhost/snapshot/<id>/`, with its other files under it, so a
//! card can show what the page looks like without running it.
//!
//! Three guards keep it inert: this policy allows no script and no network (the CDNs an app may
//! use when it runs are not here), every script element is cut from the page before it is
//! served, and the card's frame is sandboxed without `allow-scripts`. A JavaScript file is not
//! served at all. Nothing is cached: the page is the decrypted content, so it must not land in
//! the WebView's disk cache.

use std::path::Path;

use super::{app_files, app_html, entry, load_to, mime, Depth};

/// The snapshot's policy: styles, images and fonts from the app itself or inline; nothing else.
pub(crate) const SNAPSHOT_CSP: &str = "default-src 'none'; script-src 'none'; \
    style-src cortexapp: http://cortexapp.localhost 'unsafe-inline'; \
    img-src cortexapp: http://cortexapp.localhost data: blob:; \
    font-src cortexapp: http://cortexapp.localhost data:; media-src 'none'; \
    connect-src 'none'; frame-src 'none'; form-action 'none'; base-uri 'none'";

/// Elements cut from a snapshot's page: what runs, and what only shows when nothing runs.
const CUT: [&str; 3] = ["script", "noscript", "template"];

/// Characters of text a page must show without scripts to be worth a snapshot.
const WORTH_CHARS: usize = 12;

/// The index of `needle` in `hay`, ignoring ASCII case, from `from` on.
fn find_ci(hay: &str, needle: &str, from: usize) -> Option<usize> {
    let hay_bytes = hay.as_bytes();
    let n = needle.len();
    (from..=hay.len().saturating_sub(n))
        .find(|&i| hay_bytes[i..i + n].eq_ignore_ascii_case(needle.as_bytes()))
}

/// `html` without every `<name …>…</name>` element (to the end when it is not closed).
fn without_element(html: &str, name: &str) -> String {
    let open = format!("<{name}");
    let close = format!("</{name}");
    let mut out = String::with_capacity(html.len());
    let mut at = 0;
    while let Some(start) = find_ci(html, &open, at) {
        // `<scripts>` is not `<script>`: the name must end there.
        let after = html.as_bytes().get(start + open.len()).copied();
        if !matches!(
            after,
            Some(b'>' | b' ' | b'\t' | b'\n' | b'\r' | b'/') | None
        ) {
            out.push_str(&html[at..start + open.len()]);
            at = start + open.len();
            continue;
        }
        out.push_str(&html[at..start]);
        at = match find_ci(html, &close, start) {
            Some(end) => html[end..].find('>').map_or(html.len(), |gt| end + gt + 1),
            None => html.len(),
        };
    }
    out.push_str(&html[at..]);
    out
}

/// `html` without its single tags of `name` (`<meta http-equiv="refresh">`, `<base>`) whose text
/// holds `marker`, ignoring case.
fn without_tag(html: &str, name: &str, marker: &str) -> String {
    let open = format!("<{name}");
    let mut out = String::with_capacity(html.len());
    let mut at = 0;
    while let Some(start) = find_ci(html, &open, at) {
        let end = html[start..]
            .find('>')
            .map_or(html.len(), |gt| start + gt + 1);
        out.push_str(&html[at..start]);
        if find_ci(&html[start..end], marker, 0).is_none() {
            out.push_str(&html[start..end]);
        }
        at = end;
    }
    out.push_str(&html[at..]);
    out
}

/// The page as the snapshot serves it: no script, nothing that shows only without scripts, no
/// refresh to another address, no `<base>`.
pub(crate) fn static_html(html: &str) -> String {
    let cut = CUT
        .iter()
        .fold(html.to_string(), |page, name| without_element(&page, name));
    let cut = without_tag(&cut, "meta", "refresh");
    without_tag(&cut, "base", "")
}

/// Whether a page shows something without its scripts: at least a few characters of text in its
/// body once scripts, styles and tags are gone. A page its script builds would be a blank frame.
pub(crate) fn worth_snapshot(html: &str) -> bool {
    let body = find_ci(html, "<body", 0).map_or(html, |at| &html[at..]);
    let page = [CUT.as_slice(), &["style"]]
        .concat()
        .iter()
        .fold(body.to_string(), |page, name| without_element(&page, name));
    let mut text = 0;
    let mut in_tag = false;
    for c in page.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            c if !in_tag && !c.is_whitespace() => text += 1,
            _ => {}
        }
    }
    text >= WORTH_CHARS
}

/// The page an app opens on, as HTML: a one-file app's page, or a multi-file app's entry.
fn entry_html(content: &str) -> Option<String> {
    match app_files(content) {
        Some(files) => entry(&files).map(|f| f.content.clone()),
        None => Some(app_html(content)),
    }
}

fn not_found(builder: tauri::http::response::Builder) -> tauri::http::Response<Vec<u8>> {
    builder
        .status(404)
        .header("Content-Type", "text/plain")
        .body(b"No such snapshot".to_vec())
        .unwrap_or_default()
}

/// Serves `snapshot/<id>/` (the page) and `snapshot/<id>/<file>` (one of its files, never a
/// script) of app `id`; `rest` is the path after `snapshot/`.
pub(super) fn serve(config_dir: &Path, rest: &str) -> tauri::http::Response<Vec<u8>> {
    let builder = tauri::http::Response::builder();
    let path = rest.split(['?', '#']).next().unwrap_or_default();
    let (id, file) = path.split_once('/').unwrap_or((path, ""));
    let Ok(canvas) = load_to(config_dir, id, Depth::Head) else {
        return not_found(builder);
    };
    if canvas.kind != "app" {
        return not_found(builder);
    }
    let files = app_files(canvas.content());
    let (body, kind) = match (&files, file) {
        (_, "") | (None, "index.html") => match entry_html(canvas.content()) {
            Some(html) => (static_html(&html), mime("index.html")),
            None => return not_found(builder),
        },
        (Some(files), file) => match files.iter().find(|f| f.path == file) {
            Some(f) if mime(&f.path).starts_with("text/javascript") => return not_found(builder),
            Some(f) if mime(&f.path).starts_with("text/html") => {
                (static_html(&f.content), mime(&f.path))
            }
            Some(f) => (f.content.clone(), mime(&f.path)),
            None => return not_found(builder),
        },
        (None, _) => return not_found(builder),
    };
    builder
        .status(200)
        .header("Content-Type", kind)
        .header("Content-Security-Policy", SNAPSHOT_CSP)
        .header("Cache-Control", "no-store")
        .body(body.into_bytes())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_snapshot_page_keeps_no_script() {
        let page = static_html(
            "<html><head><SCRIPT src=x.js></SCRIPT><meta http-equiv=\"Refresh\" content=\"0;url=https://x.test\"><base href=\"https://x.test/\"><meta charset=utf-8></head>\
             <body><h1>Timer</h1><script>alert(1)</script><noscript>Enable JS</noscript><scripts>kept</scripts><script>never closed",
        );
        let lower = page.to_ascii_lowercase();
        assert!(
            !lower.contains("<script>") && !lower.contains("<script "),
            "{page}"
        );
        assert!(
            !page.contains("alert")
                && !page.contains("Enable JS")
                && !page.contains("never closed")
        );
        assert!(!page.to_ascii_lowercase().contains("refresh") && !page.contains("<base"));
        assert!(page.contains("<meta charset=utf-8>") && page.contains("<h1>Timer</h1>"));
        assert!(page.contains("<scripts>kept</scripts>"), "{page}");
    }

    #[test]
    fn a_page_its_script_builds_is_not_worth_a_snapshot() {
        assert!(worth_snapshot(
            "<html><body><h1>Budget</h1><p>Rent 800</p></body></html>"
        ));
        assert!(!worth_snapshot(
            "<html><head><title>A long title that is not shown</title></head><body><div id=app></div>\
             <script>document.body.textContent = 'built by its script'</script><style>p{color:red}</style></body></html>"
        ));
        assert!(!worth_snapshot(
            "<body><noscript>Please turn JavaScript on</noscript></body>"
        ));
    }

    #[test]
    fn the_snapshot_policy_runs_nothing_and_loads_nothing_from_outside() {
        let directive = |name: &str| {
            SNAPSHOT_CSP
                .split(';')
                .map(str::trim)
                .find_map(|d| d.strip_prefix(name).filter(|r| r.starts_with(' ')))
                .unwrap_or_else(|| panic!("no {name}"))
                .trim()
                .to_string()
        };
        assert_eq!(directive("script-src"), "'none'");
        assert_eq!(directive("connect-src"), "'none'");
        assert_eq!(directive("frame-src"), "'none'");
        assert_eq!(directive("default-src"), "'none'");
        for name in ["style-src", "img-src", "font-src"] {
            assert!(
                !directive(name).contains("http://cortexapp.localhost/")
                    && !directive(name).contains("https:"),
                "{name}"
            );
        }
    }
}

//! The sandboxed frames the app draws with its own bundled code: Mermaid diagrams and Marp
//! slides (`/_diagram`), a presentation one slide at a time (`/_slides`, R2.16), and the
//! document editor (`/_editor`, Tiptap). Each page has a closed
//! policy (no network, scripts only from the app) and loads its library from
//! `cortexapp://localhost/_vendor/<name>`, built into the app by `scripts/build-webview.mjs`, so
//! everything works offline and third-party code never runs in the app's own page.

use crate::chat::presentation::{SLIDES_HTML, SLIDES_PAGE};

/// The diagram frame's policy: scripts only from the app (its inline script and the bundled
/// libraries), no network at all. `'unsafe-inline'` styles are for what Mermaid and Marp inject.
pub(super) const DIAGRAM_CSP: &str = "default-src 'none'; \
    script-src cortexapp: http://cortexapp.localhost 'unsafe-inline'; \
    style-src 'unsafe-inline'; img-src data: blob:; font-src data:; \
    connect-src 'none'; form-action 'none'; base-uri 'none'";

/// The libraries the diagram and editor frames load, and the two a mini app may load (Chart.js
/// and D3), served at `cortexapp://localhost/_vendor/<name>` from the app's embedded
/// `vendor/<name>`. `scripts/build-webview.mjs` writes them; the names match.
pub(super) const LIBRARIES: [&str; 5] = ["mermaid.js", "marp.js", "editor.js", "chart.js", "d3.js"];

/// The libraries built in for mini apps: the file under [`LIB_PREFIX`], the package's name on
/// the CDNs, and the major version bundled (`package.json` pins it).
const APP_LIBRARIES: [(&str, &str, &str); 2] =
    [("chart.js", "chart.js", "4"), ("d3.js", "d3", "7")];

/// An app's page with each CDN address of a built-in library replaced by the bundled copy, so an
/// app written for a CDN (older apps, or a model that forgot) still works offline. The app's
/// policy refuses every other remote script, so this is a convenience, not the guard. An address
/// that names another major version is left as it is: that code would not run on ours.
pub(in crate::chat::toolkit) fn offline_libraries(html: &str) -> String {
    let Ok(cdn) = regex::Regex::new(
        r#"(?i)https?://(?:cdn\.jsdelivr\.net/npm/|unpkg\.com/|cdnjs\.cloudflare\.com/ajax/libs/|d3js\.org/)([^"'\s>]*)"#,
    ) else {
        return html.to_string();
    };
    cdn.replace_all(html, |found: &regex::Captures| {
        let path = found[1].to_ascii_lowercase();
        APP_LIBRARIES
            .iter()
            .find_map(|(file, package, major)| {
                let named = version_named(&path, package)?;
                (named.is_empty() || named == *major).then(|| format!("{LIB_PREFIX}{file}"))
            })
            .unwrap_or_else(|| found[0].to_string())
    })
    .into_owned()
}

/// The major version a CDN path names for `package` (empty when it names none), or `None` when
/// the path is another package. Paths look like `chart.js`, `chart.js@4.4.0/dist/…`,
/// `chart.js/4.4.0/…` (cdnjs) and `d3.v7.min.js` (d3js.org).
fn version_named(path: &str, package: &str) -> Option<String> {
    let after = path.strip_prefix(package)?;
    let version = match after.chars().next() {
        None => "",
        Some('/' | '@') => &after[1..],
        Some('.') if after.starts_with(".v") => &after[2..],
        _ => return None,
    };
    Some(version.chars().take_while(char::is_ascii_digit).collect())
}

/// The path prefix, under the app protocol, of the bundled libraries.
pub const LIB_PREFIX: &str = "/_vendor/";

/// Serves one bundled library to a frame. `asset` looks up an embedded file and
/// returns its bytes. Only the names in [`LIBRARIES`] are looked up, so nothing from the request
/// reaches a file path. Tauri's resolver answers a missing file with `index.html` (and a MIME
/// type guessed from the name asked for), so a hit must start the way the build writes every
/// bundle: `var cortex<Name>=`, the global the frame reads.
pub(crate) fn serve_library(
    name: &str,
    asset: impl FnOnce(&str) -> Option<Vec<u8>>,
) -> tauri::http::Response<Vec<u8>> {
    let builder = tauri::http::Response::builder();
    let found = LIBRARIES
        .iter()
        .find(|known| **known == name)
        .and_then(|known| asset(&format!("vendor/{known}")))
        .filter(|bytes| bytes.starts_with(b"var cortex"));
    match found {
        Some(bytes) => builder
            .status(200)
            .header("Content-Type", "text/javascript; charset=utf-8")
            // Not cached: the same address serves a newer library after an update, and reading
            // it from the app's own files costs nothing.
            .header("Cache-Control", "no-store")
            .body(bytes)
            .unwrap_or_default(),
        None => builder
            .status(404)
            .header("Content-Type", "text/plain")
            .body(b"No such library".to_vec())
            .unwrap_or_default(),
    }
}

/// The address, under the app protocol, of the page that draws Mermaid diagrams.
pub(super) const DIAGRAM_PAGE: &str = "_diagram";

/// Draws the Mermaid code (or Marp slides) in its URL's fragment with the libraries bundled in the
/// app, and tells the conversation its height. Runs sandboxed, with no access to the app and no
/// network. A library is a classic script added only when a frame draws something of its kind
/// (an ES module import would be a CORS request, which WebKitGTK refuses from the frame's opaque
/// origin); the address is a path from the root (the frame's own address is `/_diagram/`), so it
/// resolves on Windows' `http://cortexapp.localhost` too.
pub(super) const DIAGRAM_HTML: &str = r#"<!doctype html><html><head><meta charset="utf-8">
<style>html,body{margin:0;background:transparent;font-family:system-ui,sans-serif}#out{display:flex;justify-content:center;padding:8px}#out svg{max-width:100%;height:auto}.err{color:#e5866d;font:12px ui-monospace,monospace;white-space:pre-wrap;padding:8px}</style>
</head><body><div id="out"></div>
<script type="module">
const params = new URLSearchParams(location.hash.slice(1));
const key = params.get('key') || '';
// Paint the card's colour, so the frame blends with the conversation in either theme.
const bg = params.get('bg') || '';
if (/^(#[0-9a-f]{3,8}|rgba?\([\d\s.,%]+\))$/i.test(bg)) document.documentElement.style.background = document.body.style.background = bg;
document.documentElement.style.colorScheme = params.get('theme') === 'light' ? 'light' : 'dark';
const out = document.getElementById('out');
// One of the app's bundled libraries, by the global its script sets; a script that fails while
// starting still fires `load`, so its error is what is reported.
let scriptError = '';
window.addEventListener('error', (e) => { scriptError = e.message || ''; });
const library = (file, global) => new Promise((resolve, reject) => {
  const script = document.createElement('script');
  script.src = '/_vendor/' + file;
  script.onload = () => window[global] ? resolve(window[global]) : reject(new Error(scriptError || 'the ' + file + ' library did not start'));
  script.onerror = () => reject(new Error('the ' + file + ' library did not load'));
  document.head.append(script);
});
const report = () => parent.postMessage({ diagramKey: key, height: Math.ceil(document.documentElement.scrollHeight) }, '*');
// A gallery miniature (`snapshot=1`) is asked for its SVG once drawn; it keeps the deck's CSS to
// put inside that SVG.
const snapshot = params.get('snapshot') === '1';
let marpCss = '';
try {
  if (params.get('kind') === 'marp') {
    // A Marp deck: every slide, scaled to the card's width, one under the other.
    const { Marp, browser } = await library('marp.js', 'cortexMarp');
    const { html, css } = new Marp({ html: false, math: false }).render(params.get('code') || '');
    const style = document.createElement('style');
    style.textContent = css + ' .marpit{width:100%} .marpit > svg{display:block;width:100%;height:auto;margin:0 0 10px;border-radius:6px;box-shadow:0 1px 4px rgba(0,0,0,.35)}';
    document.head.append(style);
    marpCss = css;
    out.style.display = 'block';
    out.innerHTML = html;
    // Marp's polyfill: WebKit does not scale a slide's foreignObject with its SVG on its own. Not
    // for a miniature, whose SVG is shown at its own size: the frame's scale would stay in it.
    if (!snapshot) browser(out);
  } else {
    const { mermaid, quoteLabels } = await library('mermaid.js', 'cortexMermaid');
    mermaid.initialize({ startOnLoad: false, theme: params.get('theme') === 'light' ? 'default' : 'dark', securityLevel: 'strict' });
    // A refused flowchart is tried once more with its bracketed labels quoted; if that does not
    // parse either, the message is about what was written.
    let code = params.get('code') || '';
    const parses = (text) => mermaid.parse(text, { suppressErrors: true });
    if (!await parses(code) && await parses(quoteLabels(code))) code = quoteLabels(code);
    const { svg } = await mermaid.render('diagram', code);
    out.innerHTML = svg;
  }
} catch (e) {
  const div = document.createElement('div');
  div.className = 'err';
  div.textContent = 'This diagram could not be drawn: ' + (e && e.message ? e.message : String(e));
  out.replaceChildren(div);
}
report();
new ResizeObserver(report).observe(document.body);
// The page can ask for the drawn SVG, to save it as a file.
window.addEventListener('message', (e) => {
  if (!e.data || e.data.exportKey !== key) return;
  const svg = out.querySelector('svg');
  let text = svg ? new XMLSerializer().serializeToString(svg) : null;
  // `standalone`: a Marp deck's first slide alone, its theme inside, inside the container its
  // selectors expect, so an <img> of it (which runs nothing and loads nothing) draws it.
  if (text && marpCss && e.data.standalone) {
    const box = (svg.getAttribute('viewBox') || '0 0 1280 720').split(/\s+/);
    const w = Number(box[2]) || 1280, h = Number(box[3]) || 720;
    const css = marpCss.split(']]>').join(']]]]><![CDATA[>');
    // The namespaces from the DOM itself (they are names, never fetched).
    const svgNs = svg.namespaceURI, htmlNs = document.documentElement.namespaceURI;
    text = '<svg xmlns="' + svgNs + '" width="' + w + '" height="' + h + '" viewBox="0 0 ' + w + ' ' + h + '"><foreignObject width="' + w + '" height="' + h + '"><div xmlns="' + htmlNs + '" class="marpit"><style><![CDATA[' + css + ']]></style>' + text + '</div></foreignObject></svg>';
  }
  parent.postMessage({ diagramKey: key, svg: text }, '*');
});
</script></body></html>"#;

/// The address, under the app protocol, of the document editor's page.
pub(super) const EDITOR_PAGE: &str = "_editor";

/// The document editor's policy: like the diagram frame's, plus images from the app's own
/// files (a document's images are kept, but one on the Internet is not fetched).
pub(super) const EDITOR_CSP: &str = "default-src 'none'; \
    script-src cortexapp: http://cortexapp.localhost 'unsafe-inline'; \
    style-src 'unsafe-inline'; img-src cortexapp: http://cortexapp.localhost data: blob:; \
    font-src data:; connect-src 'none'; form-action 'none'; base-uri 'none'; frame-src 'none'";

/// Loads the editor's bundle (`webview/pages/app/canvas/editor/frame.ts`) and starts it; the
/// page sends the document by message. A failure to load is told to the page as plain text.
pub(super) const EDITOR_HTML: &str = r#"<!doctype html><html><head><meta charset="utf-8"></head><body>
<script>
const script = document.createElement('script');
script.src = '/_vendor/editor.js';
script.onload = () => window.cortexEditor ? window.cortexEditor.start() : failed();
script.onerror = failed;
function failed() { document.body.textContent = 'The editor could not start.'; }
document.head.append(script);
</script></body></html>"#;

// Only the parent supplies the document, once. The response policy stays in force
// across document.open(); no app bridge, external resources or same-origin access.
const PREVIEW_CSP: &str = "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data: blob:; media-src data: blob:; base-uri 'none'; form-action 'none'";
const PREVIEW_HTML: &str = r#"<!doctype html><meta charset=utf-8><script>
addEventListener('message', event => {
  if (event.source !== parent || typeof event.data !== 'string') return;
  document.open(); document.write(event.data); document.close();
}, {once:true});
</script>"#;

/// Serves one of the frame pages, or `None` when `id` names none of them.
pub(super) fn serve_page(id: &str) -> Option<tauri::http::Response<Vec<u8>>> {
    let (csp, html) = match id {
        "_preview" => (PREVIEW_CSP, PREVIEW_HTML),
        DIAGRAM_PAGE => (DIAGRAM_CSP, DIAGRAM_HTML),
        EDITOR_PAGE => (EDITOR_CSP, EDITOR_HTML),
        // A presentation's slides, one at a time, under the diagram frame's policy.
        SLIDES_PAGE => (DIAGRAM_CSP, SLIDES_HTML),
        _ => return None,
    };
    tauri::http::Response::builder()
        .status(200)
        .header("Content-Type", "text/html; charset=utf-8")
        .header("Content-Security-Policy", csp)
        .body(html.as_bytes().to_vec())
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interactive_preview_has_no_remote_sources_or_bridge() {
        let response = serve_page("_preview").unwrap();
        let policy = response.headers()["Content-Security-Policy"]
            .to_str()
            .unwrap();
        assert!(policy.starts_with("default-src 'none'"));
        assert!(policy.contains("form-action 'none'"));
        assert!(!policy.contains("http") && !policy.contains("cortexapp:"));
        assert!(PREVIEW_HTML.contains("event.source !== parent"));
    }

    #[test]
    fn cdn_addresses_of_built_in_libraries_become_the_bundled_copies() {
        for (cdn, ours) in [
            ("https://cdn.jsdelivr.net/npm/chart.js", "/_vendor/chart.js"),
            (
                "https://cdn.jsdelivr.net/npm/chart.js@4.4.1/dist/chart.umd.min.js",
                "/_vendor/chart.js",
            ),
            ("https://unpkg.com/chart.js@4", "/_vendor/chart.js"),
            (
                "https://cdnjs.cloudflare.com/ajax/libs/Chart.js/4.4.0/chart.umd.min.js",
                "/_vendor/chart.js",
            ),
            ("https://cdn.jsdelivr.net/npm/d3@7", "/_vendor/d3.js"),
            ("https://d3js.org/d3.v7.min.js", "/_vendor/d3.js"),
            (
                "https://cdnjs.cloudflare.com/ajax/libs/d3/7.8.5/d3.min.js",
                "/_vendor/d3.js",
            ),
        ] {
            let page = format!("<script src=\"{cdn}\"></script>");
            assert_eq!(
                offline_libraries(&page),
                format!("<script src=\"{ours}\"></script>"),
                "{cdn}"
            );
        }
        // Another major version, another package, or another host stay as written (and the app's
        // policy refuses them).
        for kept in [
            "https://cdn.jsdelivr.net/npm/chart.js@2.9.4/dist/Chart.min.js",
            "https://d3js.org/d3.v3.min.js",
            "https://cdn.jsdelivr.net/npm/chartjs-plugin-datalabels@2",
            "https://unpkg.com/d3-scale@4",
            "https://cdn.jsdelivr.net/npm/three@0.160/build/three.min.js",
            "https://example.org/chart.js",
        ] {
            let page = format!("<script src='{kept}'></script>");
            assert_eq!(offline_libraries(&page), page);
        }
    }
}

//! The frame a presentation is shown in, one slide at a time (design D6 of
//! `presentation-artifact`): the deck drawn with the bundled Marp, in the same sandbox and under
//! the same closed policy as the diagram frame, so a deck the model wrote cannot run script in the
//! app or reach the network.
//!
//! Served by `canvas::serve` with the other frame pages (`canvas/frames.rs`). The page tells its
//! parent how many slides Marp drew; the parent tells it which one to show. Messages carry the
//! frame's key, as the diagram frame's do.

/// The address, under the app protocol, of the slide frame.
pub(in crate::chat::toolkit) const SLIDES_PAGE: &str = "_slides";

/// Draws the Marp deck in the URL's fragment (`code`), shows slide `at`, and answers
/// `{slidesKey, show: n}` by showing slide n. Every slide is an `<svg>` Marp scales to its box;
/// only the one on show is displayed. The library loader is the diagram frame's: a classic
/// script from the app's root, read through the global it sets.
pub(in crate::chat::toolkit) const SLIDES_HTML: &str = r#"<!doctype html><html><head><meta charset="utf-8">
<style>html,body{margin:0;height:100%;overflow:hidden;background:transparent}#out{position:absolute;inset:0}.err{color:#e5866d;font:12px ui-monospace,monospace;white-space:pre-wrap;padding:8px}</style>
</head><body><div id="out"></div>
<script type="module">
const params = new URLSearchParams(location.hash.slice(1));
const key = params.get('key') || '';
const bg = params.get('bg') || '';
if (/^(#[0-9a-f]{3,8}|rgba?\([\d\s.,%]+\))$/i.test(bg)) document.documentElement.style.background = document.body.style.background = bg;
const out = document.getElementById('out');
let scriptError = '';
window.addEventListener('error', (e) => { scriptError = e.message || ''; });
const library = (file, global) => new Promise((resolve, reject) => {
  const script = document.createElement('script');
  script.src = '/_vendor/' + file;
  script.onload = () => window[global] ? resolve(window[global]) : reject(new Error(scriptError || 'the ' + file + ' library did not start'));
  script.onerror = () => reject(new Error('the ' + file + ' library did not load'));
  document.head.append(script);
});
let slides = [];
let at = 0;
const show = (n) => {
  at = Math.max(0, Math.min(Number(n) || 0, slides.length - 1));
  slides.forEach((s, i) => s.classList.toggle('on', i === at));
};
const report = () => parent.postMessage({ slidesKey: key, count: slides.length, at }, '*');
try {
  const { Marp } = await library('marp.js', 'cortexMarp');
  const { html, css } = new Marp({ html: false, math: false }).render(params.get('code') || '');
  const style = document.createElement('style');
  style.textContent = css + ' #out .marpit{position:absolute;inset:0} #out .marpit > svg{display:none;position:absolute;inset:0;width:100%;height:100%} #out .marpit > svg.on{display:block}';
  document.head.append(style);
  out.innerHTML = html;
  slides = [...out.querySelectorAll('.marpit > svg')];
  show(params.get('at'));
} catch (e) {
  const div = document.createElement('div');
  div.className = 'err';
  div.textContent = 'These slides could not be drawn: ' + (e && e.message ? e.message : String(e));
  out.replaceChildren(div);
}
report();
window.addEventListener('message', (e) => {
  if (!e.data || e.data.slidesKey !== key || typeof e.data.show !== 'number') return;
  show(e.data.show);
  report();
});
</script></body></html>"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_frame_is_closed_and_loads_marp_from_the_app() {
        let response =
            crate::chat::canvas::serve(std::path::Path::new("/nonexistent"), "/_slides/");
        assert_eq!(response.status(), 200);
        let csp = response.headers()["Content-Security-Policy"]
            .to_str()
            .unwrap();
        assert!(csp.contains("connect-src 'none'"));
        assert!(!csp.contains("https:"));
        let body = String::from_utf8(response.body().clone()).unwrap();
        assert_eq!(body, SLIDES_HTML);
        assert!(body.contains("'/_vendor/' + file"));
        assert!(body.contains("html: false"));
        assert!(!body.contains("https://"));
    }
}

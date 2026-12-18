# Design: network-egress-inventory

## Context

`master` at `bf1a8971`. Mini apps run in a sandboxed frame under `canvas::APP_CSP`, which already closes `connect-src`, images, media, forms and frames, but lists three CDNs in `script-src` and `style-src` and Google Fonts in `style-src`/`font-src`; the `canvas` tool tells the model to take libraries from those CDNs. The diagram, slides and editor frames already load their libraries from the app (`/_vendor/<name>`, written by `scripts/build-webview.mjs`, served by `canvas::serve_library`).

The updater (`updater.rs`) runs at start when `DiagnosticsPrefs.update_checks` is on; its default was `true`. The tray's "Check for updates" runs the same check by hand.

## Decisions

### D1. Which libraries to bundle

The model has written apps with charts more than anything else, and the two libraries for that are Chart.js (charts in a few lines) and D3 (anything custom). Both are small once minified: Chart.js 4.6.3 is 214 KiB and D3 7.9.2 is 277 KiB in the bundle. They are added as exact npm dependencies and built by the same esbuild step as Mermaid and Marp, each as a classic script whose name starts `var cortex…=` (so `serve_library`'s guard against Tauri's `index.html` fallback holds), followed by `var Chart=…` or `var d3=…`, the globals their own browser builds set, so code written for a CDN copy runs unchanged.

Left out, with the reason:
- **React and JSX**: JSX needs Babel in the page (about 3 MB); apps are plain HTML and JS.
- **Three.js** (about 700 KiB) and **Tailwind's browser build** (about 400 KiB, and it generates CSS at run time): heavy for occasional use; inline CSS does the same job here.
- **Web fonts**: the system font stack (`system-ui, sans-serif`) looks native on each system and costs nothing.

### D2. The policy and old apps

`APP_CSP` keeps the app scheme, `'unsafe-inline'` and `'unsafe-eval'` (apps are inline code), and no remote host at all. The model's guidance names `/_vendor/chart.js` and `/_vendor/d3.js` and says apps load nothing from the network.

Apps already saved with a CDN address would break. So when an app's HTML is served (not when it is downloaded as a ZIP, where `/_vendor/` would not exist), `frames::offline_libraries` replaces a jsdelivr, unpkg, cdnjs or d3js.org address of `chart.js` or `d3` by the bundled copy, unless the address names another major version (Chart.js 2 or D3 3 code would not run on ours). This is a convenience; the policy is the guard. The regex is compiled per served page (no new static); serving a page is rare.

### D3. Updates: opt-in, asked once

Default and setting, as the owner's rule asks: automatic checks are **off** by default (`DiagnosticsPrefs::default`), and the person can turn them on in two places:
- the welcome's last step ("Almost ready"), beside "I'm a programmer": a switch "Check for updates automatically?", off; Start saves it only when turned on. Skipping the welcome leaves it off.
- Settings → Updates (advanced, as the section already is): the switch, renamed "Check for updates automatically", and a "Check now" row that calls the new command `chat_check_for_updates` (the same `check_and_prompt` as the tray).

`updater::startup` runs the check only when `automatic_check(turned_on, privado)` is true: Privado promises that nothing leaves, so it stops automatic checks too. A check the person asks for runs in Privado: it is an explicit action.

Existing `diagnostics.json` files keep their value; there are no migrations before the first public release. The update channel and the GitHub releases are untouched (out of scope, owner's decision).

### D4. The inventory and its check

`docs/network.md` is the inventory, for people. `scripts/check-network.py` keeps it honest, in the style of `check-layers.py`:

- **Hosts.** It scans what ships (Rust in `src-tauri/src` and the crates, JSON beside it, the window's TS/HTML/CSS/JSON, the extension, `tauri.conf.json`, the machine assets) for `http`, `https`, `ws` and `wss` URLs, leaving out comments, `#[cfg(test)]` modules, test files and generated files. Each host must match a backticked host in the first column of a table of `docs/network.md`, or a line of `docs/network-hosts.txt` (for rows that name a service generically, as model providers are), and each line there must point at an existing row. Hosts reserved for examples and loopback never count. A placeholder host (`https://{host}`) is skipped: that is an address the person types.
- **Clients.** A file that opens connections itself (a `reqwest` client, a WebSocket, a socket, a name lookup, the updater) must be listed in `scripts/check-network-clients.txt`, and a listed file must still do so. Files that use the shared client of `support::http` are not listed: their URLs are checked instead.

Alternatives weighed: a Rust test (would miss the window's TypeScript and the JSON catalogs); a proper lexer per language (heavier; the comment rule "a `//` not preceded by `:`, or a line that starts a block comment" has no false failure on today's code, and a false pass only lets a URL hide in a comment, which never runs).

What the check cannot see: destinations a dependency builds (each model provider's API host inside `rig`), and addresses the person types. The inventory lists them in words.

## Layers

`canvas/frames.rs` stays in `toolkit`; `settings_commands.rs` is in `commands` and calls `crate::updater`, outside the chat engine. No new layer edge.

## Approval and sandbox

Nothing here runs commands or lets a model act. The mini app sandbox gets stricter. The update check that runs is either turned on by the person or asked for by them.

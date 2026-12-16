# Design: app-sandbox-offline

## Context

See proposal.md for why. Current behaviour, `master` at `836e100`:

- **Where Mermaid and Marp come from.** Not from the main page: `webview/pages/app/canvas/diagrams.ts:44` puts each diagram in an `iframe` with `sandbox="allow-scripts"` pointing at `cortexapp://localhost/_diagram#code=…`. That page is `DIAGRAM_HTML` (`src-tauri/src/chat/toolkit/canvas.rs:59-97`), whose inline module script imports `https://cdn.jsdelivr.net/npm/@marp-team/marp-core@4.0.0/+esm` (line 76) or `https://cdn.jsdelivr.net/npm/mermaid@11.4.1/dist/mermaid.esm.min.mjs` (line 84) every time a diagram is drawn. Neither library is in `package.json` (whose runtime dependencies are `dompurify`, `katex`, `marked`).
- **Which policy applies.** `serve` (`canvas.rs:254`) answers `/_diagram` with `APP_CSP` (line 278-285), the same policy as mini apps. `APP_CSP` (`canvas.rs:50-54`): `default-src 'none'`; `script-src` the app scheme, `'unsafe-inline' 'unsafe-eval'` and three CDNs (`cdn.jsdelivr.net`, `unpkg.com`, `cdnjs.cloudflare.com`); `style-src` the same plus `fonts.googleapis.com`; `font-src` the scheme, `fonts.gstatic.com`, `data:`; `img-src` and `media-src` the scheme, `data:`, `blob:`, **`https:`**; **`connect-src https:`**; `form-action 'none'`; `base-uri 'none'`.
- **Frames.** Mini apps run in `iframe sandbox="allow-scripts allow-forms allow-modals allow-popups"` both in the chat (`webview/pages/app/canvas/canvas.ts:45-52`, `appFrame`) and in their own window (`canvas.rs:232-246`, `window_html`, under `WINDOW_CSP`). No `allow-same-origin`, so the origin is opaque and the app has no IPC.
- **Shared pages.** `integrations/share.rs:27` serves shared apps with its own `APP_CSP`: inline scripts and styles only, `connect-src 'none'`, `img-src data: blob:`. So a shared app is already offline; the in-app one is not.
- **What the model is told.** The `canvas` tool's `kind` description (`turn/builtins/schemas.rs:118`) tells the model an app may use "libraries only from cdn.jsdelivr.net, unpkg.com or cdnjs.cloudflare.com". So generated apps legitimately load **scripts** from the network; nothing tells the model apps may `fetch`.
- **Serving.** `serve_app_uri` (`src-tauri/src/app.rs:96-123`) routes `cortexapp:` paths: `/emoji/…`, `/sandbox/…`, else `canvas::serve`. The main window's own CSP (`tauri.conf.json`, `app.security.csp`) allows frames only from `cortexapp:`.

## Goals / Non-Goals

**Goals:**
- Diagrams and slides draw with the network off, on Linux, macOS and Windows.
- No mini app can send data to a server by `fetch`, XHR, WebSocket, `EventSource`, `sendBeacon`, an image or media URL, a form or a popup.
- Apps that use a CDN library keep working while online.

**Non-Goals:**
- Making apps that use CDN libraries work offline.
- Any app capability or permission UI.

## Decisions

### D1. Bundle the two libraries as app assets, served on `cortexapp:`

Add `mermaid` and `@marp-team/marp-core` to `dependencies`, pinned to exact versions (implemented with `11.17.2` and `4.4.0`, the latest of the majors used today: they carry the security fixes since 11.4.1 and 4.0.0). `scripts/build-webview.mjs` gains a vendor step: esbuild bundles each into one self-contained **classic script** (`format: 'iife'`, a global `cortexMermaid` / `cortexMarp`, `splitting: false`, minified, licence comments kept at the end) written to `src-tauri/dist/vendor/mermaid.js` and `dist/vendor/marp.js`. Tauri embeds `dist/` in the binary like the rest of the frontend.

`serve_app_uri` serves `cortexapp://localhost/_vendor/<name>.js` for exactly those two names from the embedded assets (`app.asset_resolver().get("vendor/<name>.js")`), with `Content-Type: text/javascript` and `Cache-Control: no-store` (the same address serves a newer library after an update). Any other name is 404, and so is a lookup that does not start with `var cortex` (Tauri's resolver answers a missing file with `index.html`). The serving function and the list of names live in `toolkit/canvas.rs` (layer 1); `app.rs` only passes the asset lookup.

`DIAGRAM_HTML` adds `<script src="/_vendor/mermaid.js">` (or `marp.js`) when it draws, and reads the global. The path is from the root because the frame's own address is `/_diagram/`; it resolves on Windows' `http://cortexapp.localhost` too. The libraries are still loaded only when a frame draws something, which satisfies T3 ("a heavy renderer is loaded only when the artifact is opened").

*Changed during implementation:* ES modules (`import('./_lib/x.mjs')`, with `Access-Control-Allow-Origin: *`) do not work: a module is fetched in CORS mode and WebKitGTK refuses it from the frame's opaque origin to the app's scheme ("Cross-origin script load denied by Cross-Origin Resource Sharing policy"). Classic scripts need no CORS. A long `immutable` cache was dropped too: a stale entry outlives an update.

*Rejected:* importing Mermaid and Marp into the main page bundle and drawing there. It would load several MB into `app.js` at startup for every user, and run third-party rendering code with access to the app's IPC. The sandboxed frame keeps both costs away.

*Rejected:* `include_bytes!` of the bundles in Rust. It ties a Rust rebuild to an npm step and duplicates what the asset resolver already embeds.

### D2. A closed policy for the diagram frame

New `DIAGRAM_CSP` in `canvas.rs`: `default-src 'none'; script-src cortexapp: http://cortexapp.localhost 'unsafe-inline'; style-src 'unsafe-inline'; img-src data: blob:; font-src data:; connect-src 'none'; form-action 'none'; base-uri 'none'`. `serve` uses it for `/_diagram` instead of `APP_CSP`. `'unsafe-inline'` remains for the page's own inline script and for the styles Mermaid and Marp inject. Checked when bundling: the pinned Mermaid and Marp draw without `'unsafe-eval'`, so it is not added. Marp's themes `@import` web fonts in their CSS; the policy blocks those and the slides use local fonts.

### D3. Mini-app policy: no outbound network; scripts from the three CDNs stay

`APP_CSP` becomes:

```
default-src 'none';
script-src cortexapp: http://cortexapp.localhost 'unsafe-inline' 'unsafe-eval' https://cdn.jsdelivr.net https://unpkg.com https://cdnjs.cloudflare.com;
style-src  cortexapp: http://cortexapp.localhost 'unsafe-inline' https://cdn.jsdelivr.net https://unpkg.com https://cdnjs.cloudflare.com https://fonts.googleapis.com;
font-src   cortexapp: http://cortexapp.localhost https://fonts.gstatic.com data:;
img-src    cortexapp: http://cortexapp.localhost data: blob:;
media-src  cortexapp: http://cortexapp.localhost data: blob:;
connect-src 'none'; form-action 'none'; base-uri 'none'; frame-src 'none'; worker-src blob:
```

`connect-src 'none'` closes `fetch`, XHR, WebSocket, `EventSource` and `sendBeacon`. Removing `https:` from `img-src` and `media-src` closes the classic "load an image whose URL carries the data" channel. `frame-src 'none'` stops an app from framing an outside page. `allow-popups` is removed from both `appFrame` (`canvas.ts:50`) and `window_html` (`canvas.rs:245`), so `window.open` and `target="_blank"` links to outside addresses do nothing.

The three script CDNs and the Google Fonts style and font hosts stay, because the model is told to use them and most generated apps depend on them. They are fixed, well-known hosts that serve published packages; a request to them is not a channel an attacker can read. The `canvas` tool description adds one sentence: "Apps run offline: they cannot fetch data from the network; put the data in the app."

**To decide (owner), with the safe default chosen for R1:** whether apps may get Internet access. Default: none, no switch, no prompt. When the bridge arrives (R5/R6, B12), `network` becomes a per-domain capability asked for in the app's manifest and approved by the user, as report 09 §11.2 proposes. Removing the CDN script allowance waits for the bundled library set (`cortexapp://lib/…`, report 09 §11.1), which is out of scope here.

*Rejected:* a per-app "Allow Internet" toggle now. It needs storage of grants per app and version, UI in five languages and a review of what an app with network and model access could do together (B13); that is the bridge's job, and shipping a half version first would set a precedent the bridge would have to undo.

### D4. Shared pages

`share.rs` `APP_CSP` already has `connect-src 'none'` and `img-src data: blob:`; it gains `frame-src 'none'` and `form-action 'none'` (already) so the shared and in-app policies close the same channels. No other change there.

### Platforms

`cortexapp:` is served by the same handler on all three; on Windows the scheme appears as `http://cortexapp.localhost`, already listed in every policy. The asset resolver reads embedded files on all three. Mermaid and Marp are plain JavaScript, no native code.

### Safety

This change only narrows what sandboxed frames can do and removes two network fetches. The frames keep their opaque origin and no IPC. No model action, command or file access is added. Serving `_vendor` reads only two fixed embedded assets; names are matched against a constant list, so no path from the request reaches the file system.

## How it is tested

Rust (`canvas.rs` tests, extending `apps_are_served_with_their_own_policy` at line 499):
- `the_app_policy_has_no_outbound_network` (asserts `connect-src 'none'`, no `https:` in `img-src`/`media-src`, `frame-src 'none'`);
- `the_diagram_page_has_its_own_closed_policy`;
- `the_diagram_page_loads_libraries_from_the_app` (no `https://` in `DIAGRAM_HTML`);
- `an_app_window_frames_the_app_without_popups` (extends `an_app_window_frames_the_app_in_the_sandbox`, line 570);
- `only_known_libraries_are_served` (a helper in `canvas.rs`: `mermaid.js` 200, `../x`, `other.js` and an `index.html` fallback 404).
- `share.rs`: `shared_apps_cannot_frame_or_post`.

Build: a check in `scripts/build-webview.mjs` fails if either vendor bundle is missing or contains `https://cdn.` imports.

In the running app (Linux, macOS, Windows), with the network off: an answer with a Mermaid block and one with a Marp deck draw; export SVG and PNG still work. With the network on: ask for an app that calls `fetch('https://example.com')` and one that sets an `<img src="https://example.com/x.png">`; the developer tools show both blocked by the policy; an app that loads Chart.js from `cdn.jsdelivr.net` still works; a link with `target="_blank"` in an app does nothing. Light and dark themes.

## Risks / Trade-offs

- [Existing apps that fetch remote data stop working] → expected; the tool description now tells the model to embed data; the bridge's `network` capability is the way back (R5/R6).
- [Apps with external links lose them] → acceptable for R1; the bridge will offer "open in browser after confirmation" (report 09 §11.1).
- [Bundle size grows by several MB] → loaded only into diagram frames, never into the main page; R8 may move renderers to optional packages; the size is reported in the PR and in `docs/performance.md`.
- [Mermaid's bundle uses dynamic imports for diagram types] → `splitting: false` makes esbuild inline them; the build check above catches a bundle that still imports from a URL.
- [License] → Mermaid and Marp are MIT; add them to the third-party notices the build already keeps, if any.

## Migration Plan

None: no stored data changes.

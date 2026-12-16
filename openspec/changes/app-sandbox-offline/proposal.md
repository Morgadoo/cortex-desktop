# Proposal: app-sandbox-offline

## Why

Roadmap phase **R1 (Base)**, package R1.7. Report 09 §2.4 points 5–6, §9.4, §11.1 and §14 (listed there under R0, moved to R1 by the plan): Mermaid diagrams and Marp slides are drawn with libraries fetched from `cdn.jsdelivr.net` at the moment they are shown, so they fail without Internet, which contradicts local-first; and mini apps run under a policy with `connect-src https:` and `img-src https:`, so an app the model wrote (possibly steered by injected text) can send whatever it holds to any server, with no permission asked.

## What Changes

- **Mermaid and Marp ship with the app.** Both libraries, at pinned versions, are bundled into the app's own files and served to the diagram frame from the app's `cortexapp:` scheme. They are still loaded only when a diagram or deck is shown.
- **The diagram frame gets its own, closed policy**: it may load scripts only from the app and has no network.
- **Mini apps lose outbound network by default**: `connect-src 'none'`; `img-src` and `media-src` limited to the app's own files, `data:` and `blob:`; `form-action 'none'` kept; the frame loses `allow-popups`, so an app cannot open a window to an outside address. The same policy applies in the app's own window.
- Shared app pages (`integrations/share.rs`) already use `connect-src 'none'`; they are brought in line on images too.
- **To decide (owner):** whether apps may ask for Internet access. Proposed safe default for R1: no app gets network and there is no permission switch; the controlled `network` capability arrives with the app bridge (report 09 §11.2, R5/R6). Script and style libraries from the three CDNs the model is told to use stay allowed until the app serves its own library set (report 09 §11.1, R2/R8); see design.md D3.

## Capabilities

### New Capabilities

- `artifacts/app-sandbox`: what a mini app and a diagram frame may load and reach, and that diagrams and slides draw without Internet.

### Modified Capabilities

None.

## Impact

- `src-tauri/src/chat/toolkit/canvas.rs` (`APP_CSP`, a new `DIAGRAM_CSP`, `DIAGRAM_HTML`, `window_html`, `serve`), `src-tauri/src/app.rs` (`serve_app_uri` serves the bundled libraries), `src-tauri/src/chat/integrations/share.rs` (`APP_CSP` images).
- `webview/pages/app/canvas/canvas.ts` (`appFrame` sandbox), `canvas/diagrams.ts` (comment only).
- `package.json` (two dependencies), `scripts/build-webview.mjs` (vendor bundle step).
- `turn/builtins/schemas.rs` (canvas tool description: apps cannot fetch from the network).
- App size grows by the two libraries (several MB); measured and written in the PR.
- No new user-facing string.

## Out of scope

- The app bridge (`storage`, `model`, `connections`, `network` capabilities over `postMessage`), app permissions UI and audit log: R5/R6 (decision B12).
- A bundled library set for apps under `cortexapp://lib/` and removing the CDN script allowance.
- Loading heavy renderers as optional packages (R8).
- Slides as an artifact type with presentation mode (R2).

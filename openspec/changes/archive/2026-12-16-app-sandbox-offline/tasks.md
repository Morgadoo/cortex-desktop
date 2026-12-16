# Tasks: app-sandbox-offline

## 1. Bundle the libraries

- [x] 1.1 Add `mermaid` and `@marp-team/marp-core` to `dependencies` at exact versions; run `npm audit` and note the result in the PR; verify `npm ci` succeeds
- [x] 1.2 Add the vendor step to `scripts/build-webview.mjs` (one classic script each in `dist/vendor/`, no splitting, minified; see design D1) and a check that fails if a bundle is missing or imports from `https://`; verify `npm run build:webview` produces both files and record their sizes

## 2. Serve them and draw offline

- [x] 2.1 Serve `cortexapp://localhost/_vendor/{mermaid,marp}.js` from the embedded assets in `serve_app_uri` (not cached), everything else under `_vendor` 404; verify `only_known_libraries_are_served`
- [x] 2.2 Point `DIAGRAM_HTML` at `/_vendor/…`, add `DIAGRAM_CSP` and use it for `/_diagram`; verify `the_diagram_page_has_its_own_closed_policy` and `the_diagram_page_loads_libraries_from_the_app`
- [ ] 2.3 With the network off, on Linux (and macOS and Windows if available): a Mermaid diagram and a Marp deck draw; SVG and PNG export work; light and dark themes (Linux, light theme: both draw under a frame policy that allows no network at all, so the libraries came from the app; network not physically off; export, dark theme, macOS and Windows not checked)

## 3. Close app networking

- [x] 3.1 Change `APP_CSP` as in design.md D3 and remove `allow-popups` from `appFrame` (`canvas/canvas.ts`) and `window_html` (`canvas.rs`); verify `the_app_policy_has_no_outbound_network` and `an_app_window_frames_the_app_without_popups`
- [x] 3.2 Add `frame-src 'none'` to the shared-page policy in `integrations/share.rs`; verify `shared_apps_cannot_frame_or_post`
- [x] 3.3 Update the `canvas` tool description in `turn/builtins/schemas.rs` ("Apps run offline: they cannot fetch data from the network; put the data in the app."); verify the schema test, if any, and by reading the tool list in the context view
- [x] 3.4 In the running app with the network on: an app's `fetch` and remote `<img>` are blocked (developer tools show the policy violation), an app loading Chart.js from `cdn.jsdelivr.net` works, a `target="_blank"` link does nothing; in the chat and in the app's own window

## 4. Strings and docs

- [x] 4.1 Confirm no user-facing string was added in the interface (`npm run check:i18n` shows no catalog change); the diagram error text inside the frame is unchanged
- [x] 4.2 Record the bundle sizes and the app size difference (in `docs/architecture.md`, as `docs/performance.md` does not exist on `master` yet); note the two libraries in `docs/architecture.md` (`cortexapp:` routes)
- [ ] 4.3 Run `/security-review` on the branch and put the result in the PR

## 5. Checks

- [x] 5.1 Run the checks in CONTRIBUTING.md "Before you push" (`npm run typecheck && npm run lint && npm run build:webview && npm run check:i18n && npm test`; in `src-tauri` `cargo fmt --all --check`, `cargo clippy --workspace --features cortex/test-utils --all-targets -- -D warnings`, `cargo test --workspace --features cortex/test-utils`; `python3 scripts/check-layers.py`, `check-statics.py`, `measure-plan.py --check`, `generate-commands.py --check`); all pass

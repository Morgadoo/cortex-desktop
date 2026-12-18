## Why

Roadmap phase **R1** (privacy and the sandbox: R1.7 "apps sem rede"), reopened by the independent audit of 18/12 (`audit-fable`, items C4, M8 and F3, and risk 2). The canon promises that data stays on the computer and nothing leaves without the person having configured it (`goal.md`, `openspec/config.yaml`). The audit found the code breaking that promise in two places, and no way to catch the next break:

- **C4.** Mini apps may load scripts from jsdelivr, unpkg and cdnjs, and fonts from Google (`canvas::APP_CSP`), and the model is told to use those hosts. That is a network call nobody configured, and an app breaks offline.
- **M8.** The app asks GitHub for an update at every start, on by default, before the person has chosen anything.
- **F3.** There is no list of the app's network destinations. The Qdrant leak, the CDNs and the updater were all found by hand.
- **Privado leaks.** Building the inventory showed that Privado, whose promise is that nothing leaves this computer, stopped only the cloud models: web search went to Bing or DuckDuckGo, each source's icon and preview were fetched from its site, and speech, connectors and the rest still went out.

## What Changes

- **Mini apps load nothing from the network.** Chart.js 4 and D3 7 are bundled into the app (pinned by `package.json`, licences in `THIRD-PARTY-NOTICES.md`) and served at `/_vendor/chart.js` and `/_vendor/d3.js`. The app policy drops every remote host from `script-src`, `style-src` and `font-src`. The model is told to use the built-in libraries and a system font stack. A CDN address of one of those libraries in an app's page (older apps, or a model that forgot) is rewritten to the bundled copy when the page is served.
- **No update check before the person chooses.** Automatic checks are off by default. The welcome's last step asks once, "Check for updates automatically?" (off). Settings → Updates shows the switch and a "Check now" button. Privado also stops automatic checks. A check the person asks for (menu or Settings) always runs.
- **An inventory of network destinations**, `docs/network.md`: each destination, why it is contacted, who sets it up, and whether Privado stops it.
- **A check that keeps it true**, `scripts/check-network.py`, run in CI and in "Before you push". It fails when shipped code names a URL whose host is not in the inventory, or when a file starts opening connections without being listed.
- **Privado blocks every destination outside this computer**, through one egress gate (`chat/models/egress.rs`) that every file that connects asks first, with what the connection is for. Loopback stays reachable (a SearXNG, Whisper or MCP server here). Two visible exceptions: downloading a built-in model (nothing of the person's is sent; Privado needs a model), and web search through the chosen engine when the person turns on the new advanced setting "In Private, allow internet search" (off; the composer's mark then reads "Private + web search"). A blocked action says why in one sentence, "Blocked by Private: …", with a link to the setting; a source keeps its letter as icon. The check also fails when a listed file never asks the gate, unless its line says why (it reaches only this computer).
- Strings in five languages (pt with "tu").

## Capabilities

### New Capabilities

- `privacy/network-egress`: the inventory, its check, and the egress gate that makes Privado keep everything on this computer.
- `settings/updates`: automatic update checks are opt-in, stopped by Privado, with a check on request.

### Modified Capabilities

- `artifacts/app-sandbox`: "Published libraries still load" is replaced by "Mini apps load only libraries built into the app".
- `onboarding/welcome`: the last step also asks about automatic update checks.

## Out of scope

- The GitHub releases and the `updater` channel (a public pre-release `v0.6.0-beta.3` exists and the app follows it). Withdrawing them or fixing the line from which migrations start is the owner's decision (audit F2); this change only makes the app's behaviour honest.
- The Qdrant leak (`grounding/embeddings/qdrant.rs`): fixed by `vector-store-privacy` (its `reach.rs` holds a Qdrant elsewhere back in Privado); the inventory states it.
- Programs the app starts (`git`, `podman`, a local MCP server) reach the network on their own, outside the gate; the inventory says so.
- Shared app pages (share links) keep their own closed policy; a shared app that uses a built-in library does not draw its chart there, as with a CDN library before.
- No settings migration: a `diagnostics.json` that already says `updateChecks: true` keeps it.

## Impact

- `src-tauri/src/chat/toolkit/canvas.rs`, `canvas/frames.rs`, `canvas/snapshot.rs`, `chat/turn/builtins/schemas.rs`, `scripts/build-webview.mjs`, `package.json`.
- `src-tauri/src/updater.rs`, `reporting.rs`, `settings/schema.rs`, `chat/commands/settings_commands.rs` (one command, `chat_check_for_updates`), `webview/pages/app/settings/general.ts`, `webview/pages/app/pages/welcome.ts`.
- The egress gate: `src-tauri/src/chat/models/egress.rs`, `profiles.rs` (`private_web_search`), and every file in `scripts/check-network-clients.txt`; `webview/pages/app/core/privado.ts`, `core/call.ts`, `ui/favicon.ts`, `ui/overlay.ts`, `chat/composer/private-badge.ts`, `settings/providers.ts`, `shell/main.ts`.
- `docs/network.md`, `docs/network-hosts.txt`, `scripts/check-network.py`, `scripts/check-network-clients.txt`, `.github/workflows/ci.yml`, `CONTRIBUTING.md`, `THIRD-PARTY-NOTICES.md`.
- Linux, macOS and Windows alike: the app protocol serves the libraries on all three (`cortexapp://` and `http://cortexapp.localhost`), and the update setting is the same file everywhere. The Flatpak keeps skipping the app's own updater.

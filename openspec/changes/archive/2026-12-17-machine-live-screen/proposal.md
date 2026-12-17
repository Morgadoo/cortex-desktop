## Why

Roadmap phase **R6 (Agentes)**, package R6.5, from report 07 §6.5 ("Painel lateral 'Ecrã do agente' … noVNC … `ws://127.0.0.1:<porta efémera>/machine/<id>?token=…` … modo só ver") and §8 (risk "VNC exposto": "Socket Unix ou `127.0.0.1` sem publicar portas. Senha e token aleatórios por sessão. CSP restrito."). Goal point 5 says each agent works in a container "com ecrã, que o utilizador vê ao vivo e pode assumir". Since R6.4 an agent drives its machine, but the person sees it only through the screenshots in the chat.

## What Changes

- **"Ecrã do agente" panel** on the agent's page, in the Machine section, while the machine runs: the machine's screen live, view only, through noVNC, loaded only when the panel opens. "Show screen" opens it; closing it, leaving the page or the machine stopping ends the stream.
- **A local bridge** (`toolkit/machines/stream.rs`): for each panel session, a WebSocket listener on `127.0.0.1` with a random port and a random single-use token; it checks the path, the token and the window's Origin, accepts one connection, then stops listening. Behind it, `podman exec -i` runs a byte relay to the machine's VNC inside the container, so no port is published and the machine keeps `--network none`.
- **View only, enforced by the bridge** (`cortex-machines/src/rfb.rs`): the client's RFB messages are read, and keys, pointer, clipboard and screen-resize messages are dropped before they reach the machine; anything it cannot parse ends the stream.
- **CSP**: `connect-src` gains `ws://127.0.0.1:*` and nothing else.
- **noVNC 1.7.0** (MPL-2.0) as a pinned npm dependency, bundled into `dist/vendor/novnc.js` by the webview build, listed in THIRD-PARTY-NOTICES.md.
- **Setting** (advanced, per device): "Open the screen when the machine runs", off by default.

## Capabilities

### New Capabilities

- `agents/machine-live-screen`: the agent's live screen panel, the local bridge and its security rules.

### Modified Capabilities

None.

## Impact

- New `src-tauri/crates/cortex-machines/src/rfb.rs` (pure, layer 0 crate) and `src-tauri/src/chat/toolkit/machines/stream.rs` (layer 1); `machines/image.rs`'s `Runner` gains `pipe` (a child with stdin and stdout); two commands in `agents_commands.rs`; machine stop and destroy end the agent's stream.
- New `webview/pages/app/pages/agent-screen.ts` (+ model and test), hooked into `agent-machine.ts`; `scripts/build-webview.mjs` builds the noVNC bundle; `tauri.conf.json` CSP; `THIRD-PARTY-NOTICES.md`; new strings in five languages; CSS on tokens.
- No new static. No network call: the bridge listens on loopback only and talks to the machine through Podman.

## Out of scope

- "Assumir controlo", "Devolver", "Pausar", Esc twice, the review pause and click marks (R6.6). The panel in the chat in Agentes mode (it comes with R6.6's controls).
- Frames from the bridge for the model's screenshots and the "stable screen" wait (report 07 §6.5, later; screenshots stay `podman exec import`).
- Replay recording (F2). The image's VNC setup is unchanged (see design D1).
- Windows and macOS: machines need Podman on Linux (R6.1), so there is no screen to show there; the panel code is platform-neutral.

## Context

R6.2's image runs TigerVNC's `Xvnc :1` listening on `127.0.0.1:5900` **inside** the container, with no VNC password (`-SecurityTypes None`). R6.3 starts each agent's machine rootless, `--cap-drop=all`, `no-new-privileges`, `--network none` by default, labelled `cortex.machine.agent=<id>`, and finds it by that label. R6.4 drives it with `podman exec <id> …` through `machines::image::Runner`. Report 07 §6.5 asks for a view-only noVNC panel connected to `ws://127.0.0.1:<ephemeral port>/machine/<id>?token=…` served by the Rust backend, and §8 lists "VNC exposto" with "Socket Unix ou `127.0.0.1` sem publicar portas. Senha e token aleatórios por sessão. CSP restrito."

## Goals / Non-Goals

**Goals:** the person sees the agent's machine live on the agent's page; nothing but the app's own window can connect; nothing the person does in the panel reaches the machine; nothing listens beyond `127.0.0.1`; the stream ends with the panel or the machine.

**Non-Goals:** taking control and the review pause (R6.6); frames for the model's screenshots (later); the panel in the chat; replay.

## Decisions

### D1. Reaching the machine's VNC: a `podman exec` byte relay (`toolkit/machines/stream.rs`, layer 1)
The bridge runs `podman exec -i <container id> bash -c 'exec 3<>/dev/tcp/127.0.0.1/5900 …'`: bash opens the VNC port on the container's own loopback and two `cat`s copy bytes between it and the exec's stdin/stdout, which the bridge holds. Report 07 §5.1 offers three ways; this is the safest of them:
- **Publishing a port** (`-p 127.0.0.1:N:5900`) needs the machine to have a network (it has none by default, C8) and opens the VNC to every local process: rejected.
- **A Unix socket in a host folder mounted into the machine** (`-rfbunixpath`) puts a socket on the host that any process of the person can connect to without our token, mounts a host folder into the sandbox (R6.3 mounts none), changes the image and the container's arguments, and does not cross the VM of Podman on macOS and Windows or the Flatpak sandbox reliably: rejected.
- **The exec relay** leaves nothing listening on the host but the token-guarded WebSocket (D2), needs no image change, no mount and no network, and reaches the container exactly as R6.4's actions do (same `Runner`, same labelled id). Anyone able to run `podman exec` on the machine could already drive it, so it adds no new reach.

No VNC password: the VNC port is on the loopback of the container's own network namespace, which only processes inside the machine share, and those already draw on its X display. A password would guard nothing the sandbox does not. The image is therefore unchanged; its script's comment ("the live view (R6.5) replaces this with a socket and a per-session password") is corrected the next time the recipe changes (any byte changes the image's tag and forces a rebuild, and the build removes the current tag, which parallel work uses). Noted in track.md.

`Runner` gains `pipe(args) -> Piped` (the child's stdin and stdout, killed on drop); the fake gives in-memory pipes and records the command line.

### D2. The bridge: one listener per panel session
`stream::open(manager, runner, agent)`:
1. Finds the agent's **running** machine in the labelled list (else "The machine is not running.").
2. Ends any earlier session of that agent (one live stream per agent; reopening rotates the token).
3. Binds `TcpListener` to `127.0.0.1:0` (a random free port; never `0.0.0.0`, never a fixed port).
4. Makes a token of 32 random bytes (hex) and a session id of 16, and returns `{ url: "ws://127.0.0.1:<port>/machine/<agent>?token=<token>", session }`.
5. A task accepts connections until **one** passes the WebSocket handshake check, then **drops the listener** (the port closes, the token cannot be used again), or until 30 s pass, or the session is ended. The check (`cortex_machines::rfb::check_request`, pure) refuses with 403 when the path is not `/machine/<agent>`, the token is missing or different (compared in constant time), or the `Origin` header is missing or not the app's own (`tauri://localhost`, `http://tauri.localhost`, `https://tauri.localhost`, the three a Tauri 2 window uses on Linux, macOS and Windows). Peers that are not loopback are dropped (defence in depth: the socket is bound to loopback). A handshake has 5 s.
6. The relay (D1) starts only after the check passes, and the stream runs until the WebSocket closes, the relay ends (the machine stopped: its exec ends), or the session is ended.

Sessions live in `Machines.streams` (the machines' existing `state.part`; no new static): a map from session id to `{ agent, end }`, where `end` is a `watch` sender whose drop ends the task. `stream::close(session)` (the panel closes) and `Streams::end_agent(agent)` (called by `Manager::stop` and `Manager::destroy` before Podman is asked) remove entries; a task removes its own entry when it ends.

Commands: `chat_agent_machine_screen(id) -> MachineScreenSession` and `chat_agent_machine_screen_close(session)`, thin, in `agents_commands.rs`.

### D3. View only, enforced in the bridge (`cortex-machines/src/rfb.rs`)
noVNC's `viewOnly` is the window's promise; the bridge does not trust it. `rfb::ViewOnly` reads the client→machine byte stream as RFB (version, security choice, ClientInit, then messages) and forwards only what a viewer needs:
- forwarded: SetPixelFormat (0), SetEncodings (2), FramebufferUpdateRequest (3), EnableContinuousUpdates (150), ClientFence (248); ClientInit's shared flag is forced on, so the panel never disconnects another viewer;
- SetEncodings is rewritten without the pseudo-encodings that turn on input extensions (QEMU extended keys −258, XVP −309, extended mouse buttons −316, extended clipboard 0xC0A1E5CE), so the server never expects those messages and pointer events keep a fixed length;
- dropped (parsed and discarded): KeyEvent (4), PointerEvent (5), ClientCutText (6, either form, at most 1 MiB), XVP (250: shutdown and reboot), SetDesktopSize (251), QEMU extended key (255/0);
- anything else, a security type other than None, or a malformed message **ends the stream** (an unknown message has no known length, so it cannot be skipped safely).
The machine→window direction is passed through; the window shows it and nothing more (noVNC ignores the clipboard in view-only mode).

### D4. The panel (`webview/pages/app/pages/agent-screen.ts`)
In the Machine section of the agent's page (`agent-machine.ts`), while the machine runs: a "Show screen" button opens the "Agent's screen" panel ("Ecrã do agente"): a 16:10 frame scaled to its width, a "View only" note, and "Hide screen". Opening it calls `chat_agent_machine_screen`, then loads noVNC with a dynamic `import('/vendor/novnc.js')` (fetched the first time a panel opens, never at start-up), creates `RFB(frame, url, { shared: true })` with `viewOnly = true`, `scaleViewport = true`, `focusOnClick = false`. It closes (and calls `chat_agent_machine_screen_close`) on "Hide screen", when the machine is stopped or destroyed from the section, when the element leaves the page or is hidden (a 2 s check, since pages are kept and hidden), and shows "The stream ended." when the bridge closes it. The plan named `agentpanel.ts`; the machine already lives in `agent-machine.ts` (R6.3), so the panel is a sibling file hooked there, and `agentpanel.ts` is untouched.

Owner rule (a doubt becomes a default plus a setting): whether the screen opens by itself. Default: it opens only on "Show screen" (a live stream costs CPU and the page shows other things first). Setting, under "Mostrar opções avançadas" in the same section, per device (`core/prefs.ts`): "Open the screen when the machine runs".

### D5. noVNC, CSP and licence
- `@novnc/novnc` **1.7.0** pinned in `package.json` (the report named 1.6; 1.7.0 is the current release). Its `core/util/browser.js` uses a top-level `await`, which the vendor bundles' IIFE format cannot hold, so `scripts/build-webview.mjs` builds it as one ES module, `dist/vendor/novnc.js` (format `esm`, target `es2022`, minified, licence comments kept, checked for network imports like the other vendor bundles). Loaded by the main window from its own origin, so `script-src 'self'` covers it.
- CSP `connect-src` gains exactly `ws://127.0.0.1:*` (the port is random, so the port is a wildcard; the host is not).
- Licence: noVNC's core is MPL-2.0 (pako inside it is MIT). MPL-2.0 is file-level copyleft and §3.3 lets it be combined with GPL-3.0 code; the files are used unmodified from npm, and `THIRD-PARTY-NOTICES.md` names noVNC, its licence and where its source is.

## Approval and sandboxing

Nothing here lets a model act. The panel is the person's own view; the bridge starts only on the person's click, only for a running machine of that agent, and sends nothing to the machine but screen requests (D3). The relay is a fixed argv run through the same `podman exec` as R6.4, on the labelled container id; the machine keeps its sandbox (no network, no capabilities, no host folders).

## Security review

Done on the branch's diff with the `/security-review` criteria (injection, authentication and authorization, exposure, input validation, resource exhaustion, secrets in logs). Fixed:

- **Refusals were unbounded.** Any local process could keep handshaking with wrong tokens for the 30 s and fill the log. Now 16 refused handshakes end the session (`REFUSALS`, tested). Guessing was already hopeless (256-bit token).
- **A side that stops reading could pin a session.** A write to the relay or to the socket waited forever, and the end signal is only seen between writes. Each write now has 10 s (`WRITE_LIMIT`).
- **Killing `podman exec` left the relay in the machine** (measured on the R6.2 image: two `cat`s and an open VNC connection stayed after the exec client was killed). `Piped::end` now closes the relay's input and gives the exec 2 s to end before it is killed; the relay passes the end on and reaps its children (measured: nothing left, no zombies).

Accepted, with the reason:

- **CSP `ws://127.0.0.1:*`** lets the window open a WebSocket to any loopback port, not just the bridge's. The port is random, so it cannot be named; model output reaches the page only through `ui/markdown.ts`, and code running in the window already has IPC, which reaches further.
- **The token is in the URL's query.** It never leaves the computer, works once and dies with the session; the refusal log names only the refusal's kind, never the URL.
- **The machine→window direction is not filtered.** Besides pixels and the cursor, the machine can send its clipboard (a page can set it); noVNC drops it in view-only mode, and the extended clipboard is never turned on (D3).
- **The session id in `chat_agent_machine_screen_close` is not checked against an owner.** It only removes a session; there is one window and every agent is the person's.

Checked and fine: the agent id is validated before it reaches the URL or Podman; the relay is a fixed argv on the labelled container id (a machine recreated meanwhile makes the exec fail and the stream end); an unknown viewer message ends the stream rather than desynchronizing the filter; the viewer's buffered bytes are bounded (1 MiB messages, 1 MiB clipboard).

## Real run

On the host's rootless Podman with the R6.2 image (`98bb7e109bdf`, unchanged), from a private Xvfb: a test agent's machine (no network) started; "Mostrar ecrã" showed its Chromium live and followed `podman exec <id> xdotool …` typing two pages and opening a tab; clicks and keys on the panel changed nothing in the machine (same tab, same pointer); only one established loopback connection existed and no listener stayed open; "Esconder ecrã" removed the relay from the machine; "Parar" closed the panel; a `podman stop` from outside showed "A transmissão do ecrã terminou."; the machine, its volume and the agent were then removed in the app. The window's `Origin` on WebKitGTK is `tauri://localhost`, as assumed. A first build embedded a webview older than the panel (the webview bundle must be built before `cargo build`).

## Platforms

Linux only for machines (Podman, R6.1). On macOS and Windows an agent cannot have a machine, so the section never offers the panel; the bridge and the panel are platform-neutral (the Origin list covers Windows' `http(s)://tauri.localhost`).

## Risks / Trade-offs

- Another local process of the same user could connect to the port in the 30 s before the panel does → it needs the token, which only the window got through IPC; the Origin check stops browser pages; the first valid connection closes the listener.
- The token is in the URL's query → it never leaves the machine, is single-use and dies with the session; nothing logs it.
- bash's `/dev/tcp` is a Fedora bash feature → the image is Fedora 44 (R6.2); the real run checks it. If the image changes base, the relay command is the one place to change.
- One exec per panel session, plus the stream's CPU → only while the panel is open; it closes when hidden.

## Follow-ups

- The comment in `assets/desktop/start-desktop.sh` about a "socket and per-session password" is stale (the stream uses the `podman exec` relay and a single-use token). Fix it with the image's next change, which changes its tag.

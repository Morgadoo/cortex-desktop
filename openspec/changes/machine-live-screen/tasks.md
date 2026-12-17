# Tasks: machine-live-screen

## 1. RFB rules (pure)

- [x] 1.1 `cortex-machines/src/rfb.rs`: `check_request` (path, token in constant time, Origin) and `ViewOnly` (D2, D3)
- [x] 1.2 Tests: no token, wrong token, wrong path, missing or foreign Origin refused; handshake versions; input messages dropped, encodings rewritten, unknown message ends, split input

## 2. The bridge

- [x] 2.1 `machines/image.rs`: `Runner::pipe`; the fake's in-memory pipe
- [x] 2.2 `machines/stream.rs`: `Streams` in `Machines`, `open`, `close`, `end_agent`, the relay command line (D1, D2); `Manager::stop`/`destroy` end the agent's stream
- [x] 2.3 Commands `chat_agent_machine_screen`, `chat_agent_machine_screen_close`; regenerate commands and types
- [x] 2.4 Tests with the fake runner: the relay command line; bound to 127.0.0.1; no token, wrong token and another Origin refused; single use; bytes flow and input never reaches the machine; the stream closes on stop and on close

## 3. The panel

- [x] 3.1 noVNC 1.7.0 pinned; ESM vendor bundle in `build-webview.mjs`; CSP `ws://127.0.0.1:*`; THIRD-PARTY-NOTICES (D5)
- [x] 3.2 `agent-screen.ts` (+ model and test), hooked into `agent-machine.ts`; advanced setting; CSS on tokens (D4)
- [x] 3.3 Strings in five languages

## 4. Real run

- [x] 4.1 On host Podman: start an agent's machine, open the panel on an own Xvfb, drive the machine with xdotool through `podman exec` and see the panel update; screenshots; remove test containers and volumes by name; log host changes

## 5. Review and checks

- [x] 5.1 Security review of the diff; fix findings; record them in design.md
- [x] 5.2 CONTRIBUTING.md "Before you push", `LC_ALL=C bash scripts/generate-types.sh --check`, `bash scripts/openspec.sh validate machine-live-screen --strict`

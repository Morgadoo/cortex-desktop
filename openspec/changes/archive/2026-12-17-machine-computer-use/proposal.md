## Why

Roadmap phase **R6 (Agentes)**, package R6.4, from report 07 §6.6 (approvals inside and outside the machine), §7 phase F1 ("`MachineScreen` com `podman exec xdotool/import` … Despacho em `turn/tools.rs`") and §8 (prompt injection from pages: "o ecrã da máquina conta como não confiável"). R6.3 gave each agent a machine; nothing the model does reaches it yet: an agent's `computer` calls still go to the person's own screen. The R6 goal says "Um agente abre o Chromium na sua máquina, pesquisa e preenche um formulário; nada toca no ecrã do teu computador".

## What Changes

- **`MachineScreen`**: a `Screen` (R6.1's trait) that captures and drives the agent's machine with `podman exec <container> import|xdotool …`, on the container id from the labelled list (R6.3), with fixed argument lists and no shell.
- **Dispatch by target**: an agent with a machine gets `computer` aimed at its machine (offered even when computer use on the person's screen is off), and its calls go only there. When the machine is not running, the call fails with one sentence and the model offers to start it; the new `start_machine` action starts it. Nothing ever falls back to the person's screen. Chats and agents without a machine keep today's behaviour.
- **`Effects::InsideMachine`** in the kernel's approval rules: clicks, typing and scrolling inside the agent's own sandboxed machine run without a card in every mode but Plan, since the damage stays inside it. An action that sends, submits, posts or pays (R5.9's `sends_or_pays` words, plus "submit" and "order", read from the action's `intent`, or the action marked `irreversible`) asks in every mode and is refused in scheduled runs. Smart-approve's risky patterns still ask. An agent's "ask first" list still covers `computer`.
- **Untrusted source**: what the machine's screen shows counts as web content in the untrusted-content gate (`exposure.rs`, connector `machine`): after the model has seen it, file writes and outbound tools on the host follow the gate.
- **The image's stop** (R6.3 follow-up): `podman stop` left exit code 139 because the screen script's `trap 'kill 0'` signalled itself again; the trap now ignores the signal while it stops its children and exits 0. The recipe changes, so the image's tag changes and is rebuilt.

## Capabilities

### New Capabilities

- `agents/machine-computer-use`: computer use aimed at the agent's own machine, its approvals, and the machine's screen as untrusted content.

### Modified Capabilities

None.

## Impact

- New `src-tauri/src/chat/toolkit/machines/screen.rs` (layer 1); `computer.rs` shares its xdotool command lines, gains the machine's tool definition; `machines/image.rs`'s `Runner` gains `bytes` (raw output, for screenshots).
- `src-tauri/src/chat/turn/tools.rs` and `turn/engine/{runner,turn_parts}.rs`: the target goes with the call; the approval uses its effects.
- `cortex-kernel/src/approval.rs`: `Effects`, `needs_approval_in`, `machine_outbound`. `cortex-tools/src/exposure.rs`: connector `machine` is web content that can send.
- `src-tauri/assets/desktop/start-desktop.sh`: signal handling; new image tag.
- No new dependency, no new user-facing string in the window (the tool's texts are the model's, in English), no new static.

## Out of scope

- The live view and "Assumir controlo" (R6.5, R6.6), the review pause before irreversible actions (R6.6/F2), `browser_*`, `run_code` and terminals inside the machine (F3), the domain allow-list proxy (F3).
- A classifier of irreversible clicks beyond the model's stated `intent`: the Decisor (R5) still scores every call, and F3's "action outside the request" check comes later.
- Windows and macOS: machines need Podman on Linux (R6.1); elsewhere an agent's machine is unavailable and the call says so, still without touching the person's screen.

## Why

Roadmap phase **R6 (Agentes)**, package R6.3, from report 07 §6.2 (the machine's life cycle) and §7 phase F1 ("Manager com create/start/stop/destroy via CLI Podman … Rede on/off"), and decisions **C11** (at most 2 machines active at once) and **C8** in `docs/reports/DECISOES.md`. The plan's note on C8 says that in R6 a machine starts **without network**: the allow-list proxy of C8 is F3, outside R6. R6.2 built the image; nothing yet turns it into a machine an agent owns.

## What Changes

- **A machine manager** in `chat/toolkit/machines/lifecycle.rs`: create, start, stop, destroy and status of one container per agent, through the same Podman command the image build uses. The container is named `cortex-agent-<id>`, its home is the volume `cortex-agent-<id>-home`, and both carry the label `cortex.machine.agent=<id>`: after a restart the app finds its machines from the labels, and it never touches a container or volume without that label.
- **Hardened by default**: rootless, `--userns=keep-id`, `--cap-drop=all`, `no-new-privileges`, a pids limit, `--shm-size=1g` for Chromium, and `--network none`.
- **`Agent.machine`** (`{ network }`): `Some` when the agent has a machine. Only the machine commands write it; saving the agent from the editor keeps it.
- **At most 2 machines run at once** (C11). Starting a third is refused with a sentence that names the agents whose machines run.
- **Network off by default** (C8). A per-agent switch turns it on, with a one-line warning; it applies the next time the machine starts (the container is recreated, the home volume stays).
- **The image is built from here** when it is missing (R6.2's build, with its step events shown on the agent page). After a new tag is built, older `localhost/cortex-desktop:*` tags are removed (R6.2's follow-up).
- **Deleting an agent destroys its machine** (container and home volume), and the confirmation says so.
- **The agent page** shows the machine's state (none, building, stopped, running, error) with Create, Start, Stop and Destroy, and the network switch under "Options". Strings in five languages.

## Capabilities

### New Capabilities

- `agents/machine-lifecycle`: one machine per agent, its life cycle, the limit of two, its network switch, and what the agent page shows.

### Modified Capabilities

None (deleting an agent's tasks, R6.7, is not archived yet; the machine part is a requirement of the new capability).

## Impact

- New `src-tauri/src/chat/toolkit/machines/lifecycle.rs` (layer 1); `machines/mod.rs` gains the shared types; `machines/image.rs` gains old-tag cleanup and an `output` method on its `Runner`.
- `chat/automation/agents.rs`: `Agent.machine`; `save` keeps it; deleting destroys the machine (new `agents/machine.rs`, layer 2).
- Five thin commands in `chat/commands/agents_commands.rs`; generated commands and types.
- `webview/pages/app/pages/agent-machine.ts` (new) and its CSS; the delete confirmation in `agents.ts`.
- No new dependency. No call at app start: Podman is asked only when the agent page opens or a button is pressed.

## Out of scope

- Computer use in the machine (R6.4), the live screen (R6.5), take control (R6.6).
- Pause on idle, snapshots, CPU and memory limits, Docker (report 07 F2), and the domain allow-list proxy of C8 (F3).
- A setting for the limit of 2: C11 fixed it and nothing is in doubt.
- Windows and macOS: Podman is found only on Linux (R6.1), so the page says the machine is unavailable there; C7 sends those platforms to Cua later.

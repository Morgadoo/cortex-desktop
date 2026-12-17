## Context

R6.2 left `chat/toolkit/machines/image.rs`: the image `localhost/cortex-desktop:<hash>`, its build on request with `chat://machine-image` step events, and a `Runner` trait over the workbench's Podman command (R6.1's detection). Report 07 §6.2 draws the life cycle (Missing → Building → Created → Running ⇄ Stopped → destroyed) and §6.9 places the manager in `toolkit/machines/{mod,lifecycle}.rs` and `Agent.machine` in `automation/agents.rs`. F1 drives Podman through its command line, as the workbench does. C11 caps active machines at two; the plan's note on C8 says a machine starts with no network in R6.

## Goals / Non-Goals

**Goals:** one machine per agent that survives app restarts; create, start, stop, destroy and status; the limit of two with a refusal that names who is running; network off unless the person turns it on; the agent page shows and drives it; deleting the agent leaves nothing behind.

**Non-Goals:** what runs inside (R6.4 computer use), the live view (R6.5), pause, snapshots, resource limits beyond a pids cap, Docker (F2), the domain allow-list (F3).

## Decisions

### D1. Names and labels (`toolkit/machines/lifecycle.rs`, layer 1)
- Container `cortex-agent-<agent id>`, home volume `cortex-agent-<agent id>-home` (report 07 §6.1). Agent ids are already limited to `[A-Za-z0-9_-]{1,64}` (`valid_id`), so the names are valid Podman names; an invalid id is refused before Podman runs.
- Labels on the container: `cortex.machine.agent=<id>`, `cortex.machine.network=on|off`, `cortex.machine.image=<tag>`. The volume carries `cortex.machine.agent=<id>`; it is created explicitly with that label (`podman volume create`) instead of implicitly by `create`.
- **Finding them**: `podman ps --all --filter label=cortex.machine.agent --format json` lists every machine, with its state, labels and exit code, whatever happened to the app. Nothing is kept in memory between calls, so a restart loses nothing.
- **Never touch others**: stop, start and remove act on the ids from that labelled list, never on a bare name. A container named `cortex-agent-<id>` without the label is reported as an error ("a container with this name exists that Cortex did not create") and left alone. Volumes are removed only from `podman volume ls --filter label=cortex.machine.agent=<id>`.

### D2. The container
`podman create --name … --hostname cortex-machine --label … --userns=keep-id --cap-drop=all --security-opt no-new-privileges --pids-limit 2048 --shm-size 1g [--network none] --volume <home>:/home/agent <tag>`. The image's own command starts the screen (R6.2 D1). SELinux labelling stays on: a named volume needs no `label=disable`. No CPU or memory limits yet (F2), no ports published (R6.5 adds a socket), no secrets (report 07 §5.2).

### D3. States
`MachineState` (TypeScript `MachineState`): `none` (the agent has no machine), `unavailable` (no Podman: not Linux, or not installed), `building` (its image is being built for it), `stopped`, `running`, `error { message }`. From the labelled list: `running` (and `paused`) → running; `created`, `configured`, `exited`, `stopped` → stopped; anything else → error with Podman's state. The exit code does not tell a crash from a stop: on the real image `podman stop` leaves exit code 139 (found in the app check), so a crash is not reported here; the live screen (R6.5) can tell. `Agent.machine` set but no container → stopped: starting recreates it.

### D4. Operations
- **create**: refuse when the agent already has one; set `Agent.machine = { network: false }`; ensure the image (R6.2's `build`, events forwarded as `chat://machine-image`; while it runs, the agent's status is `building`); create the volume and the container. → `stopped`.
- **start**: under one lock (D5) list the machines; if this one runs → `running`. Count the others running; at `LIMIT` (2) → `Refused { running: [agent ids] }`. If the container is missing, or stopped with a network or image label that differs from now, remove the container (the volume stays) and create it again (ensuring the image first). Then `podman start`. → `running`.
- **stop**: `podman stop --time 10 <id>` → `stopped`.
- **destroy**: `podman rm --force --time 5` each labelled container of the agent, `podman volume rm --force` each labelled volume, then `Agent.machine = None` → `none`.
- **status**: the labelled list, filtered to the agent; `building` while its create waits for the image.
The refused ids become names in the automation layer (D6); the window writes the sentence (D8) so it is translated.

### D5. Concurrency and state (no new static)
`state.part::<Machines>()`: a `tokio::sync::Mutex<()>` taken by create, start, stop and destroy (so two starts cannot both pass the limit), and a `Mutex<HashSet<String>>` of agents whose create is waiting on the image. The image's own `MachineImage` keeps refusing a second concurrent build (R6.2 D4).

### D6. `Agent.machine` and the automation layer (`automation/agents/machine.rs`, layer 2)
`Agent.machine: Option<MachineConfig>`, `MachineConfig { network: bool }` defined in `toolkit/machines/mod.rs` (a lower layer, so `agents.rs` may use it). `agents::save` keeps the stored `machine` whatever the editor sends (the editor does not know it, and would otherwise erase it); only `set_machine` writes it. `agents/machine.rs` loads the agent, calls the toolkit with its id and config, saves `machine`, and turns refused ids into agent names (a labelled container whose agent is gone shows its container name). Deleting an agent (`agents::delete`, now async through `delete_with_machine`) destroys the machine first; if Podman answers but the removal fails, the agent is not deleted and the error says why; if Podman cannot be reached at all, the agent is deleted (nothing can be removed, and the labels let a later destroy find it). A manager agent's `manage_agents` tool (`automation/org.rs`) refuses to remove an agent that has a machine: removing a machine is the person's call, from the agent's page. Errors below the commands are `ChatError`, as the rest of `chat`; `Runner::output` returns one too.

### D7. Old image tags (R6.2 follow-up, `image.rs`)
After a build succeeds, `podman image ls --filter reference=localhost/cortex-desktop --format {{.Repository}}:{{.Tag}}` and `podman rmi` (no `--force`) every tag but the new one. An image a stopped machine still uses is not removed (Podman refuses); that machine is recreated on its next start (D4) and the next build's cleanup takes the old tag. `Runner` gains `output(args) -> Result<String, ChatError>` (what the command printed, or its errors).

### D8. Commands and window
Commands in `chat/commands/agents_commands.rs`, each one line into `agents::machine`: `chat_agent_machine` (status), `chat_agent_machine_create`, `chat_agent_machine_start` (returns `MachineStart`: `{ outcome: "done", state }` or `{ outcome: "refused", running: [names] }`), `chat_agent_machine_stop`, `chat_agent_machine_destroy`, `chat_agent_machine_network(id, on)`. `chat_delete_agent` becomes async.
`webview/pages/app/pages/agent-machine.ts` (new; `agents.ts` is near its size budget): a section "Machine" on the agent page under the stats, with a status badge, the buttons that fit the state (Create; Start/Stop; Destroy with confirmation), the build's step line from `chat://machine-image`, and under "Options" the switch "Internet in its machine" with the warning. The refusal is one sentence with the names joined by `Intl.ListFormat` in the page's language. The page asks for the status when it opens and after each action; nothing polls. The delete confirmation adds "Its machine is destroyed too." when the agent has one.

### D9. The owner's rule: default plus a setting
- Network: off by default (C8), a per-agent switch to turn it on (with a warning). Recorded here.
- The limit of two is a decision (C11), not a doubt: no setting.
- Removing old image tags: they are Cortex's own, unused by the current version, and 1.4 GB each: no setting.

## Approval and sandboxing

Every Podman call has fixed arguments (no shell, stdin closed) and runs only when the person presses a button or opens the agent page. The machine is the sandbox: rootless, user namespace mapped to the person, no capabilities, no new privileges, no network unless turned on per agent, no host folder mounted (only its own named volume), no secrets. Destroying asks for confirmation, and so does deleting the agent (which says the machine goes too). Nothing the model does reaches the machine in this package (R6.4).

## Platforms

Linux: Podman here, or the host's from a Flatpak or toolbox (R6.1). macOS and Windows: `workbench::podman()` is `None`, the state is `unavailable`, and the page says so; C7 leaves them to Cua.

## Risks / Trade-offs

- A machine started with network on and turned off keeps its network until it stops → the switch says it applies at the next start.
- A container removed by hand while the agent keeps `Agent.machine` → `stopped`, and start recreates it; its home volume, if also removed, comes back empty.
- An orphan (agent deleted while Podman was unreachable) counts toward the limit and is named by its container name; destroying it needs Podman by hand for now (follow-up).

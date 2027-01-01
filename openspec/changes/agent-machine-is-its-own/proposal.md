## Why

Phase R13 (reliability), from the review before the first version. It builds on report 07 §6.2 and §6.5.

An agent's machine is found by the agent's id alone. The built-in agents have the same id in every installation of Cortex, and all installations of one person share one Podman, so two of them (a test profile beside the ordinary one) take each other's machine for their own. A home volume that already has the expected name is given to the machine without a look at whose it is.

When the person stops a machine, it goes back to the agent before Podman has ended it. If Podman fails, the machine runs on and the agent may act on it.

## What Changes

- Containers, home volumes and restore points say which installation made them, in a label and in their name. The app lists, starts, stops, copies and removes only its own.
- A volume with the name of a home and without its labels is given to no machine. The page says so, as it does for a container.
- Stopping or destroying a machine pauses its agent at once. The agent gets the machine back only when Podman has confirmed that it ended. A failure leaves the agent paused, with the machine cut off from the network, until the person lets it go on or restarts Cortex.
- A machine that a cut-short copy left frozen can be stopped.

Machines made by earlier builds are not found by the new names. No published version makes machines, so they are not moved over, and the app opens no proxy for one that still runs.

## Capabilities

### Modified Capabilities
- `agents/machine-lifecycle`: whose a machine is, and when a stop counts as done.
- `agents/machine-take-control`: who holds a machine that is being stopped.
- `agents/machine-restore-points`: the names and labels of a point.

## Impact

- `src-tauri/crates/cortex-machines/src/{snapshots,policy}.rs`, `src-tauri/src/chat/toolkit/machines/`, `src-tauri/src/chat/automation/agents/machine.rs`.
- The activity log gets one more cause, `machine_stopping`.
- No new string, network call or stored format. Machines need Podman, so in practice this is Linux; the code is the same on the three systems.

**Out of scope:** what the model says about its own actions on the machine, the list of approved sites on a shared server, and removing machines of installations that no longer exist.

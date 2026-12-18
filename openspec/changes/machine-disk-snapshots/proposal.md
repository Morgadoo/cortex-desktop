## Why

Roadmap phase **R6 (Agentes)**, package R6.13, from decision **C10** ("Snapshots das máquinas: só o disco, Podman sem root") and report 07 §6.2, §7 F2 and §10 point 4. An agent's machine (R6.3) keeps its work in a home volume that lives until the machine is destroyed, and the agent, or the person through "Assumir controlo" (R6.6), can break it: delete a project, fill the browser profile with junk, download something bad once the machine has network (R6.12). Today the only way back is to destroy the machine and lose everything. Goal point 5 ("agentes com máquina própria") and the principle "O utilizador manda" need a way to go back that does not cost the whole machine.

## What Changes

- **Restore points ("Pontos de restauro")** of a machine's disk. The disk is the machine's home volume `cortex-agent-<id>-home`: the only place the agent can write that outlives a restart (design D1). A restore point is a Podman volume `cortex-agent-<id>-snap-<n>` that carries the app's label, a copy of the home made with shared blocks where the filesystem can (btrfs, XFS: instant and almost free) and a plain copy elsewhere. Measured on this computer in design D2 against `podman volume export`, `podman commit` and `podman checkpoint`.
- **Create** one by hand ("Criar ponto de restauro", with an optional name), and automatically at two risky moments, both on by default and few: when the person gives the machine back after "Assumir controlo", and before the agent's first action of a chat on a machine that has network. A running machine is frozen (`podman pause`) for the copy, which takes under a second, and resumes.
- **"Voltar a este ponto"**: stops the machine (and with it any action of the agent that runs), saves the current state as a restore point first so going back can be undone, replaces the home with the point's copy, starts the machine again if it ran, and leaves an agent that was acting paused, so it only goes on when the person says. A confirmation says what is lost.
- **List and delete** on the agent's Machine section: date, name, size, what made each one, and the total. Destroying a machine deletes its restore points, and the confirmation says how many.
- **Retention.** Automatic restore points keep the last 5 per machine, oldest removed first; the ones the person made stay until the person deletes them. Under "Mostrar opções avançadas": when automatic points are made (off, at risky moments, before every chat's first action) and how many are kept (1 to 20).
- **Disk-space guard.** With less than 1 GiB free where Podman keeps volumes, or less than the home's size plus 1 GiB when the copy cannot share blocks, the app refuses and says how much is free and needed.
- **Audit.** Create, restore and delete are entries of the activity log (R6.11), with the agent, the point's number, name and what made it.
- Strings in five languages ("tu" in pt, plural forms); CSS on tokens.

## Capabilities

### New Capabilities

- `agents/machine-restore-points`: what a restore point holds, creating one by hand and automatically, going back with the current state saved first, listing and deleting, retention, the disk-space guard, removal with the machine, and the audit entries.

### Modified Capabilities

None. "Destroying a machine" in `agents/machine-lifecycle` already removes every volume that carries the agent's label, which now includes its restore points; the new capability states it.

## Out of scope

- The state of running processes (CRIU): `podman checkpoint` needs root (measured, D2), and C10 decided "só o disco". Full-state snapshots belong to QEMU machines (F4).
- The container's writable layer (files outside the home, such as `/tmp`): going back gives a fresh one (D1).
- Restoring a point into another agent's machine, exporting a point to a file, and scheduled points.
- A tool for the agent to create or restore points by itself: only the person does.
- Docker (F2). macOS and Windows: machines are Linux-only (R6.1, C7); the section does not show there.

## Impact

- `src-tauri/crates/cortex-machines`: new `snapshots.rs` (pure): names and labels, reading Podman's volume list, the triggers and the automatic setting, retention, the space rule.
- `src-tauri/src/chat/toolkit/machines/`: new `snapshots.rs` (the Podman command lines and the create, restore, delete and prune flows on the `Manager`); `MachineConfig` gains `restore` (when automatic points are made, how many are kept); `control.rs` gains what a restore does to who holds the machine; the fake Podman keeps volumes with labels and content.
- `automation/agents/`: new `restore_points.rs` (the agent's side: settings, audit, the automatic moments, starting the machine again); `turn/tools/on_machine.rs` asks for the automatic point before a chat's first action.
- Commands in `agents_commands.rs`; `chat_agent_machine_control` becomes async (the point before giving back).
- Webview: new `agent-machine-points.ts` and its tested model; the destroy confirmation counts the points.
- No data migration. No new network call. No change to the machine image.

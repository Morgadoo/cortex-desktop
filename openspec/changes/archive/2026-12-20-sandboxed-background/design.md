## Context

A code task's tools get a `SessionScope` whose only root is the task's worktree (R1.4, R3.2). Its Shell `run` runs in the task's sandbox (`tools/connectors/bash/isolation.rs`, R6.9): a Podman container, else bubblewrap with this computer's programs, else this computer after a card. A background command (`terminal_start`, R3.5) is a built-in of the turn (`turn/engine/runner.rs`): it runs `sh -c` in the worktree on this computer, and since #166 it asks in every mode inside a code task and never starts unattended. The Shell connector (`bash`) is off on a new profile (#161, `ConnectorState::for_new_profile`), and the registry then neither offers nor runs any of its tools, the task's sandboxed `run` included.

## Goals / Non-Goals

**Goals:** in a code task, the sandbox is the path a model takes by default for every command, background ones included, whatever the Shell switch; grants say what they are and keep what the card says.

**Non-Goals:** a port from the sandbox for a dev server; background commands in Podman; Code chats that are not tasks (see the proposal).

## Decisions

**D1. A task's background command runs under bubblewrap.** `bash/background.rs` builds the command with `task_shell::bwrap_args`, the same arguments as the task's `run` under bubblewrap: the system read-only, the worktree and the task cache writable, no home folder, no other folder, `--unshare-all` (no network), `--die-with-parent`, the environment cleared to the task's own (`task_shell::environment`, the vault secrets granted to the chat's agent, the task's ports). `Terminals::start_process` runs it like any background command: own process group, output in the ring buffer, stopped with its group and when the app quits.
*Why not Podman, the `run` default:* killing the `podman run` client does not stop the container; a long-lived one would need `podman rm` on stop and on quit, synchronous at exit. Bubblewrap's process dies with its group and with the app. Where only Podman runs, the command asks as today (D3).
*Network:* always off, even when the task's scope allows the network. Bubblewrap can share the host's network namespace only whole, and that namespace holds the session's abstract sockets (X11 among them), which a read-only mount does not hide. The start result says so. A task whose commands need the network has its `run` in a container.

**D2. The gate is the task's `run`'s.** With the sandbox, the background command has no "outside the sandbox" risk. In Ask, a grant of the task's chat answers the card: the task's one yes for sandboxed commands (`task_commands`, the same grant its `run` uses) or "Always allow" on a background command. Any yes on the card keeps `task_commands`; "Always allow" also keeps `terminal__start`. In "Do everything" only the Decisor can ask (no Auto check model call, as for `run`: the sandbox holds what the check would weigh). A scheduled run starts it unless it is hard to undo. What asks in every mode still does (a recursive delete, the app's own data).

**D3. "Background commands in code tasks": sandbox (default) or this computer (advanced).** The owner's rule: when several answers are valid, the recommended one is the default and the other a setting. Someone who wants the dev server in their browser chooses "on this computer"; then, and wherever no bubblewrap runs (macOS, Windows, Linux without it, or only Podman), the command behaves as #166 left it: `OUTSIDE_SANDBOX` makes it ask in every mode, a run nobody watches never starts it, and the card says why. Stored in `chat/code-tasks.json` beside the other task settings (`TaskSettings::background`, `TaskBackground`).

**D4. The Shell switch means "commands on this computer".** A code task offers its sandboxed `run` whether the Shell is on or off, wherever a sandbox runs: `Connector::on_in(scope)`, false by default, lets a connector be on in one scope while the user switched it off; the registry's scoped manifest and its dispatch honour it, and the Shell answers true for a code task's scope when Podman or bubblewrap is there. With the Shell off, `tools.rs` marks the task's `run` `isolated_only`, so a backend that fails at run time refuses instead of falling back to this computer. Where no sandbox runs, the switch decides as before, and every command asks.
*Why:* the switch was turned off on new profiles because the Shell runs commands on this computer; a task's commands do not, and without `run` the model used background commands, which did. Simple for normal people: a code task works out of the box and nothing runs on the computer unless they turn something on. Power users keep the Shell for chats with folders and D3's option for background commands.
*Alternatives:* the Shell on for new profiles again (rejected: host commands by default for people who never asked); a separate "Code task commands" switch (rejected: no safe reason to turn off the safe path, and one more switch to understand); `run` in every task even without a sandbox (rejected: it would run on this computer with the Shell off).

**D5. "Always allow" keeps something or is not offered.** A sandboxed background command's "Always allow" keeps a grant of the task's chat (D2), listed in Settings and revoked there. A command on this computer asks every time, so `Why::once_only` sends `once_only: true` with the card and the page leaves the button out. Not every risky card loses it: there "Always allow" still covers the tool's other, ordinary calls.

**D6. Plain names for grants, in the window.** `grantLabel` in `chat/tool-labels.ts` names the grants the app makes (`task_commands`, `bash__run`, `terminal__start`, the file tools) in whole English phrases from the catalog, translated in five languages with the glossary's terms ("tarefa de código", "Ligação"); any other tool reads as its step label ("Ligação: Ação"). The stored name stays the key, so nothing is migrated.

**D7. The failed badge** says "Failed" (already in the catalog: a lowercase single word is taken for a key and never translated).

## Approval and sandbox

A task's background command now runs in the same bubblewrap sandbox as its `run`, offline, under the same one-yes-per-task approval; outside it (the advanced choice, or no bubblewrap) it asks every time as before. With the Shell off, a task's commands run in the sandbox or not at all.

## Platforms

Linux with bubblewrap: D1–D4 as described. macOS and Windows have no bubblewrap: a task's background command asks every time (D3), and a task offers `run` with the Shell off only where Podman runs (`run` then runs in a container, or not at all). D5–D7 are the same everywhere.

## Layers

`cortex-tools` (tools crate) gains a trait method with a default. `tools/connectors/bash/background.rs` is in the tools layer and uses `cortex-machines` as `isolation.rs` does. `chat/turn/engine/runner/background.rs` stays in the chat layer and calls the tools layer, as `runner.rs` did. `check-layers.py` is unchanged.

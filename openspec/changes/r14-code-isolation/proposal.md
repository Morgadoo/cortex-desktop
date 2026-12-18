## Why

Roadmap phase **R1**, package R1.4 `session-scope-permissions` (report 02 §5.1 n.º 3, §5.2; report 08 §7 f0). R1.4 was merged in #27 with tests and a security review, but the manual test in the app was still pending, so R1 stayed open.

The test was run on 18/12 in the real app, with a fresh profile and two code tasks on two repositories. Three properties held: task A cannot read or list task B's worktree; a command in task A's sandbox (bubblewrap) cannot write in B's worktree, the source repository or the home folder; "Permitir sempre" in task A stays in task A, and the folders open to every chat do not change.

One property failed. The model of task A started a **background command** (`terminal_start`) that wrote into task B's worktree and into the home folder. Background commands run on this computer with the user's own access, not in the task's sandbox. In "Faz tudo", the default mode of a code task, such a command could start without a card. A scheduled run allowed to make changes started one without asking.

## What Changes

- In a code task, a background command started by the model asks in every mode, "Faz tudo" included. The card says why: "Pergunta mesmo no modo atual: corre neste computador, fora da sandbox da tarefa."
- A scheduled run of a code task never starts a background command. It is refused like any call that is hard to undo when nobody is watching (R6.4).
- Outside code tasks, background commands behave as before.
- New integration tests, with no model, cover the four properties of the manual test. They call the tools through the turn's own path with two task scopes.
- One new string in five languages (pt with "tu").

## Capabilities

### Modified Capabilities

- `permissions/session-scope`: a code task's background command asks in every mode and is never started unattended.

## Impact

- Rust: `cortex-kernel` (`approval::OUTSIDE_SANDBOX`), `chat/turn/engine/runner.rs` (the background command's gate and card). Tests: `chat/turn/tools/isolation_tests.rs`, `chat/turn/engine/background_tests.rs`; a test helper `FilesystemConnector::in_app_data`.
- Window: `chat/approval-reasons.ts` lists the new reason; translations.
- No new dependency, command, setting, network destination or process-wide static. No data migration.

## Out of scope

Recorded as a new package, R3.18 `task-commands-always-sandboxed`:

- Running background commands in the task's sandbox, with a port for a dev server. Today they ask and say they run outside it.
- Offering a code task's sandboxed `run` while the Shell is off. The Shell is off on a new profile, so a new user's task has only background commands until they turn the Shell on in Ligações.
- Human names for the "Permitir sempre" grants in Settings (they show `bash__run` and `task_commands`), and an "Always allow" on a background command's card that keeps nothing.

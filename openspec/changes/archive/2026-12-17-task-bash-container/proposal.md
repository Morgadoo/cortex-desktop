## Why

Roadmap phase **R6 (Agentes)**, package R6.9, from report 08 §5.5 and §7 phase 6, report 02 §5.4 phase 3, and owner decision **C1** in `docs/reports/DECISOES.md`: "`bash` das tarefas de código em contentor Podman, como as máquinas dos agentes". Today a code task's `bash` (the Shell connector's `run`) runs straight on the user's computer: it can write anywhere the user can, read the whole home folder, reach every local socket (the Podman socket, the session bus, the keyring) and it inherits the app's own environment, API keys loaded at start included. The only limits are the folder it starts in (R1.4) and the approval prompt.

## What Changes

- **A code task's commands run isolated.** When the Shell connector runs a command for a session whose folder is a code task's worktree (`RootOrigin::Worktree`, R3.2), it runs it in a fresh rootless Podman container: the worktree mounted read-write at its own path, a named cache volume at `/cache` (cargo, npm, pip, uv, Go and XDG caches point there), a read-only root, no `$HOME`, no other host path, no socket, all capabilities dropped, `no-new-privileges`, SELinux labels kept, a process limit, a time limit, and an environment built from scratch.
- **Fallback chain, never silent.** No Podman: bubblewrap with the same rules (system folders read-only, the worktree and a Cortex cache folder writable, no home, no `/run`, network always off). Neither: the command runs as today behind the existing approval prompt, and the first result says once, in one sentence, that commands are not isolated. Each switch of backend is said once in the result the model and the user see.
- **Network follows the existing setting.** The session's network (`SessionScope::network`: on only for an agent with `code_network`) decides `--network none`. An advanced setting, "Rede dos comandos das tarefas" (follow the agent's setting / always on), gives the alternative the report leaves open ("rede configurável").
- **Image.** The agent workbench's image when it is built (the code environment the person already set up), else `registry.fedoraproject.org/fedora:44` pinned by digest (the workbench's base, report 07 §5.1), pulled once on first use; the plain image says once that build tools are missing, and a command not found (exit 127) gets a hint with the fix. Configurable in an advanced setting, "Imagem dos comandos das tarefas".
- **Pure command builders in `cortex-machines`** (new `task_shell.rs`): the Podman and bubblewrap argument lists, the path checks, the image step, testable with a fake runner.
- **Security review** of the change, written into design.md.

## Capabilities

### New Capabilities

- `code/task-shell`: where and how a code task's shell commands run.

### Modified Capabilities

None.

## Impact

- New `src-tauri/crates/cortex-machines/src/task_shell.rs`; one line in its `lib.rs`.
- New `src-tauri/src/tools/connectors/bash/isolation.rs`; `bash.rs` routes a code task's commands through it.
- `src-tauri/src/chat/toolkit/code/task_runs.rs`: `TaskSettings` gains the image and network settings; `workbench.rs` and `sandbox.rs` share their Podman and bubblewrap detection (`pub(crate)`, no new static).
- Settings schema (two advanced settings), `webview/pages/app/settings/permissions.ts`, translations in five languages.
- Host: the pinned image is pulled once (≈190 MB) if missing; a named volume `cortex-task-cache` holds the caches.

## Out of scope

- `run_code` (the chat's code tool) and the workbench: unchanged, except that `run_code`'s bubblewrap sandbox now hides `/run/user` (security review S6: it could reach the Podman socket).
- Git inside the container: the worktree's `.git` file points at the main repository, which is not mounted, so `git` there reports no repository; the app's own git work (Changes, checkpoints, commit, PR) runs on the host as before.
- Docker: only rootless Podman is used (C1); a Docker-only computer gets the bubblewrap fallback.
- macOS and Windows: no Podman machine or WSL route yet; there the fallback runs the command as today, behind the approval prompt, and says so once.
- An image with toolchains (compilers, Node, Rust): the setting lets the user point to one; a Cortex-built task image can follow the R6.2 pattern.
- No data or settings migration.

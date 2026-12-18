## Why

Roadmap phase **R3 (Código)**, with R6.9's task shell, from the UX audit of 17/12 (`u2-avancado.md`, findings **U2-06** and **U2-13**, synthesis package `code-run-in-worktree`). In a code task "Corrigir a função soma", the model said it could not run the tests in the project folder "because the code sandbox does not see it", ran a pasted copy of the two files with `run_code`, and reported the tests as passing. A one-line fix took five approval cards. In review, the new test file showed "New file, 12 lines, not yet tracked by git" and none of its content.

A developer expects what Claude Code and Codex do: the tests run in the repository itself, with the project's own command, and the review shows every line that changed. "The tests passed" on a copy is worth nothing in a coding pillar.

The audit found three causes:
1. `run_code` runs in the chat's own workspace (`chat/sandbox/<id>`), never in the task's worktree. The Shell connector's `run` does run in the worktree (R6.9), but nothing steers the model to it.
2. Without the agent workbench (a 5 GB build) or an image the user named, R6.9 runs `run` in a plain Fedora 44 image, which has no Python, Node.js or compilers. So `python3 -m pytest` is "not found" even on the right path. Checked on 18/12: `podman run fedora:44 python3` → `command not found`.
3. Every `run` asks in "Pergunta antes de editar", and "Permitir sempre" on `run_code` grants every chat at once. So there is no middle answer: "this task may run its tests".

## What Changes

- **`run_code` in a code task runs in the task's worktree.** It becomes the Shell connector's `run`, with the same sandbox, approval, audit and output. The program goes to its interpreter on standard input through a quoted here-document, so the card shows it as written. Outside code tasks, `run_code` is unchanged.
- **The coding session's prompt says how to run the tests:** with `run`, in the folder itself, never on a copy. It also names `cortex.json`'s `test` command (R3.5's Testes) when there is one.
- **The project's tests can run without the workbench.** When the only image would be the plain Fedora and the command is offline, a code task's command runs with this computer's programs under bubblewrap. The rules are R6.9's: only the worktree and the cache can be written, there is no home folder, no socket and no network. The first result says so once. An advanced setting, "Programas dos comandos das tarefas", keeps commands in the plain container instead. This follows the owner's rule that a doubt becomes a setting.
- **One approval per task** for its sandboxed commands. The first `run` (or `run_code`) of a task asks, and the card says that a yes covers the task's next commands. The yes is kept as a grant of the task's chat in `chat/grants.json` (tool `task_commands`). It is recorded in the activity log (R6.11) and can be revoked in Definições → Privacidade. Every command still asks when the network is on or when it would run unisolated on the host. A recursive delete, the app's own data and the other things that ask in every mode also keep asking. A command allowed this way runs isolated or not at all.
- **The review shows every changed file whole.** A new (untracked) file shows its full content as additions. A deleted file shows its full content as removals. A renamed file says what it was renamed from. The status labels ("Modificado", "Novo ficheiro", …) are translated.
- Strings in five languages ("tu" in pt), CSS on tokens.

## Capabilities

### Modified Capabilities

- `code/task-shell`: new requirements: `run_code` in a code task runs in its worktree; offline commands use this computer's programs when the only image has none; one approval per task for its sandboxed commands.
- `code/review-comments`: new requirement: the review shows each changed file's content, new, deleted and renamed files included.

## Out of scope

- The untrusted-content gate on edits after reading a command's output (U2-14), and the raw JSON on the `write_file` card (the second half of U2-13). Both belong to the approval-card work of `ux-unattended-trust`.
- `run_code` in Code chats on a folder that is not a task worktree: their `run` runs on the host, behind its card, as before.
- A toolchain image (Rust, C) and building the workbench automatically.
- macOS and Windows: there are no task sandboxes there (R6.9 is Linux-only). `run_code` in a task still runs in the worktree through `run`, as an argument instead of a here-document. Every command keeps asking because none runs isolated.

## Impact

- `src-tauri/src/chat/turn/tools/task_commands.rs` (new, layer `turn`): the task grant, the sandbox check, the `run_code` → `run` conversion. `tools.rs`: its tests move to `tools/tests.rs` (the file was over the 800-line budget).
- `src-tauri/src/chat/turn/engine/runner.rs`: `run_code` in a task goes through `tools::execute` with the `run` tool.
- `src-tauri/src/tools/connectors/bash.rs`, `bash/isolation.rs`: `task_sandboxed`, the `isolated_only` guard, this computer's programs first.
- `cortex-machines/src/task_shell.rs`: `workbench_built`.
- `src-tauri/src/chat/toolkit/code/{task_runs.rs, workspace.rs}`, `code.rs`: the `shellPrograms` setting, untracked files' diff, the rename origin, the prompt.
- `src-tauri/src/chat/base/approval.rs`: `Why::task`, reason kind `task`.
- `webview/pages/app/chat/{changes.ts, approval-reasons.ts}`, `settings/permissions.ts`, `settings/schema.rs`, generated types, five translation files.

# Proposal: worktree-environment

## Why

Roadmap phase **R3 (Código)**, package R3.5. Source: report 08 §7 phase 4 ("Ambiente por worktree": `cortex.json`, port reservation, copying ignored files, ▶ Executar and Testes), §5.3 point 2 (environment preparation), §5.5 (security: copied `.env` files out of what the model reads) and §8 (risks: port collisions, secrets leaking).

After R3.2 a task is a branch and a worktree, but the worktree is a bare checkout:

- **It does not run.** The ignored files a project needs (`.env`, `config/local.*`) are not there, the dependencies are not installed, and nothing says how to start or test the project.
- **Two tasks collide.** Each dev server takes the same port (3000, 5173, 8000), so the second task's server fails or, worse, the user tests the first task's code thinking it is the second's.
- **Secrets are one tool call away.** Copying `.env` into a folder the model reads and searches would hand the keys to the model and, through it, to the provider.

## What Changes

- **Repository configuration**: a `cortex.json` at the repository root, read when a task's worktree is made: `setup` (commands), `run`, `test`, `ports` (names of the ports the project needs) and `env` (names of env files to copy). Unknown keys, wrong types, paths that leave the repository and oversized files are refused with a message; the task is still created, without the configuration. Also `.worktreeinclude` (the format Claude Code and Codex share): glob lines, gitignore style, naming ignored files to copy into a new worktree.
- **Files for the processes, out of the model's reach**: the files named in `env` or matched by `.worktreeinclude` (ignored or untracked files only, regular files only, inside the repository) are copied into the app's own data folder **only**, never into the worktree, where the model reads and runs shell commands. The processes the user starts (setup, ▶ Executar, Testes, the Terminal panel) get the env files' variables (read as dotenv) and `CORTEX_ENV_DIR`; the model's commands get neither. On top of that the task's chats get a **deny list**: the file tools refuse to read, write or list those copies (also through a symbolic link, a hard link or a `..` path), search skips them, and the tool descriptions say only that they exist.
- **Project instruction files**: a Code chat reads `AGENTS.md` and the like into its prompt only when it is a regular file of its folder, not a link (a fix for every Code chat, found by the security review).
- **Setup approval**: setup commands run in the task's terminal only after the user approves the repository's configuration once, in a dialog that shows every command (`setup`, `run`, `test`) as it will run and says the approval covers the commands, not the code they run. A changed `cortex.json` asks again; invisible and bidirectional characters in a command are refused. The model cannot approve, and the configuration is read from the main checkout, not from the worktree the model edits.
- **Ports per task**: each task reserves its own ports (one per name in `ports`, at least one) from a fixed range, skipping ports something on the computer already listens on. They are saved with the task, released on archive and taken again on restore. The task's terminal processes (the user's, the model's `terminal_start`, ▶ Executar, Testes and setup) get `PORT`, `CORTEX_PORT` and `CORTEX_PORT_<NAME>`, so two tasks never collide.
- **▶ Executar and Testes**: entries in a task's Code header (its ⋯ menu's run group) that run the configured `run` and `test` commands in the task's terminal, and a "Preparar" entry while setup waits for approval. The Terminal panel shows the task's ports.
- Strings in five languages; CSS on tokens.

## Capabilities

### New Capabilities

- `code/environment`: the repository configuration and its validation, files copied for the processes and the deny list, setup approval, ports per task, ▶ Executar and Testes.

### Modified Capabilities

None. `code/tasks` keeps its requirements: creating a task is still one backend command, and the page still names no folder, branch or permission. `permissions/session-scope` is unchanged; the deny list narrows what a scope's roots give, it never widens them.

## Impact

- Rust: new `src/chat/toolkit/code/environment.rs` (layer 1, `toolkit/`), with `environment/include.rs` and `environment/dotenv.rs`, and its tests; `toolkit/code.rs` (instruction files); `turn/subagents.rs` (workers carry the task); `toolkit/code/tasks.rs` (the task's environment, prepare on create and restore, release on archive; `Repo.approved_config`); `toolkit/terminal.rs` (environment variables per command); `turn/scope.rs` and `turn/engine.rs` (the deny list in the scope); `turn/engine/runner.rs` (the model's `terminal_start` gets the ports); `crates/cortex-tools/src/session_scope.rs` (`SessionScope.hidden`); `tools/connectors/filesystem.rs` and its operations (the deny list); `commands/code_commands.rs` (`chat_task_environment`, `chat_task_approve`, `chat_task_command`); generated `handlers.rs`, `permissions/commands.toml`, TypeScript bindings.
- Webview: `chat/chat-view.ts` (the header menu's run group), new `chat/task-environment.ts`, `chat/terminal.ts` (ports), CSS.
- Stored format: `CodeTask.environment` and `Repo.approvedConfig` (new fields with defaults; no migration, proposal rule). Copied files live in `<app local data>/task-files/<task id>/`.
- No network call. Linux, macOS and Windows alike.

## Out of scope

- Running the task's commands in a container (C1, R6.9): until then the shell, the external agent CLIs and the processes the user starts run on the computer without a sandbox (design, security note, residual risks).
- An `archive` script, a setup log as its own panel, "Corrigir com o agente" for failed tests, test result badges, detecting `npm test`/`cargo test` with no `cortex.json`, and importing `conductor.json`, `.cursor/worktrees.json` or `.claude/launch.json` (later R3 packages or follow-ups).
- Sharing dependencies between worktrees (`cp --reflink` of `node_modules`, shared caches).
- The `MAX_RUNNING` limit per task (report 08 §5.3 point 3) and the concurrency queue: R3.3.
- Per-repository settings stored by the app (the configuration is the committed or local `cortex.json`).
- Masking secrets in terminal output the model reads with `terminal_read`.

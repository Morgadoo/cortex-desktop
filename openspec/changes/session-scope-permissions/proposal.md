# Proposal: session-scope-permissions

## Why

Roadmap phase **R1 (Base)**, package R1.4. Report 02 §5.1 point 3 and §5.2 ("permissões calculadas por sessão ou agente, `Scope { roots, network, runtime }`") and report 08 §7 phase 0 ("deixar de acumular worktrees em `filesystem_allowed_roots`; raiz por conversa"). Today the folders the file and shell tools may use come only from the account's global settings, and the interface adds every Code folder, every worktree, every folder picked in the composer and every watched folder of a scheduled task to that global list. A folder given to one chat is therefore open to every chat, and the list only grows. R3 (Código: several tasks in parallel on worktrees) and R6 (Agentes) need each session to see only its own folders; the canonical vision makes R6 depend on this package.

## What Changes

- **A per-session scope.** Each turn computes a `SessionScope { roots, network, runtime }` from its chat (its Code folder or worktree, and folders added to that chat), its scheduled task (the watched folder) and its agent (whether its code may use the network), and passes it with every tool call. The file and shell connectors resolve paths against the session's roots plus the folders the user opened to every chat in Settings.
- **Folders given to one chat stay in that chat.** Choosing a Code folder, creating a worktree, adding a folder from the composer's + menu, and choosing a scheduled task's watched folder no longer write `filesystem_allowed_roots`. **BREAKING** (behaviour): a folder added from the composer is now readable in that chat only.
- **The backend checks a chat's folder.** A Code folder sent with a new chat is accepted only if the user approved it for Code work on this computer (a new `code_folders` setting, filled by the confirmation dialog of R0.7) or it is a git worktree of such a folder; anything else is refused.
- Settings → Permissions shows the global list as "Folders every chat can read", unchanged in content.
- No migration: folders already in the global list stay there until the user removes them.

## Capabilities

### New Capabilities

- `permissions/session-scope`: which folders, network access and runtime a chat, task or agent session may use, how they are computed, and how they are kept apart from other sessions.

### Modified Capabilities

None.

## Impact

- `src-tauri/crates/cortex-tools`: new `session_scope.rs`; `CallContext` (`registry.rs:29`) gains the scope; `Connector` (`registry/connector.rs:148`) gains a scoped invoke and readiness; dispatch passes the scope through.
- `src-tauri/src/tools/connectors/filesystem.rs`, `bash.rs`: resolve against session roots plus global roots.
- `src-tauri/src/chat/turn/`: new `scope.rs`; `turn/tools.rs` (`CallContext` at line 278), `engine/runner.rs` (`run_code` network, terminal folder).
- `src-tauri/src/chat/commands/code_commands.rs` (`chat_create_worktree` checks the source folder), `chat_send` request validation, a new `chat_add_chat_folder` command; `cortex-store` `Conversation` gains `folders`.
- `src-tauri/src/settings.rs`: `code_folders`.
- Interface: `chat/send.ts`, `chat/home-view.ts`, `chat/composer/pickers.ts`, `chat/composer/plus-menu.ts`, `pages/tasks.ts`, `settings/permissions.ts`; new strings in five languages.
- Coordinates with R0.6/R0.7 (folder name decoding, `.git` refusal, confirmation dialog), which touch `home-view.ts` and `send.ts` first.
- Security review required (T4).

## Out of scope

- Confining what a shell command can touch: the shell still runs on the host with the session folder as its working directory, after approval as today. Running it in a Podman container is R3 (decision C1).
- Per-domain network allow-lists and agent machines: R6 (decision C8). This change carries `network` in the scope and applies it only where a switch exists today (an agent's `code_network` for `run_code`).
- App artifact capabilities (report 09 §11.2): the bridge comes with R5/R6; `app-sandbox-offline` closes app networking meanwhile.
- The `chat_task_create` backend command, worktree lifecycle and cleanup: R3.
- Removing folders already in the global list.

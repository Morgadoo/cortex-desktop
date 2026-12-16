# Proposal: code-task-entity

## Why

Roadmap phase **R3 (Código)**, package R3.2. Source: report 08 §5.1–§5.2 (Repositório and Tarefa, the data model), §5.3 points 1 and 8 (creation, archive and restore), §7 phase 3, §8 (risks); report 02 §5.1 n.º 2 (business logic in the interface: `send.ts` makes the worktree; "this should be one backend command, `chat_task_create`").

After R3.1 a Code chat can work in a worktree, and the conversation records where it came from. But:

- **There is no unit of parallel work.** Nothing ties a branch, its worktree and its chat together, so nothing can list "the tasks of this repository", archive one, or bring one back. R3.3 (sidebar grouped by repository), R3.5 (environment per task), R3.6 (checkpoints), R3.8 (PR, merge, cleanup), R3.9 (board), R3.10 (external agent per task) and R3.11 (task artifacts) all hang off that unit.
- **The interface makes the worktree.** `send.ts` calls `chat_create_worktree` and then sends the first message with the new folder; the roadmap's R3 "Feito quando" asks that creating a task be one backend command and that the interface never touch permissions.
- **Worktrees land beside the repository** (`../<repo>-<slug>`), filling the user's projects folder with copies.

## What Changes

- **Repositório**: a git repository the user added to the Code pillar (main checkout path, name, default branch, remote). Commands `chat_repo_add`, `chat_repo_list`, `chat_repo_remove`. Adding accepts only a folder the user approved for Code work or just chose in the folder picker; removing is refused while the repository has active tasks and never touches its files or branches.
- **Tarefa** (`code_task_id`): repository, title, branch, worktree folder, base branch and commit, state (active or archived), linked conversations, snapshot of uncommitted work, created/updated. Commands `chat_task_create`, `chat_task_list`, `chat_task_archive`, `chat_task_restore`.
- **One command creates a task**: `chat_task_create(repo_id, title)` makes the branch `cortex/<slug>` and its worktree in an app-owned folder (`<app local data>/worktrees/<repo>/<slug>`, outside the repository and the user's folders), creates the task's conversation with that worktree as its Code folder, and so gives it the session scope of R1.4 (read, write and shell in its worktree, nothing in another task's). The page never names a folder or a permission.
- **Archive and restore**: archiving removes the worktree with R3.1's safe removal (warning for unsaved work, snapshot of uncommitted changes) and keeps the branch; restoring recreates the worktree from the branch and puts the snapshot back.
- **The R3.1 record moves into the Tarefa.** `Conversation.worktree` is replaced by `Conversation.code_task_id`. A chat started in an existing worktree joins that worktree's task, or a new one. The Changes panel's Branch mode and its "Remove worktree" action (now "Archive task") read the task.
- **The new-worktree switch on the Code home** creates a task through the new commands; `chat_create_worktree` and `chat_remove_worktree` are removed.
- **A minimal task list on the Code home**: repositories, their tasks (open, archive, restore), "New task", and adding a repository. R3.3 does the real grouping in the sidebar.
- Strings in five languages; counts through `plural()`.

## Capabilities

### New Capabilities

- `code/tasks`: repositories and code tasks, their commands, the app-owned worktree folder, archive and restore, the minimal list.

### Modified Capabilities

- `code/worktrees` (from R3.1, merged and not yet archived): the record lives in the task the conversation links to; "Remove worktree" archives the task, and a task can be restored.

`permissions/session-scope` is unchanged: a task's conversation has its worktree as Code folder, and the existing rule (a worktree git lists for an approved folder) grants it.

## Impact

- Rust: new `src/chat/toolkit/code/tasks.rs` (layer 1, `toolkit/`); `workspace.rs` (worktree in a given folder, record type), `worktrees.rs` (restore), `folders.rs`; `crates/cortex-store/src/store.rs` + `index.rs` (`code_task_id` replaces `worktree`); `turn/engine.rs` (one call); `commands/code_commands.rs`; `src/settings.rs` (the worktrees folder); `tools/connectors/filesystem.rs` and `turn/tools.rs` (the worktrees folder is not "Cortex's own data"); `handlers.rs`, `permissions/commands.toml` (generated).
- Webview: new `chat/code-tasks.ts`; `chat/home-view.ts`, `chat/send.ts`, `chat/changes.ts`; generated `core/generated/*`.
- Stored format: `chat/repos.json` and `chat/repos/<repo_id>/tasks/<task_id>.json`; conversations lose `worktree` and gain `codeTaskId`. No migration (proposal rule: no users yet).
- No network call: everything is local git. Linux, macOS and Windows alike.

## Out of scope

- Sidebar grouped by repository, status badges, live status events, queue and concurrency limit (R3.3); the board (R3.9); the Código pillar's own space and human mode labels (R3.4).
- Environment per task: `cortex.json`, `.worktreeinclude`, ports, `.env` copies, setup scripts (R3.5).
- Checkpoints (R3.6), line comments (R3.7), PR, merge, deleting branches, automatic cleanup, keeping the last N archived tasks and reconciliation of worktrees deleted by hand at start-up (R3.8).
- Agent per task and ACP `cwd` (R3.10); task artifacts (R3.11).
- `git fetch` before creating a task (a network call): the base is the default branch as it is locally. Choosing another base ("from my current HEAD") and a worktree inside the repository (`.worktrees/`) are later options.
- A repository as a Projeto with its notebook (report 08 §5.1; R4).
- Composer folders, agent and project chosen on the Code home for a task's first message: the task's conversation is created by the backend before the message and keeps only its worktree (as R3.1's worktree chats had no project).

# Proposal: code-task-sidebar

## Why

Roadmap phase **R3 (Código)**, package R3.3. Source: report 08 §5.4 (the Código sidebar: repositories as groups, tasks with a state badge), §5.3 point 3 (a limit on tasks running at once, with a queue) and §7 phase 3 (sidebar grouped by repository, state events, queue and concurrency limit).

After R3.2 a repository has code tasks, each with its worktree, branch and chat, but:

- **The sidebar does not know them.** The Código pillar lists "Sessions" as a flat list of chats with a working folder, so three tasks in two repositories read as three unrelated chats. Only the Code home's minimal list groups them.
- **Nothing says what a task is doing.** The user has to open each chat to see whether it is still working, waiting for an approval, or done with changes to look at. The R3 "Feito quando" asks for the states "A trabalhar", "Precisa de ti" and "Para rever" (R3.9's board shows the same states, so they belong to the backend, not to one view).
- **Nothing limits parallel work.** Each task's turn runs a model and, through `bash`, builds and tests; ten tasks sent at once would start ten. Report 08 asks for a configurable limit with a queue, enforced where turns start.

## What Changes

- **Task status**: the backend works out each code task's status: *Na fila* (queued, with its position), *A trabalhar* (its chat's turn is running), *Precisa de ti* (the turn waits for an approval or an answer, or the last run failed), *Para rever* (the last run finished and the worktree has changes or commits since its base), *Inativa*, *Arquivada*. How the last run ended is kept in the task (`lastRun`), so the badge survives a restart.
- **Live status events**: the backend emits `chat://code-task` with a task's status whenever its chat's turn is queued, starts, waits for an approval or a question, resumes, finishes, fails or is cancelled. A command returns every task's status for a window that opens later. No polling.
- **Queue and concurrency limit**: a new advanced setting, "Code tasks running at once" (Settings → Tools and access, default 3, 1 to 10). `chat_send` to a task's chat beyond the limit puts the turn in a first-in, first-out queue instead of starting it; it starts by itself when a running task's turn finishes, fails or is cancelled. Cancelling a queued turn takes it out of the queue. Chats that are not tasks are not limited.
- **The Código sidebar**: under Code, the tasks grouped by repository: each repository a collapsible header with its count of active tasks; each task its title and its status badge, the queue position on a queued one; archived tasks hidden behind a per-repository "Archived (n)" row. Code chats that belong to no task stay listed under "No repository". The Code home's list shows the same badges.
- **The open chat** of a queued task says it is waiting, with its place in the queue.
- Strings in five languages (European Portuguese with "tu"); counts through `plural()`; CSS on the design tokens.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `code/tasks`: adds task status, its events, and the queue with its limit.
- `shell/navigation`: the Code pillar's list is the tasks grouped by repository, plus the Code chats with no task.

## Impact

- Rust: new `src/chat/toolkit/code/task_runs.rs` (layer 1: statuses, deriving them from turn events, the queue); new `src/chat/turn/task_slots.rs` (layer 2: starting, queueing and finishing a task's turns); `toolkit/code/tasks.rs` (`CodeTask.last_run`, `TaskSettings` in `chat/code-tasks.json`); `turn/host.rs` (`TauriHost` reports a turn's events and approvals); `commands/conversations_commands.rs` (`chat_send`, `chat_cancel`); `commands/code_commands.rs` (three commands); `settings/schema.rs` (one setting, a `number` value type); `handlers.rs`, `permissions/commands.toml` (generated).
- Webview: new `shell/code-list.ts` (+ test); `shell/sidebar.ts`, `core/state.ts`, `shell/main.ts`, `chat/code-tasks.ts`, `chat/chat-view.ts`, `settings/permissions.ts`; generated `core/generated/*`; `styles/app/chat/code-tasks.css`.
- Stored format: `CodeTask` gains `lastRun`; new `chat/code-tasks.json`. No migration (proposal rule: no users yet).
- No network call; nothing leaves the computer. Linux, macOS and Windows alike.

## Out of scope

- The repository board with columns (R3.9); the Código pillar's own home and labels (R3.4).
- PR states and badges (PR aberto, Integrado, CI), cost and `+/−` on the row (report 08 §5.4's sketch), "Marcar como revisto": R3.8 and later.
- System notifications and a tray count when a task needs the user (report 08 §5.4 "Notificações"): the existing "reply ready" notification still fires; a task-specific one is later.
- Keeping the queue across a restart: a queued turn, like a running one, does not outlive the app.
- Limiting the terminal's `MAX_RUNNING` per task, or setup scripts (R3.5).
- External agents (ACP) as task runners (R3.10): their turns go through the same `chat_send` and so the same queue, but their own approval cards are not tracked as "Precisa de ti" yet.

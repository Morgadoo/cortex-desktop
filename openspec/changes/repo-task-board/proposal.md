# Proposal: repo-task-board

## Why

Roadmap phase **R3 (Código)**, package R3.9. Source: report 08 §5.4 ("Quadro do repositório": columns in the style of Vibe Kanban and Codex, cards with title, branch, time, `+/−` and quick actions) and §7 phase 5 (the Kanban board). The R3 "Feito quando" list asks: "O quadro mostra as tarefas em 'A trabalhar', 'Precisa de ti' e 'Para rever'".

After R3.3 every code task has a status worked out by the backend and sent live (`chat://code-task`), and the sidebar shows it as a badge on a row. With three or more tasks in one repository a list still makes the user read every row to know what to do next. A board puts the tasks in columns by what they need: the ones working, the ones waiting for the user, the ones to review, the ones done.

## What Changes

- **A board page per repository** (`pages/repo-board.ts`), opened from the repository's header in the Código sidebar and from its section on the Código home. Columns: **Na fila**, **A trabalhar**, **Precisa de ti**, **Para rever**, **Concluídas/Integradas**. Each column has its count; an empty one says so.
- **Columns come from the backend's status**: each task sits in the column of its `TaskActivity` (R3.3). The board has no drag and drop: the user cannot move a task to another column, because a column is what the task is doing, not a label the user sets. R3.8's pull request statuses (PR aberto, CI a falhar, Integrada, Órfã) have a column each worked out in advance (design D2).
- **Cards**: the title, the branch, the status badge (the same as the sidebar's), the time of the last activity, the change count of the last run (files, `+` and `−` lines) its pull request's number and CI state when it has one, and quick actions: open the chat, **Alterações** (the Changes panel) and the task's own actions (**Arquivar**; **Limpar** once merged; **Restaurar**/**Esquecer** for an orphan). Archived tasks are hidden behind a "Mostrar as n tarefas arquivadas" switch and then sit in Concluídas/Integradas with Restore in place of Archive.
- **Live, no polling**: the board redraws from the statuses the page already keeps, which `chat://code-task` updates; the change count travels in the same event.
- **Change count in the backend**: when a task's run ends, the backend counts the files and lines changed in its worktree since the task's base (committed and uncommitted, new files included) and keeps it with the run's end (`LastRun.changes`). The status event and `chat_task_states` carry the last run, so the board needs no extra call.
- **Keyboard**: the arrow keys move between cards (up and down in a column, left and right across columns), Enter opens the focused card's chat; one card at a time is in the tab order. Focus ring, `aria-label`s on cards, columns and actions, CSS on the design tokens.
- Strings in five languages (European Portuguese with "tu"); counts through `plural()`.

## Capabilities

### New Capabilities

- `code/board`: the repository's task board: columns, cards, live updates, archived switch, keyboard.

### Modified Capabilities

- `code/tasks`: the end of a task's run also records its change count, and the status event carries the last run.

## Impact

- Rust: `toolkit/code/task_runs.rs` (`ChangeCount`, `LastRun.changes`, `CodeTaskStatus.last_run`, `change_count`), `toolkit/code/tasks.rs` (`record_run` counts), `turn/task_slots.rs` (queue positions carry no last run). Regenerated `core/generated/ipc.ts`. No new command.
- Webview: new `pages/repo-board.ts` (the page) and `pages/repo-board-model.ts` (columns and keyboard moves, tested without a window, + test); `core/state.ts` (a `board` view and when each task's status last changed), `core/pillars.ts`, `shell/main.ts` (route and event), `shell/code-list.ts` (board button on the repository header), `chat/code-tasks.ts` (board button on the Código home), `chat/code-status.ts` (last run from the event); new `styles/app/pages/repo-board.css`.
- Stored format: `LastRun` gains `changes`. No migration (no users yet).
- No network call; nothing leaves the computer. Linux, macOS and Windows alike.

## Out of scope

- The "Lista | Quadro" toggle of report 08 §5.4: the sidebar and the Código home are the list.
- Agent or model, cost, test and CI badges on cards (cost: R3.10 reports it for external agents; CI: R3.8 adds its statuses, which this board places).
- Quick actions Parar, Criar PR and Merge (R3.8 owns PR actions; stopping is in the chat).
- "Nova tarefa" with N variants (`models/arena.rs`, decision A3), the repository's notebook and environment settings on the board.
- Changing a task's state by dragging, or any user-set column.
- Recounting changes the user makes by hand between runs: the count is the last run's.

# Design: repo-task-board

## Context

On `master` at `99b515f` (R3.1–R3.7 merged; R3.3's and R3.5's changes not yet archived):

- `toolkit/code/task_runs.rs` (layer 1) works out a task's `TaskActivity`: `Queued { position }`, `Running`, `NeedsYou { reason: Approval | Question | Failed }`, `ToReview`, `Idle`, `Archived`. A task keeps `last_run: Option<LastRun { end, at }>`, written by `tasks.rs → record_run` when a turn ends. `CodeTaskStatus { task_id, activity }` is what `chat_task_states` returns and `chat://code-task` carries (`turn/task_slots.rs → announce`, `announce_queue`).
- The page keeps `state.repos`, `state.codeTasks` and `state.taskStatus` (task id → activity) (`chat/code-status.ts`); `shell/main.ts` applies each `chat://code-task` event (reloading the tasks when the event names an unknown one). `badge(activity)` gives a status's label, tooltip and tone; `taskBadge(task)` draws it.
- The sidebar (`shell/code-list.ts`) draws each repository as a header button that folds, and its tasks; the Código home (`chat/code-tasks.ts`) lists each repository in a section with "New task" and remove, and its tasks with Archive or Restore (`archiveTask`, with R3.1's warnings).
- The Changes panel is a dialog, `chat/changes.ts → openChanges(conversationId, folder, onRemoved)`.
- Views are a union in `core/state.ts` (`home`, `agent`, `chat`, `compare`, `page`); `shell/main.ts → viewKey`, `renderMain` pick the view object; `core/pillars.ts → pillarOf` says which pillar a view belongs to.
- R3.8 (`task-pr-merge-cleanup`, merged at `c15ce88` while this change was being built; this branch is rebased on it) adds `TaskActivity::PrOpen { ci: CiState }`, `Merged`, `Orphan`, `TaskState::Orphan`, `CodeTask.pr` and `merged`, the Code home's Restore/Forget (orphan) and Clean up (merged) actions, and `task-pr.ts → ciSummary`.

## Goals / Non-Goals

**Goals:** one board per repository, its columns read from the backend's statuses, live from the events the page already receives, with cards that say what changed and offer the three common actions, usable from the keyboard.

**Non-Goals:** see the proposal's Out of scope.

## Decisions

### D1. The change count (`toolkit/code/task_runs.rs`, layer 1)

```rust
pub struct ChangeCount { pub files: u32, pub additions: u32, pub deletions: u32 }
pub struct LastRun { pub end: RunEnd, pub at: DateTime<Utc>, #[serde(default)] pub changes: Option<ChangeCount> }
pub struct CodeTaskStatus { pub task_id: String, pub activity: TaskActivity, pub last_run: Option<LastRun> }
```

`change_count(dir, base) -> Option<ChangeCount>`: `git diff --numstat <base>` in the worktree (the base against the working tree: commits and uncommitted changes to tracked files, so a file changed then committed counts once) plus `git ls-files --others --exclude-standard` (new files: one file each, their lines as additions, binary or unreadable as 0). `None` when git fails (no worktree, base gone). Binary files in numstat (`-\t-`) count as a file with no lines.

`record_run` stores it beside `end` (also for a failed run: what it changed is still there). Worked out at the end of a run only, on the blocking thread that already runs `has_work`: two more git calls per run, none while the board is open. A change the user makes by hand between runs is counted at the next run's end (accepted: the board says "last run" in the tooltip).

`status_of` fills `last_run` from the task; `announce_queue` sends `None` (a queue position does not change the last run). The page therefore treats `lastRun: null` in an event as "unchanged", never as "erased": a `last_run` once set is only ever replaced.

No new command: the board reads what `chat_task_list`, `chat_task_states` and the event already give.

### D2. Columns (`pages/repo-board-model.ts`, pure)

```ts
type Column = 'queued' | 'working' | 'needsYou' | 'toReview' | 'done';
function columnOf(activity: TaskActivity): Column
```

| Activity (R3.3) | Column |
|---|---|
| `queued` | Na fila |
| `idle` | Na fila |
| `running` | A trabalhar |
| `needsYou` (approval, question, failed) | Precisa de ti |
| `toReview` | Para rever |
| `archived` | Concluídas (shown only with the switch on) |

An inactive task (never run, or its last run changed nothing) sits in **Na fila**: nothing is running and nothing waits for review, so the next step is the user's message; its badge ("Inativa") tells it apart from a queued turn ("Na fila · 2").

**R3.8's statuses.** `columnOf` is an exhaustive `switch` over `activity.kind` (its `default` takes a `never`), so a status kind added later is a type error until it has a column. R3.8's columns:

| Activity (R3.8) | Column | Why |
|---|---|---|
| `prOpen { ci: none \| running \| passing }` ("PR aberto", "CI a correr", "CI passou") | Para rever | The work waits for a review, by the user or on the forge |
| `prOpen { ci: failing }` ("CI a falhar") | Precisa de ti | The user has to act ("Corrigir CI") |
| `merged` ("Integrada") | Concluídas | Done; always shown, not behind the archived switch |
| `orphan` ("Órfã") | Precisa de ti | The user restores or forgets it |

The column header reads "Concluídas/Integradas" so that it holds archived tasks now and merged ones after R3.8 without a rename (report 08 §5.4's *Integrado* column folds into it; its *PR aberto* column folds into Para rever, since a board of six columns does not fit beside the sidebar at 1280 px).

**No drag and drop.** A column is a status the backend works out from what the task's turns do (and, after R3.8, from the forge); there is no state the user could set by dropping a card, and a dropped card would jump back at the next event. Moving a task is doing the thing: answering it, reviewing it, archiving it.

`boardColumns(repoId, tasks, statuses, showArchived) -> Record<Column, CodeTask[]>`: the repository's tasks (active ones; archived ones only when `showArchived`), each in its column; inside a column the most recent activity first (D4). `archivedCount(repoId, tasks)` for the switch's label.

### D3. Keyboard (`pages/repo-board-model.ts`, pure)

`moveFocus(lengths: number[], at: { col, row }, key) -> { col, row } | null` over the columns' card counts:

- ArrowUp / ArrowDown: the previous / next card in the column, stopping at the ends.
- ArrowLeft / ArrowRight: the nearest column in that direction that has cards, at the same row or its last card.
- Home / End: the first / last card of the column.
- Anything else: `null` (the key is not the board's).

The page uses a roving `tabindex`: one card (the last focused, else the first) has `tabindex=0`, the rest `-1`; Tab enters the board at that card and leaves it. Enter (or Space) on a card opens its chat. The action buttons inside a card are reached with Tab from the card; arrow keys on them do nothing (they belong to the card's own controls). After a redraw the card with the focused task id gets the focus back, so a live update does not throw the user out of the board.

### D4. Last activity

The newest of the time the page last received a status for the task (`state.taskSeen`, set in `applyTaskStatus`, in memory), its `lastRun.at` and its `updatedAt`. Shown as the time of day for today and as "Yesterday" / "n days ago" otherwise (`core/clock.ts`), so the label does not go stale while the board is open and no timer runs.

### D5. The page (`pages/repo-board.ts`)

- View `{ kind: 'board'; repoId: string }` in `core/state.ts`; `viewKey` `board:<repoId>`; `pillarOf` → `code`; `renderMain` builds a `RepoBoardPage`. A repository removed while its board is open shows an empty state with a way back to the Código home.
- Header (`pageHeader`): the repository's name (`no-translate`), its path and default branch, actions "New task" (`code-tasks.ts → newTask`) and the switch "Show the n archived tasks" (`aria-pressed`, in memory per board; "No archived tasks", disabled, when there are none).
- Five columns in a grid (`role="list"` per column with `aria-label` "Na fila, 2 tarefas"; headers with the count). An empty column shows a short muted line.
- Card (`role="listitem"`, `tabindex`, `aria-label` "<title>. Status: <badge label>"): title (`no-translate`), branch (monospace, `no-translate`), when the task has a pull request a line with its number and `ciSummary` (the CI sub-badge: "2 checks running", "1 check failing"…), then the badge (`taskBadge`), last activity and the change count ("3 ficheiros +40 −7", through `plural()`; nothing when there is no count or it is zero), and actions: open the chat (icon button), "Changes" (`openChanges(chat, task.title, refresh)`, active tasks only) and the task's own actions from the Code home, shared as `code-tasks.ts → taskActions`: Archive; Clean up and Archive once merged; Restore when archived; Restore and Forget for an orphan.
- `update()` (called on every `changed()`) redraws only when what the board shows changed: a signature of the repository's tasks, their statuses and last runs, the switch. `chat://code-task` → `applyTaskStatus` → `changed()` → the board moves the card. No timer, no polling.
- Opened from: the repository header in the sidebar (`shell/code-list.ts`: a small board icon button beside the count; the header keeps folding; the header shows as current while its board is open) and the Código home's repository section (`chat/code-tasks.ts`: "Board" button).
- CSS in new `styles/app/pages/repo-board.css` (added to `order.txt`), colours and radii from tokens; the focus ring is the app's `:focus-visible` outline. Columns scroll horizontally below about 1100 px.
- Layer: `pages/` (full pages); it imports `chat/code-status.ts` and `chat/code-tasks.ts`, as other pages import `chat/` modules; `shell/` imports the page.

### D6. Approval and sandbox

Nothing new runs for a model. The only new process calls are D1's two read-only git calls, with fixed arguments, in the task's own worktree (a folder from the task record), at the end of a run, beside R3.3's. The board's actions are existing commands behind existing confirmations (`chat_task_archive` with R3.1's warnings, `chat_task_restore`, `chat_task_create`).

### Platforms

Nothing depends on the platform: git through the same helper as the rest of `toolkit/code/`, the page in the webview. Linux, macOS and Windows alike.

## Risks / Trade-offs

- **The count is the last run's**: a hand edit shows at the next run. Counting on every board render would run git per card per event.
- **Inactive in "Na fila"**: a never-run task and a queued one share a column; the badge separates them. A sixth column for inactive tasks would push the board past the window's width.
- **Conflict with R3.8** in `task_runs.rs` (both touch `LastRun`, `resting` and the tests) and `code-status.ts`: small, and the exhaustive `columnOf` makes the missing columns a type error rather than a silent miss.

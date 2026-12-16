# Design: code-task-sidebar

## Context

On `master` at `5332185` (R3.1, R3.2 and R3.7 merged):

- `toolkit/code/tasks.rs` keeps `Repo` and `CodeTask` (`TaskState::{Active, Archived}`) in `chat/repos.json` and `chat/repos/<repo>/tasks/<task>.json`; `chat_task_list` returns them. A task's first conversation is its own chat; `Conversation.code_task_id` (and `ConversationSummary.codeTaskId`) links a chat to its task.
- `chat_send` (`commands/conversations_commands.rs`) checks the request, registers the turn with `ChatState::begin` (one turn per conversation; `is_running` is true from here) and spawns `engine::run_turn`, which builds a `TauriHost`, emits `Started`, runs the turn and always emits `Done` or `Error` last. `chat_cancel` flips the turn's cancel channel.
- Every event of a turn goes through `Host::emit` (`TauriHost::emit` → `base/events.rs → emit`). An `ask_user` question is `ChatEvent::Question` and its answer ends with the tool's `ToolEnd`. Approvals go through `Host::approve` (eight call sites in the engine and its handlers), which for the app is `base/approval.rs → request_approval_because`: it emits `tool:approval_request` without naming the conversation.
- The sidebar (`shell/sidebar.ts`) lists, for Code, `renderConversations('sessions')`: the chats with a working folder, flat, by date. The Code home has R3.2's list (`chat/code-tasks.ts`), which loads repositories and tasks itself.
- Settings: `settings/schema.rs` declares every setting (section, level, value type: switch, choice, text, group, action); `settings/cards.ts` draws each by id. Tools and access (`permissions.ts`) is an advanced section.

## Goals / Non-Goals

**Goals:** one status per task, worked out in the backend from what its turns do, so the sidebar now and R3.9's board later show the same thing; events that carry it live; a limit on task turns running at once, enforced where turns start, with a FIFO queue; the Código sidebar grouped by repository.

**Non-Goals:** see the proposal's Out of scope.

## Decisions

### D1. The status (`toolkit/code/task_runs.rs`, layer 1)

```rust
pub enum Waiting { Approval, Question, Failed }            // why a task needs the user
#[serde(tag = "kind")]
pub enum TaskActivity {
    Queued { position: u32 },   // 1 = next to start
    Running,                    // A trabalhar
    NeedsYou { reason: Waiting },// Precisa de ti
    ToReview,                   // Para rever
    Idle,                       // Inativa
    Archived,                   // Arquivada
}
pub struct CodeTaskStatus { pub task_id: String, pub activity: TaskActivity }
pub enum RunEnd { Changes, NoChanges, Failed }
pub struct LastRun { pub end: RunEnd, pub at: DateTime<Utc> }
```

All exported with ts-rs (`CodeTaskStatus`, because `TaskStatus` is already the scheduled tasks' type in `ipc.ts`). `CodeTask` gains `last_run: Option<LastRun>` (`lastRun`), written when a task's turn ends.

A task's status is its **live** state while one of its turns is queued or running, else its **resting** state:

- live: queued → `Queued { position }`; running and waiting for an approval or an answer → `NeedsYou { Approval | Question }`; running → `Running`. With two chats of one task busy, the most urgent wins (needs you, then running, then queued).
- resting: `Archived` when archived; else by `last_run`: `Changes` → `ToReview`, `Failed` → `NeedsYou { Failed }`, `NoChanges` or none → `Idle`.

A failed run reads as "Precisa de ti" because the user has to act (retry, or look at the error); the badge's tooltip says it failed. "Para rever" lasts until the next run starts or the task is archived: R3.8's pull request states take over from it later.

`RunEnd` at a turn's end: `Failed` when the turn emitted `Error`; else `Changes` when the worktree has uncommitted changes (`git status --porcelain`) or commits since its base (`git rev-list --count <base>..HEAD`), `NoChanges` otherwise. A cancelled turn is judged the same way: what it changed is still there to review.

### D2. Status from a turn's events

`task_runs::signal(&ChatEvent) -> Option<Signal>` turns the events a turn already emits into status changes:

| Event | Signal |
|---|---|
| `Started` | running (clears any wait) |
| `Question` | waiting: question |
| `ToolEnd` | resumed (the question was answered, or a tool after an approval ended) |
| `Error` | failed (the turn ends next) |
| anything else | none |

Approvals have no `ChatEvent` and their card does not name the chat, so the turn's host reports them: `TauriHost` gains the conversation of the turn it runs (`TauriHost::turn(app, request)`, used by `run_turn`), and its `approve` sends *waiting: approval* before asking and *resumed* after the answer. The eight call sites are unchanged. A sub-agent's approval, asked through its parent's host, marks the parent's task: that task is the one waiting.

`Runs::observe(conversation, signal)` applies a signal to the running entry of that conversation and says whether the task's status changed, so only changes are emitted. Chats that are not task turns have no entry, and the lookup is one map read under a lock per event (text deltas map to no signal and skip it).

### D3. The queue (`toolkit/code/task_runs.rs`, layer 1)

`Runs<T>` holds the running task turns (conversation → task, wait, failed) and a `VecDeque` of queued ones (conversation, task, `T`), generic over what a queued turn needs to start so it is tested without a window:

- `admit(conversation, task, limit, item) -> Option<T>`: when fewer than `limit` turns run and none waits, the turn runs and `item` comes back to be started; otherwise it joins the back of the queue.
- `end(conversation, limit) -> (Option<Ended>, Vec<Started<T>>)`: the turn leaves; queued turns start from the front while there is room.
- `pump(limit) -> Vec<Started<T>>`: the same, after the limit was raised.
- `withdraw(conversation) -> Option<(task, T)>`: a queued turn leaves the queue.
- `live(task)` and `queued()` give the live state and every queued task's position for D1.

One slot is one task turn, from start to `Done`/`Error`, including the time it waits for the user: a turn waiting for an approval still holds its worktree, model and shell, and freeing its slot would let a third task start and then two resume at once. A task with two chats busy takes two slots.

### D4. Starting, queueing and ending a task's turn (`turn/task_slots.rs`, layer 2)

The `Runs<Pending>` (with `Pending = (TurnRequest, cancel receiver)`) lives in `ChatState` as its own part type, `TaskSlots` (no new static).

- `chat_send` keeps its checks and `ChatState::begin` (so a second message to a queued chat is refused as "already answering", `is_running` is true, and archiving the task is refused) and then calls `task_slots::send(app, request, cancel)` instead of spawning `run_turn` itself. `send` loads the conversation: not linked to an active task → spawn `run_turn` as before. Otherwise it reads the limit (D5) and `admit`s the turn: started, or queued with the positions emitted.
- A started task turn is spawned as `run_turn(...)` followed by `finished(app, conversation)`: `end` frees the slot and starts the queued turns that now fit, the remaining positions are emitted, then on a blocking thread the `RunEnd` is worked out (D1), saved in the task's `last_run`, and its status emitted. Every way a turn ends (done, error, cancelled, an early routing error) returns from `run_turn`, so every one frees the slot.
- `chat_cancel` first asks `task_slots::cancel`: a queued turn is withdrawn, `ChatState::finish` releases the conversation, `ChatEvent::Done { cancelled: true }` lets the page clear its pending reply, and positions are emitted. A running turn is cancelled as before, and frees its slot when it returns.
- `TauriHost::emit` passes each event to `task_slots::observe` (D2); `approve` to `task_slots::waiting`.

The queue is in memory: like a running turn, a queued one does not outlive the app (the message was not saved yet; the page keeps it as typed text only until it reloads). The limit is read at each admission and end, so a lower limit lets running turns finish and starts nothing until there is room; a higher one starts queued turns at once (`chat_task_set_settings` pumps).

Events: `chat://code-task` with a `CodeTaskStatus`, emitted on every change of a task's status: admitted (running or queued), a position moving, a signal that changes the status, the turn's end with its resting status, a queued turn withdrawn, and archive, restore and create (`task_slots::announce`).

### D5. The setting

`TaskSettings { max_running: u32 }` (default 3, kept between 1 and 10) in `chat/code-tasks.json` through `SettingsFile::sealed`; commands `chat_task_settings` and `chat_task_set_settings`. Three: two tasks working and one more being reviewed is the common case in report 08 §3.A's tools, and each running task can be building and testing.

Schema: `code-tasks-at-once`, section Tools and access, **advanced**, label "Code tasks running at once", value `Number { default: 3, min: 1, max: 10 }` (a new `SettingValue` variant; the schema test checks the default against `TaskSettings::default()`). Advanced per the project rule: the default suits everyone, and only someone running many tasks on a large machine changes it. The card is a number field in `settings/permissions.ts`, next to Terminal.

### D6. Commands

New, in `commands/code_commands.rs`, thin, `pub(crate)`: `chat_task_states() -> Vec<CodeTaskStatus>` (every task's status, for a window that opens or reloads), `chat_task_settings()`, `chat_task_set_settings(settings)`. Changed: `chat_send` and `chat_cancel` (D4); `chat_task_create`, `chat_task_archive`, `chat_task_restore` announce the new status. Run `python3 scripts/generate-commands.py` (they join the code commands' permission, main window only) and `LC_ALL=C bash scripts/generate-types.sh`.

Sandboxing: nothing here runs a command for the model or grants access. The only git calls are the two read-only ones of D1, with fixed arguments, in the task's worktree (a folder from the task's record).

### D7. The page

- `core/state.ts`: `repos`, `codeTasks` and `taskStatus` (task id → `TaskActivity`).
- New `chat/code-status.ts` (what the sidebar and the Code home share, and what is tested without a window; `chat/` cannot import `shell/`) and new `shell/code-list.ts` (the drawing):
  - `loadCodeTasks()`: `chat_repo_list`, `chat_task_list`, `chat_task_states` into the state; called at start, after the conversations change, and by the Code home's list after each action.
  - pure `groupCodeList(repos, tasks, conversations)`: one group per repository, in the order added, with its active tasks (newest first) and its archived ones; and the loose Code chats (working folder, not archived, no project or agent, and no known task), as the list had them.
  - pure `activityOf(task, statuses)` (the status received, else the task's own resting state) and `badge(activity)` (label, tooltip, CSS class).
  - `renderCodeList()`: heading "Tasks" with "New session"; each repository a button-like header (chevron, name, count of active tasks, `aria-expanded`), folded state kept per device (`core/prefs.ts`, `cortex.codeFolded`); under it each task's row: title (opens its first chat; `no-translate`), badge, the running dots; its other chats nested; a closing "Archived (n)" row that shows the archived tasks of that repository. Then "No repository" with the loose chats, and the existing "Archived" chats link.
- `shell/main.ts`: listens to `chat://code-task`, sets the status, and reloads the tasks when the status names a task it does not know.
- `shell/sidebar.ts`: Code's list is `renderCodeList()`; `renderConversations` keeps only the Chat pillar's case.
- `chat/code-tasks.ts`: writes what it loads into the state (so the sidebar follows) and shows the same badge on each row.
- `chat/chat-view.ts`: while the open chat's task is queued, a line above the composer says it waits and its place, with "Cancel" (`chat_cancel`).
- CSS in `styles/app/chat/code-tasks.css`, colours from tokens: running `--accent`, needs you `--warning`, to review `--success`, the rest `--text-secondary`.
- New strings in the catalogue and in pt (European, "tu"), es, fr, de, ar; the count on a header and the archived row through `plural()`.

### Platforms

Nothing here depends on the platform: the git calls use the same helper as the rest of `toolkit/code/`, the settings file and events are the app's own. Linux, macOS and Windows alike.

## Risks / Trade-offs

- **A slot held while waiting for the user** (D3): with the limit at 1, a task stuck on an approval holds up the queue. The badge says "Precisa de ti" and the queued task shows its place, so the cause is visible; cancelling or answering frees it.
- **Queue lost at quit** (D4): accepted, as for running turns; the queued message was not yet saved.
- **"Para rever" is coarse**: any change or commit since the base after a run counts, including changes the user made by hand. Good enough until R3.8 adds pull request states.
- **External agents' approvals** (ACP) are asked outside `Host::approve`, so their task reads "A trabalhar" while it waits; R3.10.

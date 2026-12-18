## Context

A code task's status is worked out by the backend (`chat/toolkit/code/task_runs.rs`): `Runs` folds the chat's events into `TaskActivity` and `task_slots.rs` sends `chat://code-task`. Approval cards come from two paths: the chat's approval mode (`chat/base/approval.rs`, through `TauriHost::approve_why`, which reported waiting) and the connectors' untrusted-content gate (`tools/approvals.rs::InteractiveApprovalGate`, which did not). The window drew each view's labels on its own: `code-status.ts`, `repo-board-model.ts`, `activity-model.ts`, `sidebar.ts`.

## Decisions

**D1. The window owns the vocabulary; the backend keeps its statuses.** `TaskActivity` stays as it is on the wire (generated types, events, tests). `core/work-state.ts` maps it to six work states (`codeTaskState`), with each state's word and meaning; every view takes its labels and tooltips from there. "Inactive" disappears: a task that never ran is Na fila, one that ran without changes is Concluída. A failed run and an orphan are Interrompida. An open PR is Para rever whatever its CI says: its badge shows the CI, and "Precisa de ti" stays for what waits for an approval or an answer.

**D2. Waiting is a count of open cards.** `Running` holds the number of approvals waiting and whether a question waits. `Signal::Waiting(Approval)` adds one, `Signal::Resumed` (one card answered) takes one, a new step clears both, a tool's end clears only the question. Before, one `ToolEnd` of a parallel call, or one answer of two cards, set the task back to working. Approval comes before question in the status.

**D3. The gate marks the task through a guard.** `task_slots::UserWait` signals waiting when it is made and resumed when dropped, so every way out of the gate (answer, cancel, timeout, error) ends the wait. `tools/` may call `chat::task_slots`, which `scripts/check-layers.py` allows.

**D4. The gate waits as long as the chat's cards.** Its 120-second timeout was the likely cause of the demo's "tool call not approved": a card left open while the person worked in another task was refused at two minutes. It now waits `APPROVAL_WAIT` (15 minutes), the chat's own. No view change answers a card: cards are answered only by their buttons, cancel, or the turn's stop.

**D5. Each chat keeps its model and mode.** The model picked in a saved chat is written to the conversation (`chat_set_conversation` with `model`) and the composer shows it when the chat opens (`composerModel`); in a new chat it becomes the default model. The Code mode is kept per chat in the window's storage (`cortex.chatModes`), the device's mode staying the one new chats start with. Deviation from the brief: the demo showed the mode had the same fault as the model (picking "Asks before editing" in one task made the Automatic tasks ask for edits), so it is fixed here.

**D6. Automatic asks 0 times inside the sandbox, verified.** In the demo's first round the Haiku task in Automatic edited two files and ran the tests with no card; in the third round two Automatic tasks that had read shell output edited files with no card, while only the task set to "Asks before editing" waited. The untrusted-content gate is already answered for a code task's file calls and sandboxed commands in Automatic (`task_commands::sends_nothing`, `dogfood-fixes-1`); the cards seen in the second round came from D5's fault, not from the gate.

**D7. Slugs transliterate.** `support/names.rs::slug` maps Latin-1 and Latin Extended-A letters to plain ones (`plain_latin`); other scripts still drop out, as before, and the name falls back as it did.

**D8. Same-file notes are read when Changes opens.** `overlaps.rs` lists the changed files of each other active task of the repository (`git diff --name-only base` plus untracked files) and intersects them with this task's. It runs in `spawn_blocking`, only for a task's Changes, never on a timer. The note is informational (an `info` icon, muted text), never a block.

**D9. A waiting notice from the status event.** `shell/main.ts` compares a task's status before and after each event (`startsWaiting`): a toast when the task is not the chat on screen, and `chat_notify` when the window is unfocused and finish notifications are on, so it follows the existing setting.

**D10. Thinking folds.** The raw text of a reasoning step goes in a closed `<details>`; a group of only thoughts is not opened as the live tail. Which ones the person opened is remembered while the chat is open.

## Risks / Trade-offs

- A per-chat mode lives in the window's storage: another computer, or a cleared cache, starts each chat with the default mode. Acceptable: the default is Automatic, and the backend's checks are the same in every mode.
- The same-file check costs a `git diff` per active task of the repository when Changes opens; repositories with many tasks are capped by the task limit and archiving.

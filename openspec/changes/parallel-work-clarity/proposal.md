## Why

Roadmap phase **R6** (Agentes), package R6.26 `parallel-work-clarity`, from the owner's parallel demo of 18/12: four code tasks and a routine running at once, on `local/mistral-5-nano` and one task on `claude-haiku-5-5`. The demo showed the app could not be trusted to say what was going on:

- Picking a model in one task changed it in another task; so did picking a mode, which made Automatic tasks show edit cards.
- A task waiting for an approval still read "A trabalhar": the connectors' untrusted-content card did not mark the task, and two cards open at once, or another call ending beside them, flipped it back.
- That card waited 2 minutes, so a task left waiting while the person worked in another task came back "tool call not approved".
- Each view used its own words: "Na fila" next to "Inativa", Activity put work to review under "Precisa de ti", the Agents badge counted reviews, and a routine run started by hand was called "Execução agendada".
- Branch names lost accented letters ("adicionar-fun-o-de-iva"); long names were cut with no tooltip; the queue said nothing about its limit; a reasoning model's raw thinking filled the chat; model lists read "Profiles · Fast" in every language.
- Two tasks changing the same file found out only when merging.

## What Changes

- **One vocabulary for work**, defined once (`core/work-state.ts`): Na fila, A trabalhar, Precisa de ti (an approval or an answer only), Para rever, Concluída, Interrompida. The sidebar badges, the board's columns, the Code page and Activity use it, and every badge, column and group heading has a tooltip that says what it counts.
- **A task waits while any card is open.** Every approval card counts for its task, whichever path asked (the chat's mode or the untrusted-content gate); the task is "Precisa de ti" until the last one is answered. The gate waits as long as the chat's own cards (15 minutes), so changing view never answers a card.
- **A background task that starts waiting says so**: a toast when it is not on screen, and a system notification when the window is not focused and finish notifications are on.
- **Each chat keeps its own model and mode.** A model or mode picked in a chat is that chat's; one picked on a home is the one new chats start with.
- **Activity has four groups**: Precisa de ti, A trabalhar, Para rever, Terminado (completed and interrupted). The Agents badge counts only what needs the person.
- **Names**: branch and folder names turn accented Latin letters into plain ones (á→a, ç→c, ß→ss); truncated names have a tooltip; the queue's badge says its place, the limit and where to change it; a routine's run is "Execução da rotina".
- **Thinking folds**: a reasoning model's raw thinking stays closed until opened.
- **Model lists translate**: profiles read "Rápido (perfil)", the automatic choice "Automático".
- **Two tasks, one file**: a task's Changes says, calmly and without blocking, "Esta tarefa e «X» mudaram o mesmo ficheiro: …".
- **A new task opens its chat.**

## Capabilities

### Modified Capabilities

- `code/tasks`: one vocabulary; waiting while any card is open; per-chat model and mode; a waiting notice; transliterated names; same-file notes; queue explanation; badges renamed.
- `code/board`: columns are the work states; failing CI stays in Para rever; Interrompida shows only when it holds a task.
- `agents/needs-you-list`: four groups; "Needs you" holds only approvals and answers.
- `chat/simple-mode`: a reasoning model's raw thinking is folded.

## Impact

- Rust: `chat/toolkit/code/task_runs.rs` (count of open cards), `chat/turn/task_slots.rs` (`UserWait`), `tools/approvals.rs` (gate marks the task, 15-minute wait), `chat/base/approval.rs`, `support/names.rs` (transliteration), `chat/toolkit/code/overlaps.rs` (new), `workspace.rs`, `code_commands.rs`, `conversations_commands.rs` and `commands.rs` (a chat's model).
- Window: `core/work-state.ts` (new), `chat/code-status.ts`, `pages/repo-board*.ts`, `pages/activity*.ts`, `shell/sidebar.ts`, `shell/code-list.ts`, `shell/main.ts`, `core/state.ts`, `core/models.ts`, `chat/composer/*`, `chat/changes.ts`, `chat/transcript.ts`, `core/model-list.ts`; translations in pt, es, fr, de, ar.
- e2e: new `parallel` journey in CI; the mock model learns `[mock:command]` and `[mock:slow]`.
- No new dependency, network destination or process-wide static. `chat_set_conversation` takes an optional `model`.

## Out of scope

- A per-chat mode stored by the backend (it stays per device, in the window, as the default mode was).
- Blocking or merging help when two tasks change the same file: the note only informs.
- Desktop notifications for a waiting task while the window is focused (the toast covers it).

## Why

Roadmap phase **R4 (Projetos)**, new package R4.9 `project-tasks`, added to `docs/plano-de-implementacao.md` from the UX audit of 17/12 and on the owner's request. The owner's focus is the personal app: an agent that helps one person manage their day-to-day projects, simple by default.

Two findings of that audit:

- **U3-03 (grave):** "um Projeto não tem tarefas, estado ou próximo passo; é uma pasta de chats com Caderno, Decisões, Ficheiros e Memórias." Someone who uses the app to run their projects has nowhere to write what there is to do, and nothing on the page says what comes next.
- **U1-08 (grave):** asking a chat for a "lembrete" creates a scheduled AI task ("executa instruções", "chega como uma nova conversa", "Correr agora") that lives in Agentes › Agendado. The person expected a notification at 9:00, not an agent run, and cannot find it again.

Report 08 §4 gives a project shared knowledge (notebook, decisions); it has no notion of work to do. This change adds the smallest one that makes a project feel alive without turning the app into a project-management suite.

## What Changes

- **Tasks in a project.** A task has a title, is done or not, and may have a day it is due, a reminder time and a note. No subtasks, priorities, tags, assignees, recurrence or board (see the design for what the research said).
- **"Próximo passo".** At most one task per project is its next step. The person picks it; the assistant may only *suggest* one, which the person accepts or dismisses. Completing the next step clears it.
- **Project state:** ativo, em pausa or concluído, set in the project's settings and shown on the project page and the Projects list.
- **A Tarefas tab**, first on the project page and where a project now opens: the next step on top, a field that adds a task with Enter, the open tasks (Space toggles), the done ones folded. The Projects list shows each project's next step and state.
- **Tasks outside a project** ("As tuas tarefas"): the same list, on top of the Projects page, for what belongs to no project, standalone reminders included.
- **The assistant reads and changes tasks through tools:** `list_todos`, `add_todo`, `complete_todo`, `update_todo`, `propose_todos` and `delete_todo`. Adding, completing and changing never ask and show in the chat with **Undo**; deleting follows the approval mode (an approval card in Ask, refused in Plan and in unattended runs). A suggestion of the next step is never applied by the model.
- **From a chat:** "transforma isto em tarefas" makes the model call `propose_todos`; the tasks show in the chat as a card, each with a tick, and enter the list only when the person accepts them (as decisions do in "Para rever").
- **Reminders that only notify.** A task with a reminder time shows a desktop notification at that time, once, with no model call. One missed while the app was closed shows once at the next start, marked as late. "Lembra-me…" in a chat now creates such a task (`add_todo` with `remind_at` or `remind_in_minutes`), not a scheduled agent task; `schedule_task` is described as "the assistant does work later".
- **Storage:** one `task-list` artifact per project (and one for the person's own list) in the sealed artifact store, every change a version. The envelope's type vocabulary gains the internal type `task-list`.
- **Hoje.** A read API (`chat_tasks_overview`, `core/tasks.ts`) gives "tasks due today or overdue", "today's reminders" and "the next step of each active project". The Hoje start screen (package `today-home`, merged while this was built) adopts it with a small change: such tasks join its "Today" section, and "Active projects" shows each project's next step and leaves out paused and finished projects.
- A per-device preference, behind advanced options: whether a project opens at Tarefas (default) or at the Caderno.
- Strings in five languages (pt with "tu", plural forms); CSS on tokens only.

## Capabilities

### New Capabilities

- `projects/project-tasks`: tasks, the next step, the project's state, the Tarefas tab, the person's own list, the tools, proposals from a chat, reminders, and the overview.

### Modified Capabilities

- `projects/project-page`: six tabs with Tarefas first; a project opens at Tarefas unless the person chose the Caderno.
- `artifacts/envelope`: the v1 type vocabulary gains `task-list` (31 values).

## Impact

- `src-tauri/crates/cortex-artifacts/src/artifact_type.rs`, `docs/schemas/artifact-envelope-v1.schema.json`: the new type.
- New `src-tauri/src/chat/grounding/project_tasks.rs` (+ `stored.rs`, `tests.rs`), layer 1: the model, its operations, the overview, storage.
- `chat/base/tool_names.rs`, `chat/base/events.rs` (layer 0); `chat/turn/builtins.rs`, new `builtins/todos.rs`, `builtins/schemas.rs`, `turn/engine/handlers.rs`, `turn_parts.rs`, `prompt.rs` (layer 2): the six tools, their hidden arguments, approval of `delete_todo`, the guidance.
- `chat/automation/tasks/scheduler.rs` (layer 2): fires due reminders each tick.
- New `chat/commands/project_task_commands.rs` (layer 3) with its own permission; `knowledge_commands.rs` deletes a project's list with the project.
- Window: new `core/tasks.ts`, `pages/project-tasks.ts`, `chat/todo-cards.ts`; `core/project-page.ts`, `pages/project-home.ts`, `pages/projects.ts`, `pages/project-settings.ts`, `pages/today.ts`, `pages/today-model.ts`, `chat/transcript.ts`, `chat/tool-labels.ts`, `core/state.ts`, `core/api.ts`; a stylesheet on tokens; generated types; translations.
- No new dependency, no network call, no new static, no data migration.

## Out of scope

- Any change to Hoje beyond its "Today" and "Active projects" rows (package `today-home` owns the screen).
- Subtasks, recurrence, priorities, tags, assignees (a person or an agent), a board, drag-and-drop order, natural-language dates typed in the add field.
- Showing scheduled agent tasks and agent runs inside the project (U3-03's second half); they stay in Agentes.
- Reminders by e-mail or messenger, snooze, and a click on the notification opening the task.
- Putting the open tasks in every chat's system prompt (the model reads them with `list_todos`).
- Calendar sync and import from other task apps.

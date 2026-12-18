# Design: project-tasks

## Context

`master` at `f144acfc`. A project (report 08 §4) is a group of chats with instructions, a notebook (R4.3, a `project-notebook` artifact), a decision log (R4.4, a `decision` artifact, proposals in "Para rever"), files and memories. Its page (`pages/project-home.ts`) has five tabs listed in `core/project-page.ts`. Nothing in it says what there is to do.

"Lembra-me…" in a chat reaches `schedule_task`, whose description offers itself for "tomorrow at 8 remind me…": a scheduled *agent* task (R6.19) that calls a model and lives in Agentes › Agendado (UX audit U1-08).

Built-in tools have an `Effect` (`Reads`, `Memory`: never asks; `Standing`: follows the approval mode through `Runner::confirm_change`), and hidden arguments the engine sets (`_project`, `_conversation`, `_message`). The scheduler loop (`automation/tasks/scheduler.rs`) ticks every 30 seconds. `engine::notify` shows a desktop notification.

## Research

The owner asked to look at the best personal tools and decide. The local SearXNG answered only through two engines on 18/12 (the others were rate-limited), so the product pages were read directly.

| Tool | What it does | What we take |
|---|---|---|
| **Things 3** — <https://culturedcode.com/things/support/articles/4001304/>, <https://culturedcode.com/things/support/articles/2803577/>, <https://culturedcode.com/things/support/articles/2803573/> | A to-do has a title, notes, a "when", a separate *deadline*, and a *checklist* inside it (not nested to-dos). "Using a date time string adds a reminder for that time": a reminder is a property of a to-do, not another object. Projects are broken up by headings, not by depth. Today is "a filter across the entire app". | A reminder is a time on a task. One level only. Today is a read over all lists. |
| **Todoist** — <https://www.todoist.com/help/articles/introduction-to-sub-tasks-kMamDo>, <https://www.todoist.com/help/articles/introduction-to-reminders-9PezfU> | Sub-tasks to any depth, each with its own date; "a reminder sends you a notification about a task". | The reminder definition. Sub-tasks cost a task view, indent rules and "what does completing the parent do": not taken. |
| **Linear** — <https://linear.app/docs/conceptual-model> | Issues move through a per-team workflow of statuses, with cycles, triage, priorities, labels. | Only the idea that a *project* has a state. A task has two states: open or done. |
| **Sunsama** — <https://help.sunsama.com/docs/daily-planning> | The planning agent creates the tasks "and shows you everything it did so you can keep it, adjust it, or undo it". | What the assistant does to the list shows in the chat with Undo. |
| **ChatGPT** — <https://help.openai.com/en/articles/10291617-scheduled-tasks-in-chatgpt> | "Scheduled tasks … can handle reminders, recurring work, daily updates, and monitoring": a reminder *is* a model run, with a cap on active tasks, and "a task you create in a project can't access files … in that project". | The opposite: this is exactly U1-08. A reminder must not be an AI run. |
| **Claude Projects** — <https://support.anthropic.com/en/articles/9517075-what-are-projects> | The new projects say "what's done and what's waiting on you". | The next step answers "what is waiting on me" for each project. |
| **Raycast** — <https://www.raycast.com/core-features/ai> | Automations are scheduled agents ("Daily at 09:00 · Next tomorrow at 09:00"), kept apart from to-dos, which live in connected apps. | Automations (R6.19) and tasks stay two things with two names. |
| **GTD** (David Allen), **Apple Reminders**, **TickTick**, **Notion** | From knowledge, pages not reachable this session: GTD's rule is one concrete *next action* per project; Reminders has subtasks and a due time that notifies; TickTick adds priorities, habits and a matrix; Notion makes tasks a database the person designs. | One next step per project. The rest is the suite we are told not to build. |

**Conclusion.** What makes a project feel alive is *one sentence saying what comes next*, plus a short list it comes from. Everything else (depth, priorities, workflow) is where the personal tools diverge and where the complaints about them start.

## Proposal

```
📁 Clientes 2027   [Em pausa]                        [biblioteca] [⚙] [+ Novo chat]
Instruções …
[Tarefas 3] [Caderno] [Decisões 2] [Ficheiros] [Chats 4] [Memórias]
┌─ Próximo passo ──────────────────────────────────────────────────────────────┐
│ ○  Ligar ao Rui Silva            amanhã · 🔔 09:00                            │
└──────────────────────────────────────────────────────────────────────────────┘
   (none chosen:  "Sugestão: Enviar a proposta"   [É este] [Agora não])
[ Adicionar uma tarefa…                                        ] (Enter)
┌─ Para rever (2) — sugeridas pelo Cortex ─────────────────────────────────────┐
│ Marcar reunião com a contabilista          [Aceitar] [Editar] [Recusar]      │
└──────────────────────────────────────────────────────────────────────────────┘
○  Ligar ao Rui Silva      ★ próximo passo · amanhã · 🔔 09:00            ▸
○  Enviar a proposta       sex., 20/12                                    ▸
   ├ note …   Prazo [    ]   Lembrete [dia] [hora]  (Daqui a 1 hora) (Amanhã 9:00)
   └ [Marcar como próximo passo] [Eliminar]
▸ Concluídas (2)
```

In a chat:

```
✓ Tarefa adicionada: Ligar ao Rui Silva · 🔔 amanhã 09:00          [Anular]
┌ Tarefas sugeridas ─────────────────────────────────────────────────┐
│ ☑ Enviar a proposta   ☑ Marcar reunião   ☐ Rever o contrato        │
│ [Adicionar 2 tarefas] [Nenhuma]                                    │
└────────────────────────────────────────────────────────────────────┘
```

## Self-critique of the first draft, and what changed

1. *A "Próximo passo" text field on the project* (U3-03's proposal, "que o Caderno atualiza"). Rejected: a free field goes stale the moment the thing is done, and a model rewriting it is a silent change. The next step is **a task that is starred**: completing it clears it, and the page then offers the next candidate.
2. *The model sets the next step.* Rejected by the owner's rule ("never silently set"). `update_todo { next_step: true }` records a **suggestion**; the page shows it for the person to accept or dismiss. When nothing is chosen or suggested, the page itself offers the open task with the nearest due day (else the oldest), marked as a suggestion; this is computed in the window and writes nothing.
3. *Subtasks.* Rejected. Things, the reference for calm, has none (a checklist inside a to-do). A note holds a checklist well enough for one person; depth needs a detail view, indent rules and parent/child completion. If the need shows up in use, a checklist in the note is the next step, not nesting.
4. *A separate Reminder object and a Lembretes page.* Rejected by "uma ideia, um sítio" and by Things and Todoist: a reminder is a time on a task. A standalone reminder is a task in the person's own list.
5. *The project's state in `projects.json`.* Moved into the task list: the state is about the work, it is read together with the next step by every caller, and `Project` gains no field (seventeen test literals and three other packages in flight build that struct).
6. *Open tasks in every project chat's system prompt.* Rejected for now: the prompt would change each time a box is ticked, which breaks the provider's prompt cache for the whole project, to save one `list_todos` call.
7. *Overview page with tasks, decisions and notebook together* (U3's "Visão geral"). Rejected: it duplicates three tabs. Tarefas becomes the first tab and where a project opens; **this is in doubt** (the Caderno was the landing tab by R4.3's reasoning), so per the owner's rule of 17/12 the recommended default ships with a setting for the alternative (D9).
8. *A setting for missed reminders* (as R6.19 has for missed runs). Rejected, not a valid alternative: R6.19's policy exists because a late AI run costs money and acts on stale context; a late notification costs nothing, and a reminder dropped silently breaks the one promise it makes. It shows once, marked late.
9. *Natural-language dates in the add field* (Todoist). Rejected: five languages of date grammar, when the assistant already does it ("adiciona … para sexta").

## Decisions

### D1. The model (`grounding/project_tasks.rs`, layer 1, pure)

```rust
pub struct Task {
    pub id: String,                          // "t" + 7 hex, unique in the list
    pub title: String,                       // ≤ 200 characters, one line
    pub note: String,                        // ≤ 2 000 characters
    pub due: Option<NaiveDate>,              // a day, in the person's calendar
    pub remind_at: Option<DateTime<Utc>>,    // a moment; only notifies
    pub reminded_at: Option<DateTime<Utc>>,  // when the notification was shown
    pub status: Status,                      // Proposed | Open | Done | Declined
    pub by: AddedBy,                         // Person | Cortex { model }
    pub source: Option<TaskSource>,          // { chat, title, message }
    pub created_at, pub changed_at: DateTime<Utc>,
    pub done_at: Option<DateTime<Utc>>,
}
pub struct List {
    pub tasks: Vec<Task>,
    pub next: Option<String>,            // the next step, chosen by the person
    pub suggested_next: Option<String>,  // Cortex's suggestion, waiting
    pub state: ProjectState,             // Active | Paused | Done
}
```

Operations, each refusing what does not apply with a message: `add`, `propose` (not when an open or proposed task has the same title compared on letters and digits, never again after a decline, at most 30 waiting), `accept(id, title?)`, `decline`, `set_done(id, done)` (done clears `next`/`suggested_next` when it was that task), `edit(id, Edit)` (a new `remind_at` clears `reminded_at`), `remove(id) -> Task`, `restore(Task)` (Undo), `set_next(Option<id>)` (the person; clears the suggestion), `suggest_next(id)` (Cortex; refused when it is already the next step), `take_due_reminders(now) -> Vec<Task>` (open tasks whose `remind_at ≤ now` and `reminded_at` is none; marks them).

Only `Open` and `Done` tasks are the list; `Proposed` wait; `Declined` are kept, hidden, so they are not proposed again (the oldest are dropped past 100).

### D2. Storage (`project_tasks/stored.rs`, layer 1)

One artifact of the new internal type **`task-list`** per owner, `source/tasks.json` (`application/json`): for a project, origin `projectId`; for the person's own list, no origin. Found by type and origin (the oldest when two first saves raced), every change one version with a message ("Added", "Completed", "Reminded", …) by `user:local` or `agent:cortex-tasks`; sealed like every artifact (R2.11), out of the gallery (internal type), deleted with its project. No migration: a project without the artifact has an empty list and state `active`.

*Rejected:* reusing `decision` or `project-notebook` with a subtype (their finders match on type and origin and would pick the wrong artifact); a plain JSON file beside `projects.json` (no history, a second sealing path).

The envelope's vocabulary is closed on purpose, so adding `task-list` is a deliberate change to `artifacts/envelope` (31 values) and to `docs/schemas/artifact-envelope-v1.schema.json`.

### D3. Tools (`turn/builtins/todos.rs`, layer 2)

Named `…_todo` so no model confuses them with `schedule_task` or a code task. Offered in every chat that is not temporary; the engine sets `_project` (the chat's project, absent for the person's own list), `_conversation` and `_message`.

| Tool | Arguments | Effect |
|---|---|---|
| `list_todos` | `include_done?` | `Reads` |
| `add_todo` | `title`, `due?` (YYYY-MM-DD), `remind_at?` (YYYY-MM-DD HH:MM, local), `remind_in_minutes?`, `note?` | `Memory`: never asks |
| `complete_todo` | `id`, `done?` (false reopens) | `Memory` |
| `update_todo` | `id`, `title?`, `due?`, `remind_at?`, `remind_in_minutes?`, `note?`, `next_step?` (suggests) | `Memory` |
| `propose_todos` | `tasks: [{ title, due?, note? }]` (≤ 15) | `Memory`: proposals decide nothing |
| `delete_todo` | `id` | `Standing`: approval card in Ask, runs in Auto, refused in Plan and unattended |

Each returns JSON (`{ "list": "<project id or empty>", "task": {…} }`, or `"proposed": [ids]`) so the chat can draw its card. A turn that read confidential content on a local model (R5.10) is refused the writing tools, as it is refused `remember` and `propose_decision`: `list_todos` hands the list to cloud models later. Each successful change emits `ChatEvent::Tasks { conversation_id, project_id }`.

Guidance in the prompt when the tools are offered: add a task or a reminder when the user asks; a reminder is `add_todo` with a time and only notifies; `schedule_task` is for work the assistant does later; "turn this into tasks" is one `propose_todos` call; add nothing nobody asked for. `schedule_task`'s description loses "tomorrow at 8 remind me…".

### D4. In the chat (`chat/todo-cards.ts`, layer chat)

`add_todo`, `complete_todo`, `update_todo` and `delete_todo` are pills in the answer, as knowledge writes are: "Tarefa adicionada: … · 🔔 …", with **Anular** on the first three while the change still stands (add → remove; complete → reopen; update has no Undo, the pill opens the list). `propose_todos` is a card: each proposed task with a tick (on by default), "Adicionar N tarefas" and "Nenhuma"; once handled it says what was added. Pills and card read the list's current state (cached per `tasks` event), so reloading a chat never offers a stale Undo. Task text is drawn as text nodes.

A finished answer's elements are kept by the transcript, so each pill and card follows its list itself (`subscribe` to the window's state, for as long as it is on the page) and draws again when a `tasks` event arrives: Undo disappears once the person changed the task elsewhere, and the proposals card becomes its outcome the moment they are reviewed. (Found in the app check: without it the card kept offering "Add 3 tasks" after they were added.)

**Refusals.** `project_tasks::Refusal` is the closed set of reasons a change is refused (13: no such task, not a proposal, a day that could not be read…). Its message stays English, because the model reads a tool's answer, and ends with `[task:<code>]`; `core/tasks.ts → refusalText` maps the code to a sentence the catalog translates, used by the toast of a refused command (`reported(work, refusalText)`) and by the failed card. This follows `RunProblem` (a kind from the backend, the sentence in the window) within the text channel tools have. A Rust test reads `core/tasks.ts` and fails when a code has no sentence.

A reminder is drawn with the `bell` icon, vendored from Phosphor by `scripts/vendor-icons.mjs` (regular and fill).

### D5. Reminders

`scheduler.rs` calls `project_tasks::stored::fire_reminders(config_dir, now)` first in each tick: for every list it takes the due reminders, saves the list (one version, "Reminded"), and returns `{ title, list name, late }`. The loop shows one desktop notification per reminder (title "Lembrete", translated, body the task's title and the project) and emits `Tasks`. `late` is true when it is more than five minutes past its time (the app was closed or the computer asleep): the body then says when it was for. A reminder fires once, whatever happens later; changing its time arms it again. No model, no network.

Granularity: the 30-second tick, so a reminder shows within 30 seconds after its time.

### D6. Commands (`commands/project_task_commands.rs`, layer 3, permission `chat-commands-project-task-commands`)

`chat_tasks(projectId) -> TaskList`, `chat_add_task`, `chat_edit_task`, `chat_set_task_done`, `chat_remove_task`, `chat_restore_task`, `chat_review_tasks(projectId, accept[], decline[])`, `chat_set_next_task(projectId, id?)` (null clears the next step and dismisses a suggestion), `chat_set_project_state`, and `chat_tasks_overview() -> TasksOverview`. `projectId` empty is the person's own list. Each change returns the new view and emits `tasks`.

### D7. The overview, and Hoje

`project_tasks::overview(lists, today, local_day)` → `TasksOverview { lists: [{ projectId, state, open, next }], due: [{ projectId, task }], reminders: [{ projectId, task }] }`: `due` are open tasks due today or earlier, soonest first; `reminders` are open tasks whose reminder is today in the person's time zone; `lists` carry every list's state, open count and next step. `core/tasks.ts` (pure, tested) has the matching helpers (`todayTasks`, `activeNextSteps`, `stateOf`, `byState`, `dueLabel`, `remindLabel`).

`today-home` merged (PR #146) while this was built, so Hoje adopts the read here, kept small: `today-model.ts` takes an optional `tasks` overview; `todayItems` gains a `task` item (after day-long events; untimed due tasks first, overdue on top, then everything by time); `activeProjects` drops paused and finished projects and carries each one's next step. `today.ts` reads the overview when a `tasks` event arrives or the day changes (its own read, so `readToday` and its "two commands" test stay as they are), draws a task row with **Done**, and shows the next step in place of the latest chat's title. Without the overview (loading, or a failed read) Hoje is exactly as before.

### D8. The window

- `core/tasks.ts` (layer core, pure): grouping, order (next step first, then by due day, then as added), the page's own suggestion, labels, parsing of day and time fields.
- `pages/project-tasks.ts` (layer pages): the panel in the layout above; also drawn on the Projects page for the person's own list. Keyboard: Enter in the field adds; each row's tick is a checkbox (Space toggles); ↑/↓ move between rows; Enter on a row opens its details; Escape closes them.
- Deleting by hand removes the task and shows a toast with Undo (`chat_restore_task`).
- Empty state, one sentence: "Escreve o que há para fazer, ou pede no chat: «transforma isto em tarefas»."
- The state is a field of the project's settings dialog, beside the tone (simple by default: nothing new in the header of an active project); a paused or finished project shows a badge beside its name and in the Projects list, where active projects come first.
- Dates read as the person reads them (`toLocaleDateString`), "hoje", "amanhã", "ontem"; overdue is marked with the danger token and the word, not colour alone.
- The date and time fields are `input type=date|time`; WebKitGTK may draw them as text fields, so what is typed is parsed (`YYYY-MM-DD` or `DD/MM/YYYY`, `HH:MM`), with two quick choices beside them.

### D9. The setting in doubt

`core/prefs.ts` flag `cortex.project.opensAtNotebook` (off by default: projects open at Tarefas), shown in the project's settings dialog only with "Mostrar opções avançadas" on. `core/project-page.ts → defaultTab()` reads it.

## Layers

`grounding/project_tasks*`: 1. `turn/builtins/todos.rs`, `turn/engine/*`, `automation/tasks/scheduler.rs`: 2. `commands/project_task_commands.rs`: 3. Window: `core/tasks.ts` (core) ← `pages/project-tasks.ts` (pages), `chat/todo-cards.ts` (chat). No new static.

## Approval and sandbox

Nothing runs a command or reads a file outside the app's data. The model can add, complete and change tasks in the chat's own list (set by the engine, never chosen by the model) without asking, because each is small, shown in the chat and undone with one click; it can delete only through the approval mode; it can never set the next step or accept its own proposals. Task text from the model is data: it reaches the page as text nodes and the notification as plain text.

## Platforms

Linux, macOS and Windows alike: the sealed store, the scheduler loop and `tauri-plugin-notification`, which the app already uses on the three.

## Risks

- Six more tool definitions in every chat (about 500 tokens). Mitigation: short descriptions; the composer's Tools menu can turn the group off.
- A small local model may still pick `schedule_task` for "lembra-me". Mitigation: both descriptions and the guidance say which is which; checked with claude-haiku-5-5 in the app.
- A 30-second tick is coarse for "em 1 minuto". Accepted; noted in D5.
- Two words "tarefa" in the product (project tasks, scheduled agent tasks, code tasks). The naming package (`naming-and-ia`) owns the glossary; here the model-facing name is `todo` and the scheduled ones stay "Agendado".

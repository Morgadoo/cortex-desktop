# Tasks: project-tasks

## 1. The model and its storage

- [x] 1.1 `ArtifactType::TaskList` (`task-list`, internal) in the vocabulary and the JSON schema (D2)
- [x] 1.2 `grounding/project_tasks.rs`: `Task`, `List`, the operations, `take_due_reminders`, `overview` (D1, D7)
- [x] 1.3 `project_tasks/stored.rs`: one artifact per project and one for the person; `update`, `delete`, `fire_reminders` (D2, D5)
- [x] 1.4 Tests: the operations and their refusals; the next step is cleared when done; proposals and declines; versions and sealing; reminders fire once and after the app was closed; the overview

## 2. Tools

- [x] 2.1 The six tool names, schemas and `Effect`s; `builtins/todos.rs` (D3)
- [x] 2.2 Engine: hidden arguments, the confidential gate, approval of `delete_todo`, the `Tasks` event, the guidance; `schedule_task` no longer offers itself for reminders
- [x] 2.3 Tests: add, complete with undo, propose and accept; `delete_todo` asks in Ask, is refused in Plan; the model cannot name another project; Privado: a turn that adds a task with a reminder on a local model makes no request off the computer

## 3. Commands and reminders

- [x] 3.1 `commands/project_task_commands.rs` with its permission; the project's list is deleted with it (D6)
- [x] 3.2 The scheduler fires due reminders as notifications (D5)
- [x] 3.3 Generated types and commands

## 4. The window

- [x] 4.1 `core/tasks.ts` with tests: groups, order, the page's suggestion, labels, parsing (D8)
- [x] 4.2 `pages/project-tasks.ts`: the Tarefas tab, keyboard, details, Undo on delete, empty state; the tab first in `core/project-page.ts`; the setting of D9
- [x] 4.3 The project's state in its settings and on its page; next step, state and the person's own list on the Projects page
- [x] 4.4 `chat/todo-cards.ts`: pills with Undo and the proposals card; tool labels (D4)
- [x] 4.5 Styles on tokens; strings in five languages with plural forms
- [x] 4.6 Hoje: today's tasks in "Today" with Done, the next step in "Active projects", paused projects left out; tests in `today-model.test.ts` (D7)
- [x] 4.7 Refusals by code, said in the interface language (toast and failed card); the `bell` icon for reminders

## 5. Checks

- [x] 5.1 App check on a private display with a fresh profile and claude-haiku-5-5: a project, tasks by hand and from the chat, the next step, completing, a reminder one minute ahead; screenshots in light and dark
- [x] 5.2 The plan row R4.9; `track.md`
- [x] 5.3 The checks of CONTRIBUTING.md "Before you push", `LC_ALL=C scripts/generate-types.sh --check` and `scripts/openspec.sh validate project-tasks --strict`

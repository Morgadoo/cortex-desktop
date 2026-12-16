# Tasks: code-task-sidebar

## 1. Status and queue (layer 1)

- [x] 1.1 New `toolkit/code/task_runs.rs`: `Waiting`, `TaskActivity`, `TaskStatus`, `RunEnd`, `LastRun` (ts-rs); `CodeTask.last_run`; resting status of a task; `has_work(worktree, base)` (design D1)
- [x] 1.2 `signal(&ChatEvent)` and `Runs<T>`: `admit`, `end`, `pump`, `withdraw`, `observe`, `live`, `queued` (design D2, D3)
- [x] 1.3 `TaskSettings` in `chat/code-tasks.json` (default 3, clamped 1–10) (design D5)
- [x] 1.4 Tests: grouping of signals into statuses (a turn's events → running, needs you, running again, failed); the queue keeps the limit, starts in FIFO order, frees a slot on end and on withdraw, renumbers positions, starts more when the limit rises; resting status from `last_run`; `has_work` on a temporary repository

## 2. Turns through the queue (layer 2) and commands

- [x] 2.1 New `turn/task_slots.rs`: `TaskSlots` part, `send`, `finished`, `cancel`, `observe`, `waiting`, `pump`, `statuses`, `announce`; `chat://code-task` events (design D4)
- [x] 2.2 `TauriHost::turn`; `emit` and `approve` report to `task_slots` (design D2)
- [x] 2.3 `chat_send` and `chat_cancel` go through `task_slots`; new commands `chat_task_states`, `chat_task_settings`, `chat_task_set_settings`; create, archive and restore announce; run `python3 scripts/generate-commands.py` and `LC_ALL=C bash scripts/generate-types.sh` (design D6)
- [x] 2.4 Settings schema: `SettingValue::Number`, the `code-tasks-at-once` setting (Tools, advanced) and its default test (design D5)

## 3. The interface

- [x] 3.1 `core/state.ts`, new `chat/code-status.ts` (`loadCodeTasks`, `groupCodeList`, `activityOf`, `badge`, shared with the Code home) and new `shell/code-list.ts` (`renderCodeList`); `shell/sidebar.ts` and `shell/main.ts` (event listener, loading) (design D7)
- [x] 3.2 `chat/code-tasks.ts` shares the state and shows badges; `chat/chat-view.ts` shows a queued task's place with "Cancel"; the setting's card in `settings/permissions.ts`
- [x] 3.3 CSS on tokens in `styles/app/chat/code-tasks.css`
- [x] 3.4 `chat/code-status.test.ts`: grouping (repositories in order, active and archived apart, loose Code chats, a chat of an unknown task is loose); badges follow the statuses received, and a status event changes a task's badge
- [x] 3.5 Run `node scripts/ui-strings.mjs`; translate the new strings into pt (European, "tu"), es, fr, de, ar; counts through `plural()`; `npm run check:i18n` passes

## 4. Verification in the app

- [x] 4.1 On :99 with a fresh test HOME and a throwaway repository: two or three tasks, two run with a cheap model; screenshots of the badges changing and of the queue with a limit of 1 (done on Linux in Portuguese with claude-haiku-5-5 in Ask mode: three tasks, limit 1; the first went Inativa → Precisa de ti on its write approval, the second and third showed Na fila · 1 and · 2 with the chat's queue line; cancelling the third took it out; approving the first made it Para rever and started the second, which went Precisa de ti and then Para rever. Found and fixed on the way: badges inside sidebar rows were not translated (rows are user text to the translator), now marked `app-text`)

## 5. Checks

- [x] 5.1 Run the checks in CONTRIBUTING.md "Before you push", `LC_ALL=C bash scripts/generate-types.sh --check` and `bash scripts/openspec.sh validate code-task-sidebar --strict`; all pass

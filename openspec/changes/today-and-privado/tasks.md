# Tasks: today-and-privado

## 1. Hoje shows the work (M1, D1)

- [x] 1.1 `TasksOverview.tomorrow` and `undated` in `project_tasks::overview`, with a Rust test
- [x] 1.2 `core/tasks.ts`: `undatedTasks`, `tomorrowTasks`, `openOf`
- [x] 1.3 `today-model.ts`: open tasks after what is due in "Today", the project's open count, the "Tomorrow" section (hidden when empty), tomorrow's planned runs read locally
- [x] 1.4 `today.ts`: "To do" and "Due tomorrow" labels, the open count, "Tomorrow", the empty state with "Try it"; the "Tomorrow" switch in Settings → Appearance
- [x] 1.5 Tests: `today-model.test.ts` (the audit's case, paused projects, three local reads), `tasks.test.ts`

## 2. The composer names who answers (C9, D2)

- [x] 2.1 `private-answer.ts`: `privateAnswer`, `privateSendModel`, with tests
- [x] 2.2 `private-badge.ts` keeps the profiles' view; `private-model.ts` draws the button and the "No local model" popover with the download
- [x] 2.3 `composer.ts` and `send.ts` use it

## 3. Turning Privado off does not send (C10, D3)

- [x] 3.1 `private-card.ts`: turning off only turns off; "Send to {service}" after; `destination` in `route-reason.ts` with a test
- [x] 3.2 Advanced setting `private-off-sends` (window preference, off) for the one click, secondary

## 4. A lighter request (M4, D4)

- [x] 4.1 `deferred::Deferral` and `OCCASIONAL`; the prompt names the app's own waiting tools
- [x] 4.2 `tools_for_turn` is lean unless `send_all_tools`, an agent or `only_tools`; `AccountSettings.send_all_tools`; setting `send-all-tools` with its row
- [x] 4.3 Tests: `lean_tools_tests.rs` (the measurement, core tools kept, a tool found and called, a call by name runs, a reminder reaches `add_todo` at once, the setting)

## 5. Routine suggestions per profile (M7, D5)

- [x] 5.1 `routine-suggestions.ts` per place; `tasks.ts` uses it, in the person's language
- [x] 5.2 Tests: `routine-suggestions.test.ts`

## 6. Strings, plan and checks

- [x] 6.1 New strings in five languages (pt with "tu")
- [x] 6.2 `track.md` and the plan
- [x] 6.3 App check: Hoje with a project's tasks and a routine tomorrow; Privado on with no local model; turning it off keeps the message unsent; screenshots in pt, light and dark
- [x] 6.4 Checks from CONTRIBUTING.md "Before you push", `check-network.py`, `generate-types.sh --check`, `openspec validate today-and-privado --strict`

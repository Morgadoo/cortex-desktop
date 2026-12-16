# Tasks: repo-task-board

## 1. Change count (backend)

- [x] 1.1 `toolkit/code/task_runs.rs`: `ChangeCount`, `LastRun.changes`, `CodeTaskStatus.last_run`, `change_count(dir, base)`; `record_run` keeps the count; `announce_queue` sends no last run; run `LC_ALL=C bash scripts/generate-types.sh` (design D1)
- [x] 1.2 Tests: `change_count` on a temporary repository (a committed change, an uncommitted one, a new file, a binary file, a missing worktree); `status_of` carries the last run

## 2. The board

- [x] 2.1 New `pages/repo-board-model.ts`: `columnOf` (exhaustive), `boardColumns`, `archivedCount`, `lastActivity`, `moveFocus` (design D2–D4)
- [x] 2.2 `core/state.ts` (`board` view, `taskSeen`), `core/pillars.ts`, `chat/code-status.ts` (`applyTaskStatus` keeps the last run and the time), `shell/main.ts` (route)
- [x] 2.3 New `pages/repo-board.ts`: header, switch, columns, cards with actions, roving focus, redraw on change only (design D5)
- [x] 2.4 Entry points: board button on the sidebar's repository header (`shell/code-list.ts`) and "Board" on the Código home's repository section (`chat/code-tasks.ts`)
- [x] 2.5 CSS on tokens in new `styles/app/pages/repo-board.css`, added to `order.txt`
- [x] 2.6 `pages/repo-board-model.test.ts`: each status maps to its column; a status event moves a task; archived tasks hidden unless asked; keyboard moves (within a column, across empty columns, ends, Home/End, other keys)
- [x] 2.7 Run `node scripts/ui-strings.mjs`; translate the new strings into pt (European, "tu"), es, fr, de, ar; counts through `plural()`; `npm run check:i18n` passes

## 3. Verification in the app

- [x] 3.1 On :99 with a fresh test HOME and a throwaway repository: three tasks in different states with claude-haiku-5-5; screenshots of the board in light and dark themes (done on Linux in Portuguese, Ask mode: four tasks; the board showed one each in Na fila, A trabalhar (a `sleep` command), Precisa de ti (a write approval) and Para rever ("1 ficheiro +3 −0"); the running card moved to Na fila live when its turn ended; arrows and Enter worked with the focus ring; archiving from a card and the archived switch worked. Fixed on the way: columns too wide for the window (narrower minimum, badge moved under the title), a "0 ficheiros" count, the switch's label with no archived tasks)

## 4. Checks

- [x] 4.1 Run the checks in CONTRIBUTING.md "Before you push", `LC_ALL=C bash scripts/generate-types.sh --check` and `bash scripts/openspec.sh validate repo-task-board --strict`; all pass

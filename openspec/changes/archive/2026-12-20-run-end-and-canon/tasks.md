# Tasks: run-end-and-canon

## 1. Every exit of a run records an end (C6, D1, D2)

- [x] 1.1 `RunProblem::NotStarted` and `Interrupted`, with their report sentences; runs with no chat kept
- [x] 1.2 `scheduled.rs`: the chat-save and busy-chat exits end failed (`not_started`); the run's chat recorded at its start; `run_request` split out; `chat://scheduled-runs` at every end
- [x] 1.3 `close_interrupted` at start, in `scheduler::start`, with an activity log entry
- [x] 1.4 Tests: `a_run_whose_chat_cannot_be_saved_ends_failed`, `a_start_closes_the_runs_left_running`

## 2. Failed reads as failed (C6, D3)

- [x] 2.1 Atividade: a row with no chat belongs to its task; a run that failed with no chat is listed failed under Ended and opens the scheduled tasks
- [x] 2.2 Hoje: a failed row says why
- [x] 2.3 Tests: `activity-model.test.ts` and `today-model.test.ts` (R6.23)

## 3. Readable run errors (C7, D4)

- [x] 3.1 `chat/error-text.ts`; the error card shows the sentence and the raw text under "Details"
- [x] 3.2 Tests: `error-text.test.ts`

## 4. Canon (T1, D5)

- [x] 4.1 `task-list` in the canon's type list with its purpose and fields; counts to 31; `project-notebook`

## 5. Strings, plan and checks

- [x] 5.1 Six strings in five languages (pt with "tu")
- [x] 5.2 R6.23 back to `[x]` in the plan; T1's box; `track.md`'s "what remains"
- [x] 5.3 App check: a run that fails early and a restart mid-run, with screenshots
- [x] 5.4 Checks from CONTRIBUTING.md "Before you push", `check-network.py`, `generate-types.sh --check`, `openspec validate run-end-and-canon --strict`

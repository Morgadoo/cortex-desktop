# Tasks: schedule-run-policy

## 1. Schedule kinds and the next run

- [x] 1.1 `Frequency::Hourly { every, minute }`; timing in an explicit time zone (`next_run_in`); describe "Every N hours at :MM" (D1)
- [x] 1.2 Tests: hourly next runs; daily and hourly across both DST changes in Europe/Lisbon; existing timing tests still pass
- [x] 1.3 `core/clock.ts → nextRunLabel` (today, tomorrow, weekday, date) with tests

## 2. Missed runs and Run now

- [x] 2.1 `RunPolicy` on `Task` (missed, onApproval, waitHours, keepAwake); `TaskStatus::Skipped` and `TimedOut` (D3, D5, D6)
- [x] 2.2 `take_due` applies the missed-run policy with `MISSED_AFTER` (D3)
- [x] 2.3 `start_now` (testable Run now) refusing an active run (D2)
- [x] 2.4 Tests: a run missed for days runs once at startup; skip; within N hours; Run now leaves the schedule alone and refuses a second run

## 3. Pause for approval

- [x] 3.1 `chat/base/scheduled_runs.rs`: `ScheduledRuns`, `Pausable`, `PausedRun`, `Ended` (D4)
- [x] 3.2 `approval.rs`: the paused wait (`wait_paused`), the timeout ends the run (D4, D6)
- [x] 3.3 `tools.rs` and `confirm_change` pause instead of refusing; risky calls still refused (D5)
- [x] 3.4 `TauriHost` notifies; `run_task` registers and ends the run, records `timed_out` (D5, D6)
- [x] 3.5 Tests: pause → approve → continue; pause → timeout; a paused-capable run still refuses what is hard to undo; "Refuse and continue" refuses
- [x] 3.6 After R6.21: a paused run's card is offered to the messenger like any other; test `a_paused_run_continues_when_approved_from_the_messenger` (D4)

## 4. Keep awake

- [x] 4.1 `support/keep_awake.rs`: logind, portal fallback, macOS `caffeinate`; held by `ScheduledRuns` while working (D7)

## 5. The window

- [x] 5.1 `TaskView.needsYou`; `chat://scheduled-runs`; generated types (D8)
- [x] 5.2 Editor: Every few hours, Weekdays, cron in advanced, the Advanced block; row: next run in words, Run now, statuses
- [x] 5.3 Strings in pt (tu), es, fr, de, ar; `npm run check:i18n`; CSS on tokens

## 6. Real run

- [x] 6.1 On an own Xvfb with a fresh HOME, a private D-Bus session and the mock keyring, on claude-haiku-5-5: create a schedule; Run now; change the stored next run into the past, restart, see it run once; trigger an approval pause and approve it; screenshots; stop everything by pid

## 7. Checks

- [ ] 7.1 CONTRIBUTING.md "Before you push", `LC_ALL=C bash scripts/generate-types.sh --check`, `bash scripts/openspec.sh validate schedule-run-policy --strict`; plan and track updated

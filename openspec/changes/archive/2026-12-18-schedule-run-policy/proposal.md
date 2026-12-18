## Why

Roadmap phase **R6 (Agentes)**, package R6.19 `schedule-run-policy`, added to `docs/plano-de-implementacao.md` on the owner's request of 17/12 and inspired by Raycast Agents' Automations (the analysis `raycast-appwrite-analysis.md`, personal part: "Once, Hourly, Daily or Custom (cron)", "Run now", "a run that needs approval pauses and notifies", "a missed run runs once at the next start", "Prevent Sleep During AI Runs"). The owner's focus is the personal app: a personal agent that helps manage day-to-day projects, simple by default.

Today a scheduled task can run once, daily, weekly, monthly, yearly or on cron, but not every few hours; the list shows the next run as a bare date; "Run now" is an unlabelled icon; a run missed while the computer was off or asleep always runs once at the next start, however old it is; and a scheduled run that reaches anything needing approval is refused outright, so the person never gets the chance to say yes.

## What Changes

- **Schedule kinds.** New `hourly` frequency ("every N hours", N a divisor of 24, at a minute past the hour). The editor offers Once, Every few hours, Daily, Weekdays (Monday to Friday), Weekly, Monthly and Yearly, plus the folder and feed triggers; Custom (cron) is offered only with "Mostrar opções avançadas" on (or when the task already uses it). The next run reads in words, in the five languages: "Hoje às 18:00", "Amanhã às 9:00", "Segunda-feira às 9:00", "Em 24/12 às 9:00".
- **"Correr agora"** is a labelled button on every task row, also on an agent's page. It does not move the schedule and refuses a second run while one is still going.
- **Missed runs.** A run whose time passed while the app was closed or the computer asleep runs **once** at the next start (never once per missed slot), by default only when it was missed by less than 24 hours. An advanced per-task option "Recuperar execuções perdidas": once (whatever its age), don't recover, or once only if missed by less than N hours (the default, N = 24).
- **Approval during a scheduled run.** A scheduled run that needs approval **pauses**: the run keeps its state, a desktop notification says it needs the person, the task's row shows "Precisa de ti" with a button to the chat, where the usual approval card waits. Approved or refused, the run continues. If nobody answers within the task's wait (default 24 hours, advanced), the run ends as `timed_out`, which the activity log (R6.11) records for the approval and now also for the run's end. An advanced per-task option keeps the old behaviour (refuse and continue). What is hard to undo, and what always asks (sending or paying with that setting on, the app's own data), is still refused in scheduled runs (R6.4), never paused for.
- **Keep awake** (advanced, per task, off by default): while a run of the task works (not while it is paused), the app holds a sleep inhibitor: logind on Linux (with the desktop portal as fallback, as in Flatpak), `caffeinate` on macOS. Windows is left out (see design).
- A clean, documented in-memory API for paused runs (`chat/base/scheduled_runs.rs`), which R6.21 (approve from the messenger) builds on.
- Strings in five languages (pt with "tu"); CSS on tokens.

## Capabilities

### New Capabilities

- `agents/schedule-runs`: the schedule kinds and their next run in words, Run now, missed runs, the pause for approval and its timeout, and keeping the computer awake.

### Modified Capabilities

None. The approval-risk spec's rule that sending and paying "SHALL be refused in scheduled runs" with "always ask" on stays as it is.

## Impact

- `src-tauri/src/chat/automation/tasks.rs`, `tasks/timing.rs`, `tasks/scheduler.rs` (layer 2): `Frequency::Hourly`, `RunPolicy`, missed-run policy in `take_due`, testable `start_now`, timing in an explicit time zone.
- New `src-tauri/src/chat/base/scheduled_runs.rs` (layer 0): the active and paused scheduled runs, a `ChatState` part.
- `chat/base/approval.rs`: the wait follows a paused run's limit; a timeout ends that run.
- `chat/turn/tools.rs`, `turn/engine/runner.rs` (`confirm_change`), `turn/host.rs`, `turn/engine/scheduled.rs` (layer 2): pause instead of refuse; notify; record the end.
- New `src-tauri/src/support/keep_awake.rs`: the sleep inhibitor, through the `dbus` crate the app already uses on Linux (no new dependency).
- `chat/commands.rs` (`TaskView.needsYou`), an event `chat://scheduled-runs`.
- Window: `pages/tasks.ts`, `core/clock.ts` (`nextRunLabel`), generated types, translations, `styles` on tokens.
- No new dependency, no new network call, no new static, no data migration.

## Out of scope

- The single "Precisa de ti" list across agents, scheduled runs and code tasks (R6.18).
- Answering from the messenger (R6.21); this change only gives it the API.
- Keeping a paused run across an app restart: the pause lives while the app runs; closing the app ends the run (documented).
- Pausing for code the run would execute (`code_gate`) and for background commands: those are still refused in scheduled runs.
- Scheduling a task "every N hours" from the chat's `schedule_task` tool (the editor and the agent wizard cover it).

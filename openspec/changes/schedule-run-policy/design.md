## Context

Scheduled tasks live in `chat/automation/tasks.rs` (`tasks.json`), are timed by `tasks/timing.rs` (the schedules engine in `schedules.rs` for daily, weekly and monthly; croner for cron), and are started by the 30-second loop in `tasks/scheduler.rs`. A run is `turn/engine/scheduled.rs::run_task`: a new unread chat, a turn in `ApprovalMode::Unattended` (or `Autonomous` when the task allows changes), the activity log's start and end (R6.11), the run's report for an agent (R6.8), a notification. With Privado on and no local model, the run fails with a reason (#135).

`take_due` already computes the next run from *now*, so a slot missed while the app was closed runs once, not once per slot; but always, however old. In `Unattended` mode, `turn/tools.rs` refuses every call that needs approval, and `Autonomous` refuses what is hard to undo (R6.4).

## Goals / Non-Goals

Goals: the plan row's three points (Run now and the schedule kinds; a missed run runs once at the next start; pause and notify when the run needs approval), plus the owner's additions in the task (the next run in words, a missed-run option, keep awake, a clean paused-run API for R6.21). Simple by default: every new option is behind "Mostrar opções avançadas".

Non-goals: see the proposal's "Out of scope".

## Decisions

### D1. Schedule kinds (`automation/tasks.rs`, `tasks/timing.rs`, layer 2)

- `Frequency::Hourly { every, minute }`: runs at `minute` past every hour whose number is a multiple of `every` (local time); `every` is a divisor of 24 (1, 2, 3, 4, 6, 8, 12), so the times are the same every day ("every 3 hours": 0:00, 3:00, …, 21:00). It is the cron rule `minute */every * * *` run by croner in the user's IANA time zone, so daylight-saving gaps and overlaps behave as cron does (a time skipped in spring runs at the first valid time; a time repeated in autumn runs once).
- Weekdays is not a new kind: the editor's "Weekdays" choice saves `Weekly { days: [0..4] }`, and a weekly task with exactly those days opens as "Weekdays". The backend already describes it as "Every weekday at …".
- Cron stays a kind; the editor offers it only with advanced options on, or when the task already uses it.
- Timing now takes an explicit time zone: `next_run(frequency, after)` is `next_run_in(frequency, after, zone)` with the user's zone (`iana_time_zone`, UTC when unknown). The non-engine rules (once, monthly on the 29th–31st, yearly, cron, hourly) use that zone instead of `chrono::Local`, so tests pin `Europe/Lisbon` and its DST changes without touching the process's `TZ`.
- The next run in words is computed in the window (`core/clock.ts → nextRunLabel`), in the browser's local time: "Today at {0}", "Tomorrow at {0}", the weekday ("Monday at {0}", seven whole sentences so each language words them its own way) within the week, else "On {0} at {1}" with a localized short date.

### D2. Run now

`chat_run_task` → `scheduler::run_now`, now split so the part that decides is testable: `tasks::start_now(config_dir, id, active)` refuses an unknown task and one whose run is still active (`ScheduledRuns::is_running(task)`, D4), marks it running and returns it, never touching `next_run` or `enabled`. The run is `RunTrigger::Manual`. The row's button is labelled "Run now" (pt "Correr agora").

### D3. Missed runs (`tasks.rs::take_due`)

`Task.policy: RunPolicy` (serde default; no migration) with `missed: MissedRuns`:

| Value | Meaning |
|---|---|
| `within { hours: 24 }` (default) | once, if the slot was missed by less than `hours` |
| `once` | once, however old |
| `skip` | never; wait for the next slot |

A slot counts as missed when the scheduler sees it more than 15 minutes late (`MISSED_AFTER`): the loop ticks every 30 seconds and starts 5 seconds after launch, so anything later means the app was closed or the computer asleep. A due task always gets its next run computed from *now*, so however many slots passed, at most one run starts. A skipped run sets `last_status = skipped` (shown as "Missed while the computer was off") and, for a one-time task, ends it. Why per task and not global: a daily news brief is stale after a day, a weekly report is not; one option on the task says it where it applies. Owner rule (default plus setting): "once, if missed by less than 24 h" is the default; the other two are the setting.

### D4. Paused runs (`chat/base/scheduled_runs.rs`, layer 0, a `ChatState` part)

`ScheduledRuns` holds, per conversation, the scheduled run in it: task id and title, the approval wait, whether to keep the computer awake, and, while it waits for the person, the paused approval. It is in the bottom layer because `base/approval.rs` consults it; it holds data only (and the keep-awake guard, from `support`). Its API, for R6.21 and the page:

```rust
impl ScheduledRuns {
    /// A run of `run.task_id` starts (run_task); `false` when one of that task already runs.
    pub(crate) fn begin(&self, run: ScheduledRun) -> bool;
    /// The run's conversation, once the turn has one.
    pub(crate) fn attach(&self, task: &str, conversation: &str);
    /// The run ended: `Ended::TimedOut` when nobody answered in time.
    pub(crate) fn end(&self, task: &str) -> Ended;
    /// Whether a run of `task` is active (Run now refuses a second one).
    pub(crate) fn is_running(&self, task: &str) -> bool;
    /// `Some` (title and wait) when an approval in `conversation` pauses the run.
    pub(crate) fn pauses(&self, conversation: &str) -> Option<Pause>;
    /// The runs waiting for the person now, oldest first.
    pub(crate) fn paused(&self) -> Vec<PausedRun>;
}
```

`PausedRun { task_id, title, conversation_id, request_id, tool, since, until }` is serializable (camelCase) and exported to TypeScript. **To answer a paused run from elsewhere**, call `PendingApprovals::respond(request_id, Some(conversation_id), decision)` with the ids from `paused()`; the run resumes exactly as if the card had been answered, the activity log records the decision, and `chat://scheduled-runs` fires. Nothing else is needed: the paused state is cleared by the waiting call itself.

**Messenger (R6.21, its D8 hook).** A paused run's card is an ordinary card: it waits in `request_approval_why`, which offers it to `remote_approval::Remote` before the pause starts. So a paused scheduled run can be approved or refused from Telegram with no extra code; the press goes through `Remote::answer` → `PendingApprovals::respond`, and `settled` records "From Telegram" in the activity log. The messenger's tokens live until the card settles, so they last the task's whole wait (24 h by default), not 15 minutes. What R6.21 keeps for the app (irreversible calls) never reaches a paused run: those are refused there (D5). Tested by `a_paused_run_continues_when_approved_from_the_messenger`.

`base/approval.rs` changes in one place: `request_approval_why` asks `ScheduledRuns::pauses(conversation)`; with `Some(pause)` it marks the run paused with the card's `request_id` (`pause`), waits up to `wait` instead of 15 minutes, and clears the pause when answered. On a timeout it also cancels the turn (`ChatState::cancel`) and marks the run timed out, so the run *ends* rather than carrying on with a refusal. The wait-and-mark part is a function of its own (`wait_paused`) that needs no app, so the pause → approve → continue and pause → timeout flows are tested without a window.

### D5. Where the pause happens, and what is still refused (R6.4)

`run_task` registers the run with `begin` when the task's `policy.onApproval` is `pause` (the default) and the turn is `Unattended` (the task does not allow changes; with "Allow changes" on, nothing ordinary asks). Then:

- `turn/tools.rs`: in `Unattended`, a call that needs approval is refused only when the run does not pause; when it pauses, a call that is hard to undo or always asks (`risk_here`, the machine's own asks) is still refused with the R6.4 sentence, and the rest goes to the normal card. The Decisor is not consulted (`consulted` already skips unattended modes, as the approval-risk spec requires).
- `turn/engine/runner.rs::confirm_change` (the organization, a task, a saved skill): `RefuseUnattended` becomes `Ask` for a run that pauses.
- `code_gate` (running code) and background commands keep refusing in scheduled runs (out of scope, noted for later).

Owner rule (default plus setting): pausing is the default; the per-task advanced option "When a run needs approval: Refuse and continue" keeps the previous behaviour. The R6.4 rule is kept as it was: in a scheduled run, what is hard to undo is refused, paused or not, because the owner's rule "irreversible actions ask for confirmation" is satisfied more strictly by not doing them at all when nobody is known to be watching.

`TauriHost::approve_why` sends the desktop notification ("{title}: needs you to approve a step to continue.", in the interface language via `ui_language::shown_text`) before the card, and emits `chat://scheduled-runs` around it. The chat is unread; the card waits in `state.approvals` until the chat is opened.

### D6. The end of a paused run

`run_task` calls `end` after the turn: `Ended::TimedOut` records the task as `timed_out` ("Nobody answered in time"), the activity log's run end as `Outcome::TimedOut` (the approval entry is already `timed_out` with `Decider::Timeout`), and the notification says it ended waiting. Approved or refused, the run continues and ends as before (`ok` or `failed`). The wait is `policy.waitHours` (default 24, 1–168).

If the app closes during a pause, the run ends with the process; its chat stays as it was, unread. Persisting a paused turn across restarts would need the turn engine to resume a tool call mid-step, which it cannot do today.

### D7. Keep awake (`support/keep_awake.rs`, outside `chat`)

`KeepAwake::acquire(why) -> Option<KeepAwake>`, released on drop. Linux, through the `dbus` crate already used for the tray's theme: logind's `Inhibit("sleep:idle", "Cortex", why, "block")` on the system bus (a file descriptor held while active); when that fails (Flatpak without system-bus access), the desktop portal's `org.freedesktop.portal.Inhibit` (suspend and idle), released by closing its request. macOS: a `caffeinate -i -s -w <pid>` child, killed on drop. Windows: none. `SetThreadExecutionState` holds only for the calling thread, and a run moves between Tokio threads, so it would need a dedicated thread; not simple, so left out (the option says so on Windows by doing nothing, and the design records it). `ScheduledRuns` holds the guard: taken at `begin` when the task asks for it, dropped while paused (a 24-hour wait must not keep a laptop awake), taken again on resume, dropped at `end`. Off by default; advanced, per task.

### D8. The window (`pages/tasks.ts`)

- The editor's "Repeat" menu: Once, Every few hours (with "every" and "minute past the hour"), Daily, Weekdays, Weekly, Monthly, Yearly, folder, feed, and Custom (cron) in advanced. An "Advanced" block with the three options of D3, D5 and D7, shown only with advanced options on.
- The row: "Next: Tomorrow at 09:00", a labelled "Run now" button, and statuses "Needs you" (with "Open" to its chat), "Missed while the computer was off", "Nobody answered in time". `TaskView.needsYou: PausedRun | null` comes from `ScheduledRuns::paused()`; the page reloads on `chat://scheduled-runs`.

## Approval and sandboxing

This change lets a scheduled run wait for a person instead of refusing; it never lets anything run without approval that did not before. A paused call is approved on the same card, in the same chat, with the same audit entry; a timeout is recorded as `timed_out`, never as a refusal. What is hard to undo or always asks is refused in scheduled runs as before.

## Platforms

Linux, macOS and Windows for everything but keep-awake, which works on Linux (logind or portal) and macOS (`caffeinate`) and does nothing on Windows (D7).

## Risks / Trade-offs

- A paused run holds a turn (and its chat) open for up to its wait; the person can stop it from the chat like any turn.
- A pause is lost when the app closes (D6).
- Hourly runs only on divisors of 24, which keeps times stable across days; "every 5 hours" is cron's job (advanced).

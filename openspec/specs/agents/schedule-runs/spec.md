# agents/schedule-runs Specification

## Purpose

When scheduled tasks run (repeat rules, time zones, missed runs, run now) and how a run that needs approval pauses, ends or is answered from elsewhere.

## Requirements

### Requirement: A task runs once, every few hours, daily, on weekdays, weekly, monthly, yearly or on cron
The task editor SHALL offer the schedules Once, Every few hours, Daily, Weekdays, Weekly, Monthly and Yearly, besides the folder and feed triggers. Every few hours SHALL run at a chosen minute past each hour whose number is a multiple of the chosen interval (1, 2, 3, 4, 6, 8 or 12 hours). Custom (cron) SHALL be offered only while "Mostrar opções avançadas" is on, or for a task that already uses it.

#### Scenario: Every three hours
- **WHEN** a task runs every 3 hours at minute 15 and it is 10:00
- **THEN** its next run is 12:15

#### Scenario: Cron is advanced
- **WHEN** advanced options are off and the person creates a task
- **THEN** the Repeat menu does not offer Custom (cron)

### Requirement: Next runs follow the time zone across daylight saving
Next runs SHALL be computed in the user's time zone: a time skipped in spring runs at the next valid time that day, and a time repeated in autumn runs once.

#### Scenario: Daylight saving in Lisbon
- **WHEN** a daily task at 01:30 in Europe/Lisbon is computed on the night the clocks go forward (01:00 becomes 02:00)
- **THEN** it runs once that night, at the next valid time, and at 01:30 again the night after
- **AND** on the night the clocks go back it runs once, not twice

### Requirement: The next run reads in words
The task list SHALL show each task's next run in words in the interface language: "today", "tomorrow" or the weekday within the coming week, with the time, and otherwise the date with the time.

#### Scenario: Tomorrow
- **WHEN** a task's next run is tomorrow at 9:00 and the interface is in Portuguese
- **THEN** its row says "Amanhã às 09:00"

### Requirement: Run now
Every scheduled task SHALL have a labelled "Run now" button that starts a run at once, without changing its next scheduled run. A task whose run is still going SHALL NOT start a second one.

#### Scenario: Run now leaves the schedule alone
- **WHEN** the person presses Run now on a daily task whose next run is tomorrow at 9:00
- **THEN** a run starts now and the next run is still tomorrow at 9:00

#### Scenario: Already running
- **WHEN** the person presses Run now while that task's run is still active
- **THEN** no second run starts and the person is told it is already running

### Requirement: A missed run runs once
When the app starts or the computer wakes after a task's scheduled time passed, the task SHALL run at most once, however many of its times passed. By default it SHALL do so only when the run was missed by less than 24 hours. An advanced per-task option "Recover missed runs" SHALL offer: once (whatever its age), don't recover, or once only if missed by less than a chosen number of hours (the default, 24). A run not recovered SHALL show as missed, and the task SHALL wait for its next time.

#### Scenario: Three missed days run once
- **WHEN** a daily task's runs were missed on three days while the computer was off and the app starts
- **THEN** the task runs once, and its next run is its next time from now

#### Scenario: Skip
- **WHEN** a task set to "don't recover" missed its time and the app starts
- **THEN** it does not run, its row says it was missed, and its next run is its next time from now

#### Scenario: Too old for the default
- **WHEN** a task with the default option missed its time by two days
- **THEN** it does not run at the start, and shows as missed

### Requirement: A scheduled run that needs approval pauses
When a scheduled run reaches a call that needs approval, and the task's option "When a run needs approval" is "Pause and notify me" (the default), the run SHALL pause with its state kept, the app SHALL post a desktop notification and show the task as needing the person with a way to open its chat, where the approval card waits. Approved or refused, the run SHALL continue. The option "Refuse and continue" SHALL keep refusing such calls as before.

#### Scenario: Pause, approve, continue
- **WHEN** a scheduled run without "Allow changes" wants to write a file
- **THEN** the run pauses, a notification says it needs the person, and the task shows "Needs you"
- **AND** when the person approves on the card, the file is written and the run continues to its answer

#### Scenario: Refuse and continue
- **WHEN** the task's option is "Refuse and continue" and the run wants to write a file
- **THEN** the call is refused and the run goes on without pausing

### Requirement: A paused run ends when nobody answers
If nobody answers a paused run within the task's wait (default 24 hours, an advanced option), the run SHALL end, recorded as timed out in the activity log for the approval and for the run. A paused run SHALL NOT survive the app closing.

#### Scenario: Nobody answers
- **WHEN** a paused run's wait passes without an answer
- **THEN** the run ends, the task shows "Nobody answered in time", and the activity log records the approval and the run's end as timed out

### Requirement: Scheduled runs never pause for what is hard to undo
A call that is hard to undo, or that always asks, SHALL still be refused in a scheduled run, never paused for.

#### Scenario: Hard to undo
- **WHEN** a scheduled run that may pause tries to delete a file
- **THEN** the call is refused without a card, as before

### Requirement: Paused runs can be answered from elsewhere
The app SHALL keep a list of the paused runs, each with its task, chat and approval request, and SHALL let any part of the app answer one by its request, with the same effect and the same activity-log entry as an answer on the card.

#### Scenario: Answered by request
- **WHEN** a paused run's request is answered with approval through the app's approvals, not on the card
- **THEN** the run continues and the paused list no longer has it

### Requirement: Keep the computer awake during a run
An advanced per-task option, off by default, SHALL keep the computer from sleeping while a run of the task is working, not while it is paused for approval. It SHALL use logind or the desktop portal on Linux and `caffeinate` on macOS; on Windows it SHALL do nothing.

#### Scenario: Off by default
- **WHEN** a task is created
- **THEN** its runs do not hold any sleep inhibitor

### Requirement: Run only the saved work
Manual and automatic runs SHALL execute the task without scheduling another routine and stop before model use when a connection chosen as needed by the routine is missing. The person or the assistant SHALL be who chooses it; the words of the routine SHALL NOT stop a run. The assistant SHALL be offered only the connections there are when it makes the routine; one that a saved routine names SHALL stay.

#### Scenario: Missing email
- **WHEN** a routine was given email as a connection it needs and no account is set up
- **THEN** it stops and offers a Connect action

#### Scenario: A new routine without an email account
- **WHEN** the assistant schedules a routine and no email account is connected
- **THEN** `schedule_task` does not list email among the connections it can choose

#### Scenario: A service only named
- **WHEN** a routine says not to send emails, or was saved before connections could be chosen
- **THEN** it runs

#### Scenario: Ready routine
- **WHEN** a ready routine starts
- **THEN** it executes its task once and cannot call schedule_task

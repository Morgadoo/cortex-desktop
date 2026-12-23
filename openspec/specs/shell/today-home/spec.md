# shell/today-home Specification

## Purpose

Hoje, the home the plain new chat opens: what needs the person, today's runs and events, active projects and recent results, with no network call.

## Requirements

### Requirement: The plain new chat opens Hoje
The home screen of a plain new chat (outside projects, agents and Code) SHALL show the greeting, today's date in the interface language, the message box first and focused, and below it the applicable Hoje sections in this order: Needs you, Working, Today, Active projects, Tomorrow, Recent results, Activity by day. Only daily navigation SHALL show activity totals; there SHALL be no rankings or per-person statistics.

#### Scenario: Opening the app
- **WHEN** a person with a project, an agent and a pending approval opens the app in simple mode
- **THEN** the message box has focus and Needs you precedes Today, Active projects, Recent results and Activity by day

#### Scenario: A project's new chat
- **WHEN** the person starts a new chat in a project
- **THEN** its home screen shows "New chat in" the project and no Hoje sections

### Requirement: Needs you reuses the Activity list
"Needs you" on Hoje SHALL show the Activity list's "Needs you" rows (the same rule, R6.18), at most three, each with its one action, and a link to the Activity page when there are more. It SHALL be hidden when nothing needs the person, and SHALL NOT be hideable by a setting.

#### Scenario: A pending approval
- **WHEN** an agent's run waits for approval of a simple step
- **THEN** Hoje shows its row with "Approve", and approving it there removes the row

#### Scenario: Nothing waits
- **WHEN** nothing needs the person
- **THEN** Hoje shows no "Needs you" heading

### Requirement: Today lists today's runs and events
"Today" SHALL list the scheduled runs still to come today and, when a calendar is set up in Ligações, today's calendar events: day-long events first, then by time, at most six, with a line for how many more. A calendar event SHALL show only its title, its time (or "All day") and its calendar's name.

#### Scenario: A reminder and an event
- **WHEN** a reminder is scheduled for 17:00 today and a calendar file has a meeting at 10:00
- **THEN** "Today" lists the meeting, then the reminder, each with its time

#### Scenario: Nothing scheduled
- **WHEN** the person has no scheduled task and no calendar
- **THEN** "Today" says in one sentence to ask for a reminder, with a "Try it" button that puts an example in the message box

### Requirement: Hoje makes no network call
Building Hoje SHALL use only window state, local planned runs for today and tomorrow, today's local calendar events and at most one initial bounded local activity query when enabled. Calendar links SHALL use local copies kept on assistant calendar reads, saving in Ligações or explicit refresh, with their read time. Hoje SHALL NOT fetch links by itself and removal SHALL drop the copy.

#### Scenario: A linked calendar never read
- **WHEN** a calendar link is set up and has no local copy
- **THEN** Hoje shows "Calendar not read yet" and no event from it, and makes no request

#### Scenario: Reading again on request
- **WHEN** the person presses "Read the calendar again"
- **THEN** the linked calendars are fetched, their copies replaced, and Hoje shows their events with the new read time

### Requirement: Active projects offer to continue
"Active projects" SHALL list the three projects whose latest chat is newest, each with that chat's title and when it changed, and "Continue", which opens that chat; a project without chats SHALL offer "New chat". A confidential chat's title SHALL NOT be shown.

#### Scenario: Continue
- **WHEN** the person presses "Continue" on a project
- **THEN** the project's latest chat opens

#### Scenario: Confidential latest chat
- **WHEN** a project's latest chat read confidential content
- **THEN** its row says "A confidential chat" instead of the title

### Requirement: Recent results show finished runs
"Recent results" SHALL list the Activity list's "Done" rows of agent runs and scheduled runs from the last seven days, at most three, newest first, with the row's action (the run's report when there is one).

#### Scenario: A finished scheduled run
- **WHEN** an agent's scheduled run finished this morning
- **THEN** "Recent results" shows it with "Report"

### Requirement: Empty states teach the next step
Each empty optional section SHALL teach one next step in one sentence with one action: the first reminder, the first project, the first agent. "Recent results" SHALL hide when there are agents but no results this week. A profile with no chat, project, agent or scheduled task SHALL see one "Get started" section with those three steps and the four everyday suggestions instead of the other sections. A section SHALL NOT say it is empty while its data is still loading.

#### Scenario: Fresh profile
- **WHEN** a new profile opens the app with a model set up
- **THEN** Hoje shows "Get started" with "New project", "New agent" and "Try it", and the four suggestions, and no other section

#### Scenario: Chats but no project
- **WHEN** the person has chats but no project
- **THEN** "Active projects" says what a project is in one sentence and offers "New project"

### Requirement: Simple and advanced mode, and hiding sections
Every Hoje section except Working SHALL show with advanced options off when applicable. Working SHALL appear after Needs you when work is running and either advanced options are on or a run started outside the window is active. Settings → Appearance → Start screen in advanced mode SHALL independently toggle Today, Active projects, Tomorrow, Recent results and Activity by day, all on by default.

#### Scenario: Advanced mode
- **WHEN** the only active run started inside the window and advanced options are on
- **THEN** Hoje shows Working with that run; with advanced options off it does not

#### Scenario: Outside work stays visible
- **WHEN** a terminal run is active in simple mode and a task is due tomorrow
- **THEN** Working shows the run and Tomorrow lists the task before Activity by day with default settings

#### Scenario: Hiding a section
- **WHEN** the person turns off Activity by day
- **THEN** Hoje skips its query and still shows pending approvals

### Requirement: Today lists the open work
After what is dated today, "Today" SHALL list the open tasks with no due day and no reminder, oldest first, each with "To do", leaving out an active project's next step and the tasks of a paused or finished project. When nothing is left today but the person has routines, a calendar or tasks, "Today" SHALL teach one next step in one sentence with "Try it".

#### Scenario: Open tasks without dates
- **WHEN** a project has four open tasks without dates, one of them its next step, and nothing is scheduled today
- **THEN** "Today" lists the three other tasks with "Por fazer", and the project row shows the next step

#### Scenario: An overdue task and open tasks
- **WHEN** a task was due last week and two other tasks have no date
- **THEN** "Today" lists the overdue task first, marked "Em atraso", then the two others

### Requirement: Tomorrow lists tomorrow's routines and tasks
"Tomorrow" SHALL list tomorrow's planned runs and the open tasks due or reminding tomorrow, each once, the tasks with no time first and then by time, at most three with a line for how many more. It SHALL be left out when tomorrow has nothing or while its read is loading. Tomorrow's runs SHALL be read with the same local command as today's.

#### Scenario: A reminder and a routine tomorrow
- **WHEN** a task reminds tomorrow at 9:00 and a routine runs tomorrow at 8:00
- **THEN** "Amanhã" lists the routine at 8:00, then the task at 9:00

#### Scenario: Nothing tomorrow
- **WHEN** nothing is planned or due tomorrow
- **THEN** Hoje shows no "Amanhã" heading

### Requirement: Active projects say how much is open
Each row of "Active projects" SHALL say how many tasks the project has open, beside its next step or latest chat, when it has any.

#### Scenario: A project with open tasks
- **WHEN** an active project has five open tasks
- **THEN** its row on Hoje says "5 tarefas por fazer"

### Requirement: Limited connector suggestion
Home SHALL suggest connections at most once, after three chats without a ready connection.

#### Scenario: Return after seeing the suggestion
- **WHEN** the person returns after seeing or dismissing the suggestion
- **THEN** the suggestion stays hidden

### Requirement: Find work by local date
The calendar SHALL label dates and counts without relying on colour, support keyboard and pointer selection, and show counts and source links by kind for the selected local day. Count distinct ordinary chats sent to, tasks created or completed, confirmed merges and agent runs started, once per kind and source per day. Temporary, confidential and deleted sources SHALL contribute neither labels nor counts. A project view SHALL limit results to its project.

#### Scenario: Duplicate notifications
- **WHEN** two messages go to one chat, a task opens and completes, a merge is reported twice and one run starts on Tuesday
- **THEN** Tuesday shows four items, one of each kind, and Back from the run restores Tuesday and focus

#### Scenario: Empty day
- **WHEN** the person selects an elapsed day without activity within the recorded range
- **THEN** the list explains that no work was recorded and offers to return to today

#### Scenario: Fresh profile
- **WHEN** a fresh profile opens Hoje
- **THEN** only the existing Get started experience appears without an empty calendar

### Requirement: Reach routine files from Recent results
In simple mode, Recent results SHALL keep the primary Report action and allow expansion of a single routine's recorded outputs on demand, without opening the Library or reading all file previews on page load. Expansion SHALL be available to keyboard and pointer users and SHALL NOT activate a containing row.

#### Scenario: Two similar routines on Today
- **WHEN** the person asks for more results on one of two similarly titled rows
- **THEN** only that invocation's results appear, the report first, and the fifth result is reachable in place
- **AND** refreshing the list does not move the selection to another invocation

#### Scenario: The original result is no longer available
- **WHEN** the person requests a result whose version cannot be verified
- **THEN** the app explains that the result is unavailable and does not substitute a newer version or send the person to the gallery

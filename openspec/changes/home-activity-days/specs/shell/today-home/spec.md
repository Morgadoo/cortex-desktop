# Spec Delta

## MODIFIED Requirements

### Requirement: The plain new chat opens Hoje
The home screen of a plain new chat (outside projects, agents and Code) SHALL show the greeting, today's date in the interface language, the message box first and focused, and below it the applicable Hoje sections in this order: Needs you, Working, Today, Active projects, Tomorrow, Recent results, Activity by day. Only daily navigation SHALL show activity totals; there SHALL be no rankings or per-person statistics.

#### Scenario: Opening the app
- **WHEN** a person with a project, an agent and a pending approval opens the app in simple mode
- **THEN** the message box has focus and Needs you precedes Today, Active projects, Recent results and Activity by day

#### Scenario: A project's new chat
- **WHEN** the person starts a new chat in a project
- **THEN** its home screen shows "New chat in" the project and no Hoje sections

### Requirement: Hoje makes no network call
Building Hoje SHALL use only window state, local planned runs for today and tomorrow, today's local calendar events and at most one initial bounded local activity query when enabled. Calendar links SHALL use local copies kept on assistant calendar reads, saving in Ligações or explicit refresh, with their read time. Hoje SHALL NOT fetch links by itself and removal SHALL drop the copy.

#### Scenario: A linked calendar never read
- **WHEN** a calendar link is set up and has no local copy
- **THEN** Hoje shows "Calendar not read yet" and no event from it, and makes no request

#### Scenario: Reading again on request
- **WHEN** the person presses "Read the calendar again"
- **THEN** the linked calendars are fetched, their copies replaced, and Hoje shows their events with the new read time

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

## ADDED Requirements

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

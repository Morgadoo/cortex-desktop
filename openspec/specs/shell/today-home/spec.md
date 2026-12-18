# shell/today-home Specification

## Purpose

Hoje, the home the plain new chat opens: what needs the person, today's runs and events, active projects and recent results, with no network call.

## Requirements

### Requirement: The plain new chat opens Hoje
The home screen of a plain new chat (not a project's, an agent's or Code's) SHALL show the greeting, today's date in the interface language, the message box first and focused, and below it the Hoje sections in this order: "Needs you", "Working" (advanced only), "Today", "Active projects", "Recent results". It SHALL show no statistics, counts per person or ranking.

#### Scenario: Opening the app
- **WHEN** a person with a project, an agent and a pending approval opens the app
- **THEN** the home screen shows the greeting, the date, the message box with the focus, and the sections "Needs you", "Today", "Active projects" and "Recent results" below it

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
Building Hoje SHALL use only the window's state and two local reads: today's planned runs and today's calendar events. A calendar link SHALL be shown from a local copy kept when the app already read that link (the assistant's calendar tool, saving in Ligações, or the person's "Read the calendar again" on Hoje), with the time it was read. Hoje SHALL NOT fetch a link by itself. The copy SHALL be dropped when its calendar is removed.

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
Every Hoje section except "Working" SHALL show with advanced options off. With "Show advanced options" on, "Working" SHALL be added after "Needs you". An advanced setting, Settings → Appearance → "Start screen", SHALL turn "Today", "Active projects" and "Recent results" on or off, all on by default.

#### Scenario: Advanced mode
- **WHEN** an agent's run is working and advanced options are on
- **THEN** Hoje shows "Working" with that run; with advanced options off it does not

#### Scenario: Hiding a section
- **WHEN** the person turns off "Active projects" under "Start screen"
- **THEN** Hoje no longer shows "Active projects", and "Needs you" still shows

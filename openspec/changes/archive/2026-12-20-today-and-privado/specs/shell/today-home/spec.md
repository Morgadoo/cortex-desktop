## MODIFIED Requirements

### Requirement: The plain new chat opens Hoje
The home screen of a plain new chat (not a project's, an agent's or Code's) SHALL show the greeting, today's date in the interface language, the message box first and focused, and below it the Hoje sections in this order: "Needs you", "Working" (advanced only), "Today", "Active projects", "Tomorrow" (only when tomorrow has something), "Recent results". It SHALL show no statistics, counts per person or ranking.

#### Scenario: Opening the app
- **WHEN** a person with a project, an agent and a pending approval opens the app
- **THEN** the home screen shows the greeting, the date, the message box with the focus, and the sections "Needs you", "Today", "Active projects" and "Recent results" below it

#### Scenario: A project's new chat
- **WHEN** the person starts a new chat in a project
- **THEN** its home screen shows "New chat in" the project and no Hoje sections

### Requirement: Simple and advanced mode, and hiding sections
Every Hoje section except "Working" SHALL show with advanced options off. With "Show advanced options" on, "Working" SHALL be added after "Needs you". An advanced setting, Settings → Appearance → "Start screen", SHALL turn "Today", "Active projects", "Tomorrow" and "Recent results" on or off, all on by default.

#### Scenario: Advanced mode
- **WHEN** an agent's run is working and advanced options are on
- **THEN** Hoje shows "Working" with that run; with advanced options off it does not

#### Scenario: Hiding a section
- **WHEN** the person turns off "Active projects" under "Start screen"
- **THEN** Hoje no longer shows "Active projects", and "Needs you" still shows

## ADDED Requirements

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

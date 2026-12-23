## ADDED Requirements

### Requirement: One row per task or chat
Activity SHALL show one row for each code task and each conversation. The ended replies that the app gave in it, known from the registry of runs, SHALL be folded inside that row, closed at first, each with how it ended and when. The reply that the row itself is about SHALL NOT be repeated inside it; no other ended reply SHALL be left out of the list.

#### Scenario: A task that waits, after a restart
- **WHEN** the app restarts, a code task stopped at its limit, and the registry holds an earlier completed reply of the same task
- **THEN** the task has one row, in "Needs you", with "1 earlier reply" inside it, and "Ended" has no row for that task

#### Scenario: A chat with several replies
- **WHEN** the registry holds three ended replies of one chat that has no other row in Activity
- **THEN** "Ended" shows one row, for the newest, with "2 earlier replies" inside it

#### Scenario: One reply
- **WHEN** a task to review had one reply, and the app restarts
- **THEN** its row is in "To review", with nothing folded inside it and no second row

#### Scenario: Opening an earlier reply
- **WHEN** the person opens the fold and presses one of its lines
- **THEN** the chat it was given in opens

### Requirement: An ended reply opens its chat
Opening the row of an ended reply that the app gave SHALL open the chat it was given in. When that chat was deleted, and for a run started outside the app, it SHALL open the run's own read-only page.

#### Scenario: A chat after a restart
- **WHEN** the app restarts and the person presses "Open" on a chat's row in "Ended"
- **THEN** the chat opens with its messages, not a page that says the run kept no record

### Requirement: An earlier reply is matched by conversation
A reply SHALL be matched to its task or chat by the conversation it ran in, never by title. A run started in a terminal, by a routine or by another tool SHALL keep its own row.

#### Scenario: Two tasks with the same title
- **WHEN** two code tasks have the same title and the registry holds an ended reply of each
- **THEN** each reply is inside the row of its own task

#### Scenario: A terminal run in the same conversation
- **WHEN** a run started in a terminal ended in the conversation of a task
- **THEN** it has its own row

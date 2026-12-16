# Spec Delta: code/tasks

## ADDED Requirements

### Requirement: Each task has a status worked out by the backend
The backend SHALL give every code task one status: queued with its position, working (a turn of its chat is running), needs you (a turn waits for an approval or an answer, or the last run failed), to review (the last run finished and the worktree has uncommitted changes or commits since its base), inactive, or archived. How the last run ended SHALL be kept with the task, so the status survives a restart.

#### Scenario: A task working
- **WHEN** a message is sent to a task's chat and its turn starts
- **THEN** the task's status is working

#### Scenario: Waiting for an approval
- **WHEN** a task's turn asks the user to approve a command
- **THEN** the task's status is needs you, and it is working again once the user answers

#### Scenario: Finished with changes
- **WHEN** a task's turn finishes after writing a file in its worktree
- **THEN** the task's status is to review, also after the app restarts

#### Scenario: Finished without changes
- **WHEN** a task's turn finishes and its worktree has no change and no commit since its base
- **THEN** the task's status is inactive

#### Scenario: A failed run
- **WHEN** a task's turn ends with an error
- **THEN** the task's status is needs you, marked as failed

### Requirement: Status changes reach the window as events
The backend SHALL emit an event with a task's new status whenever it changes: when its turn is queued or moves in the queue, starts, waits for an approval or an answer, resumes, finishes, fails or is cancelled, and when the task is created, archived or restored. It SHALL offer every task's current status in one call, for a window that opens later. The window SHALL NOT poll for statuses.

#### Scenario: A badge changes live
- **WHEN** the sidebar shows a task as inactive and a message is sent to its chat
- **THEN** its badge reads working without any reload, and to review when the turn finishes with changes

#### Scenario: A window opened later
- **WHEN** the window reloads while a task's turn waits for an approval
- **THEN** the task's badge reads needs you

### Requirement: A limit on tasks running at once, with a queue
The backend SHALL run at most the number of task turns set in the advanced setting "Code tasks running at once" (default 3, from 1 to 10). A message sent to a task's chat beyond the limit SHALL wait in a first-in, first-out queue, with its position shown, and SHALL start by itself when a running task turn finishes, fails or is cancelled. Cancelling a queued turn SHALL take it out of the queue. Chats that are not code tasks SHALL NOT be limited.

#### Scenario: Limit of one
- **WHEN** the limit is 1, a task's turn is running, and messages are sent to a second and then a third task
- **THEN** the second task shows queued at position 1 and the third at position 2, and neither turn starts

#### Scenario: A slot frees
- **WHEN** the running turn finishes, fails or is cancelled
- **THEN** the second task's turn starts and the third task moves to position 1

#### Scenario: Cancelling a queued turn
- **WHEN** the user cancels the second task's queued turn
- **THEN** it leaves the queue without starting, and the third task moves up

#### Scenario: Raising the limit
- **WHEN** two turns are queued and the user raises the limit by one
- **THEN** the first queued turn starts at once

#### Scenario: A plain chat
- **WHEN** the limit is reached and the user sends a message in a chat that is not a code task
- **THEN** its turn starts at once

#### Scenario: The setting is advanced
- **WHEN** the user opens Settings with "Show advanced options" off
- **THEN** "Code tasks running at once" is not shown; with it on, Tools and access shows it set to 3

### Requirement: The Code sidebar lists tasks by repository
Under Code, the sidebar SHALL list each repository as a header that folds and unfolds, showing its count of active tasks, with its active tasks under it, each with its title and its status badge (A trabalhar, Precisa de ti, Para rever, Inativa, or queued with its position). Archived tasks SHALL be hidden until the user opens the repository's archived row. Code chats that belong to no task SHALL be listed under "No repository". The Code home's list SHALL show the same badges.

#### Scenario: Two repositories
- **WHEN** one repository has two active tasks and one archived, and another has one active task
- **THEN** the sidebar shows both repositories with counts 2 and 1, three task rows with badges, and no archived task until "Archived (1)" is opened

#### Scenario: Folding a repository
- **WHEN** the user folds a repository's header and restarts the app
- **THEN** the repository's tasks stay hidden and its count stays shown

#### Scenario: A Code chat with no task
- **WHEN** a Code chat works in a repository's main checkout
- **THEN** it is listed under "No repository"

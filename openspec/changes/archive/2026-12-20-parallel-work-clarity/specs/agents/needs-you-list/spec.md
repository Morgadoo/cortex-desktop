## ADDED Requirements

### Requirement: One Activity list with four groups
The app SHALL offer one place, the "Activity" entry at the top of the Agents pillar's sidebar list, that shows four groups: "Needs you", "Working", "To review" and "Ended". It SHALL cover agent runs, routine runs and code tasks, and approvals waiting in any chat. Each row SHALL show its work state's badge, and each group heading a tooltip that says what it holds. The entry and the page SHALL be visible without "Show advanced options", and the page SHALL show no ranking and no statistics.

#### Scenario: Simple mode
- **WHEN** advanced options are off and the person opens the Agents pillar
- **THEN** the sidebar shows "Activity" above "Routines", and it opens a page with the groups "Needs you", "Working", "To review" and "Ended"

### Requirement: Needs you lists only what waits for an approval or an answer
"Needs you" SHALL list every approval waiting in a chat, agent run, routine run or code task (not a mini app's); routine runs paused for approval; a live turn waiting for an answer; and code tasks waiting for an approval or an answer. Each item SHALL be listed once. Work to review SHALL be in "To review"; failed runs and orphaned tasks SHALL be in "Ended", marked Interrompida.

#### Scenario: A pending approval
- **WHEN** an agent's run asks to approve a tool call
- **THEN** a row for it appears in "Needs you" with the agent's name and the question, and the badge count goes up by one

#### Scenario: A paused routine run
- **WHEN** a routine run pauses for approval
- **THEN** one row appears in "Needs you" for it, not one for the routine and another for the approval

#### Scenario: A failed run
- **WHEN** a routine run fails
- **THEN** its row is in "Ended" marked Interrompida, with why it failed, and the Agents badge does not count it

### Requirement: To review lists code work ready for the person
"To review" SHALL list code tasks whose last run finished with changes and tasks with an open pull request, with the action "Rever" or the pull request.

#### Scenario: A task to review
- **WHEN** a task's turn finishes with changes
- **THEN** its row moves from "Working" to "To review", and the Agents badge does not change

### Requirement: Ended lists recent results with their report or pull request
"Ended" SHALL list the runs and code tasks that completed or were interrupted in the last 7 days, newest first, and "Show more" SHALL list the older ones. A routine run of an agent SHALL link to its run report (R6.8); a code task with a pull request SHALL link to the pull request. A routine run started with "Run now" SHALL be called a routine run, not a scheduled one.

#### Scenario: A finished routine run
- **WHEN** a routine run of an agent finishes
- **THEN** its row is in "Ended" with the action "Report", which opens that run's report

#### Scenario: Older than a week
- **WHEN** a run finished 10 days ago
- **THEN** it is not shown until the person presses "Show more"

## REMOVED Requirements

### Requirement: One Activity list with three groups
**Reason**: A fourth group, "To review", takes work to review out of "Needs you".
**Migration**: Replaced by "One Activity list with four groups", which keeps the scenario "Simple mode".

### Requirement: Needs you lists what waits for the person
**Reason**: "Needs you" now means an approval or an answer only; reviews and failures moved to their own groups.
**Migration**: Replaced by "Needs you lists only what waits for an approval or an answer", which keeps the scenarios "A pending approval" and "A paused scheduled run" (as "A paused routine run") and changes "A failed run, then opened".

### Requirement: Done lists recent results with their report or pull request
**Reason**: The group is "Ended" and holds interrupted work too.
**Migration**: Replaced by "Ended lists recent results with their report or pull request", which keeps both scenarios.

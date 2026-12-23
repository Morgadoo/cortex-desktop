# agents/needs-you-list Specification

## Purpose

One Activity page that groups what needs the person, what is working and what is done across agent runs, scheduled runs, code tasks and chat approvals, with a badge that follows the events.

## Requirements

### Requirement: Working lists what runs now
"Working" SHALL list agent runs, scheduled runs and code tasks running or queued now, each with how long it has run.

#### Scenario: A running agent
- **WHEN** an agent's turn is running
- **THEN** its row is in "Working" with the time since it started, and moves to "Done" when the turn ends

### Requirement: Each row says what, who, where, which model, and one action
Each row SHALL show what it is (agent run, scheduled run, code task or chat), which agent or task, where it runs (this computer, the agent's machine, or a code worktree), the model, and one action: Open, Approve, Review, Report or Pull request.

#### Scenario: A code task
- **WHEN** a code task is running
- **THEN** its row says it is a code task, names it, says it runs in a code worktree and shows its model

### Requirement: Only simple approvals are approved from the row
A row SHALL offer Approve only when the request is not irreversible and does not always ask (the rule of the messenger approvals, which covers a machine's irreversible actions), did not follow untrusted content, its chat is not confidential, and the setting "Approve simple steps from the Activity list" is on (default on, advanced). Otherwise the row SHALL offer Review, which opens the chat with the full card.

#### Scenario: A simple approval
- **WHEN** an agent asks to write a file in a chat that is not confidential
- **THEN** its row offers Approve, and pressing it lets the call run and removes the row

#### Scenario: An irreversible approval
- **WHEN** an agent asks to delete files recursively
- **THEN** its row offers Review, which opens the chat where the full card is

#### Scenario: The setting is off
- **WHEN** the setting is off
- **THEN** every approval row offers Review

### Requirement: Rows hold no confidential content
A row SHALL NOT show a call's arguments. A row of a chat that read confidential or restricted content (R5.10) SHALL show neither the chat's title nor the tool, only that a confidential chat needs approval.

#### Scenario: A confidential chat asks
- **WHEN** a chat marked confidential asks to approve a call
- **THEN** its row says "A confidential chat" and "Needs your approval", and offers Review

### Requirement: The count follows the events
The number of "Needs you" rows SHALL show as a badge on the Activity entry and on the Agents pillar entry. The list and the badge SHALL follow the existing events (approval requests and resolutions, chat events, scheduled-run changes, code-task statuses) without polling for data.

#### Scenario: An approval is answered elsewhere
- **WHEN** a waiting approval is answered in its chat or from the messenger
- **THEN** its row leaves "Needs you" and the badge count goes down, without reloading the page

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

### Requirement: Report opens only the recorded routine result
Activity's Report action SHALL open the `run-report` version for the selected routine invocation in its own conversation. A missing or contradictory identity SHALL result in an unavailable notice, never a guess from a title, modification time, conversation or live attempt alone.

#### Scenario: Another document is newer
- **WHEN** a later invocation produces a newer report and a newer document for the same task
- **THEN** the earlier row's Report opens the earlier report version

#### Scenario: A legacy task has no invocation ID
- **WHEN** the person asks for the report of a run without verifiable identity
- **THEN** Activity explains the missing result and the person can still open the conversation

#### Scenario: The report is private
- **WHEN** the conversation or its report is confidential or restricted
- **THEN** Report opens the conversation and says the result is private and where to find it, without naming it

#### Scenario: The app restarts after a routine ended
- **WHEN** the local registry of runs still holds an ended routine run whose conversation is listed and whose task remembers how it ended
- **THEN** Activity and Today show that run once, with its Report and its results, and no second row without them
- **AND** a run nothing else accounts for keeps its own row

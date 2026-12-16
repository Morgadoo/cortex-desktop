# Spec Delta: code/tasks

## ADDED Requirements

### Requirement: A run's end records what it changed
When a task's run ends, the backend SHALL count, in the task's worktree against the task's base, the files changed and the lines added and removed, committed or not, new files included, and SHALL keep the count with how the run ended. The task's status, as listed for a window and as sent in status events, SHALL carry the task's last run with its count.

#### Scenario: Counting a run's changes
- **WHEN** a task's run commits one changed file and leaves a new, uncommitted file of 5 lines
- **THEN** the task's last run records 2 files and at least 5 added lines, and the status event that follows carries it

#### Scenario: A run with no worktree
- **WHEN** a task's run ends and its worktree cannot be read by git
- **THEN** the run's end is recorded without a count

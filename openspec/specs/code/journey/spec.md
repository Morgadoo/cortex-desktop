# code/journey Specification

## Purpose

The end-to-end user journeys that drive the real app through WebDriver to check the Code pillar as a person meets it: parallel tasks, approvals, restore points, review, pull request, merge, cleanup and archive.

## Requirements

### Requirement: The Code pillar has an end-to-end user journey
The repository SHALL contain a user journey, run with `e2e/user-journeys/run.sh code`, that drives the built app through its window from an empty profile, from adding a repository to archiving a task: three tasks in their own worktrees, their statuses in the sidebar and on the board, approvals, a restore point, review, pull request, merge and cleanup. It SHALL write a screenshot and a pass or FAIL line per step, need no network besides a small model, and wait on state rather than fixed times.

#### Scenario: Three tasks at once
- **WHEN** the journey has sent one turn to each of the three tasks
- **THEN** all three show "Needs you" in the sidebar at the same moment and the board's "Needs you" column holds the three

#### Scenario: A command card goes away once approved
- **WHEN** the journey presses Continue on a task's command card
- **THEN** the card leaves the chat while the task works, and no call was asked about twice

#### Scenario: From review to cleanup
- **WHEN** the journey commits a task's changes, opens its pull request, merges it and cleans the task up
- **THEN** the remote's default branch has the change, and the task's worktree, its branch here and on the remote, and its restore points are gone

### Requirement: The Code journey runs without a model
The repository SHALL offer the same journey without a model (`run.sh code-offline`), which needs no provider file or key: the journey writes the tasks' changes into their worktrees itself and checks the worktrees, branches, sidebar, board, restore point, review, pull request, merge, cleanup and archive.

#### Scenario: Run with no provider
- **WHEN** a contributor runs `e2e/user-journeys/run.sh code-offline` with no provider file
- **THEN** every step passes and no model is called

### Requirement: The journeys run on demand, not in CI
The user journeys SHALL run only when a person or an agent starts them, on Linux, and SHALL record their results in the change that ran them; CI SHALL NOT run them.

#### Scenario: CI
- **WHEN** CI runs on a pull request
- **THEN** no user journey runs

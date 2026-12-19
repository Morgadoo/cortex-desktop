## ADDED Requirements

### Requirement: Creating a task shows its progress
While a new task's worktree is being prepared, the New task dialog SHALL stay open with its create button disabled and showing that the task is being prepared, and SHALL NOT close on Escape or a click outside it. When the task exists the dialog SHALL close and its chat SHALL open; when creation fails the dialog SHALL close and the error SHALL be shown.

#### Scenario: A slow worktree
- **WHEN** the person creates a task in a repository whose worktree takes seconds to prepare
- **THEN** the dialog shows "Preparing task…" until the task's chat opens

### Requirement: A commit leaves a receipt
After a commit from the Changes panel, the panel SHALL show the commit's short hash and message, and, for a task with no pull request, a way to view the branch.

#### Scenario: First commit of a task
- **WHEN** the person commits all changes of a task that has no pull request
- **THEN** the panel shows "Committed <hash>: <message>" and a "View branch" button

### Requirement: The Run by hint matches the runner
The hint under "Run by" SHALL describe Cortex's sandbox when Cortex runs the task and the external agent's own tools and permissions when an external agent does, and SHALL follow the selection as it changes.

#### Scenario: Cortex chosen
- **WHEN** the New task dialog opens with Cortex selected
- **THEN** the hint says Cortex works in its own sandbox with the person's approval mode

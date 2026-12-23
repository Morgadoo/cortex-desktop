## ADDED Requirements

### Requirement: A run that left its branch keeps commits that the report does not show
When a `--code` run ends away from its own branch, on a detached HEAD or on another branch, and there are commits that only its worktree or its branch has, the worktree and the branch SHALL stay without `--keep`, and the run SHALL say where the worktree is.

#### Scenario: A commit on a detached HEAD
- **WHEN** the run detached its HEAD and made a commit there
- **THEN** the worktree stays, and the report and the error output say where it is

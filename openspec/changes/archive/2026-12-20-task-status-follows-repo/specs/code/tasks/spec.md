## ADDED Requirements

### Requirement: Code task status follows repository history
Listing tasks SHALL trigger a rate-limited check per repository of the local and origin default branches. A failed fetch SHALL leave local checks available. A non-empty task SHALL count as merged if its tip is reachable, all its stable patches are present since the base, or the default advanced and matches all changed paths. Detection SHALL leave local branches and worktrees untouched.

#### Scenario: Another branch delivers the work
- **WHEN** a squash or rebase delivers the task under a different branch name
- **THEN** its badge shows integration with date and short commit and it leaves To review

#### Scenario: Work is closed
- **WHEN** the task branch disappears or a PR for its tip closes without merging and no integration is found
- **THEN** the task shows Closed, while archived tasks remain archived

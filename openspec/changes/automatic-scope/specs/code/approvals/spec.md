## MODIFIED Requirements

### Requirement: "Edits on its own" changes files without a card
In the "Edits on its own" mode a file change SHALL run without an approval card, unless it is hard to undo or names the app's own data. A command proven to only read SHALL run without one too, as `permissions/approval-risk` describes. Every other command and action SHALL still ask, and the mode's description SHALL say so.

#### Scenario: Editing a file
- **WHEN** the model edits a file in a task's worktree in "Edits on its own"
- **THEN** no card is shown and the file changes

#### Scenario: A command that only reads
- **WHEN** the model runs `ls src`, or `git status` in the task's sandbox, in the same mode
- **THEN** no card is shown

#### Scenario: A command that may change something
- **WHEN** the model runs `npm test` in the same mode
- **THEN** a card asks

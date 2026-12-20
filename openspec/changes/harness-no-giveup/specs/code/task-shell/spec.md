## ADDED Requirements

### Requirement: Code tasks use the actual checkout
Desktop and headless Code SHALL identify the repository root, current branch or detached state and default branch from origin HEAD, current branch or first local branch in that order, warning against assuming `main`.

#### Scenario: Detached checkout without a remote
- **WHEN** only a local master branch exists and HEAD is detached
- **THEN** the prompt reports detached HEAD and master as the base

### Requirement: Unexplained empty work gets one more chance
Within the turn limits Code SHALL prompt once on an otherwise accepted unexplained clean ending with unchanged HEAD unless done-check is disabled. Plan mode, scheduled runs, workers, declined actions and interactive turns limited to delegation or background process management are exempt.

#### Scenario: Exploration stops twice
- **WHEN** a task ends twice with no edits and no explanation of why changes are unnecessary
- **THEN** only the first ending triggers the empty-diff note

### Requirement: Tool results fit a bounded reading budget
Code SHALL show both ends of long command output with an omission notice and paginate long text reads.

#### Scenario: Long build log
- **WHEN** a command exceeds the model view budget
- **THEN** the model sees the beginning and final diagnostics

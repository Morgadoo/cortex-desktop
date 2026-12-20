# code-trial Specification

## Purpose

Keep Code tasks tied to the checkout the person selected and show when delegated work has finished.

## Requirements

### Requirement: Explicit checkout selection
Code SHALL accept an explicitly approved linked checkout and require native confirmation for startup grants.

#### Scenario: Approve a linked repository
- **WHEN** the person confirms the requested worktree
- **THEN** a task can branch from it without selecting the main checkout

### Requirement: Task completion
Code SHALL settle child timers at completion, instruct the agent to check and commit changes and offer a way to request checks.

#### Scenario: A child finishes
- **WHEN** a terminal child record arrives
- **THEN** stale running progress cannot restart its timer

### Requirement: Navigation
Code SHALL open its home and projects SHALL offer repository setup in context.

#### Scenario: A project has no repository
- **WHEN** the person adds one from the empty selection
- **THEN** the project remains available for configuration

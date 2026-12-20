## Purpose

Make the authority, progress and output of a Chat or Code run visible in its conversation.

## ADDED Requirements

### Requirement: Composer controls
Chat and Code SHALL expose approval mode beside add. Active Code tasks SHALL offer Cortex Code by default and available external runners beside the model.

#### Scenario: Choose a runner
- **WHEN** a user switches to an available ACP agent
- **THEN** the next task turn uses the saved selection

### Requirement: Auto review
Auto SHALL submit code and command decisions with an action summary to the risk reviewer while preserving mandatory approvals.

#### Scenario: Routine work
- **WHEN** a task creates src, runs cargo init or writes a local file safely
- **THEN** routine work proceeds without a prompt while deletion, suspicious downloads and sandbox escape require approval

### Requirement: Run feedback
The timeline SHALL keep plans aligned, use transparent icons and distinguish pending from delivered instructions.

#### Scenario: Steer a run
- **WHEN** a user sends an instruction during work
- **THEN** it appears immediately and changes to delivered on consumption

### Requirement: Interactive output
The conversation SHALL offer an isolated side preview for generated HTML.

#### Scenario: Open a game
- **WHEN** the user clicks its card
- **THEN** the game accepts input without access to the parent document

### Requirement: Simple Code home
Code SHALL prioritize repositories and tasks and keep worktree options under Advanced.

#### Scenario: Pick a folder
- **WHEN** a user selects a folder
- **THEN** the user can proceed without choosing a branch strategy

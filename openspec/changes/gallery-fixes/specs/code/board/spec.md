## ADDED Requirements

### Requirement: Explicit repository selection
Code SHALL require folder selection before sending and distinguish duplicate repository names by parent.

#### Scenario: Cancel folder selection
- **WHEN** the user sends without a folder and cancels selection
- **THEN** the draft and mode remain and no chat starts

#### Scenario: Compact board
- **WHEN** a repository opens
- **THEN** the header reveals the path only on hover and long branch names use ellipses

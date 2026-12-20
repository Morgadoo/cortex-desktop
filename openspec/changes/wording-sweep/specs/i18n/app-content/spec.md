## ADDED Requirements

### Requirement: Plain language for task actions

The interface SHALL describe separate task folders and project access limits in everyday language in English and all five translations. European Portuguese SHALL address the user as tu.

#### Scenario: Choosing where to work

- **WHEN** a person chooses a separate folder in Code
- **THEN** the option describes the folder and its own branch without requiring knowledge of worktrees

#### Scenario: Project limits cannot be applied

- **WHEN** a project request cannot be restricted to the project
- **THEN** the message explains the access limit without requiring knowledge of runners

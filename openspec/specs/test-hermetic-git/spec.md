# test-hermetic-git Specification

## Purpose

Keep tests independent of the surrounding Git checkout and of the developer's home folder.

## Requirements

### Requirement: Git fixture isolation
Tests SHALL ignore system and global Git configuration and SHALL prevent discovery outside the fixture.

#### Scenario: Nested task creation
- **WHEN** a test creates a task in a nested repository or tries a plain folder
- **THEN** only the nested repository permits creation and the outer branches and worktree list remain unchanged

### Requirement: Private probe home
Sandbox write tests SHALL target a disposable home and skip the probe without isolation.

#### Scenario: Missing sandbox
- **WHEN** no sandbox can run
- **THEN** no home write is attempted

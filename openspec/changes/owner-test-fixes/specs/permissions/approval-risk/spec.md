## ADDED Requirements

### Requirement: Confined chat checks
Chat SHALL default to Auto and allow reversible sandbox tests while retaining approval for irreversible or unconfined operations.

#### Scenario: Local Node test
- **WHEN** a sandboxed Node heredoc reads the chat's game.js in Auto
- **THEN** no approval interrupts the test

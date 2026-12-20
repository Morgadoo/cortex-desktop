## ADDED Requirements

### Requirement: Run only the saved work
Manual and automatic runs SHALL execute the task without scheduling another routine and stop before model use when a required connection is missing.

#### Scenario: Missing email
- **WHEN** a routine needs an unconfigured email account
- **THEN** it stops and offers a Connect action

#### Scenario: Ready routine
- **WHEN** a ready routine starts
- **THEN** it executes its task once and cannot call schedule_task

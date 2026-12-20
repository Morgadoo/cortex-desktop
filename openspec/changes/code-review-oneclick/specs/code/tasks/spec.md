## ADDED Requirements

### Requirement: Guided task review
The Changes panel SHALL show diff totals, check state and a primary next action. It SHALL disable integration for unsaved work and offer an explanation and Save changes. Save SHALL supply an editable message and use a temporary identity when Git lacks one, explaining this once. Failures SHALL offer localized recovery without Git output.

#### Scenario: Dirty task in branch view
- **WHEN** a task has unsaved files and the user views committed work
- **THEN** integration stays disabled and saving requires no typing

#### Scenario: Review ready
- **WHEN** a clean task is ready to integrate
- **THEN** the panel identifies the destination, permits integration in one click and keeps method selection available

#### Scenario: Review needs changes
- **WHEN** review comments await delivery
- **THEN** the user can request changes from the task agent

#### Scenario: Review fails
- **WHEN** reading or applying the changes fails
- **THEN** a translated card offers retry

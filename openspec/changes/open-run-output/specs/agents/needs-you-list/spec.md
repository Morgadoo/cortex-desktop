# Spec Delta

## ADDED Requirements

### Requirement: Report opens only the recorded routine result
Activity's Report action SHALL open the `run-report` version for the selected routine invocation in its own conversation. A missing or contradictory identity SHALL result in an unavailable notice, never a guess from a title, modification time, conversation or live attempt alone.

#### Scenario: Another document is newer
- **WHEN** a later invocation produces a newer report and a newer document for the same task
- **THEN** the earlier row's Report opens the earlier report version

#### Scenario: A legacy task has no invocation ID
- **WHEN** the person asks for the report of a run without verifiable identity
- **THEN** Activity explains the missing result and the person can still open the conversation

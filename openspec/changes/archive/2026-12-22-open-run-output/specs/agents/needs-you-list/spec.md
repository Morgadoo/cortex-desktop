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

#### Scenario: The report is private
- **WHEN** the conversation or its report is confidential or restricted
- **THEN** Report opens the conversation and says the result is private and where to find it, without naming it

#### Scenario: The app restarts after a routine ended
- **WHEN** the local registry of runs still holds an ended routine run whose conversation is listed and whose task remembers how it ended
- **THEN** Activity and Today show that run once, with its Report and its results, and no second row without them
- **AND** a run nothing else accounts for keeps its own row

## ADDED Requirements

### Requirement: Routine results explain missing evidence
The routine history and agent report SHALL identify why a turn was unverified.

#### Scenario: Text imitates a call
- **WHEN** a routine ends with only a textual tool call
- **THEN** its result explains that the call was written as text and does not report success

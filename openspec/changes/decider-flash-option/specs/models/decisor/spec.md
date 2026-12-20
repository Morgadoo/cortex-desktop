## ADDED Requirements

### Requirement: Optional Flash reader
Advanced Decisor settings SHALL offer Decider Flash v1.3 with its measured 57 of 68 result. The local chat reader SHALL remain the default.

#### Scenario: Explicit selection
- **WHEN** Flash is selected and its server is ready
- **THEN** the local tier reads from Flash through the local decision endpoint

#### Scenario: Unavailable reader
- **WHEN** Flash is selected but missing, starting or fails to answer
- **THEN** the local tier tries the local chat reader

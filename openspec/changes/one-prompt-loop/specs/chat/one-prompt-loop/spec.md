## ADDED Requirements

### Requirement: A plain question stays plain
A chat turn that answers without making anything SHALL NOT get a list, a check, a review or an added model call from this capability.

#### Scenario: A greeting
- **WHEN** the person writes a greeting and the assistant answers without a tool
- **THEN** the turn ends with that answer after one model call

### Requirement: Added work respects the limits and Stop
Every model call or tool run this capability adds SHALL count towards the turn's existing limits and SHALL end when the person stops the turn.

#### Scenario: Stop during added work
- **WHEN** the turn is continuing on its own and the person presses Stop
- **THEN** no further model call or tool run starts and the finished work is kept

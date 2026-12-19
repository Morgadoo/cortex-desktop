## ADDED Requirements

### Requirement: A turn stopped at a limit waits for the person
After a cost, monthly, time or step limit stop, the page SHALL neither request follow-ups nor send queued messages automatically. The follow-up command SHALL return no suggestions without calling a model. The existing limit card SHALL remain the only limit notice.

#### Scenario: Messages are waiting
- **WHEN** a turn reaches a limit with messages queued
- **THEN** all messages remain visible in order and the person can send the next one

#### Scenario: No messages are waiting
- **WHEN** a turn reaches a limit with suggestions enabled and the queue empty
- **THEN** no follow-up request is made

#### Scenario: Normal completion
- **WHEN** a turn succeeds without a limit stop
- **THEN** the next unpaused message goes automatically, or with an empty queue eligible follow-ups are requested

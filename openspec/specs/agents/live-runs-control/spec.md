# agents/live-runs-control Specification

## Purpose

Let the person following a local terminal run guide it and decide pending actions safely.

## Requirements

### Requirement: Control a recorded terminal turn
The window SHALL offer stop and guidance only for controllable live turns and queue literal follow-ups only for terminal chat.

#### Scenario: Command replay
- **WHEN** a sequence is repeated or a print run receives a queue command
- **THEN** the executor records refusal without applying it

### Requirement: Decide once
The executor SHALL accept only the first matching answer, audit its origin and keep mandatory approvals mandatory. Print mode SHALL deny by default and wait with --ask for --ask-wait seconds (default 900).

#### Scenario: Concurrent answers
- **WHEN** terminal and window answer together
- **THEN** one answer takes effect and the card closes on both surfaces

#### Scenario: No valid answer
- **WHEN** only an unrelated request ID arrives before expiry
- **THEN** the action is refused

#### Scenario: New card
- **WHEN** outside approvals are enabled and a card appears
- **THEN** the window offers a decision and gives one generic system alert

## ADDED Requirements

### Requirement: Web and Files respect the agent's machine
When the agent has a machine, the turn SHALL use only machine implementations of Web and Files or make these tools unavailable with a reason. No call SHALL fall back to the host, including after restart.

#### Scenario: An agent has broad desktop permissions
- **WHEN** a machine agent requests a host-only file or a domain refused by its machine
- **THEN** neither the host filesystem nor the host browser or search service handles the request, and the interface explains the restriction

#### Scenario: Reopening with a stopped machine
- **WHEN** the app reloads the saved agent and the machine has yet to start
- **THEN** the host-only file and refused domain remain inaccessible through Web and Files

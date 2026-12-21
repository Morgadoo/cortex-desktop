## ADDED Requirements

### Requirement: Browse ACP agents on demand
Cortex SHALL contact the official ACP registry only when the user opens the catalogue and SHALL respect private mode.

#### Scenario: Visit Code home
- **WHEN** the user views local agents without opening the catalogue
- **THEN** no registry request or installation occurs

### Requirement: Confirm an external agent
Cortex SHALL require explicit consent for the selected distribution, construct structured npx or uvx arguments or verify a matching binary against SHA-256, and never run registry shell strings.

#### Scenario: Add an agent
- **WHEN** the user confirms a supported distribution and setup succeeds
- **THEN** the existing task model list includes the new ACP agent and preserves manual entries

#### Scenario: Reject a corrupted download
- **WHEN** a binary fails integrity verification
- **THEN** no executable or agent is installed

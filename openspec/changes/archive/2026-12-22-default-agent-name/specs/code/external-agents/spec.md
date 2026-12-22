## ADDED Requirements

### Requirement: New task respects the repository's default runner
The Code interface SHALL call the native runner Cortex and let users save a default per repository on this device. New task SHALL preselect that runner only when available. The submitted choice SHALL take precedence without changing the default or other tasks.

#### Scenario: Reload and override
- **WHEN** a user saves an available agent for one repository, reloads and opens New task there
- **THEN** Run by shows that agent and choosing Cortex creates a native task while retaining the default only in that repository

#### Scenario: Agent unavailable
- **WHEN** the saved agent is absent from the current list
- **THEN** New task defaults to Cortex even if a different external agent is available

#### Scenario: Reset
- **WHEN** the user saves Cortex as the repository default
- **THEN** subsequent new tasks start with Cortex and existing tasks keep their runners

## ADDED Requirements

### Requirement: Offline task builds
The shell SHALL direct Cargo output to a task-specific cache outside the checkout and Cortex SHALL provide its pinned OpenSpec CLI with installed development dependencies.

#### Scenario: Two tasks without registry access
- **WHEN** two Cortex tasks with seeded dependencies build and validate offline
- **THEN** they use distinct Cargo targets and the locally installed validator

## ADDED Requirements

### Requirement: Linux CI isolates container commands
Linux Rust tests and user journeys SHALL prevent PATH-based container probes from starting a real engine directly or through a host bridge. Test and cleanup errors SHALL still fail CI.

#### Scenario: An engine is installed
- **WHEN** a test profile probes a container CLI on the runner
- **THEN** the command fails without initialising overlay storage in the profile

#### Scenario: Cleanup fails
- **WHEN** removal of a journey profile fails
- **THEN** the job fails and retains its failure evidence

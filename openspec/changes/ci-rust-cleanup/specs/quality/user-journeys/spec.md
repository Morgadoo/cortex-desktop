## ADDED Requirements

### Requirement: Linux CI isolates container commands for disposable journey profiles
Only the Linux CI journey invocation SHALL block PATH-based container CLI probes, including host bridges. Journey and cleanup errors SHALL still fail CI.

#### Scenario: An engine is installed
- **WHEN** the app probes a container CLI in a disposable journey profile
- **THEN** the command fails without initialising overlay storage in the profile

#### Scenario: Other steps run
- **WHEN** the Rust job or another journey job step runs
- **THEN** its command lookup is unchanged

#### Scenario: Cleanup fails
- **WHEN** removal of a journey profile fails
- **THEN** the job fails and retains its failure evidence

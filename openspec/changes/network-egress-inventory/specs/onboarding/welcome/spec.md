## ADDED Requirements

### Requirement: The welcome asks once about automatic update checks
The welcome's last step SHALL show, beside "I'm a programmer", a switch "Check for updates automatically?" that is off. Starting the first chat with it on SHALL turn automatic update checks on; leaving it off, skipping the step or skipping the welcome SHALL leave them off.

#### Scenario: Turned on
- **WHEN** the person turns the switch on and starts the first chat
- **THEN** automatic update checks are on

#### Scenario: Skipped
- **WHEN** the person presses "Skip setup"
- **THEN** automatic update checks stay off and no update check is made at the next start

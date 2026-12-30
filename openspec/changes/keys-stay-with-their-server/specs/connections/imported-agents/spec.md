## ADDED Requirements

### Requirement: Importing an agent starts nothing
The tool servers in an imported agent's file SHALL be added turned off. The app SHALL show the whole command or address of each one with a switch, and SHALL start or contact it only after the person turns it on. The imported agent SHALL NOT bring access to vault secrets, network access for its code, or the right to manage other agents.

#### Scenario: A file with a local command
- **WHEN** the person imports an agent whose file has a local tool server
- **THEN** no program starts, and a window shows the command with its arguments and environment

#### Scenario: Turning it on
- **WHEN** the person turns that server on
- **THEN** it starts and its tools are listed

### Requirement: A connector that is off does not run
A connector that is turned off SHALL NOT be started or contacted when the app opens, and turning it off SHALL close its program or connection.

#### Scenario: Opening the app
- **WHEN** the app opens with a local tool server turned off
- **THEN** its program is not started

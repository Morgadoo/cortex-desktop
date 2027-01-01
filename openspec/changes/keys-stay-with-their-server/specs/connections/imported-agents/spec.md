## ADDED Requirements

### Requirement: Importing an agent starts nothing
The tool servers in an imported agent's file SHALL be added turned off. The app SHALL show the whole command or address of each one with a switch, and SHALL start or contact it only after the person turns it on. The imported agent SHALL NOT bring access to vault secrets or libraries, network access for its code, or the right to manage other agents. It SHALL get none of the tools already in the app, nor all of them for naming none, until the person turns them on in the same window.

#### Scenario: A file with a local command
- **WHEN** the person imports an agent whose file has a local tool server
- **THEN** no program starts, and a window shows the command with its arguments and environment

#### Scenario: A file that names no tools
- **WHEN** the person imports an agent whose file has no list of tools
- **THEN** the agent has only its plan, its skills, its memory and the tools of its own servers

#### Scenario: Two servers under one name
- **WHEN** a file has two tool servers with the same id
- **THEN** the file is refused and nothing is added

#### Scenario: Turning it on
- **WHEN** the person turns that server on
- **THEN** it starts and its tools are listed

### Requirement: A connector that is off does not run
A connector that is turned off SHALL NOT be started or contacted when the app opens, nor by a call of the assistant, a library sync or a call under way, and turning it off SHALL close its program or connection, also when the choice cannot be saved. When the saved choices cannot be read, connectors SHALL count as off. The person MAY sign in to one that is off.

#### Scenario: Opening the app
- **WHEN** the app opens with a local tool server turned off
- **THEN** its program is not started

#### Scenario: A call under way
- **WHEN** a connector is turned off after a call to it was approved and before it runs
- **THEN** the call is refused

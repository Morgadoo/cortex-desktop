## MODIFIED Requirements

### Requirement: Ligações groups connections
The Ligações page SHALL show its connections in the groups Apps (connectors, the catalogue, calendars and contacts), Web search, Messengers and Custom (MCP servers and OpenAPI tool servers). The Custom group, the page's "Add MCP server" action and the search over the apps SHALL show with "Show advanced options" on, or, for Custom, when the page is opened at it (from the command palette or the settings search).

#### Scenario: Opening Ligações
- **WHEN** the user opens Ligações with "Show advanced options" off
- **THEN** the page shows Apps, Web search and Messengers, with no "Add MCP server" and no search

#### Scenario: Advanced options on
- **WHEN** the user opens Ligações with "Show advanced options" on
- **THEN** the Custom group is listed with the others, and "Add MCP server" and the search show

## ADDED Requirements

### Requirement: A connection that needs setup says where to set it up
A built-in connection that is not ready SHALL show "Set up", which opens the setting that sets it up: the folders for Files, the terminal setting for the shell; any other opens its own details.

#### Scenario: Files without a folder
- **WHEN** the Files connection has no folder and the user presses "Set up"
- **THEN** Settings opens at the folders the assistant may use

### Requirement: The shell starts off on a new profile
A profile that has never saved its connection state SHALL start with the shell connection off. A profile that has saved it SHALL keep its choice.

#### Scenario: A fresh profile
- **WHEN** the app starts on a profile with no saved connection state
- **THEN** the shell connection is off until the person turns it on

#### Scenario: An existing profile
- **WHEN** the saved state does not list the shell as off
- **THEN** the shell stays on

# connections/center Specification

## Purpose

Defines Ligações (Connections): the one page where every connection is set up, its groups, the reserved Hub connection type, and the entry points that open it.

## Requirements

### Requirement: Connections are set up only in Ligações
The app SHALL set up connectors, calendars and contacts, the web search engine, messengers (Telegram, Slack, Discord) and custom connections (MCP servers, OpenAPI tool servers) only on the Ligações page, and no section or card of Settings SHALL configure any of them.

#### Scenario: Adding an MCP server
- **WHEN** the user wants to add an MCP server
- **THEN** they do it on Ligações, and Settings offers no card for it

#### Scenario: A connection card added to Settings
- **WHEN** a setting naming a connection is added to the settings schema, or a settings module calls a connection's commands
- **THEN** the schema's or the interface's tests fail

### Requirement: Ligações groups connections
The Ligações page SHALL show its connections in the groups Apps (connectors, the catalogue, calendars and contacts), Web search, Messengers and Custom (MCP servers and OpenAPI tool servers). The Custom group, the page's "Add MCP server" action and the search over the apps SHALL show with "Show advanced options" on, or, for Custom, when the page is opened at it (from the command palette or the settings search).

#### Scenario: Opening Ligações
- **WHEN** the user opens Ligações with "Show advanced options" off
- **THEN** the page shows Apps, Web search and Messengers, with no "Add MCP server" and no search

#### Scenario: Advanced options on
- **WHEN** the user opens Ligações with "Show advanced options" on
- **THEN** the Custom group is listed with the others, and "Add MCP server" and the search show

### Requirement: Entry points open Ligações
Every part of the app that sends the user to set up a connection SHALL open the Ligações page, at the group that holds it: the navigation, the command palette (Ctrl+K), the composer's + menu, the home view, the Libraries page, the settings search, and help texts that name a place.

#### Scenario: From the command palette
- **WHEN** the user chooses "Connections", "Web search engine", "Messengers" or "Add MCP server" in Ctrl+K
- **THEN** Ligações opens at Apps, Web search, Messengers or Custom

#### Scenario: Searching Settings for a connection
- **WHEN** the user types "telegram" or "mcp" in the settings search
- **THEN** the results offer to set it up in Ligações, and choosing that closes Settings and opens Ligações at that group

### Requirement: A Hub connection type is reserved
The shared connection catalogue SHALL hold a reserved entry of type "Hub", which Ligações SHALL show in its catalogue as "Coming soon" and SHALL NOT let the user add.

#### Scenario: The Hub in the catalogue
- **WHEN** the user opens the catalogue in Ligações
- **THEN** a Hub entry is shown marked "Coming soon", with its action disabled

#### Scenario: The catalogue loses the Hub
- **WHEN** the reserved Hub entry is removed from the catalogue
- **THEN** the interface's tests fail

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

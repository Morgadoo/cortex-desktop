# Spec Delta: connections/center

## Purpose

Defines Ligações (Connections): the one page where every connection is set up, its groups, the reserved Hub connection type, and the entry points that open it.

## ADDED Requirements

### Requirement: Connections are set up only in Ligações
The app SHALL set up connectors, calendars and contacts, the web search engine, messengers (Telegram, Slack, Discord) and custom connections (MCP servers, OpenAPI tool servers) only on the Ligações page, and no section or card of Settings SHALL configure any of them.

#### Scenario: Adding an MCP server
- **WHEN** the user wants to add an MCP server
- **THEN** they do it on Ligações, and Settings offers no card for it

#### Scenario: A connection card added to Settings
- **WHEN** a setting naming a connection is added to the settings schema, or a settings module calls a connection's commands
- **THEN** the schema's or the interface's tests fail

### Requirement: Ligações groups connections
The Ligações page SHALL show its connections in the groups Apps (connectors, the catalogue, calendars and contacts), Web search, Messengers and Custom (MCP servers and OpenAPI tool servers). The Custom group SHALL show with "Show advanced options" on, or when the page is opened at it; the page's "Add MCP server" action SHALL open it for every user.

#### Scenario: Opening Ligações
- **WHEN** the user opens Ligações with "Show advanced options" off
- **THEN** the page shows Apps, Web search and Messengers, and "Add MCP server" opens the Custom group

#### Scenario: Advanced options on
- **WHEN** the user opens Ligações with "Show advanced options" on
- **THEN** the Custom group is listed with the others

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

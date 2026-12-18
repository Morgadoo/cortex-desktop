# agents/community-sources Specification

## Purpose

Where agents come from: made or imported by the user, never from a community catalogue fetched over the network.

## Requirements

### Requirement: Agents come only from the user

Agentes SHALL offer to make a new agent and to import an agent file the user picks. It SHALL NOT offer a community catalogue of agents, and the app SHALL NOT fetch an agent index from the network.

#### Scenario: Agentes has no community catalogue

- **WHEN** the user opens Agentes
- **THEN** there is a "New agent" action and an "Import" action, and no "Browse community agents" button

#### Scenario: No agent index is fetched

- **WHEN** the app runs with Agentes open
- **THEN** it makes no request to an agent catalogue

# startup-deferred-work Specification

## Purpose

Keep the initial chat responsive while secondary views remain available offline.

## Requirements

### Requirement: Independent startup
The shell SHALL render the initial view independently of skills, agents, live runs and model lists while preserving welcome and link handling.

#### Scenario: Slow lists
- **WHEN** a secondary list remains pending
- **THEN** the shell can render and a later snapshot cannot replace newer live events

### Requirement: Local lazy pages
The desktop SHALL load secondary page implementations from packaged modules on demand under the existing CSP.

#### Scenario: Navigate offline
- **WHEN** a user opens Settings, Agents, Activity or Library without a network
- **THEN** the requested view opens and a late import cannot replace a newer route

# Spec Delta

## Purpose

Use the configured Mistral account to determine chat availability and automatic profile choices.

## ADDED Requirements

### Requirement: Explicit account discovery
Cortex SHALL query the configured endpoint only on explicit key verification or refresh, respect Privado and reuse the last valid inventory for the same credential and endpoint offline.

#### Scenario: Key check
- **WHEN** a user verifies Mistral with remote access allowed
- **THEN** Cortex makes one authenticated GET to the prefixed `/v1/models` without redirects, generation or file uploads

#### Scenario: Private mode
- **WHEN** Privado is active
- **THEN** discovery sends no remote request

#### Scenario: Account replacement
- **WHEN** an earlier refresh completes after a key change
- **THEN** Cortex discards that response

### Requirement: Capability-aware selection
The picker and engine SHALL use advertised chat and tool support, preserve manual choices and recognize declared aliases.

#### Scenario: Specialist inventory
- **WHEN** the server advertises only specialist models
- **THEN** no chat candidate is offered and Cortex explains the absence

#### Scenario: Manual selection
- **WHEN** a refresh removes a pinned ID
- **THEN** the saved choice remains available for review without silently substituting another model

## ADDED Requirements

### Requirement: Guided local setup
Welcome SHALL show up to three fitting chat and speech choices before the full catalogue and offer explicit alternatives without a chat model.

#### Scenario: Empty setup
- **WHEN** a person finishes without a chat model
- **THEN** they can download a fitting recommendation when available, choose a provider or defer setup

#### Scenario: Browsing models
- **WHEN** the person expands the selection
- **THEN** all downloads remain available with offline fit and speed estimates for chat when hardware is known

### Requirement: Model and privacy visibility
Settings SHALL identify the selected model and provider and link to Private and a summary of remote services and payloads.

#### Scenario: Cloud provider configured
- **WHEN** Privacy opens
- **THEN** the provider and data it can receive appear alongside the Private control

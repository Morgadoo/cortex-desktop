## ADDED Requirements

### Requirement: Compact settings navigation and provider setup
Settings SHALL use aligned full-width navigation rows, keep advanced controls reachable and initially show local and OpenAI-compatible options with third-party providers collapsed together.

#### Scenario: Choosing a service
- **WHEN** the user opens Model
- **THEN** Ollama, llama.cpp and OpenAI-compatible setup are visible and expanding one group reveals the other services

### Requirement: Explicit model discovery
The user SHALL be able to fetch IDs from their compatible endpoint subject to Private mode, select several IDs and save them alongside manual entries.

#### Scenario: Selecting a subset
- **WHEN** a user checks two of three new IDs and saves
- **THEN** only the two checked IDs are added and existing entries are retained without duplication

#### Scenario: Unavailable endpoint
- **WHEN** discovery fails
- **THEN** the form retains the user's edits and offers manual entry

### Requirement: Compact local downloads
The built-in list SHALL offer recommendations first, searchable collapsible categories and accessible ring progress for Whisper.

#### Scenario: Finding a speech model
- **WHEN** the user searches for Whisper and starts a download
- **THEN** matching models are visible and the ring reports progress without requiring motion

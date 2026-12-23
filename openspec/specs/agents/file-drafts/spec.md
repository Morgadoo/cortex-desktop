# agents/file-drafts Specification

## Purpose

Let people review a file and its intended agent before sending a request.

## Requirements

### Requirement: Recipient-specific file drafts

The app SHALL stage files for the exact selected agent, identify the recipient and allow removal without copying, sending, granting folder access or starting a routine.

#### Scenario: Similar names

- **WHEN** a person drops a file on one of two similarly named agents
- **THEN** only that agent's new chat shows the file and names the recipient
- **AND** switching to the other agent leaves its draft unchanged

#### Scenario: Keyboard and removal

- **WHEN** a person activates Use with… on a project reference file by keyboard and chooses an agent
- **THEN** the same unsent draft opens with a removable file
- **AND** removing it leaves the source untouched and sends nothing

#### Scenario: Explicit send

- **WHEN** the person sends after reviewing the draft
- **THEN** only remaining files are prepared for the selected agent and a change of recipient during preparation aborts delivery

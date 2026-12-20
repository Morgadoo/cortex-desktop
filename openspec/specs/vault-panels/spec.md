# vault-panels Specification

## Purpose

Help readers navigate a local Markdown vault and edit properties safely.

## Requirements

### Requirement: Optional note panels
Notes SHALL offer collapsible right-side icon panels for backlinks, outline, tags and typed properties.

#### Scenario: Navigate a reference
- **WHEN** a reader chooses a linked or unlinked mention or a heading
- **THEN** the editor scrolls to the corresponding note and line

#### Scenario: Filter nested tags
- **WHEN** a reader selects a counted parent tag
- **THEN** the tree includes notes tagged with its descendants

#### Scenario: Change one checkbox
- **WHEN** a reader edits a checkbox defined in types.json and saves
- **THEN** only that YAML line changes, with the same conflict checks as text, list, number and date edits

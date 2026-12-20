# notes/vault-format Specification

## Purpose

Share a plain notes folder with Obsidian without converting its contents.

## Requirements

### Requirement: Read configuration without modifying it
The engine SHALL read app, daily notes, templates and property types from `.obsidian` and preserve source bytes including unknown YAML keys and their order.

#### Scenario: Open a configured folder
- **WHEN** a folder specifies link, attachment and new note preferences
- **THEN** the preferences are available and no folder entry or modification time changes

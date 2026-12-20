# vault-notes-page Specification

## Purpose

Let people browse, read and edit local Markdown notes alongside Obsidian.

## Requirements

### Requirement: Local navigation
Library SHALL offer Notes with native vault selection, a tree and quick switching.

#### Scenario: Choose a note
- **WHEN** a person approves a folder and presses Ctrl+O
- **THEN** matching notes in that folder can be opened without network access

### Requirement: Source fidelity
Notes SHALL decorate Markdown, complete wiki links and tags, show local embeds in reading mode and guard edits with a revision hash.

#### Scenario: Reading only
- **WHEN** a person switches views without editing
- **THEN** the original bytes remain unchanged

#### Scenario: Another editor saves
- **WHEN** the watched note changes on disk
- **THEN** the page warns the person and preserves the draft without overwriting the external edit

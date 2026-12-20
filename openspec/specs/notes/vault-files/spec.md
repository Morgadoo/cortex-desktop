# notes/vault-files Specification

## Purpose

Protect edits while other applications share the notes folder.

## Requirements

### Requirement: Guard file changes
The engine SHALL watch for changes, refresh affected records, and save only requested byte ranges by atomic replacement with an expected digest. Deletion SHALL require confirmation and respect trash preferences.

#### Scenario: Concurrent change
- **WHEN** an external edit changes the digest before save
- **THEN** return the proposed and disk versions without replacing either

#### Scenario: Successful save
- **WHEN** an edit replaces one word in a BOM-prefixed CRLF note
- **THEN** all other bytes survive and no temporary file remains

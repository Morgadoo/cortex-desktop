# notebook-into-vault Specification

## Purpose

Keep project notebook pages editable and available to project context inside the selected local vault.

## Requirements

### Requirement: Safe notebook publication
The app SHALL preserve pages, links and history, verify publication before marking the notebook migrated and retain the original artifact.

#### Scenario: Existing note or interrupted move
- **WHEN** publication encounters existing files or resumes
- **THEN** unrelated bytes remain intact and retrying a verified move creates no duplicates

### Requirement: One project knowledge view
The app SHALL offer vault creation alongside the unattached notebook and use live notes for attached project context.

#### Scenario: Edit outside Cortex
- **WHEN** a person edits a migrated note
- **THEN** project grounding reads the edit and Notes replaces the separate Notebook tab

#### Scenario: Detach
- **WHEN** the person removes the grant
- **THEN** the notebook is available again and vault files remain on disk

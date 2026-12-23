# action-card-setup Specification

## Purpose

Keep the calendar and note actions useful before a calendar or a vault is set up.

## Requirements

### Requirement: Local calendar fallback
Chat SHALL offer a matched calendar event without a connection and preserve the composer draft.

#### Scenario: No calendar configured
- **WHEN** the user accepts a calendar card without a calendar
- **THEN** the editor offers local .ics export and an explicit path to calendar setup without sending the event

### Requirement: Note draft during setup
Notes SHALL keep the accepted text in memory through vault creation without overwriting existing notes.

#### Scenario: First vault
- **WHEN** the user accepts a note, creates a vault and confirms a new filename
- **THEN** the editor contains the note body ready for review and explicit saving

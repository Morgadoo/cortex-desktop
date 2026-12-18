# settings/updates Specification

## Purpose

When the app looks for updates: never by itself until the person turns it on, never with Privado on, and always on request.

## Requirements

### Requirement: No update check before the person chooses
The app SHALL NOT look for an update by itself unless the person turned automatic checks on (in the welcome or in Settings → Updates); the default SHALL be off.

#### Scenario: First start
- **WHEN** the app starts on a fresh profile
- **THEN** it makes no request to the update server

### Requirement: Privado stops automatic update checks
With Privado on, the app SHALL NOT look for an update at start, even when automatic checks are on.

#### Scenario: Privado on
- **WHEN** automatic checks are on and Privado is on and the app starts
- **THEN** no update check is made

### Requirement: A check on request
Settings → Updates SHALL show whether automatic checks are on, with a switch, and a "Check now" button that looks for an update at once, whatever the switch and Privado say, as the app menu's "Check for updates" does.

#### Scenario: Check now
- **WHEN** the person presses "Check now"
- **THEN** the app asks the update server once and says whether a newer version exists

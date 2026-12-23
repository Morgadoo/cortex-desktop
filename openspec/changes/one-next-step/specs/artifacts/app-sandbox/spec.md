# Spec Delta

## ADDED Requirements

### Requirement: An earlier version of an app takes one row
In a chat, a card of an app that has a later version there SHALL take one row while it does not run: the app's name, its version and the button that runs it. Running it SHALL bring back the whole card, with its code, share and download.

#### Scenario: An app changed three times
- **WHEN** a chat holds four versions of an app
- **THEN** the newest one is a whole card and the other three are one row each

#### Scenario: Running an earlier version
- **WHEN** the person presses "Run this version" on one of those rows
- **THEN** that version runs in a whole card, and the card does not move from under the pointer

#### Scenario: Two different apps
- **WHEN** a chat holds two apps with one version each
- **THEN** both cards are whole

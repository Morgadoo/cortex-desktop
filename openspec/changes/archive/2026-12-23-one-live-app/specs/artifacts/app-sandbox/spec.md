# Spec Delta

## ADDED Requirements

### Requirement: A chat runs one app at a time
Of the app cards in a chat, only the newest SHALL run unless the person asks for another. Every other card SHALL show the app's title, its version and a button that runs it in place of the running one.

#### Scenario: A long chat is opened
- **WHEN** the person opens a chat with several versions of an app
- **THEN** at most the newest one is started

#### Scenario: An older version
- **WHEN** the person presses "Run this version" on an older card
- **THEN** that version runs and the other one stops

### Requirement: A redrawn reply keeps the running app
Drawing the conversation again SHALL NOT load the running app again.

#### Scenario: A reply ends or is stopped
- **WHEN** a reply ends or is stopped while an app runs in the chat
- **THEN** the app keeps what it held

### Requirement: No second copy behind another view
A card SHALL NOT start its app while the side panel, a dialog or the app's own window shows it.

#### Scenario: The side panel
- **WHEN** the person opens a not yet used app in the side panel
- **THEN** one copy of it runs

#### Scenario: A chat opened while the app is in its own window
- **WHEN** the person opens an app in a window of its own, leaves the chat and comes back
- **THEN** no copy starts in the chat, and "Run this version" brings the window forward

#### Scenario: The window is closed
- **WHEN** the person closes the app's own window while its card is on screen
- **THEN** the card runs the app with what the window saved

### Requirement: A version runs as it was saved
An app shown as version n, in a card or in the history, SHALL be that version's page and files, not the current one.

#### Scenario: An older version with several files
- **WHEN** the person runs version 1 of an app that has a version 2
- **THEN** its page and every file it links to are version 1's

#### Scenario: A version that does not exist
- **WHEN** a version the app does not have is asked for
- **THEN** nothing is served

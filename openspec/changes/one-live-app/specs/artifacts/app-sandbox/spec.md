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

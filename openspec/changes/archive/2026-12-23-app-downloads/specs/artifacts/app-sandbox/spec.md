# Spec Delta

## ADDED Requirements

### Requirement: An app can give the person a file
A download link with a `blob:` or `data:` address SHALL open the system's save dialog with the suggested name, and nothing SHALL be written unless the person confirms. MCP interfaces SHALL NOT have this.

#### Scenario: Export button
- **WHEN** the person clicks a button that makes the app click a download link
- **THEN** a save dialog opens, and confirming it writes the app's bytes

#### Scenario: Without a click
- **WHEN** an app starts a download by itself
- **THEN** no dialog opens

#### Scenario: A name that would run
- **WHEN** the suggested name is a program or launcher
- **THEN** the dialog suggests it with `.txt` added

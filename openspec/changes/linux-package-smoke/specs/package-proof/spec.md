## ADDED Requirements

### Requirement: The installation that is handed over is proved
Before a Linux package is handed to a person, the procedure SHALL run on that file, on a throwaway profile, and leave one result file naming the file, its commit and every step as passed, failed or not run.

#### Scenario: An app made in a chat
- **WHEN** an app and a diagram are made in a chat of the packaged build
- **THEN** both are drawn with their content

#### Scenario: No tray icon
- **WHEN** the packaged build starts where no tray icon can be shown
- **THEN** it opens its window and works

### Requirement: Data is never lost to a new installation
The procedure SHALL show that a data folder made before v1 is kept intact and that one written by a newer version is refused with a message and left untouched.

#### Scenario: A newer data format
- **WHEN** the packaged build starts on a folder with a format above its own
- **THEN** it says it cannot open the data, writes nothing and closes

### Requirement: Local answers need no network
With a local model on the computer the packaged build SHALL answer after a restart with the network off, and without one it SHALL say what is missing.

#### Scenario: Restart with no network
- **WHEN** the model is in place, the network is off and the app is started again
- **THEN** a message gets an answer from that model

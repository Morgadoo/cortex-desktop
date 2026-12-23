## ADDED Requirements

### Requirement: A connection's row has one control
A connection that needs setup or a sign-in SHALL show the button that does it. A connection that is ready SHALL show its switch, and its settings when it has them. A connection that needs setup SHALL NOT show a switch, nor repeat its state in a badge. A built-in connection SHALL say what it is for instead of how many tools it has.

#### Scenario: Files without a folder
- **WHEN** no folder is shared and the person opens Connections
- **THEN** the row of Files says that it reads and changes files in the folders you share, and has "Set up" as its only control

#### Scenario: A connection that works
- **WHEN** a connection is ready
- **THEN** its row has a switch, which turns it on or off

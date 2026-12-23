## ADDED Requirements

### Requirement: An entry says first what it does
Each entry of the `/` menu SHALL show what it does in the interface's language and, under it, the name to type. Typing SHALL find an entry by the start of its name or, from three letters on, by the start of a word in the line shown. A command that has nothing to act on SHALL NOT be listed.

#### Scenario: Finding a command in Portuguese
- **WHEN** the interface is in Portuguese and the person types "/escolhe"
- **THEN** the menu lists "Escolhe o modelo", with "/model" under it

#### Scenario: Nothing is attached
- **WHEN** the message has no attachment
- **THEN** the menu does not offer to remove the attachments

### Requirement: The menu does not cover what is typed
The menus of the message box SHALL open above it, or below it when there is more room there, and SHALL NOT cover it while the window has room on either side.

#### Scenario: The start page
- **WHEN** the message box is near the top of the window and the person types "/"
- **THEN** the menu opens below the box and the text typed stays visible

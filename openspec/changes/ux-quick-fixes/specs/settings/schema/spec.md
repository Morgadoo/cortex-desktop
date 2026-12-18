## ADDED Requirements

### Requirement: Deleted chats are recoverable in simple mode
"Recently deleted" SHALL be a basic setting in Privacy and permissions, where the delete dialog sends people. Emptying it SHALL ask first. Deleting a chat or a project SHALL show a toast with "Undo" for about 8 seconds: a chat is restored from the bin; a project, which has no bin, SHALL only be deleted when the toast ends.

#### Scenario: Undo a deleted chat
- **WHEN** the person deletes a chat and presses "Anular" within 8 seconds
- **THEN** the chat is back in the sidebar

#### Scenario: Undo a deleted project
- **WHEN** the person deletes a project and presses "Anular"
- **THEN** the project is back and nothing of it was removed

#### Scenario: Recently deleted in simple mode
- **WHEN** advanced options are off and the person opens Privacy and permissions
- **THEN** "Recently deleted" is there

## ADDED Requirements

### Requirement: Deleting every chat at once
"Your data" SHALL offer "Delete all chats…". It SHALL ask first, with the number of chats, saying that archived chats and those in projects are included and that they stay in Recently deleted for 30 days. It SHALL then move each one there, and offer Undo. It SHALL NOT delete projects, agents, libraries, or the folders of code tasks. When a chat cannot be moved, the others SHALL still go and the message SHALL say how many stayed.

#### Scenario: Deleting and undoing
- **WHEN** the user confirms with 42 chats and then presses Undo
- **THEN** the question named 42 chats, the list was empty, and the same 42 are back

#### Scenario: Nothing to delete
- **WHEN** there are no chats
- **THEN** "Delete all chats…" is disabled

### Requirement: Restoring every deleted chat
Recently deleted SHALL offer "Restore all" when it holds more than one chat.

#### Scenario: Noticing the next day
- **WHEN** the user opens Recently deleted with several chats and presses "Restore all"
- **THEN** all of them are back in the list

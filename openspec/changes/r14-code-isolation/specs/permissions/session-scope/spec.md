## ADDED Requirements

### Requirement: A code task's background command on this computer asks in every mode
In a code task, a background command the model starts on this computer, outside the task's sandbox, SHALL ask the user in every approval mode, with a card that says it runs on this computer, outside the task's sandbox; a scheduled run SHALL NOT start one.

#### Scenario: Do everything in a code task
- **WHEN** a code task's chat is in "Faz tudo" and its model starts a background command that runs on this computer
- **THEN** a card asks first and says the command runs outside the task's sandbox, and refusing it starts nothing

#### Scenario: Scheduled run of a code task
- **WHEN** a scheduled run that may make changes asks to start a background command on this computer in a code task
- **THEN** no card is shown, nothing is started, and the model is told nobody is watching to approve it

#### Scenario: Background command outside a code task
- **WHEN** a chat in an approved Code folder that is not a task's worktree starts a background command in "Faz tudo"
- **THEN** it goes through the mode's usual check, as before

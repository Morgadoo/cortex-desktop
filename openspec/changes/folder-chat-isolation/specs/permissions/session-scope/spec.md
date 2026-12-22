## MODIFIED Requirements

### Requirement: A code task's background command on this computer asks in every mode
A background command the model starts on this computer, without isolation, SHALL ask the user in every approval mode, with a card that says it runs on their computer, with access to their files and the internet. In a code task it SHALL ask each time. In another chat with a Code folder "Always allow" SHALL keep the permission to work without isolation for that chat, which answers later cards of this kind. A scheduled run SHALL NOT start one.

#### Scenario: Do everything in a code task
- **WHEN** a code task's chat is in Automatic and its model starts a background command that runs on this computer
- **THEN** a card asks first and says so, and refusing it starts nothing

#### Scenario: Scheduled run of a code task
- **WHEN** a scheduled run that may make changes asks to start a background command on this computer in a code task
- **THEN** no card is shown, nothing is started, and the model is told nobody is watching to approve it

#### Scenario: Background command outside a code task
- **WHEN** a chat in an approved Code folder that is not a task's worktree starts a background command in Automatic
- **THEN** it runs isolated in that folder, without a card, and its result says how to start a server that the browser can open

#### Scenario: Always allow in a chat
- **WHEN** the person chooses "Always allow" for a background command on this computer in such a chat
- **THEN** the chat's next commands on this computer run without a card, another chat's still ask, and Settings → Privacy lists the permission and can take it back

## ADDED Requirements

### Requirement: A yes to isolated commands does not cover this computer
In a chat with a Code folder, the permission for isolated commands and the permission to work without isolation SHALL be separate grants. Neither SHALL answer a card for what asks every time, such as a push, `sudo`, a change outside the folder or reading credentials.

#### Scenario: Isolated commands were allowed
- **WHEN** the person chose "Always allow" on an isolated command and the model then runs one with `on_computer`
- **THEN** a card asks first

#### Scenario: A push
- **WHEN** a chat may work without isolation and the model runs `git push`
- **THEN** a card asks first

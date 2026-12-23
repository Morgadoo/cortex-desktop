## MODIFIED Requirements

### Requirement: A code task's background command on this computer asks in every mode
A background command the model starts on this computer, without isolation, SHALL ask the user in every approval mode, with a card that says it runs on their computer, with access to their files and the internet. In a code task it SHALL ask each time. In another chat with a Code folder "Always allow" SHALL keep the permission to work without isolation for that chat, which answers later cards of this kind. In a code task a scheduled run SHALL NOT start one.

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
In a chat with a Code folder, the permission for isolated commands and the permission to work without isolation SHALL be separate grants, and a yes to one SHALL keep nothing else. Neither SHALL answer a card for what asks every time, in any mode, such as a push, `sudo`, a change outside the folder or reading credentials.

#### Scenario: Isolated commands were allowed
- **WHEN** the person chose "Always allow" on an isolated command and the model then runs one with `on_computer`
- **THEN** a card asks first

#### Scenario: A push
- **WHEN** a chat may work without isolation and the model runs `git push`, in Ask, Accept edits or Automatic
- **THEN** a card asks first and does not offer "Always allow"

#### Scenario: The folder is no longer approved
- **WHEN** the person allowed the isolated commands of a chat and then removes its Code folder
- **THEN** the chat's next command asks first

### Requirement: A background command meets the check for untrusted content
Once a chat has read untrusted content, a background command on this computer SHALL ask again as `run` does. What a background command prints SHALL count as shell output that the chat has read.

#### Scenario: After a command's output
- **WHEN** a chat in Ask may work without isolation, has read a command's output and starts another in the background
- **THEN** a card asks first and says what the chat has read

### Requirement: A routine asks before it works on this computer
In a routine that answers in a chat with a Code folder, a command on this computer SHALL ask like the routine's other questions. "Always allow" SHALL be kept in the run's chat only: a routine that starts a new chat for each run asks again in the next one. Where the routine does not wait for the person, the command SHALL be refused and the result SHALL say that nobody is watching.

#### Scenario: A routine that waits
- **WHEN** a routine with "Allow changes" that pauses for approval runs a command with `on_computer`, and the person chooses "Always allow"
- **THEN** the command runs, and later commands in that chat do not ask for this

#### Scenario: The next run
- **WHEN** that routine runs again in a new chat and its command needs this computer
- **THEN** a card asks again

#### Scenario: A routine that does not wait
- **WHEN** a routine set to refuse and continue runs a command with `on_computer`, or any command where nothing isolates it
- **THEN** no card is shown, nothing runs, and the model is told nobody is watching to approve it

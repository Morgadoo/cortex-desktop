## ADDED Requirements

### Requirement: A code task's background command runs in its sandbox
In a code task, a background command the model starts SHALL run in the task's sandbox where bubblewrap runs, unless the user chose in the advanced settings to run background commands on this computer: only the task's worktree writable, the home folder and other folders absent, and no network. It SHALL go through the same approval as the task's sandboxed commands.

#### Scenario: A dev server that writes outside the worktree
- **WHEN** a code task's model starts a background command that writes a file outside the task's worktree, and the user allows it
- **THEN** the command runs in the sandbox, the write fails, and no file appears outside the worktree

#### Scenario: A write inside the worktree
- **WHEN** a code task's background command writes a file in the task's worktree
- **THEN** the file is written

#### Scenario: One yes for the task
- **WHEN** the user allows a code task's sandboxed command once in Ask mode, and the model then starts a sandboxed background command in the same task
- **THEN** it starts without a card

#### Scenario: No sandbox here
- **WHEN** bubblewrap cannot run on this computer, or the user chose to run background commands on this computer, and a code task's model starts one
- **THEN** a card asks in every mode, says it runs outside the task's sandbox and offers no "Always allow", and a scheduled run does not start it

### Requirement: A code task has its sandboxed run whatever the Shell switch
Where a sandbox runs, a code task SHALL be offered the Shell's `run` in its sandbox even when the user switched the Shell off; with the Shell off, such a command SHALL run in the sandbox or not at all. Chats that are not code tasks SHALL follow the Shell switch.

#### Scenario: New profile with the Shell off
- **WHEN** the Shell is off and a code task's model runs the project's tests with `run`
- **THEN** the tool is offered and the command runs in the task's sandbox

#### Scenario: A chat that is not a code task
- **WHEN** the Shell is off and a chat with a folder that is not a code task asks for its tools
- **THEN** the Shell's `run` is not offered

### Requirement: Always allow keeps what it says
"Always allow" on a card SHALL keep a grant of that chat that answers the next card for the same kind of call, listed under its plain name in Settings → Privacy in the interface's language; a card whose call asks every time SHALL NOT offer "Always allow".

#### Scenario: Always allow on a sandboxed background command
- **WHEN** the user chooses "Always allow" on a code task's sandboxed background command
- **THEN** the task's next background command starts without a card, another task's still asks, and Settings → Privacy lists the grant as "Start background commands" in the interface's language

#### Scenario: A command on this computer
- **WHEN** a code task's background command will run on this computer
- **THEN** its card offers "Allow" and "Decline" only

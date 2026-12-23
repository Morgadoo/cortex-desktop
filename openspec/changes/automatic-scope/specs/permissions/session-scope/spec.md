## MODIFIED Requirements

### Requirement: A code task's background command on this computer asks in every mode
A background command the model starts on this computer, without isolation, SHALL ask the user, with a card that says it runs on their computer, with access to their files and the internet. The chat's permission to work without isolation SHALL cover it, except in a code task outside Automatic, where it SHALL ask each time. Taking that permission back SHALL stop it. A scheduled run SHALL start one only with a yes on its card, never where it may not pause.

#### Scenario: Do everything in a code task
- **WHEN** a code task's chat is in Automatic and its model starts a background command that runs on this computer
- **THEN** a card asks before the first one and says so, refusing it starts nothing, and allowing it covers the chat's next commands

#### Scenario: Scheduled run of a code task
- **WHEN** a scheduled run that may make changes and may not pause asks to start a background command on this computer in a code task
- **THEN** no card is shown, nothing is started, and the model is told nobody is watching to approve it

#### Scenario: Background command outside a code task
- **WHEN** a chat in an approved Code folder that is not a task's worktree starts a background command in Automatic
- **THEN** it runs isolated in that folder, without a card, and its result says how to start a server that the browser can open

#### Scenario: Always allow in a chat
- **WHEN** the person chooses "Always allow" for a background command on this computer in such a chat
- **THEN** the chat's next commands on this computer run without a card, another chat's still ask, and Settings → Privacy lists the permission and can take it back

#### Scenario: After outside content
- **WHEN** the chat has read content from outside and its model starts a background command on this computer that could send it
- **THEN** a card asks, as for the chat's other commands, although the chat may work without isolation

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
- **THEN** a card says that it runs on the person's computer, once for the chat in Automatic and every time in the other modes, and a scheduled run that may not pause does not start it

### Requirement: Delegation preserves task background approvals
A worker SHALL inherit the parent's approval mode and SHALL NOT gain scope or terminal access beyond the parent's. Stricter agent restrictions SHALL still apply.

#### Scenario: Offline task in Automatic
- **WHEN** a task or its permitted worker starts an ordinary background command under bubblewrap without network in Automatic
- **THEN** the command starts without an approval card

#### Scenario: Crossing the sandbox boundary
- **WHEN** an interactive background command requests network access, asks for this computer or lacks isolation
- **THEN** it requires explicit approval even in Automatic: a task's network each time, this computer until the person chooses "Always allow", and missing isolation once for the chat

#### Scenario: Stricter approval
- **WHEN** a worker starts an unapproved background command in Ask or the command is hard to undo
- **THEN** the user must approve before it starts

#### Scenario: Worker approval is kept with the task's chat
- **WHEN** the user approves a worker's sandboxed background command in Ask
- **THEN** any grant it leaves is recorded under the task's chat, never under the worker's temporary conversation

#### Scenario: Scheduled run asks for network
- **WHEN** a scheduled run that may not pause starts a sandboxed background command that asks for network
- **THEN** the command does not start and the model is told why, not that the user declined

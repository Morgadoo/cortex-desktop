# code/approvals Specification

## Purpose

How a code task asks the user before it runs a command or changes something risky, and how each answer reaches only the conversation that asked.

## Requirements

### Requirement: An approval request belongs to its conversation
Every tool approval request the app shows SHALL carry the id of the conversation whose turn asked for it, or none when the call belongs to no conversation. This SHALL hold for the connectors' approvals, the engine's own approvals and an external agent's approvals.

#### Scenario: A task asks
- **WHEN** task A's turn needs approval to write a file
- **THEN** the request names task A's conversation

### Requirement: An approval card renders only in its own conversation
A chat view SHALL draw approval cards only for requests of its own conversation, and for requests that belong to no conversation. A view with several conversations (the compare view) SHALL draw each request in its own conversation's column. A card's answer SHALL name the conversation of the view it was drawn in.

#### Scenario: Two tasks, one asks
- **WHEN** tasks A and B are running, task B's chat is open, and task A asks for an approval
- **THEN** no approval card is drawn in task B's chat, and opening task A's chat shows the card

#### Scenario: A request with no conversation
- **WHEN** a call outside any conversation asks for an approval
- **THEN** its card is drawn in the open chat, as before

### Requirement: Other chats and the sidebar point to the chat that needs you
While a conversation waits for an approval, every other chat view SHALL show a line that says which chat needs the user, with a link that opens it, and the sidebar SHALL mark that chat's row "Needs you".

#### Scenario: The pointer
- **WHEN** task A waits for an approval and task B's chat is open
- **THEN** task B's chat shows "A needs you" with Open, and Open opens task A's chat with its card

#### Scenario: The sidebar
- **WHEN** a chat waits for an approval
- **THEN** its sidebar row shows "Needs you" until the approval is answered or times out

### Requirement: The backend refuses an answer from another conversation
The backend SHALL deliver an approval answer only when the conversation it names equals the pending request's conversation (none for none). A mismatched answer SHALL be refused with an error, SHALL NOT approve or deny anything, and the request SHALL stay pending so its own chat can still answer it.

#### Scenario: A mismatched answer
- **WHEN** an answer for task A's request arrives naming task B's conversation
- **THEN** the command fails, and task A's turn still waits for its answer

#### Scenario: The right answer
- **WHEN** the answer names task A's conversation
- **THEN** task A's turn receives it and goes on

### Requirement: One approval card per call
A tool call SHALL show the user at most one approval card. When the chat's approval mode asked about a call and the user approved it, the untrusted-content gate SHALL NOT ask about the same call again, unless its input hides text, which only the gate's card shows. The gate SHALL still refuse what it refuses.

#### Scenario: A command after reading a command's output
- **WHEN** a chat in "Edits on its own" has read a command's output and runs another command, and the user presses Continue on its card
- **THEN** the command runs with no second card

#### Scenario: Hidden text still asks
- **WHEN** the user approves a call on the chat's card and its input contains hidden characters
- **THEN** the gate's card shows the revealed input and asks again

### Requirement: "Edits on its own" changes files without a card
In the "Edits on its own" mode a file change SHALL run without an approval card, unless it is hard to undo or names the app's own data; every command and other action SHALL still ask.

#### Scenario: Editing a file
- **WHEN** the model edits a file in a task's worktree in "Edits on its own"
- **THEN** no card is shown and the file changes

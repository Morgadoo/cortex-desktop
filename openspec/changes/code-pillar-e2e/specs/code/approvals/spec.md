# Spec Delta: code/approvals

## ADDED Requirements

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

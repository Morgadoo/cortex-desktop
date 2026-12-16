# performance/turn Specification

## Purpose

Defines what a chat turn may read from disk before it calls the model, so preparing a turn stays fast as the user's data grows while every change to that data still reaches the next turn.

## Requirements

### Requirement: Unchanged state is not read again
A turn SHALL NOT read the contents of a state file (projects, instructions, memories, knowledge pages, skills, canvases, libraries, agents, tool definitions, settings used by the turn) that has not changed since an earlier turn in the same app session read it.

#### Scenario: Second turn in the same chat
- **WHEN** two turns run in the same chat and nothing was changed between them
- **THEN** preparing the second turn reads zero state files

#### Scenario: Another chat's canvases
- **WHEN** a turn runs in one chat and another chat gained a canvas since the last turn
- **THEN** the turn reads only the new canvas file and no other canvas file

### Requirement: Any change reaches the next turn
A change to a state file SHALL be reflected in the next turn that starts after the change, whether the change was made by the app, by another Cortex process, or by another program.

#### Scenario: Instructions edited in Settings
- **WHEN** the user changes their instructions between two turns
- **THEN** the second turn's system prompt contains the new instructions

#### Scenario: File changed outside the app
- **WHEN** a memories file is rewritten by another process between two turns
- **THEN** the second turn uses the rewritten memories

#### Scenario: Skill deleted
- **WHEN** a skill folder is deleted between two turns
- **THEN** the second turn does not list that skill

### Requirement: Sibling cards without opening other chats
In a project that shares chats, gathering the cards of the project's other chats for a turn SHALL NOT open their conversation files; it SHALL use what was recorded when each of those chats was last saved.

#### Scenario: Cards of eight chats
- **WHEN** a turn runs in a project with eight other chats that have cards and sharing on
- **THEN** the turn opens none of those eight conversation files

#### Scenario: Cards reflect the other chat's latest card
- **WHEN** another chat in the project saves a new card and then a turn starts in this chat
- **THEN** this chat's prompt contains the new card, and preparing the turn reads only that chat's file

### Requirement: The project notebook is read once while unchanged
Preparing a turn in a project chat SHALL read the project's notebook from the artifact store only when it changed since an earlier turn in the same app session read it, and SHALL find it without reading any manifest that did not change.

#### Scenario: Two turns, no change
- **WHEN** two turns run in a chat of a project with a notebook and nothing changed between them
- **THEN** preparing the second turn reads no file of the notebook

#### Scenario: The notebook changed
- **WHEN** Cortex or the person saves the notebook between two turns
- **THEN** the second turn's prompt contains the new notebook

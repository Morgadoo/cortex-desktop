# Spec Delta: performance/turn

## Purpose

Defines what a chat turn may read from disk before it calls the model, so preparing a turn stays fast as the user's data grows while every change to that data still reaches the next turn.

## ADDED Requirements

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

### Requirement: Project digest without opening other chats
In a project that shares chats, building the digest of the project's other chats SHALL NOT open their conversation files; it SHALL use what was recorded when each of those chats was last saved.

#### Scenario: Digest of eight chats
- **WHEN** a turn runs in a project with eight other chats and sharing on
- **THEN** the turn opens none of those eight conversation files

#### Scenario: Digest reflects the other chat's last answer
- **WHEN** another chat in the project finishes a turn and then a turn starts in this chat
- **THEN** this chat's digest contains the start of that other chat's latest answer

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

### Requirement: Older tool results are cut in batches, not one per step
While the tool results of a request fit their share of the model's window, each SHALL be sent as it was first shown; what the model itself wrote SHALL NOT count toward that share. When the results pass it, those before a point SHALL be cut to a short head, down to half the share, never into the eight most recent. The point SHALL be saved with the conversation, so that between two cuts the history only grows at its end.

#### Scenario: A long exploration
- **WHEN** a turn has read twenty files of 8,000 characters with a 128,000-token window
- **THEN** all twenty results are still sent in full

#### Scenario: The share of the window
- **WHEN** the model's window is 100,000 tokens, 1,000,000 tokens or 8,000 tokens
- **THEN** the share is 40,000 tokens (40 %), 64,000 tokens (the most) and 8,000 tokens (the least)

#### Scenario: Over the share
- **WHEN** the next results take the request over its share
- **THEN** the oldest results are cut together to their first 600 characters, the request falls to about half the share, and the following steps change nothing before the new point

#### Scenario: A shorter history
- **WHEN** the user edits an earlier message or regenerates an answer
- **THEN** the point moves back to the history's new end, and otherwise it only moves forward

### Requirement: A long turn folds its earlier steps at a moment the model chooses
A turn with tools SHALL offer the model a `fold_context` tool, and SHALL say once, in a note that is not saved, when the context passes 75 % of the room (the model's window, 200,000 tokens at most; `--fold-at` gives another percent). When the model calls the tool, the steps before the newest ones SHALL be replaced by a note of the work with what the model asked to keep; the turn's own prompt SHALL still be sent whole and first. `--without fold` SHALL leave all of it out.

#### Scenario: The model folds at a break
- **WHEN** the model, told that the context is filling, finishes a test run and calls `fold_context` with its notes
- **THEN** the next request carries the task, a note of the earlier steps that ends with those notes, and the newest steps as they were

#### Scenario: Too early to be worth it
- **WHEN** the model calls the tool with the context under 30 % of the room
- **THEN** nothing is folded

### Requirement: A fold the model does not make, or that fails, does not stop the turn
When the context grows a fifth of the room past the offer without a call to `fold_context`, the app SHALL fold by itself before the next request. The call that writes the note SHALL be streamed. A fold that fails SHALL leave the conversation as it was and MAY be tried again, three times a turn at most.

#### Scenario: The model does not fold
- **WHEN** the context reaches 95 % of the room and the model has not called the tool
- **THEN** the app folds by itself before the next request

#### Scenario: The note could not be written
- **WHEN** the call that writes the note fails or returns nothing and the model gave no notes
- **THEN** the conversation is unchanged, the turn goes on, and a later step may try again

### Requirement: The model reads tool reports as plain text
A request to the model SHALL carry the report of a shell command, a file read, a file edit, a file write or a file search as plain text, with the report's facts on lines of their own and no field lost except those that are false or empty. The conversation SHALL keep the report as the tool made it, for the window. Any other tool result SHALL go to the model unchanged, and `--without plain-view` SHALL send reports as before.

#### Scenario: Reading a source file
- **WHEN** the model reads a Go file with tabs and quoted strings
- **THEN** the request carries the file's path and line count on a line and then its lines as they are, with no `\n`, `\t` or `\"` escapes

#### Scenario: A failing test run
- **WHEN** a command exits 1 with output
- **THEN** the model reads `exit code 1` and the output below it, without the command and folder it wrote, and the stored report is still the tool's JSON

#### Scenario: A search
- **WHEN** a file search finds two matches
- **THEN** the model reads them one a line as `path:line: text`

#### Scenario: A result too long to keep whole
- **WHEN** a command prints more than the conversation keeps
- **THEN** what is stored, cut and read back in parts is the plain text, not the report's JSON

#### Scenario: Another tool's JSON
- **WHEN** a connector returns a JSON object that is none of these reports
- **THEN** the model receives it unchanged

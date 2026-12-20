## ADDED Requirements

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

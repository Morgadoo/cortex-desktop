# Spec Delta: artifacts/canvas-edits

## Purpose

Defines how the model changes part of an existing document, app or sheet canvas without sending its whole text again, and what happens when such an edit cannot be applied exactly.

## ADDED Requirements

### Requirement: Targeted text edits on documents and apps
The `canvas` tool SHALL accept, for an existing document or app canvas, a list of edits that replace, insert before or after, or delete text identified by an anchor, applied in order to the canvas's latest version.

#### Scenario: Replacing one sentence
- **WHEN** the model sends an edit replacing a sentence that occurs once in a long document
- **THEN** the new version differs from the previous one only in that sentence

#### Scenario: Inserting after a heading
- **WHEN** the model sends an insert with text after an anchor that occurs once
- **THEN** the text appears right after the anchor and nothing else changes

#### Scenario: Editing one file of a multi-file app
- **WHEN** the model sends edits for a named file of a multi-file app
- **THEN** only that file changes and the app's other files are kept as they were

### Requirement: Anchors must match exactly once
Each anchor SHALL occur exactly once in the text at the moment its edit applies; if any edit's anchor occurs zero times or more than once, the tool SHALL save nothing and return an error naming the edit and the number of matches.

#### Scenario: Ambiguous anchor
- **WHEN** an edit's anchor occurs three times
- **THEN** no version is saved and the error says the anchor was found 3 times

#### Scenario: Missing anchor among valid edits
- **WHEN** the first two edits are valid and the third edit's anchor is not found
- **THEN** no version is saved and the canvas is unchanged

### Requirement: Cell edits on sheets
The `canvas` tool SHALL accept, for a sheet canvas, cell edits that write a grid of values into a range given in A1 notation on a named sheet, extending the table when the range goes past its current size.

#### Scenario: Setting one cell
- **WHEN** the model sets cell B3 of the only sheet
- **THEN** the new version differs from the previous one only in that cell

#### Scenario: Several sheets
- **WHEN** a sheet canvas has several sheets and the model sets cells without naming a sheet
- **THEN** no version is saved and the error asks for the sheet name

#### Scenario: Growing the table
- **WHEN** the model sets cells beyond the last row
- **THEN** the table grows with empty cells to fit and existing cells are unchanged

### Requirement: An edit is one version
A successful edit call SHALL save exactly one new version authored by the assistant, which the history, the comparison view and restore treat like any other version.

#### Scenario: History after an edit
- **WHEN** the model makes one edit call with three edits
- **THEN** the canvas history gains one version and its comparison with the previous version shows the three changes

### Requirement: Edits are shown in the chat
The chat SHALL show an edit call as an edit of the named canvas with its number of changes, and SHALL show the version that call saved.

#### Scenario: Card after an edit
- **WHEN** an edit call finishes
- **THEN** the card reads "Edited" with the canvas title and the number of changes, and shows the saved version's content

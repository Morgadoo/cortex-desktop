# agents/run-outputs-bar Specification

## Purpose

Let people see how an agent run started and open everything it produced from its row.

## Requirements

### Requirement: Historical run details
The app SHALL record the starting model, effort and execution place for a new agent chat and display only recorded details on its run bar.

#### Scenario: Settings change after a run
- **WHEN** an agent's settings change or a later reply uses a different model
- **THEN** the row retains the starting details

#### Scenario: An older chat lacks a snapshot
- **WHEN** the person views or continues that chat
- **THEN** the bar omits unrecorded details even if current settings are available

### Requirement: Inline run results
The row SHALL show up to four outputs initially, report first, and allow keyboard and pointer access to the rest in place.

#### Scenario: Two runs of the same agent
- **WHEN** a person activates the more button on a row with five outputs
- **THEN** the fifth output becomes available in that row without showing another run's results or leaving the page
- **AND** opening it displays it beside the original chat

### Requirement: A routine bar belongs to one invocation
For a routine the bar SHALL show only the starting details and outputs recorded for that invocation. Only the `run-report` subtype SHALL count as its report. Ordinary chat artifacts SHALL remain accessible separately. Confidential chats and private outputs SHALL NOT expose their result titles or contents on the bar.

#### Scenario: Two invocations in one chat
- **WHEN** a routine runs twice in one conversation and the person later adds a document by hand
- **THEN** each recorded invocation has its own starting details and report first, and neither includes the manual document
- **AND** a later change to the agent does not change those details

#### Scenario: Private results
- **WHEN** the conversation is confidential or an output has become confidential or restricted
- **THEN** the summary reveals no title, path or preview of the protected results

#### Scenario: Files outside a routine
- **WHEN** an agent's ordinary chat, or a routine's chat besides its recorded runs, holds artifacts
- **THEN** they stay on a bar of that chat, and none of a routine's is presented as its report

### Requirement: Opening and returning use stable identities
Opening a routine output SHALL display the exact recorded version beside its original conversation. Equal titles SHALL have distinct visible and accessible labels. Back SHALL restore the expanded results and focus to the same control in that visit, without selecting another result if it disappeared.

#### Scenario: Fifth result by keyboard after restart
- **WHEN** two files have the same title and a later edit has changed their contents
- **THEN** using only the keyboard the person can expand the selected row, open its fifth result, read its recorded content and return to the same focused button
- **AND** the same sequence works after restarting the app

#### Scenario: Result removed or changed during navigation
- **WHEN** a requested binding is missing, an unsaved draft of the same document would be displaced or the person leaves before the result arrives
- **THEN** no unrelated content opens, no edits are lost and a late response does not move focus into a different visit

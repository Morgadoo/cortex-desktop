# chat/composer-action-cards Specification

## Purpose

Let people reach familiar actions from a draft without sending it.

## Requirements

### Requirement: Local action previews
Chat SHALL suggest an action only from ready local centroids without logging drafts or calling a network service.

#### Scenario: Draft changes
- **WHEN** suggestions are enabled (the default) and three or more words remain unchanged for 250 ms
- **THEN** only a current confident match may appear

#### Scenario: Approval
- **WHEN** the person presses Tab or Enter on a focused card
- **THEN** the app opens the proposed action with its parsed fields and usual approvals

#### Scenario: Ordinary chat
- **WHEN** the person dismisses with Escape or sends from the text box
- **THEN** no suggested action runs

### Requirement: Supported actions
The registry SHALL offer a routine, project, vault note, Private mode, Code task, local search and calendar event. The hover explanation SHALL give the action, local level and confidence.

#### Scenario: An approved search
- **WHEN** a person accepts a search card
- **THEN** local conversations and passages in the active vault are searched for the extracted query

#### Scenario: Calendar access
- **WHEN** the person accepts a calendar card with a configured calendar
- **THEN** an editable event offers local calendar file export without a remote write

#### Scenario: Disabled suggestions
- **WHEN** the Chat switch is off
- **THEN** new edits issue no card requests and any pending preview is dismissed

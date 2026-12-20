## ADDED Requirements

### Requirement: Local action previews
Chat SHALL suggest an action only from ready local centroids without logging drafts or calling a network service.

#### Scenario: Draft changes
- **WHEN** suggestions are enabled (the default) and three or more words remain unchanged for 250 ms
- **THEN** only a current confident match may appear, with calendar restricted to configured connections

#### Scenario: Approval
- **WHEN** the person presses Tab or Enter on a focused card
- **THEN** the app opens the proposed action with its parsed fields and usual approvals

#### Scenario: Ordinary chat
- **WHEN** the person dismisses with Escape or sends from the text box
- **THEN** no suggested action runs

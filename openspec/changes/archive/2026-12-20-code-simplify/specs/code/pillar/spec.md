## ADDED Requirements

### Requirement: Compact Code home
Code home SHALL show repository names, branch chips and labelled icon actions, with paths and secondary actions available on demand. Tasks SHALL show state by icon and colour, title, relative time and a primary action. Empty lists SHALL offer an icon and a next action.

#### Scenario: Tasks change state
- **WHEN** a task starts waiting for approval
- **THEN** its row moves to Needs you and the nonempty groups show current counts in Needs you, Running, To review, Done order, with Done initially folded

#### Scenario: Inspect a merge
- **WHEN** the person expands a merged task in Done
- **THEN** they can inspect its branch, date and commit, clean up or archive it

### Requirement: Automatic Code session
The composer SHALL ask what to build in the selected folder and put worktree overrides in Advanced.

#### Scenario: First session
- **WHEN** a person sends a first message with Automatic selected
- **THEN** a registered repository gets a new worktree and an ordinary folder stays in place

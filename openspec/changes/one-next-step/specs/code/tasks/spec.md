## ADDED Requirements

### Requirement: A task shows its next step first
Wherever a code task is listed, it SHALL show at most one button with its next step (start, review, clean up or open), and the other actions SHALL be in a "…" menu beside it. The board and the lists SHALL offer the same actions for the same state.

#### Scenario: A queued task on the board
- **WHEN** a task that was not started is on the board
- **THEN** its card shows "Start" and "…", and the menu has its chat, its changes and "Archive"

#### Scenario: A task to review
- **WHEN** a task finished with changes
- **THEN** its button is "Review", on the board and in the list

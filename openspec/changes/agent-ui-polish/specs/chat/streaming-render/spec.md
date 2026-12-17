## ADDED Requirements

### Requirement: A running turn's steps are drawn once
While a turn runs, the chat SHALL draw each of its steps once. When the chat is opened, or opened again, during a turn whose finished steps are already saved, those steps SHALL be drawn by the live reply only; when the turn ends, the saved conversation SHALL be drawn in full.

#### Scenario: Back to a chat during a run
- **WHEN** the person opens the agent's page during a turn and comes back to the chat while the turn waits for an approval
- **THEN** the agent's messages of that turn show once, and after the turn ends the whole answer shows once

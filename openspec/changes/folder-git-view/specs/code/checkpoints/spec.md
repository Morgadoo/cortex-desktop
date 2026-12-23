## ADDED Requirements

### Requirement: The chat says when a turn has no restore point
When the point before a turn's first edit cannot be made, the turn SHALL go on and the chat SHALL show, and keep, a short notice that its changes cannot be undone from there. The notice SHALL name the filter that did not run when that is the reason, and SHALL say what the person can do.

#### Scenario: A filter that only the repository names
- **WHEN** a changed file needs a filter that only the repository's settings name, and the agent edits files
- **THEN** the agent's edit is made, and the chat says that this turn has no restore point, names the filter and says how to add it to the person's own Git settings

#### Scenario: Reading the chat again
- **WHEN** the person opens that chat later
- **THEN** the notice is still in that turn

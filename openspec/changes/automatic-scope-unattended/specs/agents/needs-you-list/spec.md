## MODIFIED Requirements

### Requirement: Needs you lists only what waits for an approval or an answer
"Needs you" SHALL list every approval waiting in a chat, agent run, routine run or code task (not a mini app's); routine runs paused for approval; routines that wait for the person to say if they may still send by themselves; a live turn waiting for an answer; and code tasks waiting for an approval or an answer. Each item SHALL be listed once. Work to review SHALL be in "To review"; failed runs and orphaned tasks SHALL be in "Ended", marked Interrompida.

#### Scenario: A pending approval
- **WHEN** an agent's run asks to approve a tool call
- **THEN** a row for it appears in "Needs you" with the agent's name and the question, and the badge count goes up by one

#### Scenario: A paused routine run
- **WHEN** a routine run pauses for approval
- **THEN** one row appears in "Needs you" for it, not one for the routine and another for the approval

#### Scenario: A failed run
- **WHEN** a routine run fails
- **THEN** its row is in "Ended" marked Interrompida, with why it failed, and the Agents badge does not count it

#### Scenario: A routine that waits for a choice
- **WHEN** a routine that used to send by itself has not been answered yet
- **THEN** one row in "Needs you" names it and offers "Choose", which opens the routine, and the row goes away when it is saved

## RENAMED Requirements

- FROM: `### Requirement: Scheduled runs never pause for what is hard to undo`
- TO: `### Requirement: A scheduled run asks each time about what is hard to undo`

## MODIFIED Requirements

### Requirement: A scheduled run asks each time about what is hard to undo
A scheduled run set to pause for approval SHALL pause for a call that is hard to undo, or that always asks, as a chat would show its card. The answer SHALL count for that call alone and SHALL NOT be kept for the next call or the next run. A run set to "Refuse and continue" SHALL refuse such a call.

#### Scenario: Hard to undo
- **WHEN** a scheduled run that may pause tries to delete a file
- **THEN** the run pauses with a card, and the file is deleted only if the person approves

#### Scenario: The next run
- **WHEN** the person answered that card with "Always allow", from the app or a messenger, and a later run in the same chat deletes a file
- **THEN** it asks again

#### Scenario: Nobody may answer
- **WHEN** a scheduled run set to refuse and continue tries to delete a file
- **THEN** the call is refused without a card

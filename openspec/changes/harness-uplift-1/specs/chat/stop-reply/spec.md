## ADDED Requirements

### Requirement: A coding turn does not end on an empty or announcing reply
In a coding session, once the turn has used a tool, a model reply with no tool call that is empty, or whose text ends announcing a step still to come (a colon or an ellipsis at its end), SHALL NOT be taken as the answer: the next request SHALL tell the model so and the turn SHALL go on. A chat that is not a coding session SHALL keep every reply as its answer.

#### Scenario: A step announced and not made
- **WHEN** the model, after a tool call, replies "Now the crucial test:" with no tool call
- **THEN** the turn goes on and the next request says no tool ran

#### Scenario: An empty reply
- **WHEN** the model replies with no text and no tool call after a tool result
- **THEN** the model is asked to go on

#### Scenario: A chat's answer
- **WHEN** a chat that is not a coding session answers, after a tool call, with a text that ends in a colon
- **THEN** that text is the answer and the turn ends

### Requirement: The notes about such replies are not kept, differ, and are few
The note about an empty or announcing reply SHALL NOT be saved in the conversation, and an empty reply SHALL NOT be saved either. Each note of a turn SHALL be worded differently from the one before it. After three such replies in a row (six in a headless code run), the next one SHALL end the turn; a tool call between them SHALL start the count again, and forty in a whole turn SHALL be the most.

#### Scenario: Nothing of it is saved
- **WHEN** the model makes the announced call after the note
- **THEN** the saved conversation holds neither the note nor an empty message

#### Scenario: Two empty replies in a row
- **WHEN** the model answers the note about an empty reply with another empty reply
- **THEN** the second note's text differs from the first, so the request is not the same twice

#### Scenario: A model that keeps announcing
- **WHEN** the model announces a step four times in a row in the app without calling a tool
- **THEN** the fourth reply ends the turn

#### Scenario: A model that goes back to work each time
- **WHEN** the model of a headless run announces a step seven times over a run, and calls a tool after each note
- **THEN** the seventh announcement gets its note like the first, and the run goes on

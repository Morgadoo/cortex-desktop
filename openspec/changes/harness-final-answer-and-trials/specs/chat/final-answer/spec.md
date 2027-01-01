## ADDED Requirements

### Requirement: The last answer is never a tool call written as text
When a reply that calls no tool holds a tool call written as text, the turn SHALL take the reply back and ask the model once more. The added request SHALL count towards the turn's limits and SHALL end when the person stops the turn.

#### Scenario: The last request offers no tools
- **WHEN** the turn's last reply says a sentence and then holds a tool call written as text
- **THEN** the model is asked once more, and the chat ends with its new answer
- **AND** the written call is not kept in the chat

#### Scenario: Tools are still offered
- **WHEN** the model writes a call as text while it could have made it
- **THEN** the turn goes on, and the model can make the call

#### Scenario: It fails again
- **WHEN** the second reply is also a written call, or none comes
- **THEN** the chat ends with one sentence that says what was saved and that the final summary is missing
- **AND** the last answer the model gave in that turn follows, when there is one
- **AND** the turn does not count as verified

#### Scenario: Such text is what was asked for
- **WHEN** the person asks about the way tool calls are written, or the answer shows one in a code block, between backticks or in quotation marks
- **THEN** the answer stays as it is and nothing more is asked

### Requirement: Only two tildes strike text through
What the app shows, edits and exports SHALL strike text through only between `~~` marks. One `~` SHALL stand for itself.

#### Scenario: Two approximate amounts in one paragraph
- **WHEN** an answer says "~4.000 € in winter and ~8.000 € in summer"
- **THEN** no text is struck through, on the screen or in an exported document

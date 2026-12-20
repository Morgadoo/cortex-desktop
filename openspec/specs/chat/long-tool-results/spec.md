# chat/long-tool-results Specification

## Purpose

Preserve the full answers people provide to tools when the model receives the results.

## Requirements

### Requirement: The person's answers reach the model whole
An answer the person gives to an `ask_user` question SHALL be stored whole and carried whole in every later request to the model, however long it is and however many tool results follow it. A truncation note that tells the model to use `read_tool_output` SHALL name a call id whose whole output is saved in that conversation; a long result that was not saved SHALL be cut with a note that does not name `read_tool_output`.

#### Scenario: A long pasted answer
- **WHEN** the person answers an `ask_user` question with a 9,000-character pasted text and the agent then makes more tool calls than a request sends in full
- **THEN** every later request carries the answer whole, and no note sends the model to `read_tool_output` for it

#### Scenario: A long tool result
- **WHEN** a tool returns more than a request carries of one result
- **THEN** the model sees its start and end with a note naming its call id and an offset, and `read_tool_output` with that id and offset returns the rest

#### Scenario: A long result that could not be saved
- **WHEN** a long tool result cannot be saved
- **THEN** it is cut with a note that does not name `read_tool_output`

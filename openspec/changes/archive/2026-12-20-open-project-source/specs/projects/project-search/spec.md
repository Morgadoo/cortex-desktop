## ADDED Requirements

### Requirement: Verify project sources from a chat

The app SHALL scroll to and highlight the unique cited decision or notebook section in the citing chat's project. It SHALL explain an unavailable or ambiguous source without selecting a substitute.

#### Scenario: Check two sources

- **WHEN** a reader activates a decision citation and then a notebook citation in a project answer
- **THEN** each opens its own project tab at the cited row or heading and highlights it

#### Scenario: Missing or ambiguous source

- **WHEN** the decision is gone or a notebook citation no longer identifies a unique section
- **THEN** the reader sees a short explanation and no other item is selected

### Requirement: Respect withdrawn sharing at read time

Project search and prompt context SHALL exclude decisions and generated notebook sections attributed to a chat that stopped sharing, even before background consolidation.

#### Scenario: Sharing stops between searches

- **WHEN** a chat stops sharing after contributing a decision and a notebook section
- **THEN** a sibling's next retrieval omits both and keeps independently authored project content

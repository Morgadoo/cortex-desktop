## ADDED Requirements

### Requirement: A chat keeps the profile the person chose
When a turn replaces a profile or Automático with a concrete model, the chat SHALL record the choice next to that model. When the chat opens, the composer SHALL show the choice, and the next message SHALL run with it. A model chosen by name SHALL replace the recorded choice.

#### Scenario: Opening a chat again
- **WHEN** the person sends a message on Equilibrado, closes Cortex and opens the chat again
- **THEN** the composer shows Equilibrado, and not the name of the model that answered

#### Scenario: Pinning a model later
- **WHEN** a chat's choice is Inteligente and the person picks a model by name and sends a message
- **THEN** the composer shows that model when the chat opens again

#### Scenario: What answered
- **WHEN** a chat's choice is Rápido and its last reply came from a given model
- **THEN** the chat's records, ratings and spending name that model

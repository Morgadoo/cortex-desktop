## ADDED Requirements

### Requirement: Another app's request follows a chat's rules
A completion asked for through the local API, in any of its formats or with the MCP tool `ask`, SHALL go through the personal-data filter when it applies to the model, SHALL count for the agent's monthly budget and be refused once that is spent, and SHALL be recorded in the activity log when the model is on another machine. An agent with a monthly budget SHALL NOT be asked when the cost of the request cannot be recorded. The record SHALL NOT hold names found in the other app's text.

#### Scenario: Personal data
- **WHEN** the filter is on and another app sends an email address to a model elsewhere
- **THEN** the model gets a placeholder, and the answer, plain or streamed, has the address back

#### Scenario: The budget is spent
- **WHEN** another app asks an agent whose monthly budget is used up
- **THEN** nothing is sent and the answer says that the budget is used up

#### Scenario: The cost cannot be recorded
- **WHEN** another app asks an agent with a budget and the usage database cannot be opened
- **THEN** nothing is sent and the answer says why

#### Scenario: The activity log
- **WHEN** another app's request leaves for a model elsewhere
- **THEN** the activity log has a line that says another app asked, without the text

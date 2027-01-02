## ADDED Requirements

### Requirement: Another app's request follows a chat's rules
A completion asked for through the local API, in any format or with the MCP tool `ask`, SHALL go through the personal-data filter when it applies to the model. It SHALL count for the agent's monthly budget, and be refused once what was counted reaches it or when its cost cannot be recorded. When the model is on another machine and the activity log can be written, it SHALL be recorded there, without names found in the other app's text.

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

### Requirement: A request is let in before its body is read
The local API SHALL check the key before it reads anything of a request's body. It SHALL take a body of at most 2 MB, and say so when one is larger.

#### Scenario: Without the key
- **WHEN** a request with a wrong key announces a body that has not arrived
- **THEN** it is refused at once

#### Scenario: A large body
- **WHEN** a request with the key has a body of more than 2 MB
- **THEN** the answer is status 413 and says that the body is too large

### Requirement: A library search by name searches that library only
When another app names a library that is not found or cannot be read, the search SHALL be refused, and SHALL NOT be made in the other libraries.

#### Scenario: A library that cannot be read
- **WHEN** another app searches a library by a name whose file is damaged
- **THEN** the answer is an error and no service is asked

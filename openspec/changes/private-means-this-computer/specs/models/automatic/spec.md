## ADDED Requirements

### Requirement: A model is on this computer by its address
A model SHALL count as on this computer only when it is the built-in runtime, or when the server that its requests go to is on this computer (a loopback address or `localhost`). An address on the local network is another machine. The same answer SHALL decide Privado, who reads confidential content, the personal-data filter, which backup model may answer, routing, who reads images, the activity log, budgets and prices.

#### Scenario: Ollama on another machine
- **WHEN** Ollama's address is another machine's and Privado is on
- **THEN** a chat on that model is refused and nothing is sent

#### Scenario: The same model on this computer
- **WHEN** Ollama's address is `localhost` and Privado is on
- **THEN** the chat is answered

#### Scenario: The personal-data filter
- **WHEN** the filter is on, Privado is off and the chat's model is an Ollama on another machine
- **THEN** personal data is replaced before the request is sent, and the activity log records the request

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

### Requirement: No request for a model elsewhere starts in Privado
With Privado on, the app SHALL NOT make a client for a model on another machine, whatever part of the app asks for one. Testing a model in Settings SHALL be refused with the sentence a chat gives, and SHALL NOT suggest that the address or the key is wrong.

#### Scenario: Testing a model elsewhere
- **WHEN** Privado is on and the person tests a model that is not on this computer
- **THEN** no request is sent, and Settings says that Private is on and that the model is not on this computer

#### Scenario: Testing a model here
- **WHEN** Privado is on and the person tests a model on this computer
- **THEN** the model is asked and its answer is shown

### Requirement: The personal-data filter covers what the app asks about a chat
When the filter is on and the model is on another machine, the requests the app makes about a chat besides its replies (the summary of earlier messages, the title, the project card, the project notebook and suggestions) SHALL carry placeholders instead of personal data. What the model writes SHALL be kept with the person's own data back in it.

#### Scenario: A long chat is summarised
- **WHEN** the filter is on and a chat with an email address is summarised by a model elsewhere
- **THEN** the request has a placeholder, the saved summary has the address, and the next request has the placeholder again

#### Scenario: The summary is written here
- **WHEN** the same chat is summarised by a model on this computer
- **THEN** the text is sent to it as it is

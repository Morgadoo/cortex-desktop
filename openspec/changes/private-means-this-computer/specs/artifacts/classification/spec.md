## ADDED Requirements

### Requirement: Errands on a confidential chat stay here
The text of a confidential chat, and of a message that refers to confidential content, SHALL NOT be sent to a model on another machine in order to choose a model or an agent, to name the chat or to complete what is being typed. The choice SHALL then come from a model on this computer or from the rules, and the title from the chat's first words.

#### Scenario: Choosing a model
- **WHEN** a message in Automático refers to a confidential artifact and the model that routes is in the cloud
- **THEN** that model gets no request

#### Scenario: Naming the chat
- **WHEN** a confidential chat needs a title and only cloud models are set up
- **THEN** no request is sent and the chat keeps its first words as the title

### Requirement: Search services elsewhere get no confidential passage
Passages of a `confidential` or `restricted` library SHALL NOT be sent to an embedding or reranking service on another machine, in a chat or through the local API. Such a library SHALL be found by its words, or by vectors made on this computer. The question SHALL follow the rule of the chat it comes from.

#### Scenario: Two libraries and a service elsewhere
- **WHEN** one library is internal, one is confidential and the embedding service is on another machine
- **THEN** the service gets the internal library's passages only, and a search still finds the confidential one by its words

#### Scenario: The service is on this computer
- **WHEN** the same service has a loopback address
- **THEN** it gets the passages of both libraries

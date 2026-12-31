## ADDED Requirements

### Requirement: Errands on a confidential chat stay here
The text of a chat that holds or refers to confidential content, and of a message or a text that refers to it, SHALL NOT be sent to a model on another machine by anything the app asks on the side, such as choosing a model, naming the chat, or completing, translating or improving a text. One reading SHALL decide all of these and the turn itself. Without a model here, the rules choose and the chat's first words are its title.

#### Scenario: Choosing a model
- **WHEN** a message in Automático refers to a confidential artifact and the model that routes is in the cloud
- **THEN** that model gets no request

#### Scenario: Naming the chat
- **WHEN** a confidential chat needs a title and only cloud models are set up
- **THEN** no request is sent and the chat keeps its first words as the title

#### Scenario: Improving a text in such a chat
- **WHEN** a chat refers to a confidential document and the person asks to improve, complete or translate a text in it with a model elsewhere
- **THEN** that model gets no request

### Requirement: What cannot be read counts as confidential
When a chat, a library or an artifact is there and its classification cannot be read, the app SHALL treat it as confidential. Only when there is no such chat SHALL a message start a new one; a chat that cannot be read SHALL NOT be answered as a new one nor written over.

#### Scenario: A damaged chat
- **WHEN** the file of a chat cannot be read and the person sends a message in it
- **THEN** nothing is sent, the file stays as it is and the person is told

#### Scenario: A reference to a damaged library
- **WHEN** a message refers to a document of a library that cannot be read
- **THEN** no model elsewhere gets the message

#### Scenario: A reference to something deleted
- **WHEN** a message refers to an artifact that no longer exists
- **THEN** the reference does not keep the message here

### Requirement: Search services elsewhere get no confidential passage
Passages of a `confidential` or `restricted` library SHALL NOT be sent to an embedding or reranking service on another machine, in a chat or through the local API. Such a library SHALL be found by its words, or by vectors made on this computer.

#### Scenario: Two libraries and a service elsewhere
- **WHEN** one library is internal, one is confidential and the embedding service is on another machine
- **THEN** the service gets the internal library's passages only, and a search still finds the confidential one by its words

#### Scenario: The service is on this computer
- **WHEN** the same service has a loopback address
- **THEN** it gets the passages of both libraries

### Requirement: The question of a confidential search stays here
The question of a chat that holds or refers to confidential content, and of a search only in `confidential` or `restricted` libraries, SHALL NOT be sent to an embedding, reranking or vector service on another machine. The search SHALL then use the words, or vectors made on this computer.

#### Scenario: The question of a confidential chat
- **WHEN** a chat that refers to a confidential document searches the libraries and the embedding service is on another machine
- **THEN** the service gets no request and the passages are found by their words

### Requirement: A library that becomes confidential leaves nothing under way
When a library becomes `confidential` or `restricted`, its vectors made elsewhere SHALL be deleted, and an indexing under way SHALL send none of its further batches.

#### Scenario: The library becomes confidential while it is indexed
- **WHEN** the person makes a library confidential while its passages are sent in batches
- **THEN** the next batch is not sent

### Requirement: The files of a confidential library are read here
A document or a photo added to a `confidential` or `restricted` library SHALL NOT be sent to a document extraction server or to a model on another machine. It SHALL be read with what this computer has; a file that cannot be read this way SHALL be reported to the person.

#### Scenario: An extraction server elsewhere
- **WHEN** the extraction server is on another machine and a document is added to a confidential library
- **THEN** the server gets no request and the built-in reader reads the document

#### Scenario: A file only the server could read
- **WHEN** a scan with no text layer is added to that library
- **THEN** nothing is sent and the person is told that the file could not be read

#### Scenario: A photo and no model here that reads images
- **WHEN** a photo is added to a confidential library and only a model elsewhere reads images
- **THEN** nothing is sent and the person is told why, with the photo's name

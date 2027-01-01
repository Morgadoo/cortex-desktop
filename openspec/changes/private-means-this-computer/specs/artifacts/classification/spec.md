## MODIFIED Requirements

### Requirement: A turn that needs a confidential artifact stays on this computer
Before a turn runs on a cloud model, the app SHALL check what it would read. When the chat holds or read confidential content, or a message refers to some or to something that cannot be read, the turn SHALL run on the nearest model on this computer and the reply SHALL say why; with no such model it SHALL stop with one sentence. When only its project's notebook or decision log is confidential or unreadable, a turn with no model here SHALL leave it out and say so.

#### Scenario: A local model is set up
- **WHEN** the person asks about a confidential canvas of the chat on a cloud model and a model on this computer is set up
- **THEN** the turn runs on the model on this computer and the reply's reason says a confidential artifact stays on this computer

#### Scenario: No local model, a mentioned artifact
- **WHEN** the person mentions a confidential artifact on a cloud model and no model on this computer is set up
- **THEN** nothing is sent and the turn stops with one sentence saying why and what to do

#### Scenario: No local model, confidential history
- **WHEN** the chat already read confidential content and the person sends a message on a cloud model with no model on this computer
- **THEN** nothing is sent and the turn stops with one sentence saying why

#### Scenario: No local model, a confidential notebook around the chat
- **WHEN** a chat's project has a confidential notebook, no message refers to it and no model on this computer is set up
- **THEN** the turn runs without the notebook and the chat shows one sentence naming it

#### Scenario: Found during the turn
- **WHEN** `search_project` on a cloud model finds an excerpt of a confidential artifact
- **THEN** the excerpt is left out of the tool result and the result says it was left out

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

### Requirement: What a tool read counts for the later turns of its chat
When a tool gives a model the text of an artifact, of a library's document or of another chat, the app SHALL keep with the chat what it was, by id. The chat SHALL count as confidential while any of these is. What a search only looked through SHALL NOT count.

#### Scenario: Confidential after the turn that read it
- **WHEN** a turn read an internal document, the person makes its library confidential, and then sends another message with a model elsewhere
- **THEN** that model gets no request

#### Scenario: A search that found nothing in it
- **WHEN** a chat searched its project, nothing of the notebook was among what it matched, and the notebook becomes confidential
- **THEN** the chat does not count as confidential for it

### Requirement: A chat used as a source counts for what it refers to
When the app gives a chat's text or card to a model, a search or another chat, that chat SHALL count as confidential when it is marked so, or when the person refers in it to something confidential or one of its tools read it, also through another chat it refers to.

#### Scenario: A chat that was never marked
- **WHEN** a chat without the mark refers to a confidential artifact, and a model elsewhere is asked for an answer from search results that include that chat
- **THEN** the model does not get the chat, and the person is told that it was left out

#### Scenario: Two chats that refer to each other
- **WHEN** one of them also refers to a confidential artifact
- **THEN** both count as confidential

### Requirement: The class goes with a text to agents and workers
A message to another agent and the task of a worker SHALL be asked about with what their sender was given, and what they read SHALL count for whoever gets their answer.

#### Scenario: Confidential while the other agent works
- **WHEN** something the sender read becomes confidential before the other agent's model elsewhere is asked
- **THEN** that model gets no request

### Requirement: A mini app's call follows the app and its chat
The approval card of a mini app's call, and every line of the activity log about it, SHALL leave out its words when the app is confidential, when the chat it was made in is confidential or temporary, or when either cannot be read. Otherwise they SHALL say them, as for a call of an ordinary chat. The line of a call that a server's interface makes SHALL follow the chat it is shown in.

#### Scenario: An ordinary app
- **WHEN** an app that is not confidential, made in an ordinary chat, asks to use a connection
- **THEN** the card says what it asks for, and the activity log shows the arguments

#### Scenario: An ordinary app of a confidential chat
- **WHEN** the chat the app was made in is confidential
- **THEN** the card says only that approval is needed, and the activity log has no words of the call

### Requirement: A confidential task list is read only here
When a task list, a project's or the person's own, is confidential, a model on another machine SHALL NOT be given what it holds, by a task tool or in a request that delegates one of its tasks. That model SHALL be told that the list stays on this computer, and MAY still add a task. A chat that was given the list, or a task of it, SHALL count as confidential while the list does.

#### Scenario: A model elsewhere asks for the tasks
- **WHEN** the list of a project is confidential and a chat of the project, with a model elsewhere, asks for its tasks
- **THEN** the model gets a sentence that says that the list stays on this computer, and none of the tasks

#### Scenario: A model elsewhere changes a task
- **WHEN** a model elsewhere completes, changes, proposes or deletes a task of a confidential list
- **THEN** the call is refused and the list stays as it was

#### Scenario: The list becomes confidential later
- **WHEN** a chat read the list, the list becomes confidential, and the person sends another message with a model elsewhere
- **THEN** that model gets no request

### Requirement: A task list that cannot be read is left as it is
A task list that is there and cannot be read SHALL NOT be taken for an empty one, and SHALL NOT be replaced by a new one. The chat and the page SHALL say that it cannot be read.

#### Scenario: Adding to a damaged list
- **WHEN** the file of a list is damaged and the assistant is asked to add a task
- **THEN** nothing is written, and the chat says that the list cannot be read

### Requirement: A messenger gets no confidential answer
The app SHALL NOT send to Telegram, Slack or Discord the answer of a chat that is confidential, or one whose turn used confidential content. The person SHALL get one sentence there that says to open the chat in Cortex, with nothing of the content. When the linked chat is there and cannot be read, the person SHALL get one sentence that says so, and no new chat SHALL take its place.

#### Scenario: Confidential between two parts of a long answer
- **WHEN** what the answer used becomes confidential after its first message was sent
- **THEN** no further part is sent, and the person gets the sentence, which does not say that nothing was sent

#### Scenario: A linked chat that is damaged
- **WHEN** a message arrives for a linked chat whose file cannot be read
- **THEN** no model gets the message, and the person is told how to start another chat

### Requirement: Confidential text is read aloud on this computer
The text of a confidential chat, and a text whose chat is not known, SHALL be read aloud only by a voice on this computer. With none, the app SHALL say so and send nothing.

#### Scenario: A voice service elsewhere
- **WHEN** the person presses Read aloud in a confidential chat and the voice set up is a service elsewhere
- **THEN** the service gets no request, and the computer's own voice reads the text when there is one

#### Scenario: No voice here, with answers read by themselves
- **WHEN** a confidential answer cannot be read because this computer has no voice, and an answer of another chat ends after it
- **THEN** the other answer is read aloud

### Requirement: Speech becomes text where its message would be answered
What a person says in a chat, and the sound of a file attached there, SHALL go to a speech service elsewhere only when a message written there could go elsewhere, asked again right before each request. Otherwise a speech model on this computer SHALL turn it into text. With none, the app SHALL say why and how to get one, SHALL download nothing without a yes, and SHALL keep the recording until it is text or the person removes it. Speech that belongs to no chat SHALL follow Privado alone.

#### Scenario: Dictation in a confidential chat
- **WHEN** the person dictates in a confidential chat and the speech service set up is elsewhere
- **THEN** the service gets no request, and the speech model on this computer writes the text

#### Scenario: The chat becomes confidential while the person speaks
- **WHEN** a chat becomes confidential, or Privado is turned on, after a recording began and before it is sent, and there is no speech model here
- **THEN** nothing is sent, the person is told why, and the recording waits with the draft of its chat

#### Scenario: Only the project's notebook is confidential
- **WHEN** the person dictates in an ordinary chat of a project whose notebook is confidential
- **THEN** the speech goes where a written message of that chat may go

#### Scenario: The wake word with Privado on
- **WHEN** Privado is on, the speech service is elsewhere and there is no speech model here
- **THEN** the person is told once why the wake word is not heard

### Requirement: What cannot be read counts as confidential
When a chat, a library or an artifact is there and its classification cannot be read, the app SHALL treat it as confidential, and so a decision log whose content cannot be read. Only when there is no such chat SHALL a message start a new one; a chat that cannot be read SHALL NOT be answered as a new one nor written over.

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
The question of a chat that holds or refers to confidential content, one that refers to some itself, also in the Libraries page or through the local API, and that of a search only in `confidential` or `restricted` libraries, SHALL NOT be sent to an embedding, reranking or vector service on another machine. The search SHALL then use the words, or vectors made on this computer.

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

### Requirement: The classification counts at each request
The app SHALL read the classification of what a request carries again before each request to another machine, also after a wait, for another try and for a backup model. A sync or another change of a library SHALL keep the classification the person last chose.

#### Scenario: Confidential between two tries
- **WHEN** a request to a model elsewhere fails, and the artifact it carried is made confidential before the next try
- **THEN** the next try is not sent and the chat says why

#### Scenario: Confidential during a search
- **WHEN** what a search refers to becomes confidential while the libraries are searched
- **THEN** neither the reranking service nor the web gets the question

#### Scenario: Confidential during a sync
- **WHEN** the person makes a library confidential while it is being synced
- **THEN** the library is confidential when the sync ends

### Requirement: Search results are found again by the app
"Search everything" SHALL give results to a model by what they are, not by text the window holds. The app SHALL find their content again, SHALL refuse a result that is gone or cannot be read, and SHALL send a confidential one to a model on this computer only. A search that refers to confidential content SHALL NOT go to the web or to another service elsewhere.

#### Scenario: An answer from results
- **WHEN** the person asks a cloud model for an answer from an internal and a confidential document
- **THEN** the model gets the internal document's text only

#### Scenario: Asking in a new chat
- **WHEN** the person takes the results to a new chat
- **THEN** documents and chats are attached by reference, without their text

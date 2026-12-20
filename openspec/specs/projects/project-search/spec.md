# projects/project-search Specification

## Purpose

Defines `search_project`, the tool that searches one project's chats, cards and files and cites what it finds; how those citations open the message they point at; and how `search_chats` is scoped in a project chat.

## Requirements

### Requirement: A project chat can search its project
A chat that belongs to a project SHALL be offered the `search_project` tool, and a chat outside a project SHALL NOT. The tool SHALL search the cards and messages of the project's other chats and the project's library, and SHALL accept further sources (the project notebook) without a change to its arguments or its answer's shape.

#### Scenario: Offered only in a project
- **WHEN** a turn runs in a chat that belongs to a project
- **THEN** the model is offered `search_project`, and in a chat with no project it is not

#### Scenario: Cards, messages and files
- **WHEN** a project has a chat whose card says "Ficamos em Alfama", a chat whose message mentions the Alfama apartment, and a library document about the rental
- **THEN** searching the project for "Alfama" returns the card item, the message and the document's passage

### Requirement: Project search stays inside the project and its sharing
`search_project` SHALL return nothing from a chat outside the asking chat's project, from a chat whose "Share with the project" switch is off, from the asking chat itself, or from a temporary chat. When the project's sharing is off, it SHALL return no chat at all, only the project's library. The project searched SHALL be the chat's own, set by the app, never chosen by the model.

#### Scenario: Another project
- **WHEN** a chat in another project mentions "Alfama"
- **THEN** a search for "Alfama" from this project does not return it

#### Scenario: A chat that does not share
- **WHEN** a chat of the project has "Share with the project" off and mentions "Alfama"
- **THEN** a search for "Alfama" does not return its card or its messages

#### Scenario: The project's sharing is off
- **WHEN** the project's share mode is off
- **THEN** the search returns only passages of the project's library

### Requirement: Results are ranked by keywords, and by meaning when an embedding model is set up
`search_project` SHALL rank chat cards and messages by BM25. When the user has an embedding model set up, it SHALL also rank them by semantic similarity and merge both by reciprocal rank fusion; each source (chats, library) SHALL be ranked on its own and the sources merged with equal weight. With no embedding model, or when embedding fails, it SHALL rank by BM25 alone and say so when it was wanted. A chat whose model runs on this computer SHALL NOT be sent to an embedding model that does not.

#### Scenario: Keyword ranking
- **WHEN** one message contains both words of "Alfama apartment" and another only "apartment"
- **THEN** the message with both comes first

#### Scenario: No embedding model
- **WHEN** no embedding model is set up
- **THEN** the search answers with keyword matches and no request is sent to any server

#### Scenario: A message is embedded once
- **WHEN** a project is searched twice with an embedding model and no message changed in between
- **THEN** the second search embeds only the query

### Requirement: Results carry citations that open the message
Each chat result SHALL carry the chat's id, title and the index of the message it came from, and a cite tag `[chat:<id prefix>#<message index>]`; each library result SHALL carry the tag `[document name]`. In an answer, a chat cite tag SHALL show as a citation with the chat's title, and clicking it SHALL open that chat and scroll to the turn holding that message.

#### Scenario: The citation opens the message
- **WHEN** an answer cites `[chat:1a2b3c4d#4]` from a `search_project` result of chat "Viagem", and the user clicks the citation
- **THEN** the chat "Viagem" opens and the turn holding message 4 is scrolled into view and highlighted

#### Scenario: An answer message inside a turn
- **WHEN** the cited message is an assistant message followed, in the same turn, by tool results and a later answer
- **THEN** the click scrolls to that turn

### Requirement: search_chats in a project chat searches the project
In a chat that belongs to a project, `search_chats` SHALL search only that project's chats unless the model asks for `everywhere`; outside a project it SHALL search all chats. Chats with sharing off SHALL stay excluded in both cases.

#### Scenario: Scoped by default
- **WHEN** a project chat calls `search_chats` with words found in a chat of another project
- **THEN** that chat is not returned, and the answer says `everywhere` searches all chats

#### Scenario: Everywhere
- **WHEN** the same call passes `everywhere: true`
- **THEN** the chat of the other project is returned

### Requirement: Project results are reranked only on this computer
When a reranker that runs on this computer is available, `search_project` SHALL rerank the fused results before keeping the best ones. It SHALL NOT send project results to a reranker that runs elsewhere, and without a local reranker it SHALL keep the fused order.

#### Scenario: A local reranker
- **WHEN** a reranker on this computer is set up and scores a result highest
- **THEN** that result comes first

#### Scenario: A remote reranker
- **WHEN** the only reranker set up is a cloud service
- **THEN** no project result is sent to it and the fused order stands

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

## ADDED Requirements

### Requirement: Libraries carry a classification
Each library SHALL have a classification with the artifact levels, `internal` when none was set, and a new library SHALL take the classification of new artifacts. The person SHALL set it from the Libraries page.

#### Scenario: A library kept before
- **WHEN** a library saved before classifications existed is loaded
- **THEN** it is `internal`

#### Scenario: New content is confidential by default
- **WHEN** the classification of new artifacts is `confidential` and the person creates a library
- **THEN** the library is `confidential`

### Requirement: Confidential library content reaches models through the gate
Passages and documents of a `confidential` or `restricted` library SHALL reach a model in `search_library`, `read_document` and `search_project` only through the gate: a model on this computer reads them and the chat is marked confidential; a cloud model does not, and the result says what was left out.

#### Scenario: A cloud model searches a confidential library
- **WHEN** a turn on a cloud model calls `search_library` and a confidential library matches
- **THEN** its passages are left out and the result's note names the library as left out

#### Scenario: A local model reads a confidential document
- **WHEN** a turn on a model on this computer calls `read_document` on a document of a confidential library
- **THEN** it gets the text, and the chat is marked confidential

### Requirement: Search mode answers from confidential libraries only with a model here
When Search mode answers from its results, the cards of a `confidential` or `restricted` library SHALL go only to a model on this computer; for a cloud model they SHALL be left out.

#### Scenario: Answering with a cloud model
- **WHEN** the results hold a card of a confidential library and a card of an internal one, and the answer's model is in the cloud
- **THEN** only the internal library's card is sent

### Requirement: The local API keeps confidential libraries out by default
The local API's MCP `search_libraries` SHALL NOT return passages of a `confidential` or `restricted` library, and SHALL say that they were left out, unless the person turned on the advanced setting "Confidential libraries" of the local API, which is off by default.

#### Scenario: Default
- **WHEN** a client searches and a confidential library matches
- **THEN** its passages are not returned and the answer says confidential libraries were left out

#### Scenario: Allowed
- **WHEN** the setting is on and a client searches
- **THEN** the confidential library's passages are returned

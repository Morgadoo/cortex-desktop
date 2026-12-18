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

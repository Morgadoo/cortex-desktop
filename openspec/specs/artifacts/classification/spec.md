# artifacts/classification Specification

## Purpose

How an artifact's classification decides which models may read it: confidential content reaches only models that run on this computer, through one gate that every path into model input passes.

## Requirements

### Requirement: Classification decides which models read an artifact
An artifact's `classification` SHALL decide which models may read its content: `public` and `internal` content any model, `confidential` and `restricted` content only a model that runs on this computer. The decision SHALL be made by one gate, built for the model that will read the content with the same test of "runs on this computer" that the Privado rule uses, and every path that turns artifact content into model input SHALL go through it.

#### Scenario: Artefacto confidencial não chega a um modelo na cloud
- **WHEN** a confidential artifact would reach a cloud model through the chat's canvases, a mention, the project notebook or decision log, `search_project`, `search_chats` or `read_chat`, notebook consolidation, a chat card, "Improve with AI", the turn's backup model or a mini app
- **THEN** none of its content is in any request to the cloud model

#### Scenario: A model on this computer reads it
- **WHEN** the same artifact is read by a model on this computer
- **THEN** its content is in the request

#### Scenario: Public and internal artifacts
- **WHEN** a public or internal artifact is read by a cloud model
- **THEN** its content is in the request, as before

### Requirement: A turn that needs a confidential artifact stays on this computer
Before a turn runs on a cloud model, the app SHALL check whether the turn would read confidential or restricted content. If so, the turn SHALL run on the nearest model on this computer and the reply SHALL say why; with no such model, the turn SHALL leave the content out and say so in one sentence, or, when the chat's history already holds confidential content, SHALL stop with one sentence.

#### Scenario: A local model is set up
- **WHEN** the person asks about a confidential canvas of the chat on a cloud model and a model on this computer is set up
- **THEN** the turn runs on the model on this computer and the reply's reason says a confidential artifact stays on this computer

#### Scenario: No local model, a mentioned artifact
- **WHEN** the person mentions a confidential artifact on a cloud model and no model on this computer is set up
- **THEN** the turn runs without the artifact's content and the chat shows one sentence naming the artifact left out

#### Scenario: No local model, confidential history
- **WHEN** the chat already read confidential content and the person sends a message on a cloud model with no model on this computer
- **THEN** nothing is sent and the turn stops with one sentence saying why

#### Scenario: Found during the turn
- **WHEN** `search_project` on a cloud model finds an excerpt of a confidential artifact
- **THEN** the excerpt is left out of the tool result and the result says it was left out

### Requirement: Mentions travel by reference
A `#` mention of an artifact SHALL put a reference to the artifact in the message, and the app SHALL fill in the artifact's current text through the gate when it builds each request, so that the stored chat never holds the artifact's text.

#### Scenario: The stored message
- **WHEN** the person sends a message that mentions an artifact
- **THEN** the saved conversation holds the reference, not the artifact's text

### Requirement: A chat that read confidential content stays private
A chat whose turn let confidential content through to a model on this computer SHALL be marked confidential. Its later turns SHALL be treated as reading confidential content; it SHALL keep no card for its project; and project search, chat search and `read_chat` SHALL leave it out for a cloud model.

#### Scenario: Searching from a cloud chat
- **WHEN** a chat on a cloud model searches the project and another chat of the project is confidential
- **THEN** no excerpt of the confidential chat is in the result

### Requirement: The person sets the classification
New artifacts SHALL be `internal` unless the advanced setting "Classification of new artifacts" says otherwise. The artifact panel's menu and the gallery card's menu SHALL let the person set an artifact's classification to any of the four levels without adding a version, and confidential and restricted artifacts SHALL show a badge.

#### Scenario: Default
- **WHEN** a new canvas is made with the setting untouched
- **THEN** its envelope's classification is `internal`

#### Scenario: Changing the default
- **WHEN** the person sets "Classification of new artifacts" to Confidential and a canvas is made
- **THEN** its classification is `confidential`

#### Scenario: Marking an artifact confidential
- **WHEN** the person picks Confidential in the panel's menu
- **THEN** the envelope's classification is `confidential`, the version history is unchanged and the panel shows the badge

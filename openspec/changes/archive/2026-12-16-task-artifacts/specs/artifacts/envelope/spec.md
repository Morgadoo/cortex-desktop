## MODIFIED Requirements

### Requirement: Provenance records who made the artifact and what it derives from
Every envelope SHALL record in `provenance.createdBy` the user, agent or model that created it (with the model and the person acted for, when they apply) and whether its content is AI-generated; where it was born (chat, Projeto, code task and the code task's repository, agent run) when known; and, for every artifact it was derived from, that artifact's `id`, the `versionId` and `contentHash` used, and the relation.

#### Scenario: A transformation records its origin version
- **WHEN** a Documento at version 7 is summarised into a new Apresentação
- **THEN** the new artifact's `provenance.derivedFrom` holds the document's `id`, the version 7 id and its `contentHash`, with `relation` `summarized`

#### Scenario: An agent's work records the model and the person
- **WHEN** an Agente using a model creates an artifact for the local user
- **THEN** `provenance.createdBy` has the agent's `agent:` id, the `model:` id and `onBehalfOf` `user:local`

#### Scenario: An artifact made in a code task records the task and its repository
- **WHEN** the assistant creates a diagram in the chat of a code task
- **THEN** the manifest's `provenance.origin` has that chat's `chatId`, the task's `codeTaskId` and the task's repository as `repoId`
- **AND** each is an optional `origin` field holding the app's own id
- **AND** the manifest validates against the v1 schema

#### Scenario: An artifact made outside a task has no task origin
- **WHEN** the assistant creates a document in a chat that belongs to no code task
- **THEN** its `provenance.origin` has `chatId` and neither `codeTaskId` nor `repoId`

# artifacts/envelope Specification

## Purpose

Describes every durable work product Cortex keeps (documents, sheets, apps, skills, agents,
project notebooks, decisions, Hub records) with one manifest, so that artifacts of any type
can be listed, versioned, traced to their origin, shared and exported the same way, on one
computer, in a shared folder or on a server.

## Requirements

### Requirement: Every artifact has a valid envelope
Every artifact SHALL have exactly one manifest file named `artifact.json` at the root of its folder, and that manifest SHALL validate against the published schema `docs/schemas/artifact-envelope-v1.schema.json` and pass the semantic checks that the schema cannot express. A folder whose manifest is missing or invalid SHALL NOT be listed as an artifact.

#### Scenario: A new artifact is written with a valid manifest
- **WHEN** Cortex creates an artifact of any type
- **THEN** its folder contains `artifact.json`
- **AND** the manifest validates against the v1 schema

#### Scenario: An invalid manifest is reported, not used
- **WHEN** Cortex reads a folder whose `artifact.json` fails schema validation or a semantic check
- **THEN** the artifact is not listed or opened
- **AND** the error names the file and the failing field

#### Scenario: Semantic checks catch what the schema cannot
- **WHEN** a manifest's `head` names no entry of `versions`, a version's `parents` name a version that is not earlier in the list, two versions share an `id`, or an export's `fromVersion` names no version
- **THEN** validation fails

### Requirement: The schema validates the published examples
The repository SHALL contain, next to the schema, a complete example manifest for a Documento (`type: document`) and for a Hub source (`type: source`), and an automated test SHALL validate both against the schema and the semantic checks on every run of the test suite.

#### Scenario: Both examples pass
- **WHEN** the test suite runs
- **THEN** `docs/schemas/examples/document.artifact.json` and `docs/schemas/examples/hub-source.artifact.json` validate against `docs/schemas/artifact-envelope-v1.schema.json`
- **AND** both pass the semantic checks

#### Scenario: The examples round-trip through the Rust types
- **WHEN** an example is read into the envelope's Rust types and written back
- **THEN** the result is the same JSON value as the file

### Requirement: The type comes from the closed v1 vocabulary
An envelope's `type` SHALL be one of the 31 values of the v1 vocabulary: the user types `document`, `sheet`, `slides`, `app`, `image`, `diagram`, `code`, `whiteboard`, `data`, `model3d`, `page`, `audio`, `video`, `notebook`, `form`; the internal types `skill`, `tool`, `agent`, `workflow`, `memory`, `knowledge-page`, `instruction`, `project-notebook`, `decision`, `task-list`, `template`, `policy`; and the Hub types `source`, `recipe`, `topic`, `entity`.

#### Scenario: A listed type is accepted
- **WHEN** a manifest has `"type": "whiteboard"`
- **THEN** the type check passes

#### Scenario: An unlisted type is rejected
- **WHEN** a manifest has `"type": "spreadsheet"` or `"type": "mindmap"`
- **THEN** validation fails on `type`

#### Scenario: A variant is a subtype, not a type
- **WHEN** a mind map is saved
- **THEN** its manifest has `"type": "diagram"` and `"subtype": "mindmap"`

#### Scenario: A task list is an internal type
- **WHEN** a project's task list is saved
- **THEN** its manifest has `"type": "task-list"` and the Artefactos gallery does not list it

### Requirement: An artifact keeps one identity
An envelope's `id` SHALL be a lower-case UUID version 7 generated when the artifact is created, and it SHALL never change: renaming, moving to another Projeto, changing visibility or publishing keep the same `id`.

#### Scenario: Renaming keeps the id and the folder
- **WHEN** the title of an artifact changes
- **THEN** its `id` and its folder name stay the same

#### Scenario: A non-v7 id is rejected
- **WHEN** a manifest's `id` is a UUID version 4
- **THEN** validation fails on `id`

### Requirement: Versions are content-addressed
Each entry of `versions` SHALL record an `id`, the UTC time it was `created`, its `parents`, its `author`, and a `contentHash`: the full SHA-256, written `sha256:<64 hex>`, of the version's tree, the canonical list of every content file with its own SHA-256 and size.

#### Scenario: The hash identifies the content
- **WHEN** two versions, in any artifacts, hold byte-identical files at the same paths
- **THEN** their `contentHash` values are equal

#### Scenario: A short hash is rejected
- **WHEN** a version's `contentHash` is `sha256:4be1`
- **THEN** validation fails on `contentHash`

### Requirement: Identical content is stored once
Saving content identical to the current head SHALL NOT add a version, and a file or tree whose hash is already in the blob store SHALL NOT be stored again, whichever artifact it belongs to.

#### Scenario: Saving without changes adds no version
- **WHEN** an artifact is saved with content byte-identical to its head
- **THEN** `versions` keeps the same length and `head` does not change

#### Scenario: The same file in two artifacts has one blob key
- **WHEN** two artifacts contain the same image file
- **THEN** both version trees name the same blob key, `blobs/sha256/<first two hex>/<64 hex>`
- **AND** a save whose blob keys are already present asks to write none of them again

### Requirement: Version history is append-only and uncapped
`versions` SHALL only grow: no version is removed or rewritten when a new one is added, and there SHALL be no limit on the number of versions. Restoring an earlier version SHALL add a new version whose content equals it.

#### Scenario: Restoring adds a version
- **WHEN** a person restores version 1 of an artifact that has two versions
- **THEN** the artifact has three versions, the third with the same `contentHash` as the first and the second as its parent

#### Scenario: Two edits from the same parent are a visible conflict
- **WHEN** two devices each add a version whose parent is the same version
- **THEN** both versions are kept
- **AND** the artifact reports two heads until a version with both as `parents` is added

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

### Requirement: Provenance links the Hub sources it used
Each entry of `provenance.sources` SHALL record the kind and reference of the outside material used and MAY record the SHA-256 of the copy kept in the blob store and, when the material has a Hub record, its `sourceId`: the `id` of an artifact of type `source`.

#### Scenario: A citation points to the stored copy and the source record
- **WHEN** a document cites a web page registered as a Hub source
- **THEN** its `provenance.sources` entry has `kind` `web`, the page URL, the `hash` of the stored copy and the `sourceId` of the source artifact

### Requirement: Visibility defaults to private
An artifact created without an explicit visibility SHALL be written with `"visibility": "private"`. `visibility` SHALL be one of `private`, `project` or `organization`; a team is `organization` narrowed by a `group:` permission, not a fourth value, and `project` SHALL name its `projectId`.

#### Scenario: A new artifact is private
- **WHEN** a model creates an artifact in a chat and nobody chooses who may see it
- **THEN** its manifest has `"visibility": "private"`

#### Scenario: A team grant uses a group principal
- **WHEN** an artifact is shared with the team "regulacao"
- **THEN** its manifest has `"visibility": "organization"` and a permission `{ "who": "group:regulacao", "can": "view" }`

#### Scenario: Project visibility without a project is rejected
- **WHEN** a manifest has `"visibility": "project"` and no `projectId`
- **THEN** validation fails

### Requirement: Extensions are preserved
`extensions` SHALL accept any key of the form `<namespace>:<name>` (for example `hub:canonicalUrl`, `org:costCenter`) with any JSON value, and every reader and writer SHALL keep those entries unchanged when it rewrites the manifest, including keys it does not know. A key without a namespace SHALL be rejected.

#### Scenario: Unknown extension fields survive a rewrite
- **WHEN** Cortex reads a manifest with `"extensions": { "org:costCenter": "CC-104" }` and writes it back after changing the title
- **THEN** the written manifest still has `"org:costCenter": "CC-104"` with the same value

#### Scenario: An extension key without a namespace is rejected
- **WHEN** a manifest has `"extensions": { "costCenter": "CC-104" }`
- **THEN** validation fails on `extensions`

### Requirement: The envelope is closed outside extensions
A manifest SHALL NOT contain fields the v1 schema does not define outside `extensions`, and a reader SHALL reject a manifest whose `schemaVersion` is not `1`.

#### Scenario: An unknown top-level field is rejected
- **WHEN** a manifest has a top-level field `folder`
- **THEN** validation fails

#### Scenario: A newer schema version is not misread
- **WHEN** a manifest has `"schemaVersion": 2`
- **THEN** a v1 reader rejects it and reports the version

### Requirement: Paths stay inside the artifact folder
Every path in a manifest SHALL be relative to the artifact folder, use forward slashes, contain no `.` or `..` segment and no character that Windows forbids in file names, and start with the folder its role requires: `source/` for the source, `source/` or `assets/` for assets, `exports/` for exports.

#### Scenario: A path that climbs out is rejected
- **WHEN** a manifest's `source.path` is `source/../../etc/passwd`
- **THEN** validation fails on `source.path`

#### Scenario: A Windows path is rejected
- **WHEN** a manifest's `source.path` is `source\doc.md`
- **THEN** validation fails on `source.path`

### Requirement: Exports record the version they came from
Each entry of `exports` SHALL record the format, the path under `exports/`, the media type, the `fromVersion` id it was made from and when, so that an export made from a version other than the head can be shown as out of date.

#### Scenario: A new version makes an export out of date
- **WHEN** a DOCX export was made from version 2 and a version 3 is added
- **THEN** the export's `fromVersion` still names version 2 and differs from `head`

### Requirement: The origin names the agent run
`provenance.origin` SHALL describe an agent run as one optional object, `agentRun`, with the agent's `agentId` and `agentName`, the run's `runId`, the optional `taskId`, the `trigger` (one of `schedule`, `manual`, `folder`, `feed`, `api`) and the run's `startedAt` and `endedAt`; the schema and the Rust types SHALL accept the same objects and refuse a field neither defines.

#### Scenario: A run's origin is valid on both sides
- **WHEN** a manifest's origin holds an `agentRun` with every required field
- **THEN** both the JSON Schema and the Rust types accept it and a round trip keeps it unchanged

#### Scenario: An unknown trigger is refused
- **WHEN** `agentRun.trigger` is `cron`
- **THEN** both sides refuse the manifest

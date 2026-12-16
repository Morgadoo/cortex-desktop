# Design

## Context

See proposal.md for why. What exists today, and what the envelope will replace in later
changes (no migration: the app has no users):

| Today | Where | Shape |
|---|---|---|
| Canvases (`document`, `app`, `sheet`) | `src-tauri/src/chat/toolkit/canvas.rs`, `sheets.rs`; files `chat/canvases/<id>.json` | One JSON per canvas, tied to one `conversation_id`, every version's full text inside, at most 50, author `assistant` or `user` |
| Version history of agents, workflows, tools, memories, knowledge pages, agent notebooks, instructions, scheduled tasks | `src-tauri/crates/cortex-store/src/versions.rs`; `chat/versions/<kind>/<id>/<time>.json` | Full copies, newest 30 kept, a separate `production` marker |
| Artifact registry | `src-tauri/crates/cortex-traces/src/registry.rs`; table `artifacts` in `chat/traces.db` | Skills and script tools only: `kind`, `id`, `status`, `version`, a 16-hex-character `hash`, free-text `provenance`, usage counters |
| Encryption at rest | `src-tauri/crates/cortex-store/src/at_rest.rs` | Opt-in switch (Settings → Profile); XChaCha20-Poly1305 per file, key in the OS keychain; `chat/sandbox`, `chat/agent-runs` and `skills` stay plain |
| TypeScript types | `scripts/generate-types.sh` (ts-rs, feature `typescript`) | Rust types marked for export become `webview/pages/app/core/generated/ipc.ts` |

Constraints: the canon (VISAO-CANONICA §7, §8), decisions B2, B3, B5, C3 and C23, reports 09 §6
and 10 §4.3 to §4.4, the layer rules in `docs/architecture.md`, three desktop platforms, no
network calls, no migrations.

## Goals / Non-Goals

**Goals:**

- One JSON Schema (draft 2020-12) for every artifact, committed and tested, that a person, a
  shared folder and a future Hub server can all read.
- Decide every field name, type and default now, so R2 writers do not churn.
- A small Rust crate that turns the schema into types, validation and content addressing, and
  that the storage engine, the registry and a future server can depend on.

**Non-Goals:**

- Reading or writing artifact folders from the running app (storage engine change).
- The Hub's own field schemas (trust, validations, relations live in the Hub's event journal,
  report 10 §4.4); only the `hub:` extension keys used by the example are shown.
- A JSON-LD `@context` file and the RO-Crate writer (export change); the mapping is fixed here.

## Decisions

### D1. The manifest file is `artifact.json`

DECISOES B3 accepts the envelope "(`artefacto.json`), with English keys". This design names the
file `artifact.json` and keeps the decision's substance (one manifest, English keys). Reasons:
the file name is part of the machine contract, like `datapackage.json`, `ro-crate-metadata.json`
or `SKILL.md`; the interface is translated into five languages, so a Portuguese name would be
foreign to four of them and to every tool and organization outside Portugal; and a mix of an
English schema with a Portuguese file name invites both spellings in code. The same applies to
the fixed sub-folders (`source/`, `assets/`, `exports/`, `blobs/`). What a person sees stays in
their language: the artifact folder is named after its title (D6), and the UI says "Artefactos".
**This deviates from the literal wording of B3 and needs the owner's confirmation**; switching
back is a rename of one constant before R2.

Alternative: `artefacto.json` as written in B3 (rejected for the reasons above).

### D2. The id is a UUID version 7

`id` is a lower-case UUIDv7 (RFC 9562), generated on the device that creates the artifact.

- Time-ordered: ids sort by creation, which keeps index inserts local and makes folder listings
  chronological.
- Standard and already in the code base: the workspace uses the `uuid` crate (v4); v7 is a
  feature flag, and the text format is the same 36 characters.
- PostgreSQL, the decided database of the Hub server (C18), stores it in its native `uuid` type
  and generates v7 itself; no conversion when artifacts are published to the server (R11).
- No coordination: generated offline on any device, collision risk negligible (74 random bits
  per millisecond).

Alternatives: ULID (same properties, but not an RFC, a separate crate, Crockford base32 that
PostgreSQL has no type for); UUIDv4 (no ordering); content hash as id (changes with content,
so not an identity).

The first 8 hex characters of a v7 id are the top of the timestamp and are shared by every
artifact created within about 65 seconds, so the folder suffix uses the **last** 8 hex
characters (random bits), not the first 8 as report 09 §6.3 suggests.

### D3. The closed type vocabulary (30 types)

A new type needs schema v2; a variant is a `subtype` (open, kebab-case). The schema lists the
types in three groups (a `oneOf` of three enums), so tools can tell them apart.

**User types (15)**, from report 09 §5.3 (B2):

| `type` | UI (pt-PT) | Meaning |
|---|---|---|
| `document` | Documento | Text with structure: Markdown (CommonMark, tables, notes, KaTeX) plus assets |
| `sheet` | Folha de cálculo | Tables: CSV per sheet, `datapackage.json` for column types, formulas later |
| `slides` | Apresentação | Slides as Marp Markdown, theme in CSS, speaker notes |
| `app` | Aplicação | A sandboxed HTML/CSS/JS app; the only type with `capabilities` |
| `image` | Imagem | PNG, JPEG, WebP or SVG; generated ones keep their prompt |
| `diagram` | Diagrama | Mermaid text (flowchart, sequence, Gantt, timeline, mindmap as subtypes) |
| `code` | Código e ficheiros | A source file or small set of files outside a Repositório |
| `whiteboard` | Quadro branco | An `.excalidraw` scene; JSON Canvas for exchange |
| `data` | Dados e gráficos | CSV, JSON or Parquet with a Data Package; charts as Vega-Lite; `dataset`, `flashcards`, `map` subtypes |
| `model3d` | 3D e CAD | OpenSCAD source when parametric, GLB when a mesh |
| `page` | Página web e relatório | One self-contained HTML page |
| `audio` | Áudio | A Markdown script (the source) and its rendered audio, or a recording |
| `video` | Vídeo e animação | Animation source (HTML or Python) or a generated MP4 with its prompt |
| `notebook` | Notebook | A Jupyter `.ipynb` or marimo `.py` notebook (code cells and results) |
| `form` | Formulário | A JSON Schema with a UI schema; answers are stored as `data` |

**Internal types (11)**, from report 09 §6.6 to §6.7:

| `type` | Meaning |
|---|---|
| `skill` | An Agent Skill: a folder with `SKILL.md`, scripts and resources |
| `tool` | A tool the assistant wrote (script tool), approved before it runs |
| `agent` | An Agente's definition: instructions, Ligações, schedule, machine |
| `workflow` | A workflow; scheduled tasks are `workflow` with `subtype: scheduled-task` |
| `memory` | A memory in the Biblioteca; an agent's notebook is `memory` with `subtype: agent-notebook` |
| `knowledge-page` | A knowledge page in the Biblioteca (not `page`, which is a user HTML page) |
| `instruction` | Standing instructions (global, per Projeto, `AGENTS.md`-style) |
| `project-notebook` | The Caderno do projeto: the living summary of a Projeto, consolidated in the background |
| `decision` | One entry of the Registo de decisões: proposed → accepted → superseded, with its origin |
| `template` | An organization or personal template for a type ("Os meus modelos") |
| `policy` | An organization policy (metadata required, what may go to cloud models, retention) |

**Hub types (4)**, from report 10 §4.3 (B2, canon §8):

| `type` | UI (pt-PT) | Meaning |
|---|---|---|
| `source` | Fonte | The record of an outside source (page, law, API, dataset); its versions are snapshots of the extracted text; the original bytes are blobs |
| `recipe` | Receita de dados | A declarative, reusable way to obtain data through a Ligação or a plain HTTP request; never holds secrets |
| `topic` | Tópico | A confirmed subject with synonyms and a broader topic (SKOS-like) |
| `entity` | Entidade | A confirmed named thing (organization, law, place, product) with external identifiers |

Choices made here:

- `project-notebook`, not `notebook-project` (reports 09 and 10): English compound order, and it
  avoids reading as a kind of `notebook` (Jupyter). Nothing uses either name yet.
- `knowledge-page` is an **internal** type, as in report 09 §6.7 and report 10 §4.3 ("ao lado
  dos internos"); the Hub uses it but it is not one of the four Hub types of B2 and canon §8.
- Two kinds of data that `cortex-store::versions` keeps today have no type in report 09 §6.7:
  scheduled tasks and agents' notebooks. They become subtypes (`workflow/scheduled-task`,
  `memory/agent-notebook`) rather than new types, keeping the list at the decided size.
- Datasets are `data` with `subtype: dataset` (report 10 §4.3), not a fifth Hub type.
- Validations, relations, proposals and trust levels are **not** artifacts: they are events in
  the Hub journal (report 10 §4.4). Conversations stay out (report 09 §6.7).

### D4. The fields

All keys are camelCase English. Absent optional fields are omitted, never `null` (one way to
say "unknown"). Times are RFC 3339 in UTC with `Z`. Principals are strings with a prefix:
`user:`, `agent:`, `model:`, `group:` (report 09 §6.4); locally the person is `user:local`.

| Field | Type | Req. | Rationale |
|---|---|---|---|
| `$schema` | const `urn:cortex:schema:artifact-envelope:1` | no | Lets editors find the schema. A URN, so no tool fetches anything (local-first, no network) |
| `schemaVersion` | const `1` | yes | Readers refuse versions they do not know instead of misreading them |
| `id` | UUIDv7 string | yes | D2 |
| `type` | enum (D3) | yes | Closed vocabulary (B2) |
| `subtype` | kebab-case slug ≤ 64 | no | Open variants without new types |
| `title` | string 1–300 | yes | Shown everywhere; schema.org `name` |
| `description` | string ≤ 4000 | no | Search and export |
| `language` | BCP 47 tag | no | Drives spell-check, TTS voice and translation; `inLanguage` |
| `tags` | unique strings ≤ 64 | no | Free labels; a prefix gives a namespace (`topic:`) |
| `source` | `{path, format, mediaType, encoding?}` | yes | The canonical open file: `path` under `source/`, `format` a short name (`markdown`, `marp`, `csv`, `html`, `mermaid`, `excalidraw`, `vega-lite`, `openscad`, `ipynb`, `skill-md`, `yaml`), `mediaType` IANA, `encoding` only `utf-8` |
| `assets` | `[{path, mediaType}]` | no | Other files of the current content (under `source/` or `assets/`); their hashes are in the version tree, not repeated here |
| `head` | UUIDv7 | yes | The current version; a semantic check requires it in `versions` |
| `versions` | `[{id, created, contentHash, parents, author, message?, channel?}]`, ≥ 1 | yes | D5. `parents` holds 0, 1 or 2 version ids (2 = a merge of a conflict); `author` is an actor; `channel` names a marker such as `production` for agents and workflows (replaces the separate production file) |
| `versioning` | `store` \| `git` | no (default `store`) | In a plain folder inside a git repository, git keeps history and old blobs are not stored (report 09 §6.3) |
| `provenance` | object | yes | D4.1 |
| `owner` | `user:` or `group:` principal | yes | Who decides; becomes the SSO identity when joining an organization (one rewrite of `user:local`) |
| `projectId` | app id | when `visibility` is `project` | The Projeto it belongs to now (it may have been born elsewhere) |
| `visibility` | `private` \| `project` \| `organization` | yes, written `private` unless chosen | Canon §7, report 10 §5.1: a team is `organization` plus a `group:` permission |
| `permissions` | `[{who, can}]`, `who` a `user:`/`agent:`/`group:` principal, `can` one of `view`, `comment`, `edit`, `manage` | no | Recorded everywhere, enforced only by a server (report 09 §6.4, report 10 §5.1) |
| `classification` | `public` \| `internal` \| `confidential` \| `restricted` | yes, written `internal` unless chosen | Decides which models may read it (Privado (no computador) only, if an organization says so) and whether it may be published |
| `retention` | `{policy?, until?}` | no | Absent: keep until deleted. No version cap (C3); retention is a policy, not a cap |
| `license` | SPDX expression | no | `CC-BY-4.0`, `GPL-3.0-or-later`, `LicenseRef-…` |
| `createdAt`, `modifiedAt` | UTC timestamps | yes | `modifiedAt` changes with a version or metadata |
| `render` | `{renderer, theme?, options?}` | no | Viewer hints; never needed to read the content |
| `exports` | `[{format, path, mediaType, fromVersion, contentHash?, tool?, created}]` | no | Derived files under `exports/`; `fromVersion ≠ head` means out of date |
| `capabilities` | `{requested, granted, grantedForVersion?}` | only for `app` | Report 09 §11: grants hold for one version; capability names `storage`, `model`, `connection:<id>` |
| `extensions` | object, keys `<namespace>:<name>` | no | Fields Cortex does not interpret (`hub:`, `org:`); preserved on every rewrite |

Changes from the example in report 09 §6.1, all decided here: version entries use `id`,
`created`, `contentHash`, `parents`, `author`, `message` (instead of `n`, `hash`, `at`, `by`,
`note`), because two devices can both create "version 3" but never the same UUID; `head` is a
version id; derivations name `artifactId`, `versionId` and `contentHash`; an actor's kind is the
prefix of its id (no separate `kind` that could disagree); origin keys end in `Id`
(`codeTaskId` is the canon's `code_task_id`); `projectId` is added; `null` is not used.

#### D4.1 Provenance (W3C PROV-aligned)

| Field | PROV | Content |
|---|---|---|
| `createdBy` | `prov:wasAttributedTo` | Actor `{id, model?, onBehalfOf?}`: `id` is `user:`, `agent:` or `model:`; `model` the model that wrote the content; `onBehalfOf` the person (`prov:actedOnBehalfOf`) |
| `origin` | `prov:wasGeneratedBy` an activity | `chatId`, `projectId`, `codeTaskId`, `agentRunId`, each optional |
| `derivedFrom[]` | `prov:wasDerivedFrom` (Entity = artifact at a version) | `artifactId`, `versionId`, `contentHash`, `relation` (`transformed`, `summarized`, `translated`, `excerpted` = `prov:wasQuotedFrom`, `copied`), `tool` |
| `sources[]` | `prov:used` | `kind` (`file`, `web`, `connection`, `library`), `ref`, `hash` of the stored copy, `retrievedAt`, `sourceId` (a `type: source` artifact, report 10 §4.3) |
| `aiGenerated` | — | `none`, `assisted`, `generated`; required, so every artifact says whether a model wrote it. Exported as IPTC `digitalSourceType` (`generated` → `trainedAlgorithmicMedia`, `assisted` → `compositeWithTrainedAlgorithmicMedia`) |

Each version's `author` is the PROV agent of that revision; `parents` are `prov:wasRevisionOf`.

### D5. Content addressing, versions and deduplication

- **Hash:** SHA-256 of the bytes, full length, written `sha256:<64 lower-case hex>`. The
  registry's 16-character hash is not reused.
- **Tree:** a version may span several files (a document and its images, an app's files). The
  version's `contentHash` is the hash of its **tree**: the JSON object
  `{"files":[{"hash":…,"path":…,"size":…}, …]}` with files sorted by path (UTF-8 byte order),
  keys sorted and no whitespace (RFC 8785 canonical form, which for these value types equals
  `serde_json` with sorted keys). Paths are NFC-normalized before hashing (macOS file systems
  may return NFD). The tree is itself stored as a blob, so a version can be rebuilt from its
  hash alone.
- **Blobs:** every file and every tree is a blob at `blobs/sha256/<first two hex>/<64 hex>`
  (the OCI-style layout of report 09 §6.2), stored whole and compressed, never as diffs; diffs
  are computed when shown.
- **Deduplication:** saving content whose tree hash equals the head's adds no version; a blob
  whose key exists is not written again, across all artifacts of the same store root.
- **No cap (C3):** `versions` is append-only, with no limit. Restoring adds a version.
  Space is bounded by retention policies and by deduplication, not by dropping history.
- **Conflicts:** two versions with the same parent are two heads; both are kept and shown until
  a merge version names both as `parents` (report 09 §6.4). `head` is the version the user last
  chose.
- **Semantic checks** the schema cannot express, done in Rust: `head` is in `versions`; version
  ids are unique; every parent is an earlier entry; `exports[].fromVersion` and
  `capabilities.grantedForVersion` name a version; no two paths in `source`/`assets` differ
  only in case (Windows and macOS file systems are case-insensitive); `modifiedAt ≥ createdAt`.

### D6. On-disk layout

A **store root** holds artifact folders, blobs and a derived index. The same shape is used by
the local store (`<config>/chat/artifact-store/`), by a plain folder the user chose for a
Projeto, and later by the Hub team folder (report 10 §4.4, which adds `hub.json` and `events/`).

```text
<store root>/
  artifacts/
    2026/
      conformidade-com-o-regulamento-da-ia-7b4cc1d0/   plain: slug of the title + last 8 hex of the id
        artifact.json                                   the envelope
        source/
          document.md                                   current content, in the open format
        assets/
          calendario-obrigacoes.svg                     other files of the current content
        exports/
          conformidade-regulamento-ia.docx              derived; may be deleted and remade
  blobs/
    sha256/
      5c/5c00a7f1…                                      every file and tree of every version
  index/
    artifacts.sqlite                                    search index; derived, rebuilt from manifests
```

- The folder name is fixed at creation (renaming the title does not move it, so git and sync
  do not break). The slug is ASCII, at most 40 characters, without Windows reserved names
  (`con`, `nul`, `com1`…), so the deepest path stays well under Windows' 260-character limit.
  The year folder keeps directories small.
- The current version is always present in `source/` and `assets/` as plain files of the type's
  format (in plain stores), so a person without Cortex can read and use it.
- There is no per-version folder: the manifest's `versions` is the one record of versions, and
  each version's files are reachable from its tree blob ("one idea, one place").
- `index/` is local only and never synced.

### D7. Encryption at rest

- In the local store (under `chat/`), when encryption at rest is on, **every file** of the
  store root is sealed with `cortex-store::at_rest` like the rest of `chat/`, including
  `artifact.json`, `source/`, `assets/`, `exports/` and blobs.
- Sealed stores must not leak through names: artifact folders are named `<year>/<id>` (no title
  slug), and blob files are named by a keyed hash of the content hash (HMAC-SHA-256 under a key
  derived from the at-rest key) instead of the content hash, so the folder does not confirm
  whether it holds a known file. `contentHash` values inside manifests stay plain SHA-256 of
  the plaintext (manifests are sealed), so hashes are the same in every mode and deduplication
  and verification work after decryption.
- A Projeto may use **a plain folder the user chooses** (B5: "em claro por escolha, projeto a
  projeto"); that store root is never sealed and may be a git repository (`versioning: git`).
  Moving a Projeto between sealed and plain stores rewrites files; it is an explicit user
  action. The choice itself is UI and storage work (out of scope).
- Skills keep their existing exception: `skills/` stays plain because their scripts run from
  disk; a skill's manifest sits beside its `SKILL.md`.
- Today encryption at rest is opt-in. B5 says artifacts are "cifrados por defeito"; this
  design reads that as "inside the app's data folder, sealed whenever encryption at rest is on,
  unless the user picks a plain folder". Whether R2 turns encryption at rest on by default is
  left to the storage change (Open Questions).

### D8. Validation and schema evolution

- The schema is committed at `docs/schemas/artifact-envelope-v1.schema.json` with
  `$id` `urn:cortex:schema:artifact-envelope:1` (a URN: nothing to host, nothing fetched).
- It is closed: `additionalProperties: false` on every object except `extensions` values and
  `render.options`. Organization- or Hub-specific data goes in `extensions` under a namespace
  (`^[a-z][a-z0-9-]{0,31}:[A-Za-z][A-Za-z0-9._-]{0,63}$`) and is preserved on every rewrite.
- At run time the app validates with its Rust types (serde with `deny_unknown_fields`, newtypes
  that check ids, hashes, principals and paths) plus the semantic checks of D5. Tests prove the
  Rust validation and the JSON Schema agree on the examples and on a set of invalid fixtures;
  a JSON Schema validator is a dev-dependency only, so no new run-time dependency.
- A change to the schema is a new file (`…-v2.schema.json`) and `schemaVersion: 2`; v1 readers
  refuse v2 manifests. Adding a type is such a change.
- Paths are a security boundary: manifests may come from a model, a shared folder or a server,
  so every path is relative, `/`-separated, without `.`/`..` segments or characters Windows
  forbids, and under the folder its role requires. Readers refuse anything else.

### D9. Crate: `src-tauri/crates/cortex-artifacts`

A new crate in the window-free core (`src-tauri/crates/`), below the app crate:

- Holds the envelope types, the type vocabulary, validation (D8), the content-addressing
  primitives (hash, tree, blob key, "add a version unless unchanged", heads), and the layout's
  path rules (folder name from title and id). No disk I/O beyond reading the schema in tests;
  no Tauri, no model SDK.
- Depends only on `serde`, `serde_json`, `sha2`, `uuid` (with `v7`), `chrono`, `thiserror`,
  `unicode-normalization` (NFC), and optional `ts-rs` behind a `typescript` feature.
- Why not a module in `cortex-store` (report 09 §6.7 suggests one): `cortex-store` depends on
  `cortex-kernel` and `rig-core` and owns conversations and settings; the envelope is needed by
  `cortex-traces` (the registry will key on artifact ids and types), by the storage engine, and
  later by the Hub server (R11) and CLI tools, none of which should pull the conversation store
  or a model SDK. A leaf crate keeps it reusable and fast to test. The storage engine
  (`ArtifactStore`, sealing) can then live in `cortex-store` or the app's `storage/` layer
  (layer 0) and depend on `cortex-artifacts`; the canvas tool that will write artifacts stays
  in `toolkit/` (layer 1). Neither is part of this change.
- `scripts/check-layers.py` checks folders of `src/chat/`; the new crate adds no module there,
  so no layer rule changes. Dependency direction: app crate → `cortex-artifacts`; it depends on
  no other Cortex crate.

### D10. TypeScript types

Envelope types derive `ts_rs::TS` under the `typescript` feature; `scripts/generate-types.sh`
gains `-p cortex-artifacts`, and the app's `typescript` feature forwards to
`cortex-artifacts/typescript`. The window gets `Envelope`, `ArtifactType` and friends in
`webview/pages/app/core/generated/ipc.ts`, checked in CI by `--check`.

### D11. Mapping to open standards for export

The envelope keeps short JSON names; exports map them (report 09 §6.2). "Exportar tudo" and
"Exportar projeto" will write an RO-Crate 1.2 (`ro-crate-metadata.json`) built from manifests:
each artifact folder is a Data Entity, each file a `File`, each creation a `CreateAction`
(RO-Crate Process Run Crate).

| Envelope | schema.org | Dublin Core Terms | PROV-O | RO-Crate |
|---|---|---|---|---|
| `id` | `identifier` (`urn:uuid:<id>`) | `dcterms:identifier` | Entity IRI | `identifier` of the Data Entity |
| `type`, `subtype` | `@type` per type (below), `additionalType` `urn:cortex:type:<type>` | `dcterms:type` | — | `@type` |
| `title` | `name` | `dcterms:title` | — | `name` |
| `description` | `description` | `dcterms:description` | — | `description` |
| `language` | `inLanguage` | `dcterms:language` | — | `inLanguage` |
| `tags` | `keywords` | `dcterms:subject` | — | `keywords` |
| `license` | `license` (`https://spdx.org/licenses/<id>`) | `dcterms:license` | — | `license` |
| `createdAt`, `modifiedAt` | `dateCreated`, `dateModified` | `dcterms:created`, `dcterms:modified` | `prov:generatedAtTime` | same as schema.org |
| `owner` | `copyrightHolder` / `maintainer` | `dcterms:rightsHolder` | — | `maintainer` |
| `provenance.createdBy` | `creator` (Person or SoftwareApplication) | `dcterms:creator` | `prov:wasAttributedTo`, `prov:actedOnBehalfOf` | `CreateAction.agent`, `instrument` (model) |
| `provenance.origin` | — | — | `prov:wasGeneratedBy` | `CreateAction` with the chat/project as `object` context |
| `provenance.derivedFrom` | `isBasedOn` (`translationOfWork` when `translated`) | `dcterms:source` | `prov:wasDerivedFrom`, `prov:wasQuotedFrom` | `isBasedOn` |
| `provenance.sources` | `citation` | `dcterms:references` | `prov:used` | `citation`; `sourceId` as the cited entity's `@id` |
| `source.mediaType`, `assets` | `encodingFormat`, `hasPart` | `dcterms:format`, `dcterms:hasPart` | — | `File` entities with `encodingFormat`, `contentSize` |
| `versions[]` | `version` (head), earlier as `CreativeWork` | `dcterms:hasVersion`, `dcterms:isVersionOf` | `prov:wasRevisionOf` (parents) | `version`; older versions optional |
| `contentHash`, blob hashes | — | — | — | file checksum term (exact RO-Crate term to confirm at implementation) |
| `exports[]` | `workExample` / `encoding` | `dcterms:hasFormat` | `prov:wasDerivedFrom` the version | `File` entities |
| `aiGenerated` | — | — | — | IPTC `digitalSourceType` on media files |
| `visibility`, `permissions`, `classification`, `retention` | not exported by default | — | — | a `confidential` or `restricted` artifact is left out of an export unless the user includes it explicitly |
| `extensions` | under their own prefix in the crate's `@context` | — | — | kept |

schema.org `@type` per type: `document` DigitalDocument; `sheet` SpreadsheetDigitalDocument;
`slides` PresentationDigitalDocument; `app` WebApplication; `image`, `diagram` ImageObject;
`code`, `notebook`, `skill`, `tool` SoftwareSourceCode; `whiteboard`, `form`, `memory`,
`knowledge-page`, `instruction`, `project-notebook`, `decision`, `template`, `policy`
CreativeWork; `data` Dataset; `model3d` 3DModel; `page` WebPage; `audio` AudioObject; `video`
VideoObject; `agent`, `workflow` SoftwareApplication; `source` CreativeWork (with `url`);
`recipe` HowTo; `topic` DefinedTerm (SKOS `Concept`); `entity` Thing (or Organization,
Legislation, Place, Product by `subtype`). Hub `source` and `data/dataset` can also be exported
as DCAT (report 10 §3.3), later.

### D12. One envelope for skills, agents, workflows, project notebooks and decisions

| What | `type` / `subtype` | `source` | Notes |
|---|---|---|---|
| Skill | `skill` | `source/SKILL.md` (`skill-md`); scripts and resources as assets under `source/` | Lives under the plain `skills/` root; approval and usage stay in the `cortex-traces` registry, keyed by the artifact id |
| Script tool | `tool` / `script` | `source/tool.py` or `.js` | Approved before it runs, as today; the registry keeps status |
| Agente | `agent` | `source/agent.json` (definition) and `source/instructions.md` | The version that runs carries `channel: production`; edits stay drafts until marked |
| Workflow, scheduled task | `workflow`, `workflow/scheduled-task` | `source/workflow.json` | Same `channel` rule |
| Memory, agent notebook | `memory`, `memory/agent-notebook` | `source/memory.md`, `source/notebook.md` | Notebook versions are by `agent:<id>` |
| Knowledge page, instruction | `knowledge-page`, `instruction` | Markdown | In the Biblioteca |
| Caderno do projeto | `project-notebook` | `source/notebook.md` | One per Projeto; `projectId` set, `visibility: project`; versions written in the background by `model:<id>` on behalf of the user |
| Registo de decisões entry | `decision` | `source/decision.md` with front matter `status` (`proposed`, `accepted`, `superseded`) and `supersededBy` | Each status change is a version; `provenance.origin.chatId` is where it was decided |
| Template, policy | `template`, `policy` | The template's files; policy as YAML | An organization pack is a set of these (report 09 §6.6) |
| Fonte, Receita, Tópico, Entidade | `source`, `recipe`, `topic`, `entity` | Extracted text of the snapshot; recipe YAML (English keys); a Markdown description | Hub fields under `hub:` extensions until a schema version adds them (report 10 §4.3); only confirmed topics and entities get a manifest |

### D13. Examples

Both files are in `docs/schemas/examples/` and validate against the schema (checked with
`ajv-cli` 5 in draft 2020-12 strict mode while writing this change, and later by the crate's
tests). Ids are real UUIDv7 values and hashes are real SHA-256 values of sample content; the
document's `sourceId` points to the source example. The license of the EU text is illustrative
(report 10 §8.1 lists it as to be confirmed).

**Documento** (`docs/schemas/examples/document.artifact.json`):

```json
{
  "$schema": "urn:cortex:schema:artifact-envelope:1",
  "schemaVersion": 1,
  "id": "01a27e4d-64b8-73cc-a3fa-52b87b4cc1d0",
  "type": "document",
  "subtype": "report",
  "title": "Conformidade com o Regulamento da IA: obrigações para 2027",
  "description": "O que a loja tem de fazer até agosto de 2027, com o calendário das obrigações.",
  "language": "pt-PT",
  "tags": ["conformidade", "2027", "topic:legislacao-de-ia"],
  "source": { "path": "source/document.md", "format": "markdown", "mediaType": "text/markdown", "encoding": "utf-8" },
  "assets": [{ "path": "assets/calendario-obrigacoes.svg", "mediaType": "image/svg+xml" }],
  "head": "01a27e5e-50c0-7e69-8d31-e2fc06102172",
  "versions": [
    {
      "id": "01a27e4d-64b8-716f-b39d-6976ea7a8eba",
      "created": "2026-12-16T10:02:11Z",
      "contentHash": "sha256:61081d9941fbc2246b2615bc9ddaa0104038d092369b1a81c5285f302ae4bbbd",
      "parents": [],
      "author": { "id": "agent:conformidade", "model": "model:sonnet-5.5", "onBehalfOf": "user:local" },
      "message": "Primeira versão"
    },
    {
      "id": "01a27e5e-50c0-7e69-8d31-e2fc06102172",
      "created": "2026-12-16T10:20:40Z",
      "contentHash": "sha256:5c00a7f138dc88db355f881435e6f3548470fdd46b33b453626c7f7e0f9afe60",
      "parents": ["01a27e4d-64b8-716f-b39d-6976ea7a8eba"],
      "author": { "id": "user:local" },
      "message": "Corrigi o calendário"
    }
  ],
  "versioning": "store",
  "provenance": {
    "createdBy": { "id": "agent:conformidade", "model": "model:sonnet-5.5", "onBehalfOf": "user:local" },
    "origin": { "chatId": "c-71f0a2", "projectId": "p-loja", "agentRunId": "run-88a1c4" },
    "derivedFrom": [
      {
        "artifactId": "01a27a93-3f00-7b5a-a970-74c454a06320",
        "versionId": "01a27a9e-b498-7e5e-976c-cdbb09c9d992",
        "contentHash": "sha256:e4e5bb834f342b94cc70f47fc937371f02e94803b6d3878ca8768f5ed54426ac",
        "relation": "summarized",
        "tool": "model:sonnet-5.5"
      }
    ],
    "sources": [
      {
        "kind": "web",
        "ref": "http://data.europa.eu/eli/reg/2024/1689/oj",
        "hash": "sha256:ead109e1bac435e91164c90c134535b50198b2cba4485aaeccd76417e2af7672",
        "retrievedAt": "2026-12-10T09:14:03Z",
        "sourceId": "01a25f3b-2b78-71cf-a794-ba4200b839c5"
      },
      { "kind": "file", "ref": "upload:inventario-sistemas-ia.xlsx", "hash": "sha256:1b20aa184aaba74bd5d89dc0ef111a8f0b4b40d28e53bd5607e4eaa80a916e8e" }
    ],
    "aiGenerated": "assisted"
  },
  "owner": "user:local",
  "projectId": "p-loja",
  "visibility": "project",
  "permissions": [{ "who": "group:juridico", "can": "edit" }],
  "classification": "internal",
  "retention": { "policy": "default" },
  "license": "CC-BY-4.0",
  "createdAt": "2026-12-16T10:02:11Z",
  "modifiedAt": "2026-12-16T10:25:00Z",
  "render": { "renderer": "markdown", "theme": "org:relatorio" },
  "exports": [
    {
      "format": "docx",
      "path": "exports/conformidade-regulamento-ia.docx",
      "mediaType": "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
      "fromVersion": "01a27e5e-50c0-7e69-8d31-e2fc06102172",
      "contentHash": "sha256:a202f7d251ddbbc8cd1a44b4a0dad4f91552b11fb8d86e5420ddcbdac9b8bf46",
      "tool": "docx-rs 0.4",
      "created": "2026-12-16T10:25:00Z"
    }
  ],
  "extensions": { "org:costCenter": "CC-104" }
}
```

**Hub source** (`docs/schemas/examples/hub-source.artifact.json`):

```json
{
  "$schema": "urn:cortex:schema:artifact-envelope:1",
  "schemaVersion": 1,
  "id": "01a25f3b-2b78-71cf-a794-ba4200b839c5",
  "type": "source",
  "subtype": "legislation",
  "title": "Regulamento (UE) 2024/1689 (Regulamento da Inteligência Artificial)",
  "description": "Texto oficial do Regulamento da IA no Jornal Oficial da União Europeia.",
  "language": "pt-PT",
  "tags": ["topic:legislacao-de-ia", "ue"],
  "source": { "path": "source/snapshot.md", "format": "markdown", "mediaType": "text/markdown", "encoding": "utf-8" },
  "head": "01a25f3b-2b78-7885-8a88-f6a356b5eb4e",
  "versions": [
    {
      "id": "01a25f3b-2b78-7885-8a88-f6a356b5eb4e",
      "created": "2026-12-10T09:14:03Z",
      "contentHash": "sha256:48c19db40a43083c3e4644f42c42d3c246b5d2518ca94f4cb39b7f55eb14a725",
      "parents": [],
      "author": { "id": "user:local" },
      "message": "Primeira leitura"
    }
  ],
  "provenance": {
    "createdBy": { "id": "user:local" },
    "origin": { "chatId": "c-5b21e0", "projectId": "p-regulacao" },
    "sources": [
      {
        "kind": "web",
        "ref": "http://data.europa.eu/eli/reg/2024/1689/oj",
        "hash": "sha256:ead109e1bac435e91164c90c134535b50198b2cba4485aaeccd76417e2af7672",
        "retrievedAt": "2026-12-10T09:14:03Z"
      }
    ],
    "aiGenerated": "none"
  },
  "owner": "user:local",
  "visibility": "organization",
  "permissions": [{ "who": "group:regulacao", "can": "view" }],
  "classification": "public",
  "license": "CC-BY-4.0",
  "createdAt": "2026-12-10T09:14:03Z",
  "modifiedAt": "2026-12-10T09:14:03Z",
  "render": { "renderer": "markdown" },
  "extensions": {
    "hub:canonicalUrl": "http://data.europa.eu/eli/reg/2024/1689/oj",
    "hub:canonicalKey": "sha256:d533e5cca8f7afc57ed142a5e0af32807423dc10c9f958576f112f4a8b846a78",
    "hub:sourceKind": "legislation",
    "hub:publisher": "Serviço das Publicações da União Europeia",
    "hub:identifiers": { "celex": "32024R1689", "eli": "http://data.europa.eu/eli/reg/2024/1689/oj" },
    "hub:copyPolicy": "full",
    "hub:changeFrequency": "rare",
    "hub:snapshots": [
      {
        "hash": "sha256:ead109e1bac435e91164c90c134535b50198b2cba4485aaeccd76417e2af7672",
        "mediaType": "text/html",
        "retrievedAt": "2026-12-10T09:14:03Z",
        "requestUrl": "http://publications.europa.eu/resource/celex/32024R1689",
        "textHash": "sha256:bb6af3af551aca5325f29066bf163412aeaeacaa3affb8edd7920aa3f05eeffa"
      }
    ]
  }
}
```

The source's trust level is not in the manifest: it is computed from validation events
(report 10 §4.5).

### Approval and sandboxing

This change runs no commands, reads no user files and lets no model act: it adds a schema,
examples and (later) a library of pure functions. The path rules of D8 are the guard that the
storage engine will rely on when it writes manifests that a model or another device supplied.

### Platforms

The format is the same on Linux, macOS and Windows. Platform differences are handled by the
rules above: forward slashes in manifests, characters and reserved names Windows forbids,
case-insensitive collisions (macOS, Windows), NFC paths (macOS), short folder names (Windows
path length). No platform is left out.

## Risks / Trade-offs

- [The field names are hard to change after R2] → They are reviewed once here (report 09 §15
  item 2); `extensions` absorbs organization fields; a v2 schema is the only way to change v1.
- [`artifact.json` departs from the wording of B3] → Flagged for the owner; one constant.
- [Closed type list turns out too small] → Variants are subtypes; the two gaps found (scheduled
  tasks, agent notebooks) fit as subtypes; a real new type is a v2 schema, decided on purpose.
- [Rust validation and JSON Schema drift apart] → Tests run both on the same valid and invalid
  fixtures and compare the type enum in Rust with the schema's.
- [No version cap fills the disk] → Deduplication by hash, whole compressed blobs, retention
  policies; quotas count unique blob bytes (storage change).
- [Blob names leak content in sealed stores] → Keyed blob names and id-only folder names when
  sealed (D7).
- [Manifests from a model or a shared folder point outside the folder] → Path rules in the
  schema and the Rust types; readers refuse such manifests.
- [UUIDv7 reveals creation time] → Accepted: `createdAt` holds the same information.

## Migration Plan

None. Nothing reads or writes `artifact.json` yet, and the app has no users: the follow-up
changes that move canvases, `chat/versions/` and the registry onto the envelope replace the
old files instead of converting them. Rolling this change back is deleting the schema files and
the crate.

## Open Questions

- B7: the UI name for artifacts ("Artefactos", "Criações" or "Trabalhos") is still to be tested
  with three people; it does not affect the envelope.
- Whether R2 turns encryption at rest on by default (D7) is for the storage change; the
  envelope is the same either way.
- The exact RO-Crate term for file checksums (D11) is confirmed when the export is built.

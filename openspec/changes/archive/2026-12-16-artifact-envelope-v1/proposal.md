# Proposal

## Why

Cortex keeps its work products in three unrelated shapes: canvases (`chat/canvases/<id>.json`,
up to 50 versions inside the file), the version history of agents, workflows and Biblioteca
entries (`cortex-store::versions`, 30 per item), and the artifact registry in `cortex-traces`
(skills and script tools only, a 16-character hash and free-text provenance). None of them
knows the Projeto, the Agente or the source an artifact came from, and none can be shared
with a team without rewriting it. The canonical vision (VISAO-CANONICA §7) fixes "different
types, one schema", and accepted decisions B2, B3, B5 and C3 (DECISOES.md) require the
envelope v1 and the closed type list to be settled **before R2**, because the R2 work
(Biblioteca, the first artifact types and the gallery) writes these files and the Hub
(R9 to R12) is built on the same store. Changing the schema after R2 would mean changing
every writer at once.

Roadmap phase: **preparation for R2, cross-cutting** (it also serves R4 project notebooks and
decisions, R6 agent deliverables, and R9 to R12 Hub records). Source: report 09 §6
(especially §6.1 the envelope, §6.2 standards, §6.3 on-disk layout, §6.4 modes, §6.5
transformations, §6.7 internal types) and report 10 §4.3 to §4.4 (Hub types, `extensions`
with the `hub:` prefix, storage); VISAO-CANONICA §7 and §8.

## What Changes

- Define **artifact envelope v1**: one manifest, `artifact.json`, with English keys, for every
  artifact whatever its type, published as a JSON Schema (draft 2020-12) at
  `docs/schemas/artifact-envelope-v1.schema.json`, with two validated examples (a Documento and
  a Hub `source`) in `docs/schemas/examples/`.
- Fix the **closed type vocabulary** for v1: the 15 user types, 11 internal types (skills,
  tools, agents, workflows, Biblioteca entries, project notebooks, decisions, organization
  templates and policies) and the 4 Hub types (`source`, `recipe`, `topic`, `entity`).
  Variants are `subtype`, never new types.
- Fix the identity (UUIDv7), content-addressed versions (full SHA-256, no cap, deduplicated),
  W3C PROV-aligned provenance, ownership, visibility (private by default) and permissions with
  `group:` principals, classification, retention, SPDX license, exports and namespaced
  `extensions` that every reader and writer preserves.
- Fix the **on-disk layout** of an artifact folder and the blob store, and how encryption at
  rest applies to it (sealed by default, plain folders per Projeto by the user's choice).
- Plan a new crate, `cortex-artifacts`, that owns the envelope's Rust types, validation and
  content addressing, with TypeScript types generated for the window.
- The existing canvas files, `chat/versions/` and the `artifacts` table in `traces.db` will be
  **replaced, not migrated**, by the follow-up changes that move each writer onto the envelope
  (the app has no users yet). This change only defines the format they move to.

## Capabilities

### New Capabilities

- `artifacts/envelope`: the manifest every artifact has: its required fields, the closed type
  vocabulary, content-addressed versions, provenance, visibility defaults, preservation of
  `extensions`, and validation against the published schema.

### Modified Capabilities

(none: no capability specs exist yet)

## Impact

- New files: `docs/schemas/artifact-envelope-v1.schema.json`, `docs/schemas/examples/*.json`,
  and (at implementation) `src-tauri/crates/cortex-artifacts/`, its entry in the workspace
  `Cargo.toml`, and generated declarations in `webview/pages/app/core/generated/ipc.ts`.
- Dependencies at implementation: `uuid` gains the `v7` feature (the workspace already uses
  `uuid`); `sha2` is already in the workspace; `unicode-normalization` (already in
  `Cargo.lock` as a transitive dependency) becomes direct, for NFC paths; a JSON Schema
  validator crate as a **dev-dependency only**, for the schema tests.
- No behaviour of the running app changes in this change: nothing reads or writes
  `artifact.json` yet. No network call, no user-facing string, no setting.
- Follow-up changes (not this one) will replace `src-tauri/src/chat/toolkit/canvas.rs` and
  `sheets.rs` storage, `cortex-store::versions`, and the `cortex-traces` registry's `hash`,
  `version` and `provenance` columns with the envelope.

## Out of scope

- The **storage engine**: the `ArtifactStore` trait, writing folders and blobs, the search
  index, sealing, watching, sync, tombstones, quotas and garbage collection of blobs. This
  change specifies the layout they must produce; a separate change builds it.
- Any **UI**: the "Artefactos" gallery, side panel, viewers and editors, the plain-folder
  choice per Projeto, display names of types (and their translations).
- **Converters and exports** (Pandoc, Typst, `docx-rs`, Marp, PptxGenJS, RO-Crate writer):
  this change only defines how an export and a derivation are recorded, and the RO-Crate
  mapping.
- The **Hub server** (R11), the team folder and the event journal (R10), trust levels and
  validations (they are events, not envelope fields), and the Hub's own field schemas beyond
  the `hub:` extension keys shown in the example.
- Replacing the canvases, `chat/versions/` and the registry (follow-up changes; no migration).
- Conversations: they stay out of the envelope (they are the origin of artifacts, not
  artifacts).

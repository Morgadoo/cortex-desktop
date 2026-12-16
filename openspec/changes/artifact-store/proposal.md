# Proposal

## Why

The envelope v1 (`artifact.json`, crate `cortex-artifacts`) fixes the format every artifact
will have, but nothing writes it yet. Canvases, the first work products a person sees, still
live in `chat/canvases/<id>.json`: one JSON per canvas with every version's full text inside,
at most 50 versions (older ones dropped without warning), tied to one `conversation_id`, with
no provenance and no content addressing (report 09 §2.4, failures 2 and 12). Every R2 package
after this one (the Artefactos gallery R2.12, the common panel header R2.13, exports R2.15)
and later the project notebook (R4.3), agent deliverables (R6.8) and the Hub (R9.2) read and
write artifacts through one store. DECISOES B3 (envelope v1), B5 (artifacts encrypted by
default, plain by choice per Projeto) and C3 (no version limit) are accepted.

Roadmap phase: **R2**, package R2.11 `artifact-store` of `docs/plano-de-implementacao.md`.
Source: report 09 §5.4 (data model), §6.3 (on-disk layout), §6.7 (registry and migration
order) and §14 (R2 row); the archived change `artifact-envelope-v1` (design D5 to D7, D9).

## What Changes

- New module `artifacts` in `cortex-store` with an `ArtifactStore`: one folder per artifact
  holding `artifact.json` and the current content under `source/`, every file and version
  tree as a compressed, content-addressed blob under `blobs/sha256/<2 hex>/<64 hex>`,
  versions without limit, "unchanged content adds no version", and every file sealed by
  encryption at rest **by default** (B5), whatever the "Encrypt data on this computer" switch
  says: the at-rest key is kept in the keychain from the first start. The app's store is
  `<config>/chat/artifact-store/`, laid out as a sealed store (folders named by id, never by
  title). A plain store (R4.6) is a hook in the API only.
- Canvases (document, app, sheet) are saved and read through the store. The `canvas` tool
  (create, rewrite, R1.5 targeted edits), the canvas panel (history, comparison, restore),
  app serving, exports and the composer's canvas picker keep working unchanged; the 50-version
  cap goes away.
- `outputs.rs` lists canvases from the store (size and time from the head version, without
  reading content). The `cortex-traces` registry gets one row per stored artifact (its type
  and id), without the content hash, which stays in the sealed manifest.
- Sync between devices covers the new store; trials leave it out, as they left out canvases.
- **No migration.** Existing `chat/canvases/*.json` files are left on disk untouched and are no
  longer read: canvases made before this change no longer appear in the app (project rule: no
  data migrations before the first public release).

## Capabilities

### New Capabilities

- `artifacts/store`: where and how artifacts are kept on this computer: layout, blobs and
  deduplication, unlimited versions, encryption at rest, integrity on read, and canvases as
  the first artifacts in the store.

### Modified Capabilities

(none: `artifacts/canvas-edits` keeps its requirements; an edit still saves one version.)

## Out of scope

- The Artefactos gallery and "Criar" menu (R2.12), the common panel header with Accept/Undo
  (R2.13), images, diagrams and code as artifacts of their own (R2.13), exports to DOCX/PDF
  (R2.15).
- Plain folders chosen per Projeto and `versioning: git` (R4.6); the store supports a plain
  layout in its API, but nothing in the app creates one.
- The search index `index/artifacts.sqlite` (D6 of the envelope design); nothing needs it yet.
- Moving `cortex-store::versions` (agents, workflows, Biblioteca entries) onto the store
  (R8.9), and skills or script tools as artifacts.
- Deleting artifacts and collecting unreferenced blobs (canvases are never deleted today
  either).
- Turning the global encryption switch on by default (not needed, design D3).
- Migrating old canvases (see above).

## Impact

- New: `src-tauri/crates/cortex-store/src/artifacts.rs` (+ `artifacts/blobs.rs`,
  `artifacts/tests.rs`), `src-tauri/crates/cortex-store/tests/artifact_store_sealed.rs`.
- Changed: `cortex-store/src/at_rest.rs` and `chat/storage/at_rest.rs` (the key is kept
  with the switch off; the store is always sealed), `cortex-store/Cargo.toml` (depends on `cortex-artifacts`, `flate2`),
  `src-tauri/src/chat/toolkit/canvas.rs`, `toolkit/outputs.rs`,
  `src-tauri/crates/cortex-traces/src/registry.rs`, `chat/storage/mod.rs` and `chat.rs`
  (re-export), `chat/storage/sync.rs`, `chat/automation/evals/trial.rs`, the perf and turn
  tests that look at canvas files, `docs/architecture.md`, `README.md`.
- No new IPC command, no new user-facing string, no network call, no new process-wide state.
- Platforms: Linux, macOS and Windows alike (paths are short, relative and `/`-joined by the
  standard library; atomic rename replaces on all three).

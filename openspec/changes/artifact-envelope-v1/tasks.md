# Tasks

## 1. Schema and examples

- [x] 1.1 Commit the JSON Schema at `docs/schemas/artifact-envelope-v1.schema.json` (draft 2020-12, `$id` `urn:cortex:schema:artifact-envelope:1`) and verify it compiles in a strict draft 2020-12 validator
- [x] 1.2 Commit `docs/schemas/examples/document.artifact.json` and `docs/schemas/examples/hub-source.artifact.json` and verify both validate against the schema (done with `ajv-cli` 5, `--spec=draft2020`, while writing this change)
- [x] 1.3 Add invalid fixtures under `src-tauri/crates/cortex-artifacts/tests/fixtures/invalid/` (unknown type, extension key without namespace, `project` visibility without `projectId`, `capabilities` on a non-app, `..` and `\` in paths, unknown top-level field, UUIDv4 id, short hash, missing visibility, group as author, three parents, non-UTC time, `schemaVersion: 2`) and verify each is rejected by the schema in the test of 3.3

## 2. Crate setup

- [x] 2.1 Create `src-tauri/crates/cortex-artifacts` (edition 2021, `GPL-3.0-only`, `publish = false`, workspace lints), add it to the workspace members and as a dependency of the app crate, and verify `cargo build --workspace` succeeds
- [x] 2.2 Add dependencies: `serde`, `serde_json`, `sha2`, `chrono`, `thiserror` from the workspace; `uuid` with `v7` and `serde`; `unicode-normalization`; optional `ts-rs` behind a `typescript` feature; a JSON Schema validator as a dev-dependency only; verify `cargo tree -p cortex-artifacts -e normal` shows no other Cortex crate, Tauri or model SDK

## 3. Envelope types and validation

- [x] 3.1 Write the envelope types (`Envelope`, `ArtifactType` with the 30 values in three groups, `Source`, `Asset`, `Version`, `Actor`, `Provenance`, `Origin`, `Derivation`, `SourceRef`, `Permission`, `Retention`, `Render`, `Export`, `Capabilities`) with serde camelCase, `deny_unknown_fields`, omitted (not `null`) optional fields, and `extensions` as an ordered map of `serde_json::Value`; verify both examples deserialize and re-serialize to the same JSON value (spec: "The examples round-trip through the Rust types")
- [x] 3.2 Write checked newtypes for UUIDv7 ids, `sha256:` hashes, principals (author, owner, grantee), relative paths (role prefix, no `.`/`..`, no Windows-forbidden characters, NFC), slugs, BCP 47 tags and UTC timestamps; verify unit tests accept the examples' values and reject each invalid form listed in 1.3
- [x] 3.3 Add a test that validates both examples and every invalid fixture with the JSON Schema validator and with the Rust types, and fails if the two disagree on any file; verify it passes with `cargo test -p cortex-artifacts`
- [x] 3.4 Add a test that the `ArtifactType` values in Rust equal the three enums in the schema file, in order; verify it fails when a value is added to only one side
- [x] 3.5 Write the semantic checks of design D5 (head in versions, unique version ids, parents earlier in the list, `fromVersion` and `grantedForVersion` name a version, no case-only path collisions, `modifiedAt ≥ createdAt`) returning errors that name the field; verify one failing test per check and that both examples pass (spec: "Semantic checks catch what the schema cannot")
- [x] 3.6 Write `Envelope::new` defaults: a fresh UUIDv7 id, `schemaVersion` 1, `visibility` private, `classification` internal, `createdAt` = `modifiedAt`; verify a test that an envelope created without a visibility serializes `"visibility": "private"` (spec: "A new artifact is private")
- [x] 3.7 Verify extensions survive a rewrite: read the document example, change `title`, write it, and check `extensions` is unchanged, including an unknown `org:` key; verify a key without a namespace is rejected (spec: "Extensions are preserved")

## 4. Content addressing and versions

- [ ] 4.1 Write the content primitives: `sha256:` hash of bytes, the version tree (files sorted by UTF-8 path, canonical JSON, NFC paths) and its hash, and the blob key `blobs/sha256/<xx>/<64 hex>`; verify a test that the tree hash of a fixture of known files equals a value computed independently (`sha256sum` of the canonical tree JSON, written into the test), that file order and NFD/NFC spelling of a path do not change it, and that identical files in two trees give the same blob key
- [ ] 4.2 Write "add a version": returns unchanged when the new tree hash equals the head's, otherwise appends a version with a new UUIDv7, parents, author and message and moves `head`; plus "restore" (new version with an old tree) and "heads" (versions with no child); verify tests for: saving unchanged content adds no version, restore adds a third version equal to the first, two children of one parent give two heads until a merge version names both
- [ ] 4.3 Write "blobs to write": given a tree and the set of keys already present, return only the missing keys; verify a test where a second artifact with the same image asks to write no blob for it
- [ ] 4.4 Write the derivation and export helpers (record `derivedFrom` with artifact id, version id and content hash; `is_out_of_date` when `fromVersion ≠ head`); verify tests for the "transformation records its origin version" and "new version makes an export out of date" scenarios
- [ ] 4.5 Write the folder-name rule (ASCII slug of the title, at most 40 characters, Windows reserved names avoided, plus the last 8 hex characters of the id; `<year>/<id>` for sealed stores); verify tests with Portuguese titles (accents, `ç`), an empty title, a title `con`, and two ids created in the same second getting different suffixes

## 5. TypeScript types and documentation

- [ ] 5.1 Derive `ts_rs::TS` on the envelope types under the `typescript` feature, forward the app crate's `typescript` feature to `cortex-artifacts/typescript`, add `-p cortex-artifacts` to `scripts/generate-types.sh`, regenerate `webview/pages/app/core/generated/ipc.ts`, and verify `bash scripts/generate-types.sh --check` passes
- [ ] 5.2 Document the crate in `docs/architecture.md` (crate list, "Generated and committed files" for the schema and examples, "Where data lives" noting the store root of design D6 as planned) and add a crate-level doc comment pointing to the schema; verify the links resolve and `python3 scripts/check-statics.py` passes
- [ ] 5.3 Confirm no user-facing string is added (the envelope has none; type names in the UI come with the gallery change, in all five languages); verify `npm run check:i18n` passes unchanged

## 6. Checks

- [ ] 6.1 Run the checks in CONTRIBUTING.md under "Before you push" and verify all pass: `npm run typecheck && npm run lint && npm run build:webview && npm run check:i18n && npm test`; in `src-tauri`: `cargo fmt --all --check`, `cargo clippy --workspace --features cortex/test-utils --all-targets -- -D warnings`, `cargo test --workspace --features cortex/test-utils`; then `python3 scripts/check-layers.py`, `python3 scripts/check-statics.py`, `python3 scripts/measure-plan.py --check`, `python3 scripts/generate-commands.py --check`; and `scripts/openspec.sh validate artifact-envelope-v1 --strict`

## Workflow follow-up

- Follow-up changes, each planned on its own: the storage engine (`ArtifactStore`, sealing per design D7, index, tombstones); moving canvases and sheets onto the envelope (replacing `chat/canvases/`); moving `chat/versions/` kinds; re-keying the `cortex-traces` registry on artifact ids; RO-Crate export with the D11 mapping.
- Archive this change only after its pull request has merged.

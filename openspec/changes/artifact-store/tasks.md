# Tasks: artifact-store

## 1. The store (`cortex-store::artifacts`)

- [x] 1.1 Add `cortex-artifacts` and `flate2` to `cortex-store`; add `artifacts.rs` and `artifacts/blobs.rs` with `ArtifactStore` (`open`, `local`, `create`, `save`, `load`, `list`, `tree`, `files`) as in design D1 to D3: blobs gzip-compressed, written once through a temporary file, checked on read; `source/` view; manifest written last under `file_lock`; every file through `at_rest`
- [x] 1.2 Tests in `artifacts/tests.rs`: `versions_grow_and_old_ones_stay_readable` (more than 50), `an_unchanged_save_adds_no_version_and_writes_no_blob`, `identical_content_is_one_blob`, `a_title_change_alone_adds_no_version`, `the_store_reopens_with_everything`, `a_damaged_blob_is_an_error`, `sealed_folders_hide_the_title_and_plain_ones_show_it`, `a_multi_file_version_round_trips`, `an_invalid_manifest_is_not_listed`
- [x] 1.3 Integration test `cortex-store/tests/artifact_store_sealed.rs` (own process, so the at-rest key does not race other tests): with encryption on, no file under the store holds the content or the title in the clear, and everything reads back

## 2. Canvases on the store

- [x] 2.1 Re-export the module as `crate::chat::artifacts`; rewrite the storage half of `toolkit/canvas.rs` on `ArtifactStore` (design D4), with the canvas ↔ artifact mapping (kind ↔ type and files, multi-file apps as files, authors, head-only reads) in `toolkit/canvas/stored.rs` and the tests moved to `toolkit/canvas/tests.rs`; origin chat; `MAX_VERSIONS` removed; keep every public function's signature
- [x] 2.2 Adjust the tests that looked at `chat/canvases/` (`turn/engine/perf_tests.rs`, `turn/engine/turn_tests.rs`) to the store; keep the existing canvas tests passing unchanged in what they assert
- [x] 2.3 Add canvas tests: `an_edit_is_one_version_in_the_store` (R1.5 targeted edit), `history_is_not_capped`, `a_multi_file_app_is_stored_as_files`, `old_canvas_files_are_ignored`

## 3. Outputs, registry, sync

- [x] 3.1 `outputs.rs`: canvas entries from manifests and head trees (design D6); keep `outputs_gather_canvases_and_workspace_files` passing
- [x] 3.2 `cortex-traces::registry::track`; call it when a canvas is created; test `a_stored_artifact_has_one_row_without_a_hash`
- [x] 3.3 `storage/sync.rs` carries `chat/artifact-store` (keeping `chat/canvases`); `evals/trial.rs` leaves it out; extend the sync test's allowed-path check
- [x] 3.4 `docs/architecture.md` and `README.md`: where canvases live now

## 3b. Sealed by default (B5)

- [x] 3b.1 `at_rest`: hold the key with the switch off and seal `ALWAYS_SEALED` (`chat/artifact-store`) only; `unlock` handles both; `disable_files` leaves the store sealed; the app keeps the key in the keychain from the first start and on disable; `StoreKind::Plain` writes bypass `at_rest` (R4.6 hook)
- [x] 3b.2 Test `the_store_is_sealed_by_default_and_whatever_the_switch_says` in `tests/artifact_store_sealed.rs` (default settings, stray plain file, switch on and off, no key, plain store)

## 4. Translations

- [x] 4.1 No new user-facing string is added (errors reuse the existing wording); confirm with `node scripts/ui-strings.mjs` and `npm run check:i18n`

## 5. Verification in the app

- [x] 5.1 On the test display with a cheap model: create a document in a new chat, ask to change one word (targeted edit), restart the app, open the canvas history and see two versions; look at `chat/artifact-store/` on disk (layout, sealed or not as the owner's setting says); delete the test chat through the UI

## 6. Checks

- [x] 6.1 Run the checks in CONTRIBUTING.md "Before you push" (`npm run typecheck && npm run lint && npm run build:webview && npm run check:i18n && npm test`; in `src-tauri` `cargo fmt --all --check`, `cargo clippy --workspace --features cortex/test-utils --all-targets -- -D warnings`, `cargo test --workspace --features cortex/test-utils`; `python3 scripts/check-layers.py`, `check-statics.py`, `measure-plan.py --check`, `generate-commands.py --check`) and `bash scripts/openspec.sh validate artifact-store --strict`; all pass

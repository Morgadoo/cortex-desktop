# Tasks: artifact-gallery

## 1. Store: delete

- [x] 1.1 `ArtifactStore::delete` in `cortex-store::artifacts` with the store-wide blob lock, also taken by `create` and `save` (design D1)
- [x] 1.2 Tests in `artifacts/tests.rs`: `deleting_removes_the_folder_and_unshared_blobs`, `deleting_an_unknown_id_is_not_found`, `a_deleted_artifact_is_not_listed`
- [x] 1.3 `cortex-traces::registry::untrack`

## 2. Listing and commands

- [x] 2.1 `toolkit/gallery.rs`: `GalleryItem` (ts-rs), `list`, `delete`, with tests (design D2, D7)
- [x] 2.2 `chat_gallery` and `chat_delete_artifact` in `commands/canvases_commands.rs`; regenerate `handlers.rs`, `core/generated/commands.ts` and `ipc.ts`

## 3. Window

- [x] 3.1 `canvas/gallery-model.ts` and `gallery-model.test.ts` (design D3, D7)
- [x] 3.2 `canvas/artifact-panel.ts`: `exportMenuFor(trigger, id)` reusing the panel's entries and `runExport` (design D4)
- [x] 3.3 `canvas/gallery.ts → GalleryPage`: toolbar, chips, cards with preview, open in the panel beside the grid, export, open its chat, delete with confirmation, empty state, footnote, Create menu; styles in light and dark through existing tokens (design D4)
- [x] 3.4 `core/library.ts`, `pages/library.ts`: the `artifacts` section replaces `resources` and `apps`; `shell/search.ts`; delete `pages/apps.ts` and `ResourcesPage`; update `core/library.test.ts` (design D5, D6)
- [x] 3.5 `e2e/user-journeys/checklist.py`: any step naming the removed tabs reaches Artifacts instead

## 4. Translations

- [x] 4.1 Run `node scripts/ui-strings.mjs`; add the new strings to `src-tauri/i18n/{pt,es,fr,de,ar}.json` (European Portuguese with "tu"); `npm run check:i18n` passes

## 5. Verification in the app

- [x] 5.1 On :99: open Library → Artifacts, filter by a type, search, sort, open one in the panel, export menu shown; create one artifact in a new short chat (cheap model), see it in the gallery with type and source, delete it there with the confirmation, delete the test chat; no owner's artifact changed; screenshots light and dark (one document created and deleted through the gallery; the test chat deleted through the UI; theme restored to System)

## 6. Checks

- [ ] 6.1 Run CONTRIBUTING.md "Before you push" (`npm run typecheck && npm run lint && npm run build:webview && npm run check:i18n && npm test`; in `src-tauri` `cargo fmt --all --check`, `cargo clippy --workspace --features cortex/test-utils --all-targets -- -D warnings`, `cargo test --workspace --features cortex/test-utils`; `check-layers.py`, `check-statics.py`, `measure-plan.py --check`, `generate-commands.py --check`), `LC_ALL=C bash scripts/generate-types.sh --check` and `bash scripts/openspec.sh validate artifact-gallery --strict`

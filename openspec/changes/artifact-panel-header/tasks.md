# Tasks: artifact-panel-header

## 1. Store: kinds, restore, images (Rust)

- [x] 1.1 In `toolkit/canvas/stored.rs` add the kinds `diagram`, `code` and `image` (types, files, source, `language`) and in `toolkit/canvas.rs` the `language` field; verify `a_diagram_is_stored_as_mermaid`, `a_code_file_takes_its_language_extension` and the existing canvas tests
- [x] 1.2 Add `canvas::restore(config_dir, id, number)` (copies the version's files as a new version by the user); verify `undo_adds_a_version_equal_to_the_previous`, `restoring_keeps_the_model_version`, `restoring_an_image_is_byte_identical`
- [x] 1.3 Add `canvas::create_image` and `head_file`; `serve` answers image versions; the prompt shows `(image)`; `outputs.rs` skips image artifacts; verify `an_image_artifact_is_served_by_version`, `images_are_not_listed_twice_in_outputs`
- [x] 1.4 `canvas` schema: `kind` gains `diagram` and `code`, new `language`, description; `on_canvas` passes `language`; `on_generate_image` saves each image as an artifact and returns `artifacts`
- [x] 1.5 Commands: `chat_restore_canvas`; `chat_export_canvas` for diagram, code and image; regenerate the command list and types (`scripts/generate-commands.py`, `LC_ALL=C scripts/generate-types.sh`)

## 2. Panel and header (webview)

- [x] 2.1 `canvas/artifact-model.ts`: kinds, `headerModel`, export registry, `reviewOf`, `changeSummary`; `canvas/changes.ts` with `lineDiff` and `diffView`; tests in `artifact-model.test.ts`: header per type, registry order, review versions, summary sentences
- [x] 2.2 `canvas/artifact-panel.ts`: `openArtifact` with header, View/Source, Export menu, history strip (restore through `chat_restore_canvas`), body per kind
- [x] 2.3 Changes view with Accept and Undo; opened from `renderCanvasCard` and the edit card on a live model change, once per call; test that Undo asks to restore `saved - 1` and Accept saves nothing (injected api)
- [x] 2.4 Cards open the panel: document and sheet ("Open", History), app ("Expand" → panel), image card (when the output names an artifact), `outputs.ts`

## 3. Translations

- [x] 3.1 `core/i18n.ts`: templates tried most specific first; test "Version 2 of 2" → "Versão 2 de 2"
- [x] 3.2 Run `node scripts/ui-strings.mjs`; translate the new strings in `src-tauri/i18n/{pt,es,fr,de,ar}.json` (pt-PT with "tu"); verify `npm run check:i18n` and the Rust all-languages test

## 4. Verification in the app

- [x] 4.1 On :99 with claude-haiku-5-5 or claude-sonnet-5-5: create a document, have the model edit it, see the changes view, Undo, check the history; ask for a Mermaid diagram and see it as an artifact; screenshots in light and dark; delete the test chats

## 5. Checks

- [ ] 5.1 Run the checks in CONTRIBUTING.md "Before you push" (`npm run typecheck && npm run lint && npm run build:webview && npm run check:i18n && npm test`; in `src-tauri` `cargo fmt --all --check`, `cargo clippy --workspace --features cortex/test-utils --all-targets -- -D warnings`, `cargo test --workspace --features cortex/test-utils`; `python3 scripts/check-layers.py`, `check-statics.py`, `measure-plan.py --check`, `generate-commands.py --check`) and `bash scripts/openspec.sh validate artifact-panel-header --strict`; all pass

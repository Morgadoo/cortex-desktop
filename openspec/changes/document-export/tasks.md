# Tasks: document-export

## 1. Recording exports in the store

- [x] 1.1 `ArtifactStore::record_export` and `NewExport` in `cortex-store::artifacts` (design D5): sealed copy under `exports/`, one entry per path, `fromVersion` the rendered version, manifest validated and written under `file_lock`
- [x] 1.2 Tests in `artifacts/tests.rs`: `an_export_is_recorded_with_its_version`, `exporting_twice_keeps_one_entry`, `an_edit_makes_an_export_out_of_date`, `an_export_from_an_unknown_version_is_refused`

## 2. Rendering (`toolkit/document_export`)

- [x] 2.1 Add `pulldown-cmark` and `docx-rs` (default features off) and `lopdf` as direct dependencies; check their licences and the new transitive crates (GPL-3.0 compatible) (design D3)
- [x] 2.2 `blocks.rs`: Markdown → blocks (design D2), with tests for nesting, tables, links, images and raw HTML as text
- [x] 2.3 `docx.rs`: blocks → Word (design D3), with a test that unzips the package of a rich sample and finds heading styles, list numbering at two levels, a numbered list's start, the table and its header, a hyperlink, bold/italic/monospace runs and an embedded `data:` image
- [x] 2.4 `pdf.rs` and `pdf/metrics.rs`: blocks → PDF (design D4), with tests: starts with `%PDF-`, the extracted text holds the sample's words (accents included), a long document has several pages, characters outside WinAnsi are counted
- [x] 2.5 `document_export.rs`: `DocumentFormat`, `export(config_dir, id, format)` reading the head and recording the export; test that an export is recorded and goes out of date after a canvas edit; refuses a sheet or app

## 3. Command and window

- [x] 3.1 `chat_export_document` in `commands/exports_commands.rs` (design D6); regenerate `handlers.rs` and the TypeScript types
- [x] 3.2 `webview/pages/app/canvas/document-export.ts`: Word and PDF added to the document Export menu of the artifact panel (R2.13) with `addExport`, imported once by `artifact-panel.ts`; toasts
- [x] 3.3 Translate the new strings (`node scripts/ui-strings.mjs`, then pt, es, fr, de, ar); `npm run check:i18n`

## 4. Verification in the app

- [ ] 4.1 On the test display with a cheap model: create a document in a new chat, export it to Word and to PDF into a scratch folder, check both files (DOCX structure, PDF text); delete the test chat through the UI. LibreOffice is not installed on the build machine: the DOCX is checked structurally

## 5. Checks

- [ ] 5.1 Run the checks in CONTRIBUTING.md "Before you push" (`npm run typecheck && npm run lint && npm run build:webview && npm run check:i18n && npm test`; in `src-tauri` `cargo fmt --all --check`, `cargo clippy --workspace --features cortex/test-utils --all-targets -- -D warnings`, `cargo test --workspace --features cortex/test-utils`; `python3 scripts/check-layers.py`, `check-statics.py`, `measure-plan.py --check`, `generate-commands.py --check`), `LC_ALL=C bash scripts/generate-types.sh --check` and `bash scripts/openspec.sh validate document-export --strict`; all pass

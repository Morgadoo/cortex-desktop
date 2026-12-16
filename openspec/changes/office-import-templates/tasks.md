# Tasks: office-import-templates

## 1. Keeping the original in the store

- [x] 1.1 `ArtifactStore::create_with_original`, `Original` and `original` in `cortex-store::artifacts` (design D2): the original as a sealed blob named in `provenance.sources`; `delete` sweeps source blobs no other artifact names
- [x] 1.2 Tests in `artifacts/tests.rs`: the original reads back byte for byte and is named `upload:<name>` with its hash; a save keeps it; deleting removes its blob; a shared original stays while another artifact names it

## 2. Reading packages safely (`toolkit/office_import`)

- [x] 2.1 Add `quick-xml` 0.42 (default features off) as a direct dependency; confirm no new crate enters `Cargo.lock` and list the licences (design D10)
- [x] 2.2 `package.rs`: the ZIP package under the limits of design D3 (file size, entries, part size, total size, ratio counted while decompressing; encrypted, duplicate and climbing names; OLE files refused), relationships with external targets kept as text and internal targets resolved inside the package
- [x] 2.3 `xml.rs`: an element tree over quick-xml, refusing a DOCTYPE, with depth and element limits, predefined and numeric references only
- [x] 2.4 `markdown.rs`: runs with marks → Markdown (merged marks, spaces outside marks, escaping), tables, list prefixes, `data:` images with the size and format checks
- [x] 2.5 Tests: a 51 MiB file, a zip bomb (20 MiB of zeros in `word/document.xml`), too many entries, a part with an external entity, an OLE file and a duplicate name are refused; escaping and mark merging

## 3. Converters

- [x] 3.1 `docx.rs` (design D4) with tests: a Markdown document exported by the R2.15 Word writer imports back with the same headings, lists (nesting, a start number), table, links and marks; a hand-built package with a PNG image, a linked image, comments, a header, footnotes, tracked changes and `vbaProject.bin` gives the image as a `data:` URL and the right report
- [x] 3.2 `pptx.rs` (design D5) with tests: a hand-built three-slide deck (title slide, bullets with levels, a table, an image, speaker notes) gives Marp Markdown with front matter, three slides in order, headings, nested items and notes in a comment; slide order follows `sldIdLst`, not file names
- [x] 3.3 `xlsx.rs` (design D6) with tests: a workbook written with `rust_xlsxwriter` (two sheets, a formula with a cached value, an empty sheet) imports as `## Sheet:` blocks with values and the formula counted; rows past the limit are reported
- [x] 3.4 `office_import.rs`: `OfficeFormat` from the extension (macro-enabled and other extensions refused), `LeftOut`/`LeftKind`, `ImportedFile`, `import(config_dir, name, bytes, chat)` creating the artifact with its original through `canvas::create_by_person` or the chat's origin; test that each format creates the right artifact type, editable afterwards, with the original kept
- [x] 3.5 Shorten `data:` URLs in the canvases' system-prompt section (design D3), with a test; let the person save a canvas of no chat while every chat's model is still refused

## 4. Commands and window

- [x] 4.1 `chat_import_office` and `chat_create_from_template` in `commands/canvases_commands.rs`; `GalleryItem.imported` (the original's file name); regenerate `handlers.rs`, the permissions and the TypeScript types
- [x] 4.2 `canvas/templates.ts` (design D7) with `templates.test.ts`: each template's Markdown has its headings, the deck has front matter and five slides, every string goes through `translate`
- [x] 4.3 `canvas/office-import.ts`: import a picked or dropped file, open the artifact, toast and the left-out dialog (whole sentences, `plural()`)
- [x] 4.4 Gallery: "From a template" and "Import a file" tiles in the Create something new row (the templates listed in `templates.ts`, tested), "Imported from" on the card (`sourceLabel`, tested)
- [x] 4.5 Composer: a dropped or attached `.docx`/`.pptx`/`.xlsx` asks Attach as text / Import
- [x] 4.6 Translate the new strings (`node scripts/ui-strings.mjs`, then pt with "tu", es, fr, de, ar); `npm run check:i18n`

## 5. Verification in the app

- [x] 5.1 On the test display, with a fresh HOME and the in-memory Secret Service: import one `.docx`, one `.pptx` and one `.xlsx` (written by a script in the scratch folder), create a document from a template, take screenshots, then delete every artifact made through the gallery and stop the app

## 6. Checks

- [x] 6.1 Run the checks in CONTRIBUTING.md "Before you push" (`npm run typecheck && npm run lint && npm run build:webview && npm run check:i18n && npm test`; in `src-tauri` `cargo fmt --all --check`, `cargo clippy --workspace --features cortex/test-utils --all-targets -- -D warnings`, `cargo test --workspace --features cortex/test-utils`; `python3 scripts/check-layers.py`, `check-statics.py`, `measure-plan.py --check`, `generate-commands.py --check`), `LC_ALL=C bash scripts/generate-types.sh --check` and `bash scripts/openspec.sh validate office-import-templates --strict`; all pass

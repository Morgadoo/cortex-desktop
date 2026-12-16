# Tasks: presentation-artifact

## 1. The type

- [x] 1.1 Kind `slides` in `canvas/stored.rs` (↔ `ArtifactType::Slides`, `source/slides.md`, format `marp`, `text/markdown`) and in the `canvas` tool's schema and description (design D2)
- [x] 1.2 Tests in `canvas/tests.rs`: a presentation is created through the store with its file and type; a targeted edit adds one version differing only in the edited text; the prompt lists it with kind `slides`

## 2. Slides and PDF (`toolkit/presentation`, `document_export/pdf`)

- [x] 2.1 `presentation::split` and `Look` (design D3), with tests: four slides from front matter and three breaks; `***`/`___`; a break in a code block or list and a setext heading do not split; comments removed; empty deck is one slide; directives read
- [x] 2.2 `pdf.rs`: the page geometry as a `Sheet` value, A4 unchanged for documents (their tests still pass); `render_slides` with shrink-to-fit, vertical centring, colours and page numbers (design D4); `document_export::slides_pdf`
- [x] 2.3 Tests: N slides give N pages, each page's text holds its slide's title; a slide with forty bullets stays one page; a dark deck paints its background
- [x] 2.4 `presentation::export_to` for PDF and Markdown, recorded with `record_export` (design D5); tests: the PDF export is recorded from the head and goes out of date after an edit; the Markdown export adds `marp: true`; a document is refused

## 3. Commands and window

- [x] 3.1 `chat_export_presentation` and `chat_set_fullscreen` (thin), `handlers.rs` and the TypeScript types regenerated
- [x] 3.2 The `_slides` frame page (design D6), served with the diagram frame's policy
- [x] 3.3 `presentation-model.ts` (slide index, keys → moves) with `presentation-model.test.ts`; `presentation.ts`: panel View with slide navigation, Present mode, Export entries; `artifact-model.ts`/`artifact-panel.ts`/`outputs.ts` know the kind; `presentation.css` for both themes
- [x] 3.4 Translate the new strings (`node scripts/ui-strings.mjs`, then pt, es, fr, de, ar); `npm run check:i18n`

## 4. Verification in the app

- [x] 4.1 On the test display with claude-haiku-5-5 or claude-sonnet-5-5: ask for a four-slide presentation, step through it in the panel, present full screen, leave with Escape, export the PDF to a scratch folder and check it has four pages; screenshots in the light and dark themes; delete the test chat through the UI

## 5. Checks

- [ ] 5.1 Run the checks in CONTRIBUTING.md "Before you push" (`npm run typecheck && npm run lint && npm run build:webview && npm run check:i18n && npm test`; in `src-tauri` `cargo fmt --all --check`, `cargo clippy --workspace --features cortex/test-utils --all-targets -- -D warnings`, `cargo test --workspace --features cortex/test-utils`; `python3 scripts/check-layers.py`, `check-statics.py`, `measure-plan.py --check`, `generate-commands.py --check`), `LC_ALL=C bash scripts/generate-types.sh --check` and `bash scripts/openspec.sh validate presentation-artifact --strict`; all pass

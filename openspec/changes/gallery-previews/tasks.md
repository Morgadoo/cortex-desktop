# Tasks: gallery-previews

## 1. Store: last opened

- [x] 1.1 `ArtifactStore::mark_opened` and `opened` in `cortex-store::artifacts`, `<root>/opened.json` written sealed through `blobs::write_atomically`; `delete` removes the entry (design D8)
- [x] 1.2 Tests in `artifacts/tests.rs`: `opening_is_recorded_and_forgotten_on_delete`; in `tests/artifact_store_sealed.rs`, the opened file is sealed and names no title

## 2. Sources, snapshots and commands

- [x] 2.1 `toolkit/gallery.rs`: `opened` on `GalleryItem`; `PreviewSource` (ts-rs) and `preview_sources` with the per-type caps (design D1, D3); tests per type, the caps, a read-only check (no file written), and the 100-artifact timing (D11)
- [x] 2.2 `toolkit/canvas/snapshot.rs`: `SNAPSHOT_CSP`, `static_html`, `worth_snapshot`, and the `snapshot/<id>/` route in `canvas.rs → serve` (design D4); tests: policy, no script served, a `.js` file refused, worth or not
- [x] 2.3 `toolkit/canvas/frames.rs`: the diagram frame returns a standalone first-slide SVG for Marp (`standalone`) and skips the polyfill with `snapshot=1` (design D5)
- [x] 2.4 `chat_gallery_previews` and `chat_artifact_opened` in `commands/canvases_commands.rs`; regenerate `handlers.rs`, `commands.ts`, `ipc.ts`

## 3. Window

- [x] 3.1 `gallery-model.ts`: `previewKind`, `timeLine`, `galleryView` pref, `CREATE_OTHER`; tests: the kind per type, the time-line wording ("2 h", "yesterday", a date), the view remembered (design D1, D7, D9)
- [x] 3.2 `ui/markdown.ts → inertMarkdown` (design D10); `canvas/diagrams.ts → snapshotSvg` with a queue of two (design D5)
- [x] 3.3 New `canvas/gallery-previews.ts`: the in-memory cache, batching by an `IntersectionObserver`, drawing each kind, the scale observer (design D2, D3, D9)
- [x] 3.4 `canvas/gallery.ts`: Create row, controls row with the Grid/List switch, grid card and list row, perf logging; `artifact-panel.ts → openArtifact` records the open (design D6, D8, D9, D11)
- [x] 3.5 Styles: `gallery.css` (row, controls, cards, list, stages) and the `--kind-*` tokens in `tokens.css`, light and dark; `npm run check:tokens` passes

## 4. Translations

- [ ] 4.1 Run `node scripts/ui-strings.mjs`; add the new strings to `src-tauri/i18n/{pt,es,fr,de,ar}.json` (European Portuguese with "tu"); `npm run check:i18n` passes

## 5. Verification in the app

- [ ] 5.1 On :99 with a test HOME and the mock keyring: about six artifacts of different types made with a cheap model; previews per type, the time line, the Create row, the controls, grid and list (remembered), keyboard; screenshots dark, light and list; a 100-artifact gallery measured; the artifacts deleted through the gallery; the instance stopped

## 6. Checks

- [ ] 6.1 Run CONTRIBUTING.md "Before you push" (`npm run typecheck && npm run lint && npm run build:webview && npm run check:i18n && npm test`; in `src-tauri` `cargo fmt --all --check`, `cargo clippy --workspace --features cortex/test-utils --all-targets -- -D warnings`, `cargo test --workspace --features cortex/test-utils`; `check-layers.py`, `check-statics.py`, `measure-plan.py --check`, `generate-commands.py --check`), `LC_ALL=C bash scripts/generate-types.sh --check` and `bash scripts/openspec.sh validate gallery-previews --strict`

# Tasks: document-editor

## 1. Tiptap bundle and the editor frame

- [x] 1.1 Add the pinned MIT Tiptap packages (`@tiptap/core`, `pm`, `starter-kit`, `markdown`, `extension-table`, `extension-image`, 3.35.2) and check every new package's licence is MIT
- [x] 1.2 `canvas/editor/markdown.ts`: extension list, `fromMarkdown`/`toMarkdown`, front matter kept, `lossless`; `markdown.test.ts` with the rich-sample round trip, the documented normalisations, a stable second pass, front matter, and raw HTML flagged
- [x] 1.3 `canvas/editor/protocol.ts` (messages) and `canvas/editor/commands.ts` (the toolbar table: id, label, shortcut, chain, active); `commands.test.ts` on a headless editor: each command gives the expected Markdown and reads back as active
- [x] 1.4 `canvas/editor/frame.ts`: mounts the editor, applies theme and direction, runs commands, posts `ready`, `loaded`, `state`, `change`, `save`, `link`; `scripts/build-webview.mjs` writes `vendor/editor.js` (global `cortexEditor`); record its size here: 517 KiB minified, 163 KiB gzip (Tiptap, ProseMirror, `marked` 17, `linkifyjs`)
- [x] 1.5 Rust: move the diagram frame and the bundled libraries into `toolkit/canvas/frames.rs`; add the `/_editor/` page with its closed policy and `editor.js` to `LIBRARIES`; tests `the_editor_page_has_its_own_closed_policy` and `the_editor_library_is_served`

## 2. The editor in the panel

- [x] 2.1 `canvas/document-editor.ts`: the frame with its key and message checks, the toolbar from the command table with active states, the link popover, the lossy notice, the draft kept across frame reloads; `editor/draft.ts` `DocumentDraft` (save once, nothing when unchanged, newer-version notice) with `editor/draft.test.ts`
- [x] 2.2 `canvas/artifact-panel.ts`: "Edit" for documents, edit mode (View = editor, Source = Markdown text area with the Markdown toolbar and Improve writing), Save/Ctrl+S, Cancel with discard question, review not replacing a dirty editor; `canvas/canvas.ts`: the card's Edit opens the panel in edit mode (modal only without a panel); styles in `webview/styles/app/canvas/document-editor.css` (listed in `order.txt`)

## 3. Translations

- [x] 3.1 Run `node scripts/ui-strings.mjs`; translate the new strings in `src-tauri/i18n/{pt,es,fr,de,ar}.json` (pt-PT with "tu"); verify `npm run check:i18n`

## 4. Verification in the app

- [x] 4.1 On :99 with claude-haiku-5-5 or claude-sonnet-5-5: create a document, open the editor, make a heading and bold text with the toolbar, save, check the history (one new version by you) and Source (Markdown); screenshots in light and dark; delete the test chat (done with claude-sonnet-5-5: heading, bold, list, table, link; a targeted model edit after the save applied to the Markdown)

## 5. Checks

- [x] 5.1 Run the checks in CONTRIBUTING.md "Before you push" (`npm run typecheck && npm run lint && npm run build:webview && npm run check:i18n && npm test`; in `src-tauri` `cargo fmt --all --check`, `cargo clippy --workspace --features cortex/test-utils --all-targets -- -D warnings`, `cargo test --workspace --features cortex/test-utils`; `python3 scripts/check-layers.py`, `check-statics.py`, `measure-plan.py --check`, `generate-commands.py --check`) and `bash scripts/openspec.sh validate document-editor --strict`; all pass

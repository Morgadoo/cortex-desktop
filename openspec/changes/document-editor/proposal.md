# Proposal: document-editor

## Why

Roadmap phase **R2 (Artefactos)**, package R2.14. Report 09 §2.4 point 11 says the document
editor "is a Markdown text box": whoever does not know Markdown cannot format. Report 09 §15
item 5 recommends, and DECISOES.md **B9** accepts, **Tiptap inside the `iframe`, with Markdown as
the source**. R2.13 gave every artifact one panel with a common header; a document is still
edited in a modal with a Markdown text area and a live preview. Point 15 of §2.4 (panel texts in
English in the code) is closed for the editor's own strings by this change.

## What Changes

- **A formatting editor for Document artifacts in the artifact panel.** "Edit" in the panel's
  header (and "Edit" on a document card) opens the document in a rich-text editor: what you see
  is the formatted document, and a toolbar with bold, italic, strikethrough, inline code,
  headings 1–3, bulleted, numbered and check lists, quote, code block, link, table and
  horizontal line formats it, with the usual keyboard shortcuts (Ctrl+B, Ctrl+I, Ctrl+K,
  Ctrl+Z…, ⌘ on macOS). Nobody has to type Markdown.
- **Markdown stays the source.** The editor reads the current version's Markdown and turns the
  edited document back into Markdown; the store, the envelope, the export and the model's
  targeted edits (R1.5) keep working on Markdown, unchanged. A round-trip test fixes which
  Markdown survives as written and which is normalised (for example `_x_` becomes `*x*`), and the
  editor warns before editing a document whose structure it would change (raw HTML, footnotes).
- **Saving makes one version by the person.** "Save" (or Ctrl+S) saves the Markdown through the
  existing `chat_save_canvas` command: one new version, author "user", seen by the model on its
  next reply. Nothing is saved when nothing changed.
- **The Markdown source stays editable.** While editing, the header's Ver/Fonte switch moves
  between the formatted editor and the Markdown text (with the existing Markdown toolbar), and
  both edit the same draft.
- **Isolated and offline.** The editor runs in a sandboxed frame served by the app, like the
  diagram frame (R1.7): Tiptap is bundled by `scripts/build-webview.mjs` as
  `cortexapp:/_vendor/editor.js`, loaded only when a document is edited, with no network and no
  access to the app's IPC. Only MIT-licensed Tiptap packages are used (no Tiptap Pro).
- **Translations.** The toolbar, the editor's buttons and notices are new interface strings in
  the five languages (European Portuguese with "tu").

## Capabilities

### New Capabilities

- `artifacts/document-editor`: editing a Document artifact with formatting, with Markdown as the
  stored source, in an isolated frame.

### Modified Capabilities

None (`artifacts/panel` from R2.13 gains an Edit button for documents, described in the new
capability; the store and canvas-edit requirements are unchanged).

## Impact

- Webview: new `webview/pages/app/canvas/editor/` (the frame's Tiptap code, the toolbar
  commands, the message protocol, the Markdown round trip), new `canvas/document-editor.ts` (the
  editor in the panel), `canvas/artifact-panel.ts` (Edit mode), `canvas/canvas.ts` (the card's
  Edit opens the panel), a stylesheet in `webview/styles/app/canvas/`.
- Build: `scripts/build-webview.mjs` writes `vendor/editor.js`; `package.json` gains
  `@tiptap/core`, `@tiptap/pm`, `@tiptap/starter-kit`, `@tiptap/markdown`,
  `@tiptap/extension-table`, `@tiptap/extension-image` (all MIT, pinned).
- Rust: `toolkit/canvas.rs` serves the editor frame (`/_editor/`) with its own policy and adds
  `editor.js` to the bundled libraries.
- Strings in `src-tauri/i18n/{catalog,pt,es,fr,de,ar}.json`.
- No change to the envelope or the store's format; no migration (project rule).

## Out of scope

- Collaborative editing, comments, suggestions, track changes; anything from Tiptap Pro.
- Editing sheets, code, diagrams or apps with formatting (they keep their views).
- "Pedir alteração" on a selection and editing the title in the header (report 09 §9.3).
- Images inserted from files, embeds, math editing, footnotes: the editor keeps images and
  math that are already in the Markdown as they are but offers no way to add them.
- Word and PDF export (R2.15) and slides (R2.16).
- Simple/advanced split: the editor has no options, so nothing is hidden.

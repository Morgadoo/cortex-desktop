# Design: artifact-panel-header

## Context

See proposal.md for why. What exists, `master` at `b727a99`:

- Canvases (`document`, `sheet`, `app`) are artifacts in the store (R2.11):
  `toolkit/canvas.rs` keeps the `Canvas { id, conversationId, title, kind, versions[{content,
  author, at}] }` IPC shape; `toolkit/canvas/stored.rs` maps kinds to envelope types and files
  (`kind_of`, `type_of`, `content_files`, `content_of`, `canvas_of`).
- The window: `canvas/canvas.ts` draws a card per kind; only apps open in the side panel
  (`openAppPanel`, with its own head: close, Preview/Code, copy, full screen, window, share,
  download). Documents have History/Edit/Copy/Download on the card; the history (step through
  versions, "Changes", "Restore" = save the old content) lives in the card. Sheets
  (`canvas/sheet.ts`) have their own card. `outputs.ts` opens canvases in a modal or the panel.
- Mermaid blocks in answers draw in a sandboxed frame (`canvas/diagrams.ts`) with SVG/PNG
  export; they have no identity. `generate_image` writes `images/<name>` in the chat's workspace
  (`multimedia/media.rs`), shown by `chat/coderun.ts` `renderImage`.
- Translation (`core/i18n.ts`) swaps English text nodes for catalog entries; templates are tried
  in catalog order, so "Version 2 of 2" matches "Version {0}" first and reads "Versão 2 of 2".
  The diff summary is assembled from pieces (`${count(added)} added, …`), so its parts are not
  sentences and "1 line"/"2 lines" never reach the catalog.

## Goals / Non-Goals

**Goals:** one header and one panel for every artifact type that exists today; a model edit is
reviewed where it lands and undone without losing history; images, diagrams and code have an
identity, versions and an origin in the store; the panel's text is whole, translated sentences.

**Non-Goals:** see the proposal's "Out of scope".

## Decisions

### D1. Modules and layers

Webview (`webview/pages/app/canvas/`, no layer rules apply there beyond the import-cycle check):

- `artifact-model.ts` (new, no DOM): `ArtifactKind`, `headerModel(canvas, at?)` → `{ title,
  typeLabel, version: { number, count }, views: ('view' | 'source')[], exports: ExportEntry[] }`,
  the export registry (`exportsFor(kind)`, `addExport(kind, entry)`), `reviewOf(canvas, saved)`
  (the two versions a review compares), `changeSummary(added, removed)` (whole sentences).
  Pure, so it is unit-tested.
- `changes.ts` (new): `lineDiff` (moved from `canvas.ts`, still exported from there for
  `turn-actions.ts`) and `diffView`.
- `artifact-panel.ts` (new): `openArtifact(id, { review?: savedVersion, history?: boolean })`
  loads the canvas with `chat_get_canvas` and opens it in the side panel (`openSidePanel`) with
  the header and a body per kind. Cards, the image card and `outputs.ts` open it.

Rust (`src-tauri/src/chat/`):

- `toolkit/canvas/stored.rs` (layer 1): `kind_of`/`type_of` gain `diagram`, `code`, `image`;
  `content_files`/`content_of` gain their files (D4).
- `toolkit/canvas.rs` (layer 1): `restore(config_dir, id, number)`, `create_image(…)`,
  `head_file(…)` (bytes and name of a version's source file, for export and serving), `serve`
  serves image versions.
- `turn/engine/handlers/making.rs` (layer 2): after `generate_image`, saves each image as an
  artifact through `canvas::create_image`; `multimedia/` is untouched.
- `commands/canvases_commands.rs` (layer 3): `chat_restore_canvas(id, version)`; thin.
- `commands/exports_commands.rs`: `chat_export_canvas` saves diagrams (`.mmd`), code (its
  extension) and images (their bytes).
- `toolkit/outputs.rs`: image artifacts are skipped (the workspace file is already listed);
  one filter line, so R2.15's work there is not disturbed.

No new process-wide static, no new dependency.

### D2. The header

One function draws it for every kind, from `headerModel`:

| Element | Content |
|---|---|
| Title | The artifact's title (not editable yet) |
| Type label | Document, Sheet, App, Diagram, Code, Image (translated) |
| Version | "Version N of M" button; opens the history strip (older/newer, "Show changes", "Restore this version") |
| Ver/Fonte | Two-state switch "View"/"Source", shown when `views.length > 1`: document (rendered/Markdown), sheet (grid/CSV), app (running/code), diagram (drawn/Mermaid). Code and image have one view |
| Exportar | A menu built from `exportsFor(kind)`; each entry is `{ id, label, run(ctx) }` |
| Right side | Type-specific actions that are not exports (app: full screen, own window, share link) and Close |

Export entries today: document → "Markdown (.md)", "Copy text"; sheet → "Excel or CSV",
"Copy as CSV"; app → "Web page (.html or .zip)", "Copy code"; diagram → "SVG", "PNG",
"Mermaid source (.mmd)"; code → "Source file", "Copy code"; image → "Image file". The registry is
keyed by kind and kept in order, so R2.15 adds `addExport('document', { id: 'docx', … })`.

### D3. Reviewing the model's change

- Trigger: a `canvas` call that **changed an existing artifact** (it has `id`, `edits` or full
  `content`) finishes during the **live** turn (`renderCanvasCard(part, live=true)` with
  `output`). The call's output carries the saved version number. The panel opens that artifact in
  the changes view, once per call (remembered by `callId`), never when an old chat is re-drawn.
- The changes view compares version `saved - 1` with `saved` (line diff, the summary as a whole
  sentence) and shows **Accept** and **Undo** above it.
- **Accept** closes the review and shows the artifact; nothing is saved (the change is already
  the current version).
- **Undo** calls `chat_restore_canvas(id, saved - 1)`: the store copies that version's files as a
  new version by the user (`Envelope::restore` semantics, through `ArtifactStore::save`), so the
  history keeps the model's version and gains the restored one. If newer versions followed the
  model's, the same holds: the pre-change content becomes current again as a new version.
- "Restore this version" in the history uses the same command (it used to re-save the text),
  so restoring works for images too.

### D4. Image, diagram and code in the store

| Kind | Envelope type | Files | `source` (format, media type) |
|---|---|---|---|
| `diagram` | `diagram` | `source/diagram.mmd` | `mermaid`, `text/vnd.mermaid` |
| `code` | `code` | `source/code.<ext>` (`ext` from `language`, else `txt`) | the language slug, `text/plain` |
| `image` | `image` | `source/image.<png|jpg|webp|gif>` | `png`…, `image/png`… |

- `canvas` tool: `kind` gains `diagram` and `code`; a `language` property names a code file's
  language (python, rust, typescript…; a fixed map gives the extension, unknown → `txt`). The
  description tells the model to use `diagram` for a diagram the person will keep or change.
  Edits, rewrites, history and review work as for documents (they are text).
- `Canvas` gains `language` (the code file's language, from `source.format`; empty for other
  kinds). For an image, a version's `content` is its file name (`image.png`), never bytes; the
  window draws `cortexapp://localhost/<id>/?v=<n>`, which `serve` answers with that version's
  bytes and media type (the main window's CSP already allows `cortexapp:` images).
- `generate_image`: after the files are written, the handler saves each as a new Image artifact
  titled by the prompt (cut to 80 characters), `aiGenerated: generated`, origin the chat, and adds
  `"artifacts": [ids]` to the tool's output. The image card's "Open" uses that id; older calls
  without it keep today's card.
- The prompt lists images and diagrams like other canvases; an image shows `(image)` instead of
  content, so no bytes or file names reach the model as text to edit.
- `outputs.rs` skips `image` artifacts (the workspace already lists the file).

### D5. Whole sentences and plurals

- The changes summary is one of four sentences chosen by count: "1 line added, 1 line removed",
  "1 line added, {0} lines removed", "{0} lines added, 1 line removed",
  "{0} lines added, {1} lines removed" (and "No lines changed."). Folded lines: "… 1 unchanged
  line" / "… {0} unchanged lines". The English form picks the plural; each language translates
  each sentence whole. Arabic's dual and few/many forms use the "other" sentence, as everywhere
  else in the app today.
- History label: "Version {0} of {1}" with "by you" / "by the assistant" as separate whole
  strings, and the date formatted by `toLocaleString` (not catalog text).
- `core/i18n.ts` `load` sorts templates by the length of their fixed text, longest first, so a
  more specific template wins ("Version {0} of {1}" before "Version {0}"). Unit-tested.

### D6. Platforms, safety, approval

- All three platforms: the panel is page code; images use `appUrl` (`http://cortexapp.localhost`
  on Windows, `cortexapp://localhost` elsewhere), as apps already do.
- No new network call. The model acts only through the existing `canvas` and `generate_image`
  tools, approved as today. `chat_restore_canvas` reads and writes only the artifact store, by
  UUIDv7 id and version number; `serve` looks images up by id in the store and never builds a
  file path from the request. Images keep being sealed with the store (B5).
- Diagrams draw in the existing sandboxed `_diagram` frame; code is shown as text through
  `ui/markdown.ts` (a fenced block), so model output reaches the page only through it.

## Risks / Trade-offs

- [The panel opens by itself after a model edit] → only during the live turn and once per call;
  closing it is one click. It is what §9.3 asks for.
- [An image is stored twice (workspace and store)] → the workspace copy is what `run_code` and
  `reference` use; the store copy is the artifact. Small, and the store copy is sealed.
- [The old per-card history goes away] → the card's History button opens the panel's history,
  one implementation instead of two.

## Open Questions

(none)

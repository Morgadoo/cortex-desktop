# Proposal: canvas-targeted-edits

## Why

Roadmap phase **R1 (Base)**, package R1.5. Report 09 §2.4 point 3, §9.3 ("Edição dirigida") and §14 (R1 row): the `canvas` tool tells the model to "send the complete text each time", so changing one sentence in a 10-page document, one cell in a sheet or one line in an app makes the model write the whole thing again. That is slow, costs tokens, and risks silent changes elsewhere in the text. Faster, cheaper edits serve the goal of R1 (a fast turn).

## What Changes

- The `canvas` tool accepts **`edits`**, a list of targeted operations applied in order to the canvas's current version, as an alternative to `content`:
  - `replace` (`find` → `with`), `insert` (`text` `before` or `after` an anchor), `delete` (`find`), for documents and apps (in a multi-file app, on a named `file`);
  - `set_cells` (a range in A1 notation and a grid of values, on a named sheet) for sheets.
- An anchor must occur **exactly once** in the current text; otherwise the whole call fails, nothing is saved, and the model is told how many matches there were. All operations apply or none do.
- A successful edit saves **one new version** with author `assistant`, exactly like a full rewrite, so history, diff and restore keep working.
- The tool description asks the model to prefer `edits` for changes to an existing canvas and to send the full text only when creating one or when the user asks for a rewrite.
- The canvas card in the chat shows an edit as "Edited {title}" with the number of changes, and loads the saved version to show it.

## Capabilities

### New Capabilities

- `artifacts/canvas-edits`: how the model changes part of an existing document, app or sheet canvas without rewriting it, and what happens when an edit cannot be applied.

### Modified Capabilities

None.

## Impact

- `src-tauri/src/chat/toolkit/canvas.rs` (new edit application next to `write_kind`), `toolkit/sheets.rs` (`set_cells` on parsed CSV), a new `toolkit/canvas_edits.rs`.
- `src-tauri/src/chat/turn/engine/handlers/team.rs` (`on_canvas`), `turn/builtins/schemas.rs` (tool schema and description).
- `webview/pages/app/canvas/canvas.ts`, `canvas/sheet.ts` (cards for edit calls); new strings in five languages.
- No change to the canvas file format.

## Out of scope

- The 12,000-character cut of each canvas in the prompt (report 09 §2.4 point 4): the model can still only anchor on text it sees. Raising or replacing it belongs with the artifact store in R2.
- Whiteboard operations by id, slides as a type, formulas in sheets (R2/R8; decision B11 defers formulas).
- Edits by the user through the same operations, "Accept/Undo" review of model changes in the side panel (report 09 §9.3, R2).
- Moving canvases to the envelope v1 (R1.6, then R2).

# Design: canvas-targeted-edits

## Context

See proposal.md for why. Current behaviour, `master` at `836e100`:

- Tool schema: `turn/builtins/schemas.rs:104-128` defines `canvas` with `id`, `kind` (`document`, `app`, `sheet`), `title`, `content` and, for multi-file apps, `files`. The description says "Send the complete text each time"; `files` says "Send every file each time".
- Handler: `on_canvas` (`turn/engine/handlers/team.rs:125-160`) bundles `files` with `canvas::bundle`, requires non-empty `content`, and calls `canvas::write_kind` (`toolkit/canvas.rs:420-474`), which loads the canvas, refuses one from another conversation, and pushes a new `Version { content, author, at }` if the content changed, keeping at most `MAX_VERSIONS` (50, line 366). It returns `{id, title, kind, version}`.
- Formats: a document is Markdown; an app is one HTML document or a `{"lumoAppFiles":[{path, content}]}` bundle (`canvas.rs:102-135`, `app_files`, `bundle`); a sheet is CSV with optional `## Sheet: Name` sections (`toolkit/sheets.rs:76`, `split_sheets`; `parse_csv` line 13; `to_csv` line 57; `sheet_csv` strips a code fence).
- The model sees each canvas's current text in the system prompt, cut at `PROMPT_CHARS` = 12,000 characters (`canvas.rs:364`, `prompt` at 476).
- Interface: `renderCanvasCard` (`webview/pages/app/canvas/canvas.ts:296-304`) draws the card from the call's `arguments.content`; app and sheet cards (`renderAppCard`, `canvas/sheet.ts:69`) also read the arguments. A call with only `edits` has no `content` to show.

## Goals / Non-Goals

**Goals:**
- An edit of a few sentences or cells costs the model only those sentences or cells.
- Edits never apply partially and never change text the model did not name.
- Versions, diff and restore unchanged.

**Non-Goals:**
- Fuzzy matching or diff/patch formats.
- Operational transforms between concurrent user and model edits (the model always edits the latest saved version).

## Decisions

### D1. Anchored text operations, exact and unique

New module `src-tauri/src/chat/toolkit/canvas_edits.rs` (layer 1, `toolkit/`), pure functions:

```rust
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Edit {
    Replace { find: String, with: String },
    Insert  { text: String, #[serde(default)] before: Option<String>, #[serde(default)] after: Option<String> },
    Delete  { find: String },
    SetCells { #[serde(default)] sheet: Option<String>, range: String, values: Vec<Vec<String>> },
}
pub struct EditError { pub index: usize, pub reason: String } // reason: "found 0 times", "found 3 times", …
pub fn apply_text(text: &str, edits: &[Edit]) -> Result<String, EditError>;
pub fn apply_sheet(content: &str, edits: &[Edit]) -> Result<String, EditError>;
```

`apply_text` applies the edits in order to a working copy: each anchor (`find`, `before` or `after`; exactly one of `before`/`after` for `insert`) must occur exactly once in the working copy at that step, compared byte for byte after normalising line endings to `\n`. Zero or several matches fail the whole call with the edit's index and the count, so the model can add context to the anchor and retry. Text operations on a sheet and `set_cells` on a document or app are refused with a clear message.

`apply_sheet` parses the content with `split_sheets` and `parse_csv`, selects the sheet by name (the only sheet when omitted, an error when several and none named), parses `range` (`B2`, `B2:D5`, whole columns not accepted), writes the `values` grid starting at the range's top-left (the grid must fit the range when a range is given; a single cell grows to the grid's size), extends rows and columns with empty cells when the range goes past the current table, and writes the sheets back with `to_csv` and the `## Sheet:` headers in their original order.

*Rejected:* line-number based edits (or unified diffs). The model sees the canvas in the prompt without line numbers, and line numbers shift with every earlier edit in the same call; a wrong number silently changes the wrong line. A unique text anchor either matches the place the model meant or fails loudly.

*Rejected:* fuzzy matching (whitespace-insensitive or nearest match). It makes failures rarer but turns some of them into edits in the wrong place, which the user may not notice in a long document.

### D2. One write path

`canvas.rs` gains `edit(config_dir, conversation_id, id, file: Option<&str>, edits: &[Edit]) -> Result<Canvas, ChatError>`: it loads the canvas (same conversation check as `write_kind`), takes the current content (for a multi-file app, the named file from `app_files`, re-bundled after), applies `apply_text` or `apply_sheet` by kind, and saves through `write_kind` with author `assistant`. So a successful edit is one new version, subject to `MAX_VERSIONS`, and an edit that leaves the text unchanged saves nothing, as today.

### D3. Tool schema and handler

`schemas.rs`: `canvas` gains `edits` (array of the four shapes) and `file` (for an app's file). `content` stays for creation and full rewrites. The description changes from "Send the complete text each time" to: "To change an existing canvas, send `id` and `edits` with only the parts that change; each `find`/`before`/`after` must be text that appears exactly once in the canvas as shown. Send the full `content` only to create a canvas or when the user asks for a rewrite." `on_canvas` dispatches: `edits` present and non-empty → `canvas::edit` (requires `id`); otherwise the current path. `content` and `edits` together are refused. The result adds `"edits": n`.

An edit failure is returned as a tool error (`is_error: true`) with the index and reason; the turn continues and the model may retry.

### D4. Card in the chat

`renderCanvasCard` (and the app and sheet cards) detect `arguments.edits`: while running they show "Editing {0}…"; when the output arrives they fetch the canvas (`api.get(id)`, already used by the Edit button at `canvas.ts:326`) and show the version the call saved (by the `version` in the output), headed "Edited {0}" with "{0} changes" (plural form via the catalog's `{0}` template). The existing Changes view in the history shows the diff.

### Platforms

Pure Rust and interface code; no platform-specific behaviour. Line endings are normalised to `\n` before matching, so canvases written on Windows match anchors the same way.

### Safety

The tool writes only to the canvas file of the current conversation, as today; `edit` keeps the same "belongs to another conversation" check. No command runs and no file outside `chat/canvases/` is touched. Approval is unchanged: `canvas` is a built-in that does not ask, as today, and the user can restore any earlier version.

## How it is tested

Rust unit tests in `canvas_edits.rs`:
- `replace_changes_only_the_unique_match`; `an_anchor_found_twice_fails_with_the_count`; `an_anchor_not_found_fails_and_nothing_changes`; `edits_apply_in_order_on_the_working_copy`; `insert_before_and_after`; `delete_removes_the_text`; `crlf_text_matches_lf_anchors`.
- `set_cells_writes_a_range`; `set_cells_grows_the_table`; `set_cells_on_a_named_sheet_keeps_the_others`; `set_cells_without_a_sheet_name_on_several_sheets_fails`; `quotes_and_commas_survive_set_cells`.

Rust tests in `canvas.rs`: `an_edit_saves_one_new_version_by_the_assistant`; `an_edit_on_another_chats_canvas_is_refused`; `an_edit_to_one_file_of_an_app_keeps_the_others`.

Turn test in `turn_tests.rs`: `a_failed_edit_returns_an_error_and_the_turn_goes_on`.

In the running app: create a long document (about 5,000 words), then ask "change the second sentence of the conclusion to …"; check the tool call carries `edits`, not the full text, the card shows "Edited", the history shows one new version whose diff is that sentence; same for one cell of a sheet and one colour in an app. Check in light and dark themes, and in Portuguese.

## Risks / Trade-offs

- [The model keeps sending full text out of habit] → the description and an example in the schema steer it; the full path still works, so nothing breaks.
- [Anchors past the 12,000-character prompt cut] → the model cannot see that text and gets "found 0 times"; the error message suggests asking the user or rewriting; the cut itself is out of scope (R2).
- [Repeated anchors in boilerplate-heavy text (tables, code)] → the count in the error tells the model to lengthen the anchor; tests cover it.
- [Card for an edit loads the canvas after the call] → one extra IPC per edit card, only when rendered.

## Migration Plan

None: the canvas file format does not change.

# Tasks: canvas-targeted-edits

## 1. Edit operations

- [x] 1.1 Add `src-tauri/src/chat/toolkit/canvas_edits.rs` with `Edit`, `EditError` and `apply_text`; verify `replace_changes_only_the_unique_match`, `an_anchor_found_twice_fails_with_the_count`, `an_anchor_not_found_fails_and_nothing_changes`, `edits_apply_in_order_on_the_working_copy`, `insert_before_and_after`, `delete_removes_the_text`, `crlf_text_matches_lf_anchors`
- [x] 1.2 Add `apply_sheet` using `split_sheets`, `parse_csv` and `to_csv`, with A1 range parsing; verify `set_cells_writes_a_range`, `set_cells_grows_the_table`, `set_cells_on_a_named_sheet_keeps_the_others`, `set_cells_without_a_sheet_name_on_several_sheets_fails`, `quotes_and_commas_survive_set_cells`
- [x] 1.3 Verify `python3 scripts/check-layers.py` passes (new module in layer 1)

## 2. Write path and tool

- [x] 2.1 Add `canvas::edit` (conversation check, app file selection and re-bundling, save through `write_kind`); verify `an_edit_saves_one_new_version_by_the_assistant`, `an_edit_on_another_chats_canvas_is_refused`, `an_edit_to_one_file_of_an_app_keeps_the_others`
- [x] 2.2 Extend the `canvas` schema in `turn/builtins/schemas.rs` with `edits` and `file` and the new description; route `edits` in `on_canvas`; refuse `content` with `edits`; verify `a_failed_edit_returns_an_error_and_the_turn_goes_on` and the existing canvas turn tests

## 3. Interface

- [x] 3.1 In `canvas/canvas.ts` and `canvas/sheet.ts`, show edit calls as "Editing {0}…" while running and "Edited {0}" with "{0} changes" after, loading the saved version with `api.get`; verify by hand on a document, an app and a sheet, in light and dark themes

## 4. Translations

- [x] 4.1 Run `npm run i18n:catalog` and `scripts/translate_ui.py ar de es fr pt` for "Editing {0}…", "Edited {0}", "{0} changes", "1 change"; check the Portuguese uses "tu" where it addresses the user; verify `npm run check:i18n` and the Rust all-languages test pass

## 5. Verification in the app

- [ ] 5.1 With a real model: create a ~5,000-word document, ask to change one sentence, and check the call carries `edits`, the history gains one version and its diff is that sentence; repeat for one sheet cell and one app colour; note the token counts before and after in the PR

## 6. Checks

- [x] 6.1 Run the checks in CONTRIBUTING.md "Before you push" (`npm run typecheck && npm run lint && npm run build:webview && npm run check:i18n && npm test`; in `src-tauri` `cargo fmt --all --check`, `cargo clippy --workspace --features cortex/test-utils --all-targets -- -D warnings`, `cargo test --workspace --features cortex/test-utils`; `python3 scripts/check-layers.py`, `check-statics.py`, `measure-plan.py --check`, `generate-commands.py --check`); all pass

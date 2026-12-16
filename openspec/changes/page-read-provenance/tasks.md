# Tasks: page-read-provenance

## 1. The log

- [ ] 1.1 Add `src-tauri/src/chat/storage/page_reads.rs` (`PageRead` v1, `record`, `list`, `clear`, `without_credentials`; monthly JSON Lines under `chat/page-reads/`, `file_lock`, `at_rest`, 50,000 lines a month, 12 months); verify `a_read_is_appended_as_one_line`, `records_survive_a_round_trip_in_format_1`, `unknown_keys_and_versions_are_skipped`, `credentials_are_removed_from_addresses`, `files_older_than_twelve_months_are_removed`, `records_are_sealed_when_encryption_is_on`, `clear_removes_every_month`
- [ ] 1.2 Re-export it from `chat.rs` and add `chat/page-reads/` to "Where data lives" in `docs/architecture.md` with the format; verify `python3 scripts/check-layers.py`

## 2. Recording paths

- [ ] 2.1 `reader::read` takes the config folder and records `via: "reader"`; update `chat_read_article`; verify `the_reader_records_what_it_extracted`
- [ ] 2.2 `libraries::add_web_page` records `via: "library"`; verify with a unit test on the recording helper
- [ ] 2.3 In `turn/tools.rs`, record after `browser` `fetch`/`navigate` returns, skipping temporary chats; verify `a_browser_fetch_records_a_page_read`, `a_temporary_chat_records_no_page_read`, `a_failed_fetch_records_nothing`
- [ ] 2.4 Record in the `browser_view` handler, skipping temporary chats; verify with a turn test using a stubbed view result

## 3. Clearing and strings

- [ ] 3.1 `chat_clear_audit` also clears page reads; change the confirmation text in `settings/profile.ts` to "Every recorded tool call, approval and page read is removed from this computer."; verify by hand that Clear empties `chat/page-reads/`
- [ ] 3.2 Run `npm run i18n:catalog` and `scripts/translate_ui.py ar de es fr pt` for the changed sentence; check the Portuguese uses "tu" if it addresses the user; verify `npm run check:i18n` and the Rust all-languages test pass

## 4. Verification in the app

- [ ] 4.1 With encryption at rest off: open a source in the reader, ask the model to fetch a page, save a page to a library; check three lines with the right `via`, chat and hash in this month's file; with encryption on, check the file is sealed

## 5. Checks

- [ ] 5.1 Run the checks in CONTRIBUTING.md "Before you push" (`npm run typecheck && npm run lint && npm run build:webview && npm run check:i18n && npm test`; in `src-tauri` `cargo fmt --all --check`, `cargo clippy --workspace --features cortex/test-utils --all-targets -- -D warnings`, `cargo test --workspace --features cortex/test-utils`; `python3 scripts/check-layers.py`, `check-statics.py`, `measure-plan.py --check`, `generate-commands.py --check`); all pass

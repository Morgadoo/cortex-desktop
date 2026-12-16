# Tasks: turn-state-cache

## 1. File stamps and cache in cortex-store

- [x] 1.1 Add `crates/cortex-store/src/file_cache.rs` with `Stamp` (length, modification time in ns, inode on Unix), `stamp(path)` and `FileCache` (`get_or_load`, `dir_or_load`); verify unit tests `same_stamp_returns_the_cached_value`, `a_rewrite_is_seen_even_at_the_same_size`, `a_deleted_file_reads_as_absent`, `a_new_child_in_a_folder_is_loaded` pass on Linux, and run them on the Windows and macOS CI runners (Linux done; Windows and macOS run on the pull request's CI, which is not opened from this branch yet)
- [x] 1.2 Document the module in `docs/architecture.md` (cortex-store row)

## 2. Turn state cache

- [x] 2.1 Add `src-tauri/src/chat/turn/state_cache.rs` (`TurnStateCache`, a `ChatState` part) with typed getters wrapping the existing loaders; verify `python3 scripts/check-layers.py` passes
- [x] 2.2 Pass the cache into `system_prompt`, `add_turn_sections` and `tools_for_turn` and replace their direct loader calls; verify all existing `turn_tests.rs` tests pass unchanged
- [x] 2.3 Route `canvas::list_for` through the cache by folder (after the rebase onto the artifact store: by artifact manifest); verify `a_new_canvas_in_another_chat_is_not_read_for_this_chat`
- [x] 2.4 Use `Runner::workdir` for `terminal__start` instead of reloading the conversation (`engine/runner.rs:356`); verify the existing terminal tests pass (already done by R1.4, which takes the folder from the session scope; see design D4)
- [x] 2.5 Add `a_second_turn_reads_no_state_files`, `an_edited_instruction_is_in_the_next_turn`, `a_memory_written_by_another_process_is_seen`, `a_deleted_skill_disappears_from_the_next_turn` using R1.1's fixture and read counter; verify they pass

## 3. Project digest from the index

- [x] 3.1 Add the answer excerpt to the index entry (not `ConversationSummary`, see design D3), fill it when the entry is made, bump `INDEX_VERSION`; verify `the_index_keeps_the_last_answer_excerpt`
- [x] 3.2 Rewrite `project_digest` to read only the index, keeping its output format; verify `project_digest_reads_no_conversation_file` and that the existing digest test (if any) still passes with the same text
- [x] 3.3 Regenerate the TypeScript types (`scripts/generate-types.sh`) if `ConversationSummary` is exported; verify `npm run typecheck` (no exported type changed: the excerpt lives in the index entry)

## 4. Numbers

- [x] 4.1 Rerun `perf_baseline_turn` (release build) and add the row to `docs/performance.md`; verify later turns read 0 state files and preparation time meets the budget, or explain the gap in the PR — quiet (load 2.9–3.1): p50 1.74 ms, p95 2.30 ms (budget 2.5), later turns 0 reads, first turn 107; under load 21.5 p95 was 3.03 ms
- [x] 4.2 In the running app with debug logging, send two messages in a project chat, edit the instructions between them, and check the log lines and that the answer follows the new instructions — done in a plain chat (the owner's one project was left alone) with the profile name as the setting: `turn prepared` went 79.43 ms / 14 reads, then 6.67 ms / 0 reads; after the name was set in Settings the next turn read 1 file and the model answered with the new name. The name was cleared again and the chat deleted. An edited project instruction is covered by `an_edited_instruction_is_in_the_next_turn`
- [x] 4.3 Confirm no user-facing string was added (`npm run check:i18n` shows no catalog change)

## 5. Checks

- [x] 5.1 Run the checks in CONTRIBUTING.md "Before you push" (`npm run typecheck && npm run lint && npm run build:webview && npm run check:i18n && npm test`; `cargo fmt --all --check`, `cargo clippy --workspace --features cortex/test-utils --all-targets -- -D warnings`, `cargo test --workspace --features cortex/test-utils` in `src-tauri`; `python3 scripts/check-layers.py`, `check-statics.py`, `measure-plan.py --check`, `generate-commands.py --check`); all pass — after the rebase onto master: 1005 Rust tests, 129 interface tests, clippy, fmt, layers, statics (9), measure-plan, generate-commands, generate-types, openspec strict

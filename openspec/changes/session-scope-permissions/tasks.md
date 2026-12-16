# Tasks: session-scope-permissions

## 1. The scope type and its plumbing in cortex-tools

- [x] 1.1 Add `crates/cortex-tools/src/session_scope.rs` (`SessionScope`, `ScopedRoot`, `RootOrigin`, `Network`, `Runtime`, `SessionScope::global()`); verify `global_scope_matches_todays_behaviour`
- [x] 1.2 Add `scope: Option<&SessionScope>` to `CallContext`, and `invoke_in` / `readiness_in` with defaults to the `Connector` trait; pass the scope through `dispatch_with_transport`, `invoke_once_retrying` and `invoke_read_only`; verify all existing `cortex-tools` tests pass unchanged

## 2. File and shell connectors

- [x] 2.1 Make `FilesystemCore::resolve_within_roots` take the root list; implement `invoke_in`/`readiness_in` on `FilesystemConnector` with session roots first, then global roots, honouring per-root `write`; verify `session_a_cannot_read_session_b_root`, `global_roots_apply_to_every_session`, `a_session_root_without_write_refuses_writes`, `a_symlink_out_of_a_session_root_is_refused`, `protected_folders_stay_refused_inside_a_session_root`
- [x] 2.2 Same for `BashConnector::resolve_workdir` with per-root `shell`; verify `the_shell_needs_a_shell_root` and `workdir_outside_the_session_is_refused`

## 3. Computing the scope in a turn

- [x] 3.1 Add `folders: Vec<String>` to `Conversation` in `cortex-store` and `code_folders: Vec<String>` to the account settings; regenerate TypeScript types; verify `npm run typecheck` and `scripts/generate-types.sh --check` (or the equivalent CI check)
- [x] 3.2 Add `src-tauri/src/chat/turn/scope.rs` (`scope_for`), compute it once in `run`, keep it in `TurnSteps` and set it on every `CallContext` (`turn/tools.rs:278` and the external path); verify `python3 scripts/check-layers.py` and `two_chats_with_different_folders_do_not_see_each_other`
- [x] 3.3 Read `scope.network` for `run_code` instead of the agent lookup in `engine/runner.rs`; give scheduled `NewFiles` runs their folder as a read-only root; verify `an_agent_without_code_network_runs_code_offline` and a task-folder test (done as `only_an_agent_that_allows_it_gets_the_network` and `a_task_run_reads_its_watched_folder_and_nothing_more` in `turn/scope.rs`: running code offline needs bubblewrap, which unit tests cannot rely on; `run_code` reads `scope.network` directly)

## 4. Backend checks and commands

- [x] 4.1 Validate a new chat's `workdir` in `chat_send` (inside `code_folders`, or listed by `git worktree list` of one) and make `chat_create_worktree` refuse a source outside `code_folders`; verify `a_worktree_of_an_approved_folder_is_accepted`, `an_unapproved_workdir_is_refused`, `creating_a_worktree_leaves_global_roots_unchanged` with temporary repositories in `toolkit/code/tests.rs`
- [x] 4.2 Remember paths returned by `pick_directory` in `ChatState`; add `chat_add_chat_folder(conversation_id)` and accept `folders` in `chat_send` only when picked in this session; run `scripts/generate-commands.py`; verify `generate-commands.py --check` and a test that an unpicked folder is refused

## 5. Interface

Manual checks pending, done by the reviewer (5.1–5.3, 7.1, 7.2).

- [ ] 5.1 `send.ts`: stop writing the worktree to the global list; `home-view.ts` `pickWorkdir`: write `code_folders` only (after R0.7's confirmation) and stop switching on global write and shell; `tasks.ts`: stop writing the watched folder; verify by hand that Settings → Permissions is unchanged after each
- [ ] 5.2 `pickers.ts` and `plus-menu.ts`: "Add a folder…" adds to the current chat (or to the pending chat), the menu lists this chat's folders then the global ones under "Folders this chat can read"; verify by hand in two chats
- [ ] 5.3 `settings/permissions.ts`: heading "Folders every chat can read" with the hint "To give one chat a folder, use + → Add a folder… in that chat."; verify by hand
- [x] 5.4 Add `core/roots-writers.test.ts` failing if any file other than `settings/permissions.ts` assigns or pushes `filesystem_allowed_roots`; verify `npm test roots-writers`

## 6. Translations

- [x] 6.1 Run `npm run i18n:catalog` and `scripts/translate_ui.py ar de es fr pt` for the new strings ("Folders this chat can read", "This chat can now read {0}.", "Folders every chat can read", the Settings hint, "This folder was not approved for Code chats.", "Only folders chosen in the folder picker can be added."); review the Portuguese text uses "tu"; verify `npm run check:i18n` and the Rust all-languages test pass

## 7. Security review and verification

- [ ] 7.1 Run `/security-review` on the branch and put the result in the PR; resolve every finding or explain it
- [ ] 7.2 In the running app on Linux, and on macOS and Windows if available: two Code chats on different folders cannot read each other's files; creating a worktree leaves Settings → Permissions unchanged; a composer-added folder is readable only in its chat; screenshots in light and dark themes for the PR

## 8. Checks

- [x] 8.1 Run the checks in CONTRIBUTING.md "Before you push" (`npm run typecheck && npm run lint && npm run build:webview && npm run check:i18n && npm test`; in `src-tauri` `cargo fmt --all --check`, `cargo clippy --workspace --features cortex/test-utils --all-targets -- -D warnings`, `cargo test --workspace --features cortex/test-utils`; `python3 scripts/check-layers.py`, `check-statics.py`, `measure-plan.py --check`, `generate-commands.py --check`); all pass

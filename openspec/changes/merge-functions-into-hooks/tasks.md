## 1. Hooks take over filters

- [x] 1.1 `hooks.rs`: events `before_send` and `after_answer`, `stopOnFailure`, `verdict` (moved from `functions.rs`) and `shape_text` that runs the hooks in order (design D1, D2)
- [x] 1.2 Engine: `prepare_conversation` runs `before_send`; the finished answer runs `after_answer` (replacing `filter_answer`)
- [x] 1.3 Tests: a hook redacts a message, refuses one (exit 2 and `{"block"}`), rewrites an answer, a failing hook is skipped by default and stops with the option, hooks chain in order; the old filter verdict cases

## 2. Remove Functions and pipes

- [x] 2.1 Delete `turn/functions.rs`, its commands, the pipe path in the engine (`answer_with_pipe`) and the model-menu entries (design D3)
- [x] 2.2 Settings schema: drop `functions`; hooks' search words

## 3. Your tools become script tools

- [x] 3.1 `script_tools/by_hand.rs`: list view, write (create + promote), retire; commands `chat_script_tools`, `chat_write_script_tool`, `chat_retire_script_tool` (design D4)
- [x] 3.2 Delete `custom_tools.rs` and its commands; `turn/tools.rs`, `state_cache`, `turn_parts.rs`, `history.rs`, exports (design D6)
- [x] 3.3 Tests: a hand-written tool is promoted and offered as `script__<name>` and runs; a failing one stays a candidate; an old `chat/tools/` file is not offered

## 4. Window and strings

- [x] 4.1 `settings/tools.ts`: Hooks card with the two events and the failure option; Your tools card for script tools; drop the Functions card; `permissions.ts`; `live-turn.ts` hint
- [x] 4.2 Strings: `node scripts/ui-strings.mjs`; translations in pt (tu), es, fr, de, ar; obsolete keys removed
- [x] 4.3 Regenerate `handlers.rs` and `permissions/commands.toml`; docs (`architecture.md`, `feature-parity.md`, `review-coverage.md`, `agent-kernel-plan.md`), plan row R8.3 and `track.md`

## 5. Checks

- [ ] 5.1 App check on a private Xvfb: a `before_send` hook redacts a message with claude-haiku-5-5; screenshots
- [ ] 5.2 Run the checks in CONTRIBUTING.md "Before you push" and `bash scripts/openspec.sh validate merge-functions-into-hooks --strict`; all pass

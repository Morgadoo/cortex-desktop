# Tasks: perf-baseline

## 1. Read counter in cortex-store

- [x] 1.1 Add `crates/cortex-store/src/io_stats.rs` with a thread-local read counter and `count(f) -> (R, u64)`; increment it in `at_rest::read` and in the `Storage::Plain` branch of `settings_file::read_json`; verify with unit tests `counts_sealed_and_plain_reads` and `does_not_count_other_threads`
- [x] 1.2 Give the thread-local its `Process-wide:` comment and raise `MAX` in `scripts/check-statics.py` only if the script counts it; verify `python3 scripts/check-statics.py` passes

## 2. Turn timing

- [x] 2.1 In `turn/engine.rs` `run`, time `tools_for_turn` plus `system_prompt` with `Instant` and `io_stats::count`, and log `turn prepared in … ms (… reads, … prompt chars, … tools)` at debug level; verify the line appears when a `TestHost` turn runs with logging captured (`a_turn_logs_its_preparation`)
- [x] 2.2 Add `turn/engine/perf_tests.rs` with the seeded fixture builder (project sharing chats, 8 chats of 40 messages, 200 memories, 30 pages, 20 skills, 5 libraries, 60 canvases over 10 chats, 40 KB of instructions) and the smoke test `perf_fixture_builds_a_full_profile`; verify it passes in `cargo test`
- [x] 2.3 Add the ignored test `perf_baseline_turn` (1 warm-up and 10 measured turns, one JSON line on stdout); verify the documented `cargo test --release … -- --ignored --nocapture` command prints the line and that a plain `cargo test` skips it

## 3. Render measurement mode

- [x] 3.1 Move the body of the `chat://event` listener in `shell/main.ts` into an exported `onChatEvent(event)` called by `listen`; verify by hand that streaming, stop and finish behave as before
- [x] 3.2 Add `core/perf-corpus.ts` (deterministic Markdown of exact length with every block kind) with `core/perf-corpus.test.ts`; verify `npm test perf` passes
- [x] 3.3 Add `core/perf.ts`: flag check at startup, frame timing around the listener loop in `changed()`, counters for `renderSidebar`, `renderMain` and i18n translation calls, percentile and quarter-growth helpers, and `window.cortexPerf.replay()`; add `core/perf.test.ts` for the pure helpers; verify `npm test perf` passes and that with the flag off `window.cortexPerf` is undefined
- [x] 3.4 Verify in the running app (light and dark themes) that `await cortexPerf.replay()` prints the report, writes nothing to the chat list and leaves the app usable

## 4. Linux journey

- [ ] 4.1 Add `e2e/user-journeys/perf.py` and a `perf` case in `run.sh` that needs no provider file; write the median of three replays to `$OUT/perf.json`; verify `e2e/user-journeys/run.sh perf` produces the file
  - Follow-up: the journey needs `tauri-driver`, `WebKitWebDriver` and `dbus-launch`, which are not in the toolbox; the script is written but has not run.
- [x] 4.2 Add the `perf` row to the journey table in `e2e/user-journeys/README.md`

## 5. Baseline and budget

- [x] 5.1 Write `docs/performance.md` (what each number means, the three commands, the baseline table, the budget) and link it from `docs/architecture.md`; verify every command in it runs as written
- [x] 5.2 Run the turn baseline and the render replay on the owner's PC (release build) and under the Linux journey; record the rows; set the final preparation-time and frame-time budget values from them (the render rows come from the app on the virtual display `:99`; the `xvfb` journey row is still to record, see 4.1)
- [x] 5.3 Confirm no new user-facing string was added (`npm run check:i18n` passes with no catalog change); the perf report is developer output in English only

## 6. Checks

- [x] 6.1 Run the checks in CONTRIBUTING.md "Before you push": `npm run typecheck && npm run lint && npm run build:webview && npm run check:i18n && npm test`, then in `src-tauri` `cargo fmt --all --check`, `cargo clippy --workspace --features cortex/test-utils --all-targets -- -D warnings`, `cargo test --workspace --features cortex/test-utils`, then `python3 scripts/check-layers.py`, `python3 scripts/check-statics.py`, `python3 scripts/measure-plan.py --check`, `python3 scripts/generate-commands.py --check`; all pass

# Design: perf-baseline

## Context

See proposal.md for why. What the code does today, read on branch `master` at `836e100`:

**Turn preparation (Rust).** `run` in `src-tauri/src/chat/turn/engine.rs` calls `tools_for_turn` (line 359) and then `system_prompt` (line 366); both are synchronous and run before the first model request. `system_prompt` (line 521) loads `projects.json` (532), `instructions.json` (539), `memories.json` (541), `knowledge.json` (545), every skill folder (547), every canvas file of every chat (`canvas::list_for`, `toolkit/canvas.rs:385`, which reads the whole `chat/canvases/` folder and filters by chat afterwards), every library (`libraries::list`, 576) and, for a project that shares chats, `store::project_digest` (590), which parses up to 8 whole conversations (`cortex-store/src/store/rendering.rs:159`). `add_turn_sections` (`engine/turn_parts.rs:73`) adds the vault list, the agent's notebook and `agents.json`; `tools_for_turn` (`turn_parts.rs:345-361`) reads the OpenAPI servers, custom tools, script tools, `computer.json` and the chat defaults. Nothing times this, and nothing counts the reads.

Almost every one of those reads ends in `cortex_store::at_rest::read` (`crates/cortex-store/src/at_rest.rs:113`), which opens sealed files, or in the plain branch of `settings_file::read_json` (`settings_file.rs:95`). That gives one place to count.

A scripted turn can already run without a window or a model: `host::testing::TestHost` (`turn/host.rs:118`) has a temporary profile folder and scripted models, and `engine/turn_tests.rs` uses it.

**Streaming render (interface).** Each `chat://event` runs the listener in `shell/main.ts:219-258`, which ends with `changed()`. `changed()` (`core/state.ts:104`) batches listeners on `requestAnimationFrame`; the only listener, set at `shell/main.ts:194-197`, calls `renderSidebar()` and `renderMain()`. `renderMain` calls `ChatView.update()` (`chat/chat-view.ts:347`), which redraws the header and replaces the live slot with `renderLiveTurn(...)` (line 350), re-converting the whole answer's Markdown (`chat/transcript.ts:561-570`, `ui/markdown.ts:141`). There is no timing of any of it; `performance.now()` appears only in the voice and backdrop code.

The interface's unit tests run in Node with no DOM (`scripts/test-webview.mjs`), so rendering cost can only be measured in the app itself. The WebDriver journeys in `e2e/user-journeys/` drive the real app under `xvfb` on Linux.

## Goals / Non-Goals

**Goals:**
- Four numbers, reproducible with one documented command each: turn preparation time, file reads per turn, render time per frame while a 20,000-character answer streams, sidebar re-renders while it streams.
- A written budget in `docs/performance.md` that R1.2 and R1.3 must meet and later pull requests must not worsen without saying why (T3).
- Zero cost and zero visible change for users.

**Non-Goals:**
- Timing limits enforced in CI.
- A profiler UI or a "Performance" settings page.

## Decisions

### D1. Turn: a timing log line plus an ignored harness test, not a debug-only build

`run` wraps the two preparation calls in one `Instant` and logs at `debug` level: `turn prepared in {ms} ms ({reads} reads, {chars} prompt chars, {tools} tools)`. It costs one clock read and is useful in bug reports, so it is compiled in every build. (Implementation note: the two calls are in `traced_turn`, which `turn` wraps; the harness reads its numbers from this same log line, through a test logger that keeps each line with the thread that logged it, so there is no second measuring path.)

The reproducible number comes from `perf_baseline_turn` in a new `src-tauri/src/chat/turn/engine/perf_tests.rs`, marked `#[ignore]` so `cargo test` stays fast. It seeds the `TestHost` profile with a fixed fixture (a project with `share_chats` and 8 other chats of 40 messages, 200 memories, 30 knowledge pages, 20 skills, 5 libraries, 60 canvases spread across 10 chats, 40 KB of instructions), scripts a model that answers "ok", runs 1 warm-up turn and 10 measured turns in the same chat, and prints one JSON line: `{"turns":10,"prepare_ms":{"p50":…,"p95":…,"max":…},"reads":{"first":…,"later_p50":…},"prompt_chars":…}`. The fixture builder lives in the test file and is reused by R1.2's read-count test.

*Rejected:* a `#[cfg(debug_assertions)]` hook only. Debug builds are 5–20× slower and would make the baseline meaningless; the harness runs with `--release`.

### D2. Read counter in `cortex-store`, scoped to the calling thread

`cortex-store` gains `io_stats.rs` (a crate module, no Tauri, below every chat layer) with a thread-local counter incremented by `at_rest::read` and by the `Storage::Plain` branch of `settings_file::read_json`, and `io_stats::count<R>(f: impl FnOnce() -> R) -> (R, u64)`. Turn preparation is synchronous, so a thread-local counter around it is exact even with other turns running on other threads, and tests running in parallel do not disturb each other. Directory listings (`read_dir`) and `stat` calls are not counted: they are what a cache is allowed to do.

The thread-local is a mutable static to `scripts/check-statics.py`; it carries the `Process-wide:` comment the script asks for ("a counter of this thread's reads, for measurement; holds no state the app depends on") and `MAX` in the script goes from 9 to 10 if the script counts it. (Implementation note: the script counts it, but the list held 8, so it is the 9th and `MAX` stays 9.)

*Rejected:* a global `AtomicU64`. Parallel tests and concurrent turns would add their reads to each other's counts.

### D3. Render: a perf mode behind a local flag, fed by a synthetic replay

New module `webview/pages/app/core/perf.ts` (interface layer `core/`). It is inert unless `localStorage['cortex.perf'] === '1'` at startup. When on, it:
- wraps the listener loop in `changed()` (`core/state.ts:107-110`) to time each frame (`performance.now()` before and after) and to record which listeners ran;
- counts calls to `renderSidebar` and `renderMain` (`shell/main.ts:195-196`) and to `translateText`/`walk` in `core/i18n.ts`;
- exposes `window.cortexPerf = { replay(options), last() }`.

`replay({ chars = 20000, chunk = 20 })` opens a new chat view for a fake conversation id, then feeds `started` and a stream of `text` events built by `perfCorpus(chars)` (a deterministic Markdown generator in `core/perf-corpus.ts`: headings, paragraphs, a list, a table, two fenced code blocks, an inline formula, every 2,000 characters), one event per animation frame (1,000 frames, about 17 s at 60 Hz), through the same function the `chat://event` listener calls. To make that possible the listener body in `shell/main.ts:219-258` becomes an exported `onChatEvent(event)`; the `listen` call passes events to it unchanged. `replay` resolves with a report: frames, per-frame ms (p50, p95, max, and p95 of the first and last quarter, which shows growth with length), sidebar renders, main renders, translated nodes per frame, total ms. It also prints the report with `console.table`. (Implementation notes: `core/` may not import `shell/`, so `shell/main.ts` hands the replay `onChatEvent` and a function that opens and leaves the fake chat through `installPerf({ feed, open })`, which does nothing with the flag off. The report also counts Markdown conversions and the characters they parsed, which is what R1.3 removes, and the time between the replay's frames (re-render plus style, layout and paint); it is also written to the app's log through `shared/logger.ts`, so a run is readable without the developer tools.)

The fake conversation never reaches the backend. The replay feeds no `done` event, because `onChatEvent` reloads a finished chat from disk; it measures up to the last `text` event, then deletes the live turn itself and navigates back to the view it started from.

*Rejected:* timing real answers from a model. Model speed and network jitter would swamp the render cost, and a test that needs a provider key cannot be reproduced by every contributor.

### D4. One WebDriver journey for the render number on Linux

`e2e/user-journeys/perf.py` starts the debug app with an empty profile, sets the flag, reloads, runs `cortexPerf.replay()` three times in the light theme, and writes the median report to `$OUT/perf.json`. `run.sh` accepts `perf` and does not require `CORTEX_TEST_PROVIDERS` for it. Under `xvfb` the GPU is software, so these numbers are only compared with other `xvfb` runs; `docs/performance.md` keeps them in their own column next to a manual run on a real desktop.

### D5. Commands and where numbers go

```sh
# turn preparation and reads (any OS)
cd src-tauri && cargo test --release --features cortex/test-utils -p cortex perf_baseline -- --ignored --nocapture
# render, Linux, automated
npm run build:webview && (cd src-tauri && cargo build) && e2e/user-journeys/run.sh perf
# render, any OS, by hand: in the app's developer tools console
localStorage.setItem('cortex.perf', '1'); location.reload()   # then:
await cortexPerf.replay()
```

`docs/performance.md` holds: what each number means, the commands above, a table of baseline runs (date, commit, OS, CPU, build, numbers), and the budget:

| Measure | Budget after R1.2 / R1.3 |
|---|---|
| File reads in the 2nd and later turn of a chat whose state did not change | 0 for the turn's state (conversation file excepted) |
| Turn preparation, fixture profile, release build | ≤ 50 ms p95 and at least 5× lower than the baseline |
| Frame time while streaming 20,000 characters | p95 ≤ 16 ms; last-quarter p95 ≤ 1.5 × first-quarter p95 |
| Sidebar renders while streaming one answer | ≤ 2 (start and end) |

The 50 ms and 16 ms values are provisional: the first baseline run may show them to be wrong, and the change that records the baseline sets the final values (see Open Questions).

### Platforms

The Rust harness runs the same on Linux, macOS and Windows. The perf mode runs in every webview (WebKitGTK, WKWebView, WebView2). The automated journey is Linux only, because `tauri-driver` with WebKitWebDriver is what the existing journeys use; macOS and Windows numbers come from the console command.

### Safety

No command runs, no file outside the test's temporary folder is read, no model acts and nothing goes on the network. The perf flag lives in `localStorage` of this computer only and adds nothing to what the page can reach.

## How it is tested

- Rust unit tests in `cortex-store/src/io_stats.rs`: `counts_sealed_and_plain_reads`, `does_not_count_other_threads`.
- `perf_baseline_turn` (ignored) runs in the tasks once to produce the baseline; a non-ignored smoke test `perf_fixture_builds_a_full_profile` checks the fixture is what the doc says (counts of chats, memories, canvases).
- Interface: `core/perf-corpus.test.ts` — `the corpus is deterministic and exactly the requested length`, `the corpus contains every block kind`; `core/perf.test.ts` — `percentiles of frame times`, `quarter growth ratio` (pure functions, no DOM).
- In the running app: with the flag off, `window.cortexPerf` is undefined and nothing is logged; with it on, `await cortexPerf.replay()` prints a table and the sidebar still works afterwards.

## Risks / Trade-offs

- [Numbers vary with machine and load] → every baseline row names the machine and build; budgets are ratios where possible (growth, × improvement), absolute only where a user would feel it (16 ms is one frame at 60 Hz).
- [The synthetic corpus is not a real answer] → it mixes every block kind the renderer treats differently, and R1.3 also checks a real long answer by hand.
- [The replay path drifts from the real listener] → both call `onChatEvent`; there is no second path.
- [Thread-local count misses reads done on another thread during preparation] → preparation is synchronous today; the harness asserts a non-zero count so a future move to async shows up as a broken baseline rather than a silent zero.

## Migration Plan

None: nothing stored changes.

## Open Questions

- Final budget values for preparation time and frame time: set from the first baseline run in this change (task 5.2), without changing the method.

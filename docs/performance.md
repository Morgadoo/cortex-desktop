# Performance

What Cortex measures about its own speed, how to reproduce each number, the numbers recorded so
far, and the budget changes are held to. Nothing here runs in CI: CI runners are too noisy for
timing limits. A pull request that makes a measure worse than its budget says why.

Roadmap phase R1 (package R1.1, `perf-baseline`) set this up; R1.2 (`turn-state-cache`) and
R1.3 (`incremental-streaming-render`) are measured against the baseline below.

## R1.12 — Search across 1,000 chats

Run `CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=4 CARGO_PROFILE_DEV_DEBUG=0 cargo test -p cortex-store --lib perf_collection_search -- --ignored --nocapture`
in `src-tauri` (Linux, debug). The chat portion of the December audit saves `audit0` through
`audit999`, each with one 600-byte message (`fixture ` repeated 75 times). Time six calls to
`search_chats` for `audit999`, checking that it alone matches. No IPC or rendering is included.

| Backend time (ms) | December audit | Local scan (`2f217a8c`) | Local FTS5 |
|---|---:|---:|---:|
| First query after saves (target <30) | 245.94 | 184.56 | 4.89 |
| Median of next five | 11.22 | 9.48 | 2.62 |
| Saving all 1,000 chats | — | 80.50 | 282.88 |

The scan built the sidebar and transcript files on the first query. Saves now prepare the rows,
write protected transcripts and update in-memory FTS5, adding about 0.20 ms per fixture save.
The next listing persists the sidebar snapshot. This measures a first query in the saving
process. After restart the store builds FTS5 in the background from the protected text cache;
queries during that build and queries with only short terms still scan. The 30 ms target does
not describe those fallback calls, a missing transcript cache or a query matching every chat.

## The measures

| Measure | What it is |
|---|---|
| **Turn preparation time** | Wall-clock time from choosing a turn's tools to having its fitted system prompt (`tools_for_turn` and `system_prompt` in `src-tauri/src/chat/turn/engine.rs`). It runs before the first model request, so the user waits for it on every message. |
| **Reads per turn** | Files read from disk in that span, counted per thread by `cortex-store/src/io_stats.rs`: every call of `at_rest::read` and of the plain branch of `settings_file::read_json`, a missing file included. Folder listings and `stat` calls do not count. |
| **Frame time while streaming** | Time the page spends re-rendering in one animation frame (the listeners of `changed()` in `core/state.ts`) while a synthetic answer streams, one 20-character piece per frame. The report also gives the time between frames, which adds style, layout and paint. |
| **Sidebar renders while streaming** | Calls of `renderSidebar()` during that answer. The main view's renders, Markdown conversions (and the characters they parsed) and translated text nodes are counted beside it. |

Every app build logs the first two at `debug` level, one line per turn:
`turn prepared in 12.34 ms (56 reads, 7890 prompt chars, 34 tools)`.

## How to reproduce them

**Turn preparation and reads** (any OS; no window, model or network):

```sh
cd src-tauri && cargo test --release --features cortex/test-utils -p cortex perf_baseline -- --ignored --nocapture
```

`perf_baseline_turn` (in `src-tauri/src/chat/turn/engine/perf_tests.rs`) seeds a temporary
profile with a project that shares its chats, 8 other chats of 40 messages in it, 200 memories,
30 knowledge pages, 20 skills, 5 libraries, 60 canvases over 10 chats and 40 KB of standing
instructions; then runs 1 warm-up turn and 10 measured turns in one chat against a scripted model
that answers "ok", and prints one JSON line:

```json
{"turns":10,"prepare_ms":{"p50":…,"p95":…,"max":…,"first":…},"reads":{"first":…,"later_p50":…},"prompt_chars":…,"tools":…}
```

`first` is the warm-up turn (the chat's first). Percentiles are nearest-rank, so with 10 turns
the p95 is the slowest measured turn. The release profile builds with LTO and one codegen unit,
so the first run compiles for a long time.

**Streaming render, by hand** (any OS, in the app's developer tools console):

```js
localStorage.setItem('cortex.perf', '1'); location.reload()   // then:
await cortexPerf.replay()                                       // { chars: 20000, chunk: 20 } by default
await cortexPerf.replay({ tps: 80 })                            // on a clock: 80 tokens a second
await cortexPerf.replay({ tps: 80, bursty: true })              // the same rate in 100-character bursts
await cortexPerf.replay({ parallel: 4 })                        // with four chats answering beside it
localStorage.removeItem('cortex.perf'); location.reload()      // when done
```

By default one piece goes per frame; with `tps` the pieces (four characters, or 100 with `bursty`)
go on a clock, as a model sends them, and the reveal pacer (`chat/reveal-pacer.ts`) shows them at
its own pace. The report adds `frameGapMs`, the time between every animation frame of the replay
(16.7 ms at 60 Hz; a longer gap is a dropped frame), and `lagMs`, how long received text waited
before it showed.

With `parallel`, that many fake chats are listed in the sidebar and answer at the same time: each
gets a `started` event and one piece of text per frame, so the sidebar shows them working (their
running mark) while the open chat streams. They are removed when the replay ends.

The replay opens a chat that exists only in the page, streams a deterministic 20,000-character
Markdown answer (`core/perf-corpus.ts`: headings, paragraphs, a list, a table, two code blocks and
a formula in every 2,000 characters) through `onChatEvent`, the handler every real `chat://event`
goes through, then goes back to the view it started from. No model is called, nothing is written
to disk and no request leaves the computer. The report is printed with `console.table` and written
to the app's log file as a `[Cortex perf] {…}` line. (WebKitGTK's console shows a pending promise or `undefined` for
the `await` line at once; the table follows about 30 seconds later.) Without the flag, none of this code runs and
`window.cortexPerf` does not exist.

**Streaming render, automated** (Linux; needs what the user journeys need: `xvfb-run`,
`dbus-launch`, `WebKitWebDriver`, `tauri-driver` and Python's `selenium`):

```sh
npm run build:webview && (cd src-tauri && cargo build) && e2e/user-journeys/run.sh perf
```

It starts the debug app with an empty profile under `xvfb`, runs the replay three times in the
light theme, and writes every run and their median to `e2e/user-journeys/out/perf.json`. `xvfb`
renders in software, so compare these numbers only with other `xvfb` runs.

## Baseline

Recorded on 2026-12-16 at commit `cdec85b` (branch `feat/perf-baseline`, on `b0093ae`). Machine:
Intel Core Ultra 7 265H (16 threads), 30 GB, Fedora 45 (Linux 7.3.8), rustc 1.100.1, WebKitGTK
2.54.3. Other builds were running on the machine; the load average at each run is noted, and
the quiet runs (1-minute load under 3) are the baseline.

### Turn preparation (fixture profile, release build)

Each run is one `perf_baseline_turn` process (1 warm-up and 10 measured turns); five runs, and
the row gives the median of each column across them. The profile is in a temporary folder, so
every read is served from the page cache: the time is CPU (parsing, sealing checks, prompt
assembly), not disk.

| Runs | Load (1 min) | p50 ms | p95 ms | max ms | First turn ms | Reads, first turn | Reads, later turns (median) | Prompt chars | Tools |
|---|---|---|---|---|---|---|---|---|---|
| 5, quiet (03:00 UTC) | 2.1–2.7 | **9.9** (9.6–10.7) | **12.6** (12.2–14.6) | 12.6 | 30.2 (29.0–31.8) | **144** | **135** | 75,877 | 31 |
| 7, busy (02:45 UTC) | 5.2–11.0 | 17.7 (9.8–28.6) | 21.3 (13.5–67.7) | 21.3 | 55.9 | 144 | 135 | 75,877 | 31 |
| After R1.2, 5, quiet (05:34 UTC) | 2.9–3.1 | **1.74** (1.70–1.77) | **2.30** (2.14–2.49) | 2.30 | 30.3 (28.8–31.8) | **107** | **0** | 75,920 | 31 |
| After R1.2, 5, busy (05:08 UTC) | 21.5 | 2.14 (2.13–2.42) | 3.03 (2.91–5.93) | 3.03 | 46.0 (43.2–58.6) | 107 | 0 | 75,920 | 31 |
| After R1.2 on the artifact store, 1, busy (06:13 UTC) | 14.8 | 1.87 | 2.65 | 2.65 | 34.4 | 125 | 0 | 75,920 | 31 |
| On master 6171cf1 (R1 and most of R2), 5, busy (07:20 UTC) | ≈12 | **1.80** (1.71–1.81) | **2.50** (2.06–2.85) | 2.50 | 29.97 (28.7–34.6) | 125 | **0** | 75,920 | 31 |

These rows predate R1.4: on master the timed span also covers `turn_scope` (the session scope,
which reads the chat's task and the workbench settings), so a rerun there may read a few more files.
Reads do not change between turns of an unchanged chat (135 every time): nothing is kept
between turns. For scale, a debug build with the owner's small real profile logged
`turn prepared in 326.69 ms (17 reads, 4402 prompt chars, 39 tools)` for a new chat on :99.

The "After R1.2" rows are the same test and method on `feat/turn-state-cache` (the quiet row at
ce073ab, the busy row one commit earlier, while other builds used the machine). A later turn of
an unchanged chat reads no state file: 0, against 135. The first turn reads fewer files too
(107), as the project digest comes from the conversation index instead of 8 conversation files.
Since R4.2 the sibling chats' cards take the digest's place and come from the same index, so
they too open no sibling conversation file.
The prompt is the same as before the change: the branch base (ac27a95, after R1.4) also gives
75,920 chars, with 145 reads in the first turn and 136 in later ones. The time left is ranking
(BM25 over the cached indexes), the prompt itself and the tool list; see the turn-state-cache
design (D5). On :99 a debug build with the owner's profile logged
`turn prepared in 79.43 ms (14 reads, …)` for the first turn after start and `6.67 ms (0 reads,
…)` for the next; after the profile name was changed in Settings, the next turn read 1 file and
the model used the new name. The last row is one run after rebasing onto master, where canvases
moved to the artifact store (a manifest and blobs per canvas, so the first turn reads 125 files);
it ran while other agents' builds kept the load near 15, and no quiet window came.

**With the entries of a project that follow their chats** (`project-entries-follow-their-chat`), recorded on
2027-01-01 with the command above (`perf_baseline_project_entries`), before and after the change. The
project has 200 decisions and 30 notebook sections from 100 chats that are all there, or "mixed": of
every ten, two are in "Recently deleted", one is gone for good and two refer to an artifact. Three runs of
10 measured turns each; the row gives the median of each column. Other builds were running (1-minute load
5 to 9), so compare the rows with each other and not with the budget.

| Case | p50 ms, before → after | p95 ms, before → after | First turn, ms | Reads, first turn | Reads, later turns |
|---|---|---|---|---|---|
| No entries | 3.36 → 3.65 | 3.61 → 4.70 | 61.4 → 66.1 | 153 → 153 | 0 → 0 |
| All chats there | 4.92 → 5.23 | 5.94 → 5.93 | 35.9 → 35.3 | 264 → 264 | 0 → 0 |
| Mixed | 5.29 → 6.61 | 5.94 → 7.25 | 32.0 → 33.5 | 254 → 305 | 0 → 0 |

The case without entries does nothing new, so its 0.3 ms is the noise of these runs. A later turn still
reads no file. Chats that are deleted or refer to an artifact cost about 1.3 ms a turn, for checking that
their files have not changed, and 51 more files in the first turn.

**With a connected folder of 2,000 notes** (`notes-and-marks-for-project-entries`), recorded on 2027-01-02
with the command above (`perf_baseline_notes`), before and after the change. The project has 170 decisions
and 30 notebook sections from 50 chats, which are all confidential or all open, and a notebook of 1 or 200
versions. "First" is the first call after a start, "later" the median of the ten after it. Each number is
the middle one of three runs, in ms.

| Call | Case | Model | First, before → after | Later, before → after |
|---|---|---|---|---|
| `search_project` | No entries | elsewhere | 101 → 100 | 87 → 87 |
| `search_project` | No entries | here | 91 → 87 | 90 → 90 |
| `search_project` | Nothing confidential | elsewhere | 113 → 108 | 109 → 98 |
| `search_project` | Nothing confidential | here | 105 → 93 | 104 → 93 |
| `search_project` | All confidential | elsewhere | 108 → 138 | 109 → 147 |
| `search_project` | All confidential | here | 109 → 110 | 111 → 99 |
| `search_project` | Nothing confidential, 200 versions | elsewhere | 122 → 160 | 124 → 108 |
| `search_project` | Nothing confidential, 200 versions | here | 119 → 146 | 123 → 104 |
| `search_project` | All confidential, 200 versions | elsewhere | 120 → 265 | 122 → 224 |
| `search_project` | All confidential, 200 versions | here | 207 → 162 | 176 → 125 |
| `rules_check` | No entries | elsewhere | 16 → 24 | 14 → 30 |
| `rules_check` | No entries | here | 13 → 29 | 14 → 25 |
| `rules_check` | Nothing confidential | elsewhere | 14 → 29 | 14 → 27 |
| `rules_check` | Nothing confidential | here | 13 → 27 | 13 → 27 |
| `rules_check` | All confidential | elsewhere | 14 → 91 | 14 → 82 |
| `rules_check` | All confidential | here | 14 → 23 | 18 → 21 |
| `rules_check` | Nothing confidential, 200 versions | elsewhere | 23 → 75 | 22 → 37 |
| `rules_check` | Nothing confidential, 200 versions | here | 19 → 75 | 18 → 38 |
| `rules_check` | All confidential, 200 versions | elsewhere | 21 → 233 | 19 → 185 |
| `rules_check` | All confidential, 200 versions | here | 18 → 76 | 17 → 38 |

Other builds were running, and more of them in the runs before the change (1-minute load 16 to 20) than in
those after it (8 to 9), so a small difference says nothing, and the rise can be larger than it looks.
While something is confidential, every note is compared for a model elsewhere with what the saved versions
say, also those of 200 versions. The first call after a start reads them all: 929 files instead of 125 in a
search. A later one reads none of them again.

### Streaming render (20,000 characters, 20 per frame)

The owner's profile (3 conversations, 1 project, interface in Portuguese), debug build, light
theme, on the virtual display `:99` (Xvfb, 1440×900, software rendering), with the developer
tools open in their own window. Five replays; the row gives the median of each field, with the
range. WebKit rounds `performance.now()` to whole milliseconds, so frame times are integers.

| Runs | Load (1 min) | Frames | Re-render p50 ms | p95 ms | max ms | First-quarter p95 | Last-quarter p95 | Growth | Frame interval p50 / p95 ms | Sidebar renders | Main renders | Markdown conversions | Characters parsed | Translated nodes per frame |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 5, light (02:52–02:55 UTC) | 3.0–6.5 | 1001 | **8** (7–8) | **12** (11–14) | 23 (21–27) | 6 (5–6) | 14 (14–18) | **2.8** (2.3–3.0) | 30 / 39 | **1001** | 1001 | **1000** | **10,010,000** | 28 |

One more replay in the dark theme gave the same counts and a re-render p95 of 19 ms. Every
streamed piece redraws the sidebar and the whole main view, re-converts the whole answer's
Markdown (500 times its length in all) and re-translates 28 interface nodes; the re-render
time nearly triples from the first quarter of the answer to the last.

**After R1.3** (`incremental-streaming-render`), recorded on 2026-12-16 on branch
`feat/incremental-streaming-render` (on `ac27a95`), same machine, profile, build type, display
and method (developer tools in their own window). The machine was busier than for the baseline
(other agents building): the 1-minute load was 3.2–10.0.

| Runs | Load (1 min) | Frames | Re-render p50 ms | p95 ms | max ms | First-quarter p95 | Last-quarter p95 | Growth | Frame interval p50 / p95 ms | Sidebar renders | Main renders | Markdown conversions | Characters parsed | Translated nodes per frame |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 5, light (03:26–03:30 UTC) | 3.2–10.0 | 1001 | **1** (1) | **1** (1–2) | 6 (4–7) | 2 (1–2) | 1 (1–2) | **1.0** (0.5–1.0) | 17 / 29 | **1** | 1 | 1073 | **350,344** | **0.03** |
| 2, dark (03:31 UTC) | 6–8 | 1001 | 1 | 1 | 5–6 | 1–2 | 1 | 0.5–1.0 | 17 / 28–31 | 1 | 1 | 1073 | 350,344 | 0.03 |

A streaming frame now patches only the live turn: the sidebar and the main view are drawn once,
when the turn starts (the replay ends before the turn would, so the second render at the end is
not in the count). Each frame converts again only the Markdown block that grew, 17.5 times the
answer's length in all instead of 500, and translation no longer walks the answer's new nodes.
With frames of 1–2 ms, WebKit's whole-millisecond clock makes the growth ratio coarse: it moves
between 0.5 and 1.0 from run to run, and does not rise with the answer's length. The time between
frames (17 ms median, from 30) is now mostly software painting on `xvfb`.

**With the activity loaders** (`activity-loaders`, R1.9), recorded on 2026-12-18 on branch
`feat/activity-loaders`: the debug build of master (`a65a0461`, the old `.dots`) against the branch
(Deriva on the shared animation clock), interleaved, three rounds each, driven by `tauri-driver` on
a private `xvfb` display with a fresh profile. Each round replays at 20 characters a frame alone,
then with four chats answering beside it (`parallel: 4`, each showing its working loader in the
sidebar), then at 80 tokens a second with four beside. Medians of the p95 of the nine runs per
row; the machine was shared with other builds (1-minute load 3–29).

| Build | Pace | Re-render p95 ms | Frame gap p95 ms | Sidebar renders |
|---|---|---|---|---|
| master | 20 chars a frame | 7 | 18 | 1 |
| master | 20 chars a frame, 4 beside | 8 | 18 | 1 |
| master | 80 tok/s, 4 beside | 6 | 18 | 1 |
| loaders | 20 chars a frame | 7 | 18 | 1 |
| loaders | 20 chars a frame, 4 beside | 7 | 18 | 1 |
| loaders | 80 tok/s, 4 beside | 6 | 18 | 1 |

No difference beyond the noise: the loaders' clock writes a few attributes per visible loader
each frame and does not run when none is on screen.

On 20 December, the automated Linux journey (`run.sh perf`, empty profile under `xvfb`)
timed out after 180 s with Settings covering the answer. Closing Settings after reload gave
three completed replays, median 39.15 s under compiler load: frame p50/p95 4/7 ms, frame gap
p95 70 ms, quarter growth 1.33, one sidebar render and 353,308 Markdown characters. The frame
p95 exceeds budget. This is a measurement setup correction; no production streaming code changed.

## December 20 audit: vault

From `src-tauri`, run `cargo test --release -p cortex-vault --lib perf_vault_index -- --ignored --nocapture`.
Linux, shared build load, median of five observations per operation.
5,000 short Markdown files, fresh index each iteration, warm filesystem. Timers exclude seeding,
the edit itself and watcher debounce. Reconciliation receives one dirty path. The final independent
rewrite isolates persistence and checks identical JSON bytes. Compare the same fixture with the
original direct writer and a buffered writer flushed before atomic replacement.

| Operation | Direct ms | Buffered ms | Speedup |
|---|---:|---:|---:|
| Open and index | 989.00 | 58.31 | 17.0× |
| Reconcile one edit | 985.93 | 24.55 | 40.2× |
| Persist alone | 933.24 | 7.59 | 123× |

## December 20 audit: Projects

`projectRows` alone, Node 22.23.4, esbuild Node bundle, `performance.now()` median of 31
calls after four warm-ups. Create 200 projects with decimal string IDs, names `Project <id>`,
empty instructions, no assigned agents and one shared repository. Give each one visible chat
dated January 1 and a matching attributed code task dated February 1, 2026. No overview,
empty query, recent first, English. Assert one chat per row and February activity (January
when omitting code tasks). The per-call project and attribution maps cut **16.29 to 1.28 ms**
with 200 tasks and **0.70 to 0.27 ms** without tasks. The shared repository stresses the
inner scan. This excludes DOM work, IPC and paint.

## Activity and Projects refreshes (R1.14, December 20)

The audit measured navigation to a new page. The 40 ms refresh target applies to an
already mounted list. These measurements separate the two operations because the router
constructs a new page on entry and calls `update()` on subsequent state changes.

| 200 visible rows, one edit | Before median (range) | After median (range) | Nodes retained before → after |
|---|---:|---:|---:|
| Activity | 17 ms (15–49) | 2 ms (1–5) | 0 → 199 |
| Projects | 26 ms (17–38) | 1 ms (1–2) | 0 → 199 |

To reproduce, bundle the page classes and `core/state` with esbuild in a WebKitGTK
4.1 window under Xvfb (1280 × 840). Seed 200 projects with one recent empty agent chat
each, timestamps one second apart, no code tasks, and a pinned loose chat containing 500
alternating user and assistant messages (`Item <index> ` followed by `sample text ` 25 times).
Use an agent ID without a matching agent so the Activity title comes from the chat.
Mount one page at a time. Change the newest chat title or project name to a different
string each time. Time just `page.update()` with `performance.now()` for 13 iterations,
discard the first three and compare row references before and after each call outside
the timer. This includes model preparation and DOM changes, excluding IPC, CSS and paint.

For the audit's navigation measure, seed the same data in two fresh journey profiles
using `projects.py`'s JSON format and `common.connect(skip=False)`. In each Linux debug
build without debug symbols, dismiss setup, open the pinned chat, then Projects, Agents
and Activity. Repeat three times, requesting `chat_list_conversations` between cycles.
Time each click through one animation frame after the expected 200 rows appear.

| Page entry | December 20 audit median | Local before (ms) | Local after (ms) | Local median change |
|---|---:|---|---|---:|
| Activity | 179 ms | 157 / 83 / 97 | 111 / 72 / 85 | 97 → 85 ms |
| Projects | 274 ms | 251 / 149 / 160 | 185 / 133 / 144 | 160 → 144 ms |

All measured one-row refreshes finished below 40 ms after the change. Page entry still
exceeds 40 ms and includes initial creation of every row, IPC and frame scheduling.
The three navigation samples per build are sensitive to machine load.
## R1.13 startup

The December 20 audit reported 2,149 ms including the driver and 4,015,475 bytes for
the main IIFE. The comparison here rebuilds the baseline from `1af40a4ea`.
`npm run build:webview` follows static imports from `app.js`, counts each dependency
once and rejects missing or external imports and eager secondary pages. The entry
alone understates the cost of the module build.

| Measure | Before | After |
|---|---:|---:|
| Entry bytes | 4,026,429 | 318,974 |
| Initial JS bytes | 4,026,429 | 2,133,928 |
| Initial modules/scripts | 1 | 30 |
| Entry syntax check | 42.27 ms | 3.77 ms |
| Initial graph syntax check | 42.27 ms | 23.95 ms |
| First shell frame from navigation | 551 ms | 358 ms |
| Welcome button frame from navigation | 648 ms | 467 ms |
| Usable including driver (audit boundary) | 1,561 ms | 1,415 ms |

The table is the comparison of December 20. On December 22, with the later merges
in, `npm run build:webview` reports 343,426 entry bytes and 2,246,457 initial bytes
in 33 modules. These are sizes printed by the build, not a new timing measurement;
the times in the table were not repeated.

Syntax: read each file once, then time `jsc_context_check_syntax` with a monotonic
clock in a fresh JavaScriptCoreGTK 2.54.3 context per file, script mode before and
module mode after. Median of eleven passes, summing calls within each pass. This
excludes loading, compilation during execution, layout and the cost of module requests.

Launch: Linux debug binaries without debug symbols, Xvfb, WebKitGTK, 1280×840.
`e2e/user-journeys/run.sh startup` creates 200 projects with one recent agent chat
each and a pinned 500-message chat. Time from before `connect(skip=False)` to one
animation frame after detecting the welcome button, including WebDriver, sizing and
sidebar polling. For browser-only times, load a temporary local script before the
entry in both builds: observe body subtree insertions, disconnect each observer at
the first `.main > .home` or `.welcome-top button` respectively, and mark `shell`
or `welcome` in the next `requestAnimationFrame`. These are frame opportunities from
navigation, not physical display timestamps. The probe is absent from shipped builds.

Medians of three fresh profiles per version, alternating pair order (before/after,
after/before, before/after) on warm OS caches. Shell: 511/551/600 vs 354/460/358 ms;
welcome: 648/593/752 vs 465/600/467 ms; including driver: 1,561/1,590/1,487 vs
1,415/1,507/1,221 ms. Scheduling and polling varied, so the 9% end-to-end difference
is indicative. The 47% reduction in initial JavaScript is independent of machine load.
First navigation now pays for local imports, including the Notes editor in Library.
The journey also exercises the Whiteboard gallery filter; this revision has no
standalone Whiteboard page.

## Budget

| Measure | Budget after R1.2 / R1.3 |
|---|---|
| File reads in the 2nd and later turn of a chat whose state did not change | 0 for the turn's state (the conversation file excepted); baseline 135 |
| Turn preparation, fixture profile, release build, quiet machine | p95 ≤ 2.5 ms: 5× lower than the 12.6 ms baseline |
| Re-render time per frame while streaming 20,000 characters (`:99` or `xvfb`) | p95 ≤ 4 ms (baseline 12 ms), and last-quarter p95 ≤ 1.5 × first-quarter p95 (baseline 2.8 ×); after R1.3: p95 1 ms, growth 0.5–1.0 |
| Markdown characters parsed while streaming one 20,000-character answer | ≤ 50 × the answer's length (1,000,000); baseline 500 ×; after R1.3: 17.5 × |
| Sidebar renders while streaming one answer | ≤ 2 (start and end); baseline 1001; after R1.3: 1 |

The design proposed ≤ 50 ms for turn preparation and ≤ 16 ms per frame as provisional values.
The baseline is already under both on this machine, so they would not hold R1.2 and R1.3 to
anything; the values above come from the baseline instead, with the method unchanged. Re-render
time is the page's own work in a frame; the time between frames on `xvfb` also counts software
painting and is reported, not budgeted, until a real-desktop run is recorded.

## R1.11 — opening 500 messages

Run `e2e/user-journeys/run.sh history` with the debug desktop build. Repeat with
`HISTORY_BYTES=1` to measure response bodies separately. To compare an older build, set
`CORTEX_APP` to that binary and `HISTORY_BASELINE=1` to skip the checks specific to windowing.
The runner uses a disposable profile, Xvfb, a private session bus and the test keyring.
No provider is needed.

The fixture follows the December 20 audit: 200 projects with a recent empty agent chat each,
plus a pinned chat with 500 alternating messages (`Item <index> ` and 25 copies of `sample text `).
After setup, measure from the sidebar click until one animation frame after turns appear, then
visit Projects, Agents, Activity and Chat. Repeat three times. Sample RSS two seconds after setup
and two seconds after the first open. Sum the desktop, WebKit network and web processes in the
driver's process group; shared pages can count twice. The separate fetch run measures cloned
response body bytes for `chat_get_conversation`, excluding headers.

| Metric | December audit | Local baseline | R1.11 |
|---|---:|---:|---:|
| Click to first frame, ms (three runs) | 1,058 / 448 / 835 | 265 / 247 / 218 | 155 / 67 / 72 |
| Median, ms | 835 | 247 | 72 |
| Idle → open RSS, KiB | 555,004 → 609,948 | 591,184 → 645,512 | 579,172 → 590,784 |
| RSS increase, KiB | 54,944 | 54,328 | 11,612 |
| Response bytes per open | 199,418 | 199,414 | 24,347 |
| Mounted turns on opening | 500 | 500 | 15 |

The paired local runs give a 71% lower median and an 88% smaller response. All three
windowed opens finished below 200 ms. The local baseline was faster than the original audit;
the comparison uses the same local harness on both builds. These are Linux debug runs with
warm caches and variable concurrent build load. The first page carries 60 turns; earlier pages
are read on demand. The store still parses the saved file on each read. A full search can
therefore cost more than a single full read. Printing and multi-select temporarily mount all turns.

After separating the history controller from the live view, a confirmation run measured
125 / 86 / 82 ms (median 86 ms), 15 mounted turns and 24,347 bytes per response. RSS was
612,520 → 615,212 KiB. The different idle readings illustrate why the single RSS samples
should be treated as observations rather than a fixed memory saving.

## Performance in the profile menu

The last 7 or 30 days include requests started on this computer. Only top-level requests with a measured split contribute time. The engine already merges simultaneous waits. Each request gives its remaining milliseconds to approval waits, service retries, model attempts and tool batches in that order. Other is the remainder. Missing clocks and external programs are excluded from the split. Worker calls contribute usage without adding their elapsed time again.

Tool times exclude approval and use completed calls, including failures. Medians use nearest rank. Model replies include successful internal calls. First output includes thinking. Steps show completion times. Only known costs count; estimates and ambiguous old zeroes are unpriced. The separate monthly breakdown keeps the full usage of chats active this UTC month, grouped by last model and agent.

The ignored `performance::tests::thirty_days` fixture measures 1,800 requests with eight model and fifteen tool calls each. A local debug run took 388 ms to read and group them and 450 ms including JSON serialization.

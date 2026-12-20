# Cortex Desktop performance audit · 20 December 2026

R1.10. Ranked by observed impact, frequency and confidence. Times are local Linux
observations under shared compiler load. **≥5×** marks a measured complete operation;
component improvements are labelled separately. Unimplemented targets need a new paired run.
Paths below are relative to `src-tauri/` for Rust and `webview/pages/app/` for TypeScript.

| Area | Finding (file:line) | Measured cost now | Expected after | Effort S/M/L | Risk | Proper fix |
|---|---|---|---|---|---|---|
| 1. Vault edits **≥5×** | `crates/cortex-vault/src/lib.rs:122` writes individual JSON fragments directly to a temporary file | 985.93 ms for one dirty path among 5,000 | **24.55 ms measured, 40.2×** | S | Low | Buffered writes and explicit flush before replacement; preserve full reconciliation and propagate errors. |
| 2. Vault opening **≥5×** | `crates/cortex-vault/src/lib.rs:114` also pays the entire persistence cost on first scan | 989.00 ms including parsing; standalone rewrite 933.24 ms | **58.31 ms measured, 17.0×** | S | Low | Same fix as #1. Keep file hashes and symlink checks. Do not add these two savings together. |
| 3. Long chats | `chat/chat-view.ts:211` builds every turn and looks up versions per turn | 835 ms for 500 messages; +53.7 MiB RSS on first open | Bound initial DOM to viewport plus overscan | L | High | R1.11: window by stable turn index; preserve selection, search, branch controls, scroll anchors and screen-reader access. |
| 4. Startup | `shell/main.ts:535` loads skills, agents, live runs and models in successive stages | 2.15 s fresh process including driver overhead | Shorten the critical path | L | Medium | R1.13: time each dependency, overlap independent loads and defer secondary views. Preserve first-run and deep-link ordering. |
| 5. Bundle | `scripts/build-webview.mjs:121` builds one main IIFE, including inactive pages | 4,015,475 B; 102.11 ms syntax check | Smaller entry bundle | L | Medium | R1.13: split at infrequently used page boundaries with packaged offline chunks and CSP tests. |
| 6. History IPC | `src/chat/commands/conversations_commands.rs:31` synchronously loads and converts the whole conversation | 199,418 B per open | First page only | L | High | R1.11: page the view off the UI thread, retain revision and running state across reads. |
| 7. Projects | `pages/project-browser.ts:6` previously scanned chats for each project and again per matching task | 16.29 ms for shared-repository row preparation | **1.28 ms measured, 12.7× component** | S | Low | Group visible chats and identify conflicting ownership once per call. No cache invalidation or new persistent state. |
| 8. Chat search | `crates/cortex-store/src/index.rs:470` reads and lowercases each eligible transcript; fallback repeats for each word at :528 | 245.94 ms first, 11.22 ms warm; 1,000 text reads per full pass | Read candidate hits only | L | High | R1.12: a protected local candidate index with exact verification and invalidation on edit, deletion and privacy changes. |
| 9. Activity | `pages/activity.ts:253` builds the groups again and recreates row nodes; `pages/activity-model.ts:191` linearly finds related records | 179 ms for 200 completed rows | Update affected rows only | M | Medium | R1.14: key rows by stable identity, preserve focus, elapsed times and group transitions. |
| 10. Project list | `pages/projects.ts:83` serializes rows to detect changes; :94 creates all visible nodes when the key changes | 274 ms for 200 project rows | Avoid rebuilding unchanged rows | M | Medium | R1.14: compare visible fields and reuse rows, updating locale, order and relative time independently. |

## Measurements and interpretation

See [performance.md](performance.md#december-20-audit-vault) for the paired fixtures, reproduction
steps and scope. No owner profile, external provider or network search was used. `cargo flamegraph`
was unavailable; timings use operation boundaries and an independent persistence span. Background
builds varied, so small differences should be rechecked on an idle system.

### Release size

Linux x86-64 default features, `cargo build --release --bin cortex-desktop` in `src-tauri`
after building the webview: `stat -c %s target/release/cortex-desktop` reported 132,974,552 B
(126.81 MiB). This is the executable including embedded assets, before installer compression.

### Webview

`npm run build:webview` produced 12,751,257 bytes of JavaScript including secondary windows
and optional vendors. `dist/index.html:13` loads only `scripts/app.js` (4,014,911 B before,
4,015,475 B after). For each output read bytes once and call JavaScriptCoreGTK 2.54.3
`jsc_context_check_syntax` eleven times in fresh contexts, timing only the call with a monotonic
clock. Use module mode for noVNC and script mode elsewhere. All returned success. Median ms:
app 102.11, dictate 1.28, record 0.08, search 0.46, theme 0.23; optional Mermaid 89.16,
Marp 48.92, editor 15.43, noVNC 9.51, D3 9.10, Chart 5.71. These isolate parsing; they exclude
execution, bytecode caching and layout. Optional vendor times do not belong in startup totals.

### Window and IPC

Linux debug build without debug symbols, WebKitGTK under Xvfb, 1280×840. Use the journey
`common.connect(skip=False)` with an isolated session bus and the `projects.py` seed format:
200 projects each with one recent empty agent chat, plus a pinned loose chat with 500 alternating
user and assistant text messages (`Item <index> ` and 25 repetitions of `sample text `).
Start timing before connecting and finish one frame after the welcome button appears. Across
three fresh profiles: 2,551 / 1,633 / 2,149 ms. This includes WebDriver handshake, window sizing
and sidebar polling, so it is an upper bound on first interaction, with warm OS caches.

Dismiss setup and sample after two seconds, then two seconds after the first open. First run
RSS in KiB (desktop + WebKit network + web process): 314,200 + 53,320 + 187,484 = 555,004 idle;
314,080 + 53,324 + 242,544 = 609,948 open. Summing RSS double counts shared pages. Excludes
drivers and image helpers. Time from click to one animation frame after the expected node count
appears. Repeat chat → Projects → Agents → Activity → Chat three times, refreshing summaries
after each cycle. Chat `.turn`: 1,058 / 448 / 835 ms; `.projects-page .project-row`: 321 / 274 /
264 ms; `.activity-row`: 263 / 135 / 179 ms. These include IPC and scheduling. The fixture has
no code tasks; the separate shared-repository benchmark stresses attribution.

On a separate three-cycle run, wrap `window.fetch` after setup and count only `chat_` command
bodies (`Blob.size` for requests and cloned response `arrayBuffer().byteLength`), excluding
headers. Retain counts and byte totals only. Top ten by calls, breaking ties by response bytes;
this is local workload frequency, with no production telemetry. Mean bytes per call:

| Command | Calls | Request B | Response B |
|---|---:|---:|---:|
| chat_model_profiles | 6 | 2 | 827 |
| chat_tasks_overview | 6 | 2 | 63 |
| chat_list_tasks | 6 | 2 | 2 |
| chat_task_calendar | 6 | 67 | 2 |
| chat_get_conversation | 3 | 14 | 199418 |
| chat_list_conversations | 3 | 2 | 78618 |
| chat_agent_templates | 3 | 2 | 6043 |
| chat_activity_month | 3 | 38 | 107 |
| chat_agent_spend | 3 | 2 | 85 |
| chat_calendar_today | 3 | 86 | 66 |

### Search

Run `cargo test -p cortex --lib perf_collection_search -- --ignored --nocapture` from
`src-tauri` (debug, symbols disabled). Search `audit999` separately in the open vault's
1,000 note paths and the 1,000 conversation titles and 600-byte messages. Assert exactly
one correct hit in each. Initial calls took 1.70 and 245.94 ms respectively, then medians
of five were 0.467 and 11.22 ms. The vault is indexed before this timer; first chat search
includes building the derived text index. These are backend calls without IPC or rendering.

### Turn preparation

Run the release `perf_baseline` command in [performance.md](performance.md#how-to-reproduce-them).
One scripted process, first turn 72.29 ms and 152 reads; ten later turns p50 20.64 ms,
p95/max 44.77 ms, median zero reads, 75,754 prompt characters, 42 tools. This exceeds
the quiet-machine 2.5 ms reference under shared build load. The span includes tool selection
and prompt fitting (`src/chat/turn/engine.rs:361–383`). Three further runs at one-minute load
27–33 had p50 29.33–35.11 ms and p95 70.41–272.36 ms with unchanged read counts. Zero median reads argues against
more disk caching for this fixture. Separate CPU ranking and tool preparation before changing either.

### Streaming

The first stock journey timed out at 180 seconds with Settings covering the chat after reload
(`shell/main.ts:581`). Dismiss the dialog before `cortexPerf.replay()` on a disposable profile.
Three visible-answer runs of 20,000 characters, 20 per frame, under compiler load: median frame
p50/p95 4/7 ms, gap p95 69 ms, 1,005 frames, one sidebar and one main render, 1,080 Markdown
conversions and 353,559 characters parsed. The frame p95 and quarter growth (1.75) exceed the
4 ms and 1.5 budgets. The parse and sidebar counts pass. Repeat under quiet load before assigning
the gap to script, layout or software painting. No threshold was changed. The corrected stock
journey independently reproduced 4/7 ms and one sidebar render, with growth 1.33 and gap p95
70 ms; see [performance.md](performance.md#streaming-render-20000-characters-20-per-frame).
A diagnostic run of the original journey with compositing disabled had gap p95 249 ms and
frame p95 8 ms; its different rendering mode and overlay make it unsuitable for comparison.

### Further inspection

- `shell/main.ts:383` separates full and live updates. `chat/stream-text.ts` retains stable blocks
  and reparses the growing tail. `chat/chat-view.ts` reads prompt bounds for scrolling; a pass
  over visible prompts scales with history. No forced-layout trace established thrashing.
- `crates/cortex-store/src/index.rs:262` uses linear membership per key after deletions;
  :289 clones summaries before sorting. The unchanged search fixture does not exercise deletion.
  `src/chat/commands/vault_commands.rs:141` holds the session lock while folding paths and
  cloning matching paths and tags. Profile lock contention during concurrent writes before moving work.
- `crates/cortex-traces/src/lib.rs:85,146` already indexes timestamps and enables WAL.
  `attribution.rs:125` batches writes with cached statements. `queries.rs:101,115` prepares
  per-run lookups separately. Inspect query plans on a large trace database before adding composite
  indexes; the chat and note searches above are file based.
- `src/chat/grounding/embeddings.rs:646` does keyword retrieval before optional semantic work,
  then fuses and conditionally reranks. Passage clones at :390 and :459 warrant allocation
  measurements with a configured local model. Preserve provider gates and keyword fallback.
  No inference speedup is inferred from local text search.

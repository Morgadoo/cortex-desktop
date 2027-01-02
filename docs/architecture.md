# How Cortex Desktop is built

A map of the code for anyone changing it: what each part is for, which way dependencies may
point, where data lives, and the steps for the common changes. For what the app does, see the
[README](../README.md); for why the code is shaped this way, see the
[review](codebase-improvements.md) and its [plan](codebase-improvements-plan.md).

## What the shape is for

Cortex is a personal AI system that runs on the user's own computer and grows with them. Most of
what it learns is data it keeps: memories, knowledge pages, skills it saves, agents and their
notebooks, tools it writes and has approved, scheduled tasks, and traces of every run that evals
and the lifecycle job read to decide what to keep. The architecture follows from that:

- **The user owns the data.** Everything lives in one folder on their computer, in documented
  JSON files, optionally encrypted; keys live in the OS keychain. Nothing needs a server.
- **Growth is data, not code.** A new skill, agent, workflow, tool or connector is a file the app
  reads, not a build. The code is the engine that runs them, kept small and predictable.
- **Every model and tool goes through one loop and one gate.** Approvals, privacy filtering,
  hooks, traces and budgets apply whether a turn comes from the window, the terminal, a
  scheduled task, a chat platform or the local API.
- **The core does not need a window.** The agent loop and its decisions are in crates with no
  Tauri dependency, so other front ends and tests reuse them.

## The pieces

```text
webview/                  the interface: TypeScript, no framework, bundled by esbuild
   ↕  Tauri IPC: commands (src-tauri/src/handlers.rs) and events (chat://event, …)
src-tauri/src/            the app crate: window, IPC, and the chat engine
src-tauri/crates/         the AI core that needs no window
   cortex-artifacts       the artifact envelope v1 (artifact.json): types, validation, content
                          addressing and versions; a leaf that depends on no other Cortex crate
   cortex-kernel          the agent loop, approval policy, context, prompt, privacy, evals
   cortex-packages        the code packages a project uses, from its lockfiles, and the list of what
                          is reported against them; what the package store keeps, shows and refuses;
                          no network or clock, and no files but the store's, in the folder it is given
   cortex-retrieval       tokenizer and BM25
   cortex-traces          run traces, feedback and the artifact registry (SQLite)
   cortex-sandbox         the WebAssembly sandbox for tools the assistant writes
   cortex-store           the artifact store, conversations, their index, backups and trash,
                          version history, partial answers, settings files, encryption at
                          rest, storage errors, the file-stamped cache a turn reuses its
                          state from (file_cache)
   cortex-tools           the tool contract: connector trait and registry, approval and
                          exposure rules, credentials, connector state, tool results
```

### The chat engine: `src-tauri/src/chat/`

Folders sit in layers. A module may use its own layer and the layers below it, never one above;
`scripts/check-layers.py` enforces this in CI.

| Layer | Folder | What it holds |
|---|---|---|
| 0 | `base/` | What every layer shares: the events a turn streams to the window, the built-in tools' names, asking the user to approve a call |
| 0 | `storage/` | Conversations and their index, backups, versions, sync, encryption at rest, the vault and keychain, traces, uploads, imports |
| 1 | `models/` | Providers and their catalogues, connecting to a model, routing (Automático through the Decisor, `decisor/routing.rs`, whose local tier reads the served chat model, or Laya on a `llama-server` of its own when chosen, `decisor/systemone.rs`, or first, for routing, the centroids of harrier's vectors when chosen, `decisor/vectors.rs`; with the rule that keeps personal data off cloud models in a private or local setup), the artifact gate (`artifact_gate.rs`: an artifact's classification decides which models read it, asked by every path from an artifact to a model), the built-in runtime, coding-agent back ends, the privacy filter |
| 1 | `grounding/` | Memories, knowledge pages, libraries, embeddings and extraction, retrieval, web and chat search, reading pages, calendars |
| 1 | `toolkit/` | The code sandbox and workbench, script tools, OpenAPI servers, computer use, coding sessions, canvases, spreadsheets, document exports (Word, PDF), outputs, answer widgets (`widgets.rs`), the code packages of each repository (`packages.rs`) |
| 1 | `multimedia/` | Images, speech, video, animation, recording |
| 1 | `ui/` | The interface's translations |
| 2 | `turn/` | One turn: the engine and its tool handlers, the `Host` seam, tool dispatch and built-ins, sub-agents, hooks, context and prompt |
| 2 | `automation/` | Agents, scheduled tasks, workflows, skills, learning, history (restoring versions), the lifecycle job, evals |
| 3 | `commands/` | The IPC commands the window calls: thin wrappers over the layers below |
| 3 | `cli/`, `integrations/` | The terminal modes; Slack, Discord, Telegram, the local API, share links |

Every module is also re-exported by name from `chat.rs`, so code writes `crate::chat::store`,
not the folder path; moving a module between folders changes no caller.

`turn/host.rs` is the seam between a turn and whatever runs it: the window (`TauriHost`), a
terminal or eval (`turn/headless_host.rs`), or a test (`host::testing::TestHost`).

Whether a tool call runs, asks or is refused is one decision, whatever started the turn (change
`automatic-scope`). `turn/tools/facts.rs` establishes what the app can check: the effect of the
call, where it really runs, who can answer and what the person has allowed, read again for each
call (`turn/scope/current.rs`). `cortex-kernel`'s `approval/decide.rs` answers from those facts,
with no I/O and no model. `turn/tools/admit.rs` is the only caller: it shows one card with every
reason, keeps what a yes may keep and decides again before the call is sent. The Decisor, a
reviewer and an agent's "ask first" list can add a card and never remove one. The registry's check
for untrusted content stands behind it. Where nobody can answer (a routine, a messenger), "Allow
changes" covers files and commands on this computer, and a permission of its own covers sending
messages and acting on websites: `act_outside` on the routine or the messenger. It stops after the
run has read content from outside, and before a payment, which `toolkit/webpage.rs` reads in the
page itself. What was left out is kept in `ScheduledRuns` and said by the app in the run's result
or after the messenger's reply. A new tool needs its effect in `facts.rs`; a test fails
without one, and at run time an unknown tool asks. `turn/engine/policy_tests.rs` has the answers in
a table, by kind of call and surface.

A code task's answer is checked by the app before it counts as done
(`turn/engine/attempt_check.rs`): it runs the project's test command through the same tool path
as the assistant's commands, isolated or not at all, and gives a failure one correction within
the turn's limits. The result (`toolkit/code/attempt_check.rs`) is kept in the task's record with
the git tree it judged, so it counts only while the files are the same. The command comes from
the main checkout's `cortex.json` or the person's choice, never from the task's worktree.

A workbook that somebody else made (`.xlsx`, `.xlsb`, `.xls`, `.ods`) is read in a process of its
own (`toolkit/sheets/process.rs`), Cortex's own executable started with one argument, because its
reader, calamine, can crash or fill the memory on a file of a few kilobytes. It gets the bytes and
no key, folder or open file, and it ends with the app. Two run at a time, each for at most 60
seconds with an answer of at most 128 MiB, and on Linux with at most 2 GiB of memory; Windows and
macOS have no such limit on memory, only the time and the crash outside the app.
`scripts/check-layers.py` keeps calamine out of every other file. The cells of `.xlsx` and `.xlsb`
are taken one by one, without the empty ones between. The first 5,000 rows are read, each with all
the columns of the sheet; where that is more than two million cells, a line ends at its last value.
Other documents are read in the app, each within its limits: several windows add up.

A web page is read by `support/html.rs`, and `scripts/check-layers.py` keeps the HTML parser out of
every other file. At most 128 tags are open at once, and tags that a page leaves open are opened
again only up to a cost; past that the tags are left out and the text stays. After 10 seconds the
rest is not read, and the text begins by saying so, in English; what needs the title or the links
too reads the page two or three times. A page saved to a library shows this
when it is opened, not when it is saved; the side-panel reader, which shows only the article, does
not show it. The reader's own search for the article has no limit: a page of 4.5 MB with 60,000
paragraphs, each 100 tags deep, took it 13 seconds.

### The rest of the app crate: `src-tauri/src/`

| Module | Role |
|---|---|
| `app.rs`, `handlers.rs` | Startup and the command list (`handlers.rs` is generated) |
| `support/` | Services below everything: settings files, HTTP clients, slugs, ZIP archives and web pages read under limits |
| `tools/` | The connector registry, connectors (files, shell, browser, MCP, email over IMAP/SMTP), approvals, keychain |
| `settings/`, `account.rs` | Device and account settings; the active account |
| `main_window.rs`, `webview.rs`, `quick_ask/`, `dictation.rs`, `inapp_browser.rs`, `tray.rs`, `dialog/` | Windows and their behaviour |
| `updater.rs`, `reporting.rs`, `reset.rs` | Updates, diagnostics, reset |
| `schedules.rs` | The scheduling timing engine behind scheduled tasks |

### The interface: `webview/`

| Folder | Holds |
|---|---|
| `pages/app/core/` | Backend calls (`api.ts`, `call.ts`), state and the event reducer, preferences (`prefs.ts`), shortcuts, i18n |
| `pages/app/ui/` | The element builder `h()`, icons, Markdown rendering (the only place HTML from a model is inserted), dialogs, components |
| `pages/app/shell/` | The entry point, sidebar, search dialog, projects |
| `pages/app/chat/` | The chat view, composer, transcript, sending, queue, drafts, side panels |
| `pages/app/canvas/`, `pages/`, `settings/`, `voice/`, `theme/` | Work products; the full pages; the settings dialog by section; voice; appearance |
| `shared/` | What both kinds of page use: the Tauri entry point, the connector catalog (`connector-catalog.json`), the logger |
| `static/` | HTML, CSS and images, copied as they are; every colour is a token in `static/styles/tokens.css` |

## One build

There is one build: the native Cortex app, whose windows load only its own bundled pages. The
original Lumo Desktop's hosted mode (the Lumo web app in the main window, with its bridges,
sign-in and settings overlay) was removed; data it left on disk is kept under its old names
(see rule 9 in CONTRIBUTING.md).

## Where data lives

In the app's config folder (see the README for each platform). Each format's version, the
manifest `data-format.json` that records them, and what start does with a folder from before v1
or from a newer version are in [data-formats.md](data-formats.md). Files under `chat/` are sealed
when the user turns on encryption at rest (`storage/at_rest.rs`; `chat/artifact-store` always
is), except what other
programs read (`cortex-store::at_rest::plain`): `chat/sandbox`, `chat/agent-runs`, `skills`, the
homes and browser profiles of agents, installed coding agents, what Podman builds from and
`chat/traces.db`; and `chat/sandbox-runs`. What a run is
given in `chat/sandbox` (its program, the chat's attached files) is removed when it ends, or, after
Cortex was killed, at the next start or before the chat's next run (`toolkit/sandbox/lent.rs`).

| Path | Owner |
|---|---|
| `settings.json`, `accounts/<id>/settings.json` | `settings.rs` (plain: read before decryption) |
| `diagnostics.json` | `reporting.rs` (plain: read before the app starts) |
| `accounts/<id>/mcp_servers.json`, `connector_state.json`, `mcp_tools/` | `tools/` |
| `accounts/<id>/proton_mail.json` | `tools/connectors/email/` (the Email connector; its id, file and keychain entry keep the name from when it reached only Proton Mail Bridge) |
| `chat/conversations/`, `index/`, `backups/`, `trash/`, `projects.json`, `instructions.json` | `storage/store.rs`, `index.rs`, `backup.rs` |
| `chat/memories.json`, `knowledge.json`, `libraries/`, `embeddings.json`, `search.json`, `extraction.json`, `calendars.json` | `grounding/` |
| `chat/agents.json`, `tasks.json`, `workflows.json`, `skills.json`, `learning.json`, `lifecycle.json` | `automation/` |
| `chat/sandbox/`, `sandbox-runs/`, `sandbox.json`, `script-tools/`, `tools/`, `openapi/`, `workbench*`, `computer.json` | `toolkit/` |
| `chat/packages/` | `toolkit/packages/` |
| `chat/restore-points/` | `toolkit/folder_points/`; never in a backup, an export, a sync or a trial copy |
| `chat/artifact-store/` | `cortex-store::artifacts` (re-exported as `chat::artifacts`); canvases are its artifacts (`toolkit/canvas.rs`); the versions of agents, workflows, tools, memories, pages, instructions, notebooks and scheduled tasks are its items (`storage/versions.rs`; restoring is `automation/history.rs`) |
| `chat/audio.json` | `multimedia/audio.rs` |
| `chat/privacy.json`, `acp-agents.json`, `decisor-log.json` | `models/` (`decisor-log.json`: the Decisor's decisions, their corrections and its calibration; a hash of each state, never its text) |
| `chat/hooks.json`, `tool-outputs/` | `turn/` |
| `chat/slack.json`, `discord.json`, `telegram.json`, `api-server.json` | `integrations/` |
| `chat/audit/`, `page-reads/`, `recent-files.json` | `storage/` |
| OS keychain, service `io.github.morgadoo.cortex-desktop` | `tools/auth.rs`; the local profile's store is `storage/secrets.rs` |

The artifact store `chat/artifact-store/` holds `artifacts/<year>/<id>/artifact.json` (the
envelope; folders are named by id so no title shows on disk) beside `source/` with the current
version's files, and `blobs/sha256/<2 hex>/<64 hex>`: every file and version tree, gzip-compressed,
named by its SHA-256. Versions have no limit. Every file is sealed by default, with the
encryption switch on or off: the at-rest key is kept in the keychain from the first start
(decision B5; design of the `artifact-store` change). There is no `index/` yet. Canvases saved before the
store, in `chat/canvases/`, are no longer read (no migration).

It is the one mechanism of versions (R8.9 `single-version-mechanism`). What Cortex keeps under a
name of its own (`agents/<id>`, `memories/all`) is an **item**: an internal artifact whose value is
`source/items/<name>.json`, found through `items.json` at the store's root (`{"formatVersion": 1,
"items": {name: id}}`, derived, rebuilt from the manifests when lost, and joined by name when sync finds two). A workflow's production
version is the version whose `channel` is `production`. `chat/versions/` is no longer written or
read. Their versions, `schemaVersion` in each `artifact.json` and `formatVersion` in
`items.json`, are the `artifactStore` format's ([data-formats.md](data-formats.md)).

`chat/page-reads/<year-month>.jsonl` (`storage/page_reads.rs`) is a promise to later versions:
one web page read per line, by the reader, the `browser` connector's `fetch` and `navigate`,
`browser_view` or saving to a library, never in a temporary chat; kept 12 months and cleared
with the activity log. Each line is a JSON object, format version 1:

| Key | Value |
|---|---|
| `v` | `1`; a reader skips lines with a version it does not know, and ignores unknown keys |
| `at` | when the response arrived (RFC 3339, UTC) |
| `url`, `finalUrl` | the address asked for and the one after redirects, without user name or password |
| `status` | HTTP status; absent when the path does not see it (`browser_view`) |
| `title`, `contentType` | when known, else empty |
| `bytes` | size of the body, when known |
| `textSha256` | hex SHA-256 of the text handed on to the model, the reader or the library |
| `via` | `reader`, `browser_fetch`, `browser_navigate`, `browser_view` or `library` |
| `conversation`, `agent`, `run` | the chat, the agent's id and the turn's trace id, when read for one |

A settings file is declared once, with its path and whether it is sealed:

```rust
const FILE: SettingsFile<Settings> = SettingsFile::sealed("chat/example.json");
```

`support/settings_file.rs` loads it (the default when absent; logged when unreadable) and saves
it through a temporary file. Moving a file between sealed and plain is a data migration.

## Generated and committed files

| File | Made by | Checked in CI |
|---|---|---|
| `src-tauri/src/handlers.rs`, `src-tauri/permissions/commands.toml` | `scripts/generate-commands.py` | `--check` |
| `docs/schemas/artifact-envelope-v1.schema.json`, `docs/schemas/examples/*.json` | by hand: a schema change is a new file (`…-v2`) | `cortex-artifacts` tests: the examples and the invalid fixtures in `crates/cortex-artifacts/tests/fixtures/` against the schema and the Rust types |
| `webview/pages/app/core/generated/ipc.ts` | `scripts/generate-types.sh` (ts-rs, from Rust types marked `typescript`) | `--check` |
| `webview/pages/app/core/generated/commands.ts` | `scripts/generate-commands.py` (every command name, as a TypeScript union) | `--check` |
| `src-tauri/i18n/catalog.json` | `scripts/ui-strings.mjs` (`npm run i18n:catalog`) | `npm run check:i18n` |
| `src-tauri/i18n/{ar,de,es,fr,pt}.json` | `scripts/translate_ui.py` | a Rust test: every catalog string translated |
| `src-tauri/dist/vendor/{mermaid,marp}.js` (gitignored, under `dist/`) | `scripts/build-webview.mjs`, from the pinned `mermaid` and `@marp-team/marp-core` packages | the build fails if one is missing or imports from a URL |
| `src-tauri/gen/schemas/` (gitignored, not committed) | `tauri-build`, on every build | no |
| `src-tauri/crates/cortex-sandbox/wasm/js-runtime.wasm` | `scripts/build-js-runtime.sh`, with the compiler that it names | `scripts/test_private_paths.py`: no home path in it. No job builds it again |
| `src-tauri/icons/` | `npm run icons:desktop` | no |
| `scripts/check-layers-allow.txt` | `scripts/check-layers.py --write` (empty now; keep it so) | `check-layers.py` |

## The `cortexapp:` scheme

Sandboxed frames load from `cortexapp://localhost/` (`http://cortexapp.localhost/` on Windows),
answered by `serve_app_uri` in `app.rs`: `/_vendor/{mermaid,marp}.js`
(the bundled diagram and slide libraries, from the embedded `vendor/` assets; any other name is
404), `/sandbox/…` (files from code runs), `/_diagram` (the diagram frame, under its own closed
policy), `/_mcp/<token>/` (an MCP server's interface, `toolkit/mcp_views.rs`, under
`MCP_VIEW_CSP`: no remote origin at all) and `/<canvas id>/…` (mini apps, under
`canvas::APP_CSP`: no outbound network). The two
libraries add about 3.4 MB (Mermaid) and 3.8 MB (Marp) to `dist/`, about 0.8 and 1.0 MB once
Tauri compresses them into the binary; they are loaded only into a frame that draws a diagram or
a deck, never into the main page.

The window talks to mini apps and MCP interfaces through one bridge (`canvas/app-bridge.ts`,
with the MCP Apps host side in `canvas/view-protocol.ts`): `postMessage` JSON-RPC, answered only
for frames it made, with the opaque origin. A frame's tool call goes back through
`turn/app_calls.rs` to `turn::tools::execute` in Ask mode, so it meets the model's own gate; an
app's Ligações are checked in `toolkit/canvas/app_connections.rs` (R6.10).

## Common changes

### A command the window calls

1. Write the function with `#[tauri::command]` in the `commands/` file for its area (or the
   module it belongs to, outside chat). Keep it thin: parse, call one function below, convert
   the result.
2. Run `python3 scripts/generate-commands.py`. It registers the command and adds it to its
   file's permission.
3. A command in a new file: grant the file's new permission (`allow-<path>`) in
   `capabilities/chat.json` (the main window) or `default.json`. A command only a separate window
   may call: mark it `// IPC: own permission` and add it to `permissions/windows.toml`.
4. Call it from the interface through `core/api.ts` or `core/call.ts`.

`tests/ipc_surface.rs` fails if a command is registered but not permitted, or the reverse.

Command names start with a verb: `list` for a collection, `get` for one item, `save` for writing a
whole value, `set` for one field (or the fields given), `add` to put something into a collection,
`delete` for removal.

### A type the window receives

Derive its TypeScript declaration from the Rust type instead of writing it again in `api.ts`:

```rust
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
```

then run `bash scripts/generate-types.sh` and import it from `core/generated/ipc.ts`. ts-rs
follows the type's `serde` attributes, so the declaration is what the window really gets. The
provider, model, project, instructions, chat settings, memory, speed and schedule types are
converted, and so are the conversation (its turns, parts, versions and usage), the sidebar rows,
search hits, the trash, storage health, the context breakdown, an agent's spend, skills, workflows
and the events a turn streams; the others in `api.ts` are still written by hand and move over
one area at a time. Agents and scheduled tasks are generated too.

- A 64-bit integer field needs `#[cfg_attr(feature = "typescript", ts(type = "number"))]`: it
  travels as a JSON number, not a `bigint`.
- A field serde leaves out (`skip_serializing_if = "Option::is_none"`) needs `ts(optional)` to be
  declared `field?: T`. One left out when empty or false (`"Vec::is_empty"`, `"String::is_empty"`,
  `"std::ops::Not::not"`) needs `ts(as = "Option<T>", optional)`.
- A `&'static str` that holds one of a few words is better declared as their union:
  `ts(type = "'user' | 'assistant'")`.
- `cortex-kernel`, `cortex-store` and `cortex-artifacts` have their own `typescript` feature,
  turned on by the app's; types from other crates need the same before the app's types can
  name them.

### A built-in tool

Its name goes in `chat/base/tool_names.rs` and `NAMES`, its schema in `turn/builtins.rs`'s
`definitions`, and its handling in `builtins::run` (or the engine's handler table in
`turn/engine/handlers.rs` when it needs the turn's state). Add a turn test in
`turn/engine/turn_tests.rs`.

### An optional build feature

Extras that serve none of the four pillars sit behind a Cargo feature of the `cortex` crate, off
by default (report 02 §5.4): `media-extra` compiles video generation (`multimedia/videogen.rs`)
and animations (`multimedia/animation.rs`); `local-models` compiles candle's chat engine
(`models/local_models/candle_chat/`, the fallback where `llama-server` cannot be had) and the
MiniLM embedder (`local_models/embedding.rs`). Whisper stays on candle in every build. The modules and each place that names them carry
`#[cfg(feature = "...")]`. The window learns the build's features from `window.cortexFeatures`
(`webview.rs → features_script`, read by `core/features.ts`) and offers only what the build has.
CI lints one build with every feature and runs each feature's tests when its files change.

### A connector

A type implementing `cortex_tools::registry::Connector` (re-exported as `tools::registry`),
registered in `tools::swap_account` (`tools.rs`). `crates/cortex-tools/src/echo.rs` is the
smallest complete one, a model to start from. Its exposure class (`cortex-tools`'s `exposure`),
icon (`tools/icons.rs`) and log redaction (`tools/commands.rs`) are tables outside the
connector, on purpose: one table is easier to audit than a flag on each connector.

### A setting

A field on the module's settings struct (with `#[serde(default)]`, so older files still load),
and, if the window changes it, a command as above. A per-device interface convenience instead
goes in `core/prefs.ts`.

### A style

Rules for the app window go under `webview/styles/app/`, in the folder of the interface area
they style (`chat/`, `settings/`, `pages/`, ...); a new file is added to `order.txt` there, which
is the order the build joins them into `dist/styles/app.css` (a file it leaves out fails the
build). The other pages' stylesheets are under `static/styles/`. Colours, shadows and gradients go in
`static/styles/tokens.css` as named tokens (a value for each theme where they differ), and the rule uses
`var(--name)`. Rule order decides which rule wins, so moving or merging rules is checked with
screenshots of every page in both themes:

```sh
npm run build:webview && node scripts/screenshot-pages.mjs shots/before
# change the stylesheets
npm run build:webview && node scripts/screenshot-pages.mjs shots/after
node scripts/screenshot-pages.mjs --compare shots/before shots/after
```

### An error

Storage returns `StoreError` (`cortex-store`): which file, and whether it was missing, locked,
unreadable or unwritable. The layers above return `chat::error::ChatError`, which wraps it and adds
network, model and invalid-request failures; `?` converts one into the other. Words meant for the
user go in `Invalid`; a library's error with no kind of its own is `Internal`. Only the commands
(and the CLI and chat-app integrations) turn an error into a `String`, the text the window shows,
as do the few boundaries outside `chat/` that take text: the kernel's step loop, the tool
registry's connector call and the sandbox's nested calls.

### State that lasts while the app runs

A cache, the commands a module started, or the server it runs, is a type of the module's own,
made with `Default` and kept in `ChatState`: `host.chat_state().part::<Terminals>()` in a turn,
`app.state::<ChatState>().part::<Terminals>()` in a command. It belongs to the app (or to the
test's host, so tests do not share it) and nothing outside the module can reach it. A
process-wide `static` is for what really is one per process (the loaded model, the keychain,
the encryption key every file read uses); `scripts/check-statics.py` lists them, each with a
`Process-wide:` comment saying why.

### A module

Put it in the folder for its role, add it to that folder's `mod.rs` and to the folder's
`pub use` line in `chat.rs`, and import only from its own layer or below.

## Checks

| Command | What it checks |
|---|---|
| `npm run typecheck`, `npm run lint`, `npm test` | The interface: types, Biome, the HTML-sink rule and no import cycles, unit tests |
| `npm run check:i18n` | The translation catalog is current |
| `cargo fmt`, `cargo clippy -- -D warnings`, `cargo test` (in `src-tauri`, `--workspace --features cortex/test-utils`) | The Rust code, native build |
| `python3 scripts/check-layers.py` | Dependencies point down the chat engine's layers |
| `python3 scripts/check-statics.py` | At most nine process-wide mutable statics, each saying why |
| `python3 scripts/measure-plan.py --check` | The measures of the improvements plan (file and function sizes, layering, errors, statics) meet their targets |
| `python3 scripts/generate-commands.py --check` | The command list and permissions match the code |
| `python3 scripts/check-kernel-plan.py` | Every test the kernel plan cites exists and passes |
| `e2e/user-journeys/run.sh` | The real app driven like a user, against a real model (see its README) |

Performance is measured, not checked in CI: [performance.md](performance.md) has the commands that
measure turn preparation and streaming render, the baseline numbers, and the budget changes are
held to.

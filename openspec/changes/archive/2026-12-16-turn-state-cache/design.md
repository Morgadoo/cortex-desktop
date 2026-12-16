# Design: turn-state-cache

## Context

See proposal.md for why. Current behaviour, `master` at `836e100`:

- `system_prompt` (`src-tauri/src/chat/turn/engine.rs:521`) calls, on every turn: `store::load_projects` (532), `store::load_instructions` (539), `memory::load` (541, `grounding/memory.rs:102`, `SettingsFile::sealed("chat/memories.json")`), `knowledge::load` (545, `grounding/knowledge.rs:43`), `skills::list` (547, `automation/skills.rs:234`, reads every `skills/*/SKILL.md` plus a state file), `canvas::list_for` (561, `toolkit/canvas.rs:385`, reads **every** file in `chat/canvases/` and keeps the chat's own), `libraries::list` (576, `grounding/libraries.rs:79`, every `library.json`) and `store::project_digest` (590).
- `project_digest` (`crates/cortex-store/src/store/rendering.rs:159`) lists the index, then `load_conversation`s up to 8 other chats of the project in full to take a 400-character excerpt of each one's last answer.
- `add_turn_sections` (`engine/turn_parts.rs:73`) reads the vault list, the agent's notebook and `agents.json`; `tools_for_turn` (`turn_parts.rs:345-361`) reads OpenAPI servers, custom tools, script tools, `computer.json`, and `store::chat_defaults` (line 99).
- `Runner` reloads the whole conversation from disk to find the folder for `terminal__start` (`engine/runner.rs:356-358`).
- Precedent: the conversation index (`crates/cortex-store/src/index.rs:134-175`) keeps a process-wide copy and re-parses a conversation only when its file's size or modification time changed.
- `ChatState::part::<T>()` (`src-tauri/src/chat/state.rs`) already exists for "the state a module keeps while the app runs (its running commands, a cache)", one value per type, owned by the app's `ChatState` or a test's.
- Every read ends in `cortex_store::at_rest::read` or `settings_file::read_json`, counted by R1.1's `io_stats`.

## Goals / Non-Goals

**Goals:**
- The second and later turns of a chat whose state did not change read no state file contents (the conversation file is read once by `prepare_conversation` and is out of scope for this cache).
- Any change to a state file, by any writer, is seen by the next turn.
- Meet the R1.1 budget (docs/performance.md): 0 state-file reads in the 2nd and later turn of an unchanged chat (baseline 135), and turn preparation p95 ≤ 2.5 ms on the fixture profile, release build, quiet machine (baseline 12.6 ms). These replace the provisional numbers this design first had.

**Non-Goals:**
- Caching across app restarts.
- Watching the file system in the background.

## Decisions

### D1. Validate by file stamp on each use, not by explicit invalidation

`cortex-store` gains `file_cache.rs` (crate module, no Tauri):

```rust
pub struct Stamp { len: u64, modified_ns: u128, unix: Option<(u64, i64, i64)> } // inode and ctime: Unix only
pub fn stamp(path: &Path) -> Option<Stamp>;                                     // one metadata call, no read

pub struct FileCache { entries: Mutex<HashMap<(TypeId, String), Entry>> }       // Entry: files with stamps, Arc<dyn Any>
impl FileCache {
    pub fn get_or_load<T: Send + Sync + 'static>(&self, key: &str, folders: &[PathBuf], load: impl FnOnce() -> T) -> Arc<T>;
    pub fn dir_or_load<T: Send + Sync + 'static>(&self, dir: &Path, load: impl Fn(&Path) -> Option<T>) -> Vec<Arc<Option<T>>>;
}
```

The files a value depends on are not declared by hand: while `load` runs, `io_stats` (R1.1's read counter, which every `at_rest::read` and `settings_file::read_json` already passes through) records each path read, with its stamp taken *before* the read, so a write landing between stamp and read leaves a stale stamp and a reload rather than a stale value. `get_or_load` re-stats every recorded file (and each folder in `folders`, plus every folder below it to six levels, for loaders that list a folder: skills and their supporting files, libraries, custom and script tools); if all stamps are equal it returns the cached `Arc<T>`, otherwise it calls `load` (the existing loaders, so sealing, defaults and logging stay where they are) and stores the result with the new stamps. A missing file is recorded with no stamp and is cached as "absent" until it appears. A cache hit inside another load adds its files to that load's record, so values built on cached values still depend on the files behind them. Canvases live in the artifact store (one folder per artifact, `artifact.json` plus content-addressed blobs): `canvases_for` lists the manifests (`ArtifactStore::manifests`, no content read) and keeps each envelope by its manifest path, then each canvas of this chat with the manifest it re-reads and the blobs of its head, so a save, which rewrites the manifest, is seen although blobs never change. The key includes the settings folder, so two profiles never share a value.

The stamp also holds the inode and the change time on Unix: a rename gives a new inode, and no program can set the change time back, so an in-place same-size write that keeps the modification time (a `cp -p`, an editor preserving times) is still seen.

Writes go through `write_json`, which writes a temporary file and renames it over the old one (`settings_file.rs:117`, `store.rs:49`). On Linux and macOS the rename gives the file a new inode, so even a same-size write within one clock tick changes the stamp; on Windows NTFS records modification time in 100 ns steps. This is the check `index.rs` already relies on, with a finer clock.

*Rejected:* invalidation hooks in every save function (bump a generation in `memory::save`, `knowledge::save_all`, `save_projects`, …). There are dozens of writers, including the terminal mode running as another process, sync, restoring an old version, and the user editing a `SKILL.md` by hand; one forgotten hook serves stale memories silently. A stamp check catches every writer for the cost of one `stat` per file.

*Rejected:* a file-system watcher (`notify`). A new dependency with different behaviour on each OS, events that arrive after the next turn has started, and nothing it detects that a stamp misses.

### D2. Where the cache lives: `ChatState`, through `part`

New module `src-tauri/src/chat/turn/state_cache.rs` (layer 2, `turn/`) defines `TurnStateCache { files: FileCache }`; `cache.at(config_dir)` gives a `TurnState` with typed getters that wrap the existing loaders: `projects`, `instructions`, `memories`, `pages`, `skills`, `canvases_for(conversation)` (per artifact, see D1), `libraries`, `vault`, `agents`, `notebook(agent)`, `calendars`, `providers`, `computer`, `workbench_enabled`, `tasks` (the last two feed R1.4's session scope), `openapi_tools`, `custom_tools`, `script_tools`. Each returns `Arc<T>`; callers that filter (memories turned off for this turn, pages off, skills off) clone into a local value, which is a memory copy instead of a read, a decryption and a parse. `turn_scope`, `system_prompt`, `add_turn_sections`, `tools_for_turn` and the built-in tool list (`builtins::definitions_from`) take `&TurnState` (from `host.chat_state().part::<TurnStateCache>()`) instead of reaching for the loaders; `sandbox`, `media` and `videogen` definitions take the value they read instead of the folder. `chat_defaults` is read per model step, outside preparation, and is left as it is. Script tools are cached whole, approval and signature checks included: every save of a tool, by this app or another, rewrites its file, so the checks run again whenever they could give another answer. Layer check: `turn/` (2) may use `storage/` (0), `grounding/`, `toolkit/` (1) and `automation/` (2).

A `TestHost` has its own `ChatState`, so each test gets a fresh cache.

### D3. Project digest from the index

The index entry (`index.rs`, `Entry`, next to the summary rather than in `ConversationSummary`, so the sidebar's rows sent to the window do not carry 400 more characters each and no TypeScript type changes) gains `excerpt: String`: the last assistant text, whitespace collapsed, 400 characters, computed when the entry is made. `INDEX_VERSION` goes up by one so every index rebuilds from the conversation files once. `project_digest` keeps its signature and output, but takes the excerpt from `index::project_rows`, which loads no conversation that is unchanged since it was indexed. The asking chat was saved a moment before by its own turn and the digest leaves it out, so `project_rows` does not re-parse it either (its entry is brought up to date by the next full listing). Because the index is refreshed when a conversation is saved at the end of a turn, the digest a turn sees is what the other chats said at the end of their last turns, which is what "resumo de projeto guardado no fim do turno" in the plan asks for.

*Rejected:* a separate `chat/project-digests/<project>.json` written at the end of each turn. It duplicates what the index already keeps per conversation, needs its own invalidation when a chat is moved between projects or deleted, and R4 replaces the digest with per-chat cards anyway.

### D4. The terminal tool uses the turn's folder

`Runner` already has `workdir: Option<String>` (`engine/runner.rs:109`), filled from the conversation. The `terminal__start` branch uses it instead of `store::load_conversation` (line 356). A conversation's folder cannot change in the middle of a turn.

*As implemented:* R1.4 (`session-scope`) already replaced that reload with the folder from the session scope (`scope::shell_folder`), so nothing is left to change here. The one remaining `load_conversation` in `Runner` (`auto_check`, Auto mode's safety check) runs during a tool call, not while the turn is prepared, and is out of scope.

### D5. Costs that were not reads (added while measuring)

With the cache in place, the later turns of the fixture read nothing but still took about 10 ms. Timing the preparation's parts showed where the rest went, none of it in reading:

- **Attribution** wrote one SQLite statement per skill, tool, fact and page put in front of the model (about a hundred a turn), each its own transaction and, with the WAL in its default `synchronous=FULL`, its own disk sync. `cortex_traces::in_front` now records them all in one transaction, with the same rows and counts as before (`what_a_run_had_is_recorded_at_once_as_item_by_item`). On a real disk this was the largest cost of all.
- **The model's context window**: the built-in catalog's lookup of a reference it does not know (a gateway's model, the tests' `mock/main`) took milliseconds on every turn. The cache keeps each reference's window (`TurnState::context_window`); the catalog cannot change while the app runs.
- **Ranking twice**: the facts that fit the message and the knowledge pages recalled for it were ranked once for attribution and again for the prompt. They are now chosen once and passed to both (`memory::prompt_shown`, `knowledge::prompt_recalled`).
- **Building the search indexes**: ranking tokenized every page and every fact into a fresh BM25 index on each message. The cache keeps each index (`page_index`, `memory_index(project, agent)`) beside the value it was built from (`Indexed { of, index }`), and a turn uses it only when its own pages or facts are that same `Arc` and nothing was turned off for the turn (`pages_off`, `facts_off`, used by ablation runs); otherwise it builds the index as before. Search over the index is unchanged.

The proposal kept "making `system_prompt` itself cheaper" out of scope; these change no output and were needed for the budget.

### Safety

Nothing here runs commands, lets a model act or widens what is read: the cache holds what the turn read before, in the process's memory. Decrypted data stays in memory for the life of the app instead of the life of a turn. When encryption at rest is turned off or on, every sealed file is rewritten, so every stamp changes. Locking the app is not a feature today; if it becomes one, it must clear this cache (noted in the module's doc comment).

## How it is tested

Rust, using R1.1's fixture and `io_stats` counter:
- `file_cache.rs`: `same_stamp_returns_the_cached_value`, `a_rewrite_is_seen_even_at_the_same_size`, `a_deleted_file_reads_as_absent`, `a_new_child_in_a_folder_is_loaded`, plus folder listings, values built on cached values and keys of other types.
- `turn/state_cache/tests.rs`: one test per source, each changing it between two reads and checking the change is seen and an unchanged second read reads nothing: projects, instructions, memories rewritten in place by another program, knowledge pages, skills (new, disabled, deleted, a file added by hand), libraries, vault, agents, an agent's notebook, calendars, providers, computer use, the workbench switch and scheduled tasks (the session scope's inputs), OpenAPI connectors, custom tools, script tools (a hand-written file is read and not offered), canvases, two settings folders kept apart, and the search indexes following the pages and facts they index.
- `turn/engine/turn_state_tests.rs` (beside `turn_tests.rs`, which is over its size): `a_second_turn_reads_no_state_files` (two turns over the fixture; the second turn's preparation reads 0 state files); `an_edited_instruction_is_in_the_next_turn` (change `instructions.json` with `save_instructions` between turns; the second turn's system prompt has the new text); `a_memory_written_by_another_process_is_seen` (write `memories.json` directly with `write_json`); `a_new_canvas_in_another_chat_is_not_read_for_this_chat` (the only read is the new canvas's manifest); `a_deleted_skill_disappears_from_the_next_turn`, `a_setting_changed_between_turns_changes_the_tools`, `the_digest_shows_another_chat_s_latest_answer`.
- `cortex-store` index tests: `the_index_keeps_the_last_answer_excerpt`, `project_digest_reads_no_conversation_file` (counter shows only the index read).
- `perf_baseline_turn` from R1.1, rerun; the new numbers go into `docs/performance.md`.

In the running app: send two messages in a project chat with debug logging on and compare the "turn prepared" lines; edit the instructions in Settings between them and check the answer follows the new instructions.

## Risks / Trade-offs

- [A filesystem with coarse timestamps (FAT, some network shares) and an in-place same-size write] → writes from this app use rename, which changes the inode on Unix; on Windows over FAT the risk remains and is accepted (the data folder lives in the user's profile, on NTFS).
- [Memory held for the app's life] → the cached files are the same ones loaded every turn today; the canvas cache holds every artifact's envelope and the current text of each canvas a turn showed. An artifact deleted from disk leaves its entry until the app restarts (an envelope is small).
- [A loader with side effects run less often] → the loaders read only; `skills::list` also reads a state file, which is part of its stamp set.
- [Stale index excerpt after a crash between saving a conversation and updating the index] → the index already compares stamps on every listing and re-parses changed files.
- [State a loader depends on that is not a file: the keychain (script tools' signing key and ledger), the encryption key] → the key does not change while the app runs, and every change to a script tool's approval rewrites its file. A file the loader reads with plain `std::fs` instead of `at_rest`/`read_json` would not be recorded; every loader the turn uses reads through them today, and the tests above would show a new one that does not.
- [A file read by a loader only some of the time, such as an OpenAPI spec of a server that is turned off] → it is not in the record, but the file that decides whether it is read (`servers.json`) is, so turning the server on reloads.

## Migration Plan

None. The conversation index rebuilds itself after the version bump; no stored user data changes format.

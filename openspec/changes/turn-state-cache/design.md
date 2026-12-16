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
- Meet the R1.1 budget for preparation time.

**Non-Goals:**
- Caching across app restarts.
- Watching the file system in the background.

## Decisions

### D1. Validate by file stamp on each use, not by explicit invalidation

`cortex-store` gains `file_cache.rs` (crate module, no Tauri):

```rust
pub struct Stamp { len: u64, modified_ns: u128, inode: Option<u64> } // inode: Unix only
pub fn stamp(path: &Path) -> Option<Stamp>;                         // one metadata call, no read

pub struct FileCache { entries: Mutex<HashMap<PathBuf, (Stamp, Arc<dyn Any + Send + Sync>)>> }
impl FileCache {
    pub fn get_or_load<T: Send + Sync + 'static>(&self, path: &Path, load: impl FnOnce() -> T) -> Arc<T>;
    pub fn dir_or_load<T: Send + Sync + 'static>(&self, dir: &Path, file: &str, load: impl Fn(&Path) -> Option<T>) -> Vec<Arc<T>>;
}
```

`get_or_load` stats the path; if the stamp equals the cached one it returns the cached `Arc<T>`, otherwise it calls `load` (which reads through the existing loaders, so sealing, defaults and logging stay where they are) and stores the result with the new stamp. A missing file has no stamp and is cached as "absent" until it appears. `dir_or_load` lists a folder (`read_dir` is not a content read) and applies `get_or_load` to each child's `file` (`SKILL.md`, `library.json`, or the child itself for canvases), dropping children that vanished.

Writes go through `write_json`, which writes a temporary file and renames it over the old one (`settings_file.rs:117`, `store.rs:49`). On Linux and macOS the rename gives the file a new inode, so even a same-size write within one clock tick changes the stamp; on Windows NTFS records modification time in 100 ns steps. This is the check `index.rs` already relies on, with a finer clock.

*Rejected:* invalidation hooks in every save function (bump a generation in `memory::save`, `knowledge::save_all`, `save_projects`, …). There are dozens of writers, including the terminal mode running as another process, sync, restoring an old version, and the user editing a `SKILL.md` by hand; one forgotten hook serves stale memories silently. A stamp check catches every writer for the cost of one `stat` per file.

*Rejected:* a file-system watcher (`notify`). A new dependency with different behaviour on each OS, events that arrive after the next turn has started, and nothing it detects that a stamp misses.

### D2. Where the cache lives: `ChatState`, through `part`

New module `src-tauri/src/chat/turn/state_cache.rs` (layer 2, `turn/`) defines `TurnStateCache { files: FileCache }` and typed getters that wrap the existing loaders: `projects`, `instructions`, `memories`, `pages`, `skills`, `canvases_for(conversation)`, `libraries`, `vault_list`, `agents`, `notebook(agent)`, `chat_defaults`, `openapi_tools`, `custom_tools`, `script_tools`, `computer`. Each returns `Arc<T>`; callers that filter (memories turned off for this turn, pages off, skills off) clone into a local value, which is a memory copy instead of a read, a decryption and a parse. `system_prompt`, `add_turn_sections` and `tools_for_turn` take `&TurnStateCache` (from `host.chat_state().part::<TurnStateCache>()`) instead of reaching for the loaders. Layer check: `turn/` (2) may use `storage/` (0), `grounding/`, `toolkit/` (1) and `automation/` (2).

A `TestHost` has its own `ChatState`, so each test gets a fresh cache.

### D3. Project digest from the index

`ConversationSummary` (`crates/cortex-store/src/store.rs:294`) gains `answer_excerpt: String`: the last assistant text, whitespace collapsed, 400 characters, computed in `index::summarize` (`index.rs:62`) next to `preview`. `INDEX_VERSION` goes up by one so every index rebuilds from the conversation files once. `project_digest` keeps its signature and output, but takes the excerpt from the index entries and loads no conversation. Because the index is refreshed when a conversation is saved at the end of a turn, the digest a turn sees is what the other chats said at the end of their last turns, which is what "resumo de projeto guardado no fim do turno" in the plan asks for.

*Rejected:* a separate `chat/project-digests/<project>.json` written at the end of each turn. It duplicates what the index already keeps per conversation, needs its own invalidation when a chat is moved between projects or deleted, and R4 replaces the digest with per-chat cards anyway.

### D4. The terminal tool uses the turn's folder

`Runner` already has `workdir: Option<String>` (`engine/runner.rs:109`), filled from the conversation. The `terminal__start` branch uses it instead of `store::load_conversation` (line 356). A conversation's folder cannot change in the middle of a turn.

### Safety

Nothing here runs commands, lets a model act or widens what is read: the cache holds what the turn read before, in the process's memory. Decrypted data stays in memory for the life of the app instead of the life of a turn. When encryption at rest is turned off or on, every sealed file is rewritten, so every stamp changes. Locking the app is not a feature today; if it becomes one, it must clear this cache (noted in the module's doc comment).

## How it is tested

Rust, using R1.1's fixture and `io_stats` counter:
- `file_cache.rs`: `same_stamp_returns_the_cached_value`, `a_rewrite_is_seen_even_at_the_same_size`, `a_deleted_file_reads_as_absent`, `a_new_child_in_a_folder_is_loaded`.
- `turn/engine/turn_tests.rs`: `a_second_turn_reads_no_state_files` (two turns over the fixture; the second turn's preparation reads 0 state files); `an_edited_instruction_is_in_the_next_turn` (change `instructions.json` with `save_instructions` between turns; the second turn's system prompt has the new text); `a_memory_written_by_another_process_is_seen` (write `memories.json` directly with `write_json`); `a_new_canvas_in_another_chat_is_not_read_for_this_chat` (reads stay 0 apart from the new file); `a_deleted_skill_disappears_from_the_next_turn`.
- `cortex-store` index tests: `the_index_keeps_the_last_answer_excerpt`, `project_digest_reads_no_conversation_file` (counter shows only the index read).
- `perf_baseline_turn` from R1.1, rerun; the new numbers go into `docs/performance.md`.

In the running app: send two messages in a project chat with debug logging on and compare the "turn prepared" lines; edit the instructions in Settings between them and check the answer follows the new instructions.

## Risks / Trade-offs

- [A filesystem with coarse timestamps (FAT, some network shares) and an in-place same-size write] → writes from this app use rename, which changes the inode on Unix; on Windows over FAT the risk remains and is accepted (the data folder lives in the user's profile, on NTFS).
- [Memory held for the app's life] → the cached files are the same ones loaded every turn today; the canvas cache holds every canvas, bounded by what is on disk (each up to 50 versions). If that becomes large, the cache keeps only the current version of each canvas for the prompt (`Canvas::content`), not the history.
- [A loader with side effects run less often] → the loaders read only; `skills::list` also reads a state file, which is part of its stamp set.
- [Stale index excerpt after a crash between saving a conversation and updating the index] → the index already compares stamps on every listing and re-parses changed files.

## Migration Plan

None. The conversation index rebuilds itself after the version bump; no stored user data changes format.

# Proposal: turn-state-cache

## Why

Roadmap phase **R1 (Base)**, package R1.2. Report 02 §1.7 point 1 and §5.4 phase 1: every turn reads and decrypts the projects, instructions, memories, knowledge pages, skills, canvases and libraries again, and in a project that shares chats it parses up to 8 whole conversations to build the project digest. None of it is cached, so a turn gets slower as the user's data grows, before the model has said a word. R1.1 (`perf-baseline`) gives the numbers this change must improve.

## What Changes

- A **turn state cache** kept for the life of the app in `ChatState`: each file or folder the turn reads is parsed once and reused until it changes on disk. A change is detected from the file's size, modification time and (on Linux and macOS) inode, the same kind of check the conversation index already uses, so a write by this app, by the terminal mode, by sync or by the user's own editor all invalidate it.
- `canvas::list_for` stops reading every canvas of every chat on each turn: canvases are cached per file and filtered by chat from memory.
- The **project digest is kept in the conversation index**: when a conversation is saved, its index entry stores the excerpt of its last answer, so building the digest reads only the index instead of up to 8 conversation files. The index format version goes up and the index rebuilds itself once.
- The terminal tool stops reloading the whole conversation from disk to find its folder (`engine/runner.rs:356`); it uses the folder the turn already has.

## Capabilities

### New Capabilities

- `performance/turn`: what a turn may read from disk, and how fast a change to the user's state is reflected in the next turn.

### Modified Capabilities

None.

## Impact

- `src-tauri/src/chat/turn/engine.rs` (`system_prompt`, `run`), `engine/turn_parts.rs` (`add_turn_sections`, `tools_for_turn`), `engine/runner.rs`, a new `turn/state_cache.rs`.
- `src-tauri/crates/cortex-store`: a new `file_cache.rs` (stamps and a typed cache), `index.rs` (excerpt field, version bump), `store/rendering.rs` (`project_digest` from the index).
- `src-tauri/src/chat/toolkit/canvas.rs` (`list_for` through the cache).
- Depends on R1.1 for the fixture, the read counter and the budget.
- No interface change; no new string.

## Out of scope

- The project notebook ("Caderno do projeto") and per-chat cards that replace the digest: R4 (report 08 §7 phase 1). This change keeps the digest's content as it is and only changes where it is read from.
- Caching what tools return, or the model's prompt cache.
- Making `system_prompt` itself cheaper (fitting, ranking knowledge pages): only the reads are in scope.
- Data migration: the conversation index is derived data and rebuilds itself.

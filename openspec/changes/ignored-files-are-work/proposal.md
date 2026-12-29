## Why

Archiving a code task deletes its folder. Files that git ignores were not counted as work, so a `.env` that the person wrote there was deleted without a question, and no copy of it exists anywhere: the snapshot of uncommitted changes leaves ignored files out. Cleaning up a merged task did the same. A repository inside the folder was counted as an uncommitted change, and the question said that a snapshot kept it, which was not true.

## What Changes

- Before a task's folder is deleted, one function says what would be lost for good: ignored files that no tool made and that the main checkout does not have, repositories inside the folder, and what cannot be read.
- Archiving and cleaning up name those files, say that no copy is kept and where to copy them from, and wait for the answer.
- A run from the command line, where nobody can answer, keeps the folder and says where it is.
- Nothing ignored is put in a commit or a ref: a key must not end in the repository.

## Capabilities

### New Capabilities
- None.

### Modified Capabilities
- `code/worktrees`, `code/tasks`, `code/headless-runs`: what is asked, or kept, before a task's folder is deleted.

## Impact

- `src-tauri/src/chat/toolkit/code/unsaved.rs`, `worktrees.rs`, `integration.rs`, `src-tauri/src/chat/cli/headless_code.rs`
- `webview/pages/app/chat/code-tasks.ts`, `task-pr.ts`
- `erase-everything` will ask the same function.

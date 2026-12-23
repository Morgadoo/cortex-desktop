## Why

Archiving a code task says that commits which no remote has stay on the task's branch. With a detached HEAD they are on no branch: git records that HEAD only for the folder, so the commits went with it. A test lost them when archiving and when cleaning up after a merge. When the folder was on another branch than the task's, the commits stayed, but the question named the wrong branch.

## What Changes

- Before a task's folder is deleted, commits of its HEAD that no branch has get a branch, `<the task's branch>-kept`. If the branch cannot be made, nothing is deleted.
- The questions of archiving and of cleaning up name the branch that the commits are really on, or the one that will be made.
- A folder deleted by hand leaves its commits the same way, before git forgets it.
- A `--code` run that left its branch with commits that the report does not show keeps its worktree.
- Restoring a task says when its uncommitted changes did not go back, and where they are.

## Capabilities

### New Capabilities
- None.

### Modified Capabilities
- `code/worktrees`, `code/headless-runs`: where a folder's commits stay when it goes.

## Impact

- `src-tauri/src/chat/toolkit/code/head.rs`, `worktrees.rs`, `integration.rs`, `tasks.rs`, `src-tauri/src/chat/cli/headless_code.rs`
- `webview/pages/app/chat/code-tasks.ts`, `task-pr.ts`
- `erase-everything` will use the same functions before it deletes a task's folder.

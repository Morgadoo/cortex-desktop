## Why

The review of 19/12 (F5) asked that an agent in a code task can check its work with `git status` and `git diff` and undo a single mistake, such as an unwanted reordering, without touching anything else. R3.20 already gives each sandboxed foreground command a throwaway Git repository that mirrors the task branch. No test proved the review's acceptance, so the plan row stayed open.

## What Changes

- No behaviour changes. The R3.20 task Git already does this.
- New bubblewrap tests, one per acceptance clause, in a linked worktree with a dirty main checkout, another branch and an earlier task commit:
  - status and diff show only the task;
  - reverse-applying one hunk restores only the reordering, and `git restore` restores one whole file;
  - the earlier edit, the other branch and the main checkout survive even forceful commands;
  - paths outside the worktree and the main repository's Git are refused;
  - the command's Git has no host refs, config or remotes, and the shared objects are read-only.

## Impact

- `src-tauri/crates/cortex-machines/src/task_shell/scoped_git_tests.rs` (new test module).
- Plan row R3.20b.

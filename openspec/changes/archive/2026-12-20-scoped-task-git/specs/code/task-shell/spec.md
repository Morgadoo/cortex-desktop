## ADDED Requirements

### Requirement: A task command's Git is scoped to its task
In a linked task worktree, a sandboxed foreground command SHALL see the status and diff of its task only, and SHALL be able to restore one file or one part of a file to the task's last commit. Its Git SHALL NOT reach the main checkout, the repository's other branches, paths outside the worktree, or the host's Git configuration, refs and hooks. Only commits on the task branch SHALL leave the command, after the checks of the task Git.

#### Scenario: Status and diff show only the task
- **WHEN** the task has uncommitted edits, the main checkout has its own, and another branch exists
- **THEN** `git status` and `git diff` in the task command list only the task's files, the task's earlier commit is in its history, and `git branch -a` shows only the task branch

#### Scenario: Restore only the unwanted reordering
- **WHEN** a file has an unwanted reordering and a good edit in separate hunks, and the command reverse-applies only the reordering hunk from `git diff`
- **THEN** the file keeps the good edit in its original order, and another file's uncommitted edit stays

#### Scenario: Restore one whole file
- **WHEN** the command runs `git restore` or `git checkout --` on one file
- **THEN** that file matches the task's last commit, and the task's other uncommitted and committed edits stay

#### Scenario: Earlier edit, other branch and main checkout preserved
- **WHEN** the command resets hard, checks out from other branches, and deletes or moves branches
- **THEN** the task branch keeps its earlier commit, the other branches keep their commits, and the main checkout keeps its uncommitted edits and branch

#### Scenario: Paths outside the task are refused
- **WHEN** the command names a path outside the worktree, or points Git at the main repository with `-C`, `--git-dir` or `--work-tree`
- **THEN** the command fails, and nothing outside the worktree is read or changed

#### Scenario: No general access to the host's Git
- **WHEN** the command looks for the host's branches, remotes or worktrees, or writes to the shared objects
- **THEN** it finds only the task branch and a throwaway repository, and the shared objects are read-only

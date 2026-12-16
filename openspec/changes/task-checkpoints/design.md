# Design: task-checkpoints

## Context

On `master` at `5332185` (R3.1, R3.2 and R3.7 merged):

- A code task (`toolkit/code/tasks.rs`) owns a branch, a linked worktree in the app's folder, its base commit and its chats (`Conversation.code_task_id`).
- `toolkit/code/worktrees.rs → snapshot` already commits everything uncommitted (untracked included) through a temporary index and `commit-tree`, without touching the branch, index or files, and stores it under `refs/cortex/archive/<branch>`.
- The Alterações panel (`chat/changes.ts`) reads `chat_code_changes(conversationId, mode)` with `ChangesMode` `uncommitted` or `branch` and draws each file with `reviewDiff` (`chat/review-diff.ts`), which makes lines commentable (R3.7).
- A turn runs its steps in `turn/engine/steps.rs → TurnSteps`; `run_calls` runs one step's tool calls, concurrently where they need no approval.

## Goals / Non-Goals

**Goals:** a point before each editing turn, a list with time and turn, going back that can be undone, file and hunk revert, pruning; never rewriting commits or touching the main checkout.

**Non-Goals:** see the proposal's Out of scope.

## Decisions

### D1. One new module: `toolkit/code/checkpoints.rs` (layer 1, `toolkit/`)

It holds everything git-side: `create`, `list`, `restore`, `revert_file`, `revert_hunk`, `diff_since`, `prune`, and the settings file. It takes the worktree folder and the task id; the commands and the turn find those from the conversation. The capture through a temporary index moves here from `worktrees.rs` (`capture`), and `worktrees.rs → snapshot` uses it, so there is one way to commit a worktree's state.

### D2. A point is a commit under `refs/cortex/checkpoints/<task_id>/<n>`

- **Capture**: a temporary index in the worktree's own git folder (`<git-dir>/cortex-index-<uuid>`), started from a copy of the worktree's real index when there is one (its stat cache makes `add -A` fast on large trees) or from `read-tree HEAD`; then `add -A` (ignored files stay out) and `write-tree`. The temporary index is removed whatever happens. The real index, HEAD and the branch are never written.
- **Commit**: `commit-tree <tree> -p HEAD` with the app's identity (`Cortex <cortex@localhost>`, so it works without a git identity) and a message whose body has `key: value` lines: `kind` (`turn`, `manual`, `undo`), `turn` (the turn number), `conversation` (the chat). The commit date is the point's time.
- **Ref**: `<n>` is one more than the highest existing number of the task (never reused while points exist). `refs/cortex/…` is shared by every worktree of the repository and is on no branch, so no branch's history changes and `git log` of any branch does not show points. The parent keeps HEAD's history reachable for `diff`.
- **Not made again**: when the captured tree equals the newest point's tree, no new point is made and that point is returned (`created: false`). Automatic points therefore appear only when something changed since the last one, and undo points reuse the newest point when nothing changed.
- `task_id` is a UUID the app made (`store::valid_id`), so the ref name is safe.

### D3. Only code tasks, only their worktree

Points need a conversation linked to an **active** code task; the folder used is the task's `worktree`. A Code chat in a main checkout or a plain folder gets none (proposal: going back there would rewrite the user's own checkout). Every operation checks again that the folder is one of the repository's linked worktrees (`git worktree list`, skipping the first entry, the main checkout), as `remove_worktree` does.

### D4. Automatic points: before the first editing step of a turn

`TurnSteps` gains `checkpointed: bool`. In `run_calls`, before any call of the step starts, when it is still false, the conversation has a `code_task_id`, the approval mode is not Plan, and one of the step's calls edits files, the turn makes a point (`spawn_blocking`) and sets it true. A call "edits files" when it is a `filesystem` tool that is not read-only, any `bash` tool, or `terminal_start`. A failure is logged and the turn goes on: a missing point must not stop the agent. The turn number is the count of the conversation's user messages that are not only tool results.

### D5. Going back ("Go back here")

`restore(dir, task, n)`:

1. Resolve the point; make an undo point of the current state (D2, kind `undo`; it may reuse the newest).
2. `git diff --name-status --no-renames -z <undo tree> <point tree>`: paths deleted in the point are removed from the folder (and their emptied parent folders up to the worktree); added, modified or type-changed paths are written from the point with a temporary index (`read-tree <point>`, `checkout-index -f -z --stdin`).
3. Nothing else: HEAD, the index and the branch stay; the result shows as uncommitted changes against HEAD. Ignored files are untouched.

Paths come from git and are checked to be relative with only normal components before anything is removed.

### D6. Reverting a file or a hunk

The page names the left side by the panel mode: `RevertTo::Head`, `RevertTo::Base` (the task's `base_commit`) or `RevertTo::Point { n }`. Both make an undo point first.

- **File**: when the path exists in the left side, it is written from there (temporary index, `checkout-index` of that path); otherwise it is removed.
- **Hunk**: the page sends the path and the hunk's text as it showed it (header and lines). The backend computes that file's diff again for the same mode (`git diff HEAD -- p`, `git diff <base>...HEAD -- p`, or point tree against the current captured tree) and looks for a hunk with exactly that text; if there is none the diff changed and the user is asked to refresh. The patch is the file's header lines from git plus that hunk, applied reversed to the folder with `git apply -R` (no `--index`, so the index is untouched). Only text git produced is applied.

### D7. Pruning and the setting

After a new point, the task's points beyond the newest `keep` are deleted (`update-ref -d`). `keep` is read from `chat/checkpoints.json` through `support::settings_file` (default 20, at least 5, at most 200). Settings → Tools and access (advanced) gets a "Restore points" card with a choice of 10, 20, 50 or 100. It is advanced because the default suits nearly everyone (config rule "Simple by default").

### D8. The panel

- `ChangesMode` gains `checkpoint`; `chat_code_changes` takes an optional `checkpoint: n` and returns the diff from that point to the files now (untracked files included, since both sides are trees) through a `diff_trees` helper in `workspace.rs`.
- The mode switch shows "Restore points" for a task. In that mode the left column lists the points, newest first: time (`core/format.ts`), "Before turn {0}", "Made by hand" or "Before going back", and a "Go back here" button; a "Create restore point" button tops the list. Choosing a point shows its diff on the right, all files, each file head with "Revert file" and each hunk header with "Revert hunk".
- In "Uncommitted" and "Branch", each file head gets "Revert file" and each hunk header "Revert hunk" (to HEAD or to the base). Untracked files in "Uncommitted" can be reverted (removed) as a file.
- Review comments (R3.7) stay in their two modes: in "Restore points" the diff is drawn with `reviewDiff` with comments off.
- Going back and reverting confirm first (`confirmDialog`), then refresh the panel and toast that an undo point was made.
- New CSS in `styles/app/chat/checkpoints.css` with tokens only.
- Finding a hunk's lines in a file's diff (`hunkAt`) lives in `chat/hunks.ts`, without DOM, tested in Node.

### D9. Commands (thin, in `commands/code_commands.rs`)

`chat_checkpoint_list(conversationId)`, `chat_checkpoint_create(conversationId)`, `chat_checkpoint_restore(conversationId, n)`, `chat_code_revert_file(conversationId, path, to)`, `chat_code_revert_hunk(conversationId, path, to, hunk)`, `chat_checkpoint_settings()`, `chat_set_checkpoint_settings(keep)`. Each loads the conversation, finds its active task (else "This chat is not a code task."), refuses while a reply is running in one of the task's chats for restore and reverts ("Wait for the answer to finish, or stop it, first."), and calls one function of `checkpoints.rs` on a blocking thread.

## Approval and sandboxing

Nothing here is run by the model: the user's click starts every restore and revert, after a confirmation, and they act only on the task's own linked worktree (checked against `git worktree list`). The automatic point only reads the worktree and writes git objects and one ref. No command runs through a shell; git is called with arguments. The model's tools and the session scope are unchanged.

## Platforms

Git only, through `std::process::Command` with `CREATE_NO_WINDOW` on Windows (as `worktrees.rs`). Paths from git use `/`; joining them to the folder works on Windows. `checkout-index` keeps file modes on Linux and macOS and follows `core.filemode` on Windows.

## Risks

- **Large worktrees**: capturing hashes changed files only, thanks to the copied index; untracked large files outside `.gitignore` are stored as blobs. Acceptable; ignored folders are not captured.
- **Objects pile up**: pruned points leave unreachable objects that `git gc` removes in time.
- **A hunk that no longer applies**: refused with a message; the file can still be reverted whole.

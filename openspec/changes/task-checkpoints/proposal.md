# Proposal: task-checkpoints

## Why

Roadmap phase **R3 (Código)**, package R3.6. Source: report 08 §5.2 (the CHECKPOINT entity and "Checkpoints sem tocar no ramo"), §5.3 point 4 ("Reverter ficheiro/hunk"), §5.4 (the Checkpoints timeline with "voltar aqui"), §6 story C5 ("Quero desfazer o último passo do agente") and §7 phase 5 (f5).

Today a code task's agent edits its worktree and the only way back is git by hand (report 08 §2.2: "Desfazer = git manual"). A turn that goes wrong mixes its edits with the good ones before it, and the user has no point to return to. Every comparable tool (Claude Code's `/rewind`, Cline and Cursor checkpoints) gives one.

## What Changes

- **Restore points** for code tasks: a commit object capturing the whole worktree (tracked and untracked files, not ignored ones), with the branch's HEAD as parent, kept under `refs/cortex/checkpoints/<task_id>/<n>`. Making one never changes the user's index, HEAD or branch, and the commit is on no branch.
- **Automatic** before each agent turn that is about to edit files (the first step of the turn with a file-writing or shell call), and **on demand** from the panel. A point whose files are the same as the newest point's is not made again.
- **A list of points** in the Alterações panel, as a third mode ("Restore points") beside "Uncommitted" and "Branch": each point with its time, the turn it was made before (and whether it was made by hand or to undo), and the diff from that point to the files now.
- **"Go back here"** restores the worktree's files to a point, after a confirmation, and first makes a point of the current state, so going back can itself be undone. HEAD, the index and the branch's commits stay as they are; the restored files show as uncommitted changes.
- **Revert a file or a hunk**: in each mode, a file or one hunk of its diff goes back to the diff's left side (HEAD in "Uncommitted", the task's base in "Branch", the chosen point in "Restore points"), also with an undo point first.
- **Pruning**: after each new point, only the newest N of the task are kept (default 20; "Restore points kept per task" in Settings → Tools and access, an advanced section).
- The main checkout is never touched: points exist only for code tasks, whose folder is a linked worktree.
- Strings in five languages.

## Capabilities

### New Capabilities

- `code/checkpoints`: restore points of a code task's worktree, made automatically and by hand, listed, restored, pruned; reverting a file or a hunk.

### Modified Capabilities

None. `code/worktrees` and `code/review-comments` keep their requirements: the panel gains a mode and buttons, and comments keep working in the two modes they cover.

## Impact

- Rust: new `src/chat/toolkit/code/checkpoints.rs` (layer 1, `toolkit/`) with its tests; `workspace.rs` (a diff between two trees); `turn/engine/steps.rs` (one call before the first editing step of a turn); `commands/code_commands.rs`, `handlers.rs`, `permissions/commands.toml`; `settings/schema.rs` (one advanced setting card).
- Webview: `chat/changes.ts`, `chat/review-diff.ts` (a revert button on hunk rows), new `chat/checkpoints.ts` (the list) and `chat/hunks.ts` (finding a hunk, tested in Node), `settings/permissions.ts` (the card), CSS with tokens.
- Stored: git refs and commit objects in the task's repository; `chat/checkpoints.json` (`keep`). No migration.
- No network call; git only. Linux, macOS and Windows alike.

## Out of scope

- Truncating the conversation when going back (report 08 §5.2 says "trunca a conversa"): the files go back, the chat stays as it is. Conversation rewind is its own change.
- Points for Code chats outside a task (a repository's main checkout, a plain folder): going back there would rewrite the user's own checkout. External agents (ACP/CLI, R3.10) edit without the app's tool calls and get only on-demand points.
- A "Last turn" diff mode (between two consecutive points); deleting a task's refs when the task is deleted (R3.8's cleanup); restoring ignored files (`node_modules`, `target`), which points do not capture.
- Restoring the old path of a renamed file when reverting it: the file is reverted under its new path.

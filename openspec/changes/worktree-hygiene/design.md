# Design: worktree-hygiene

## Context

On `master` at `502f3f5`:

- `toolkit/code/workspace.rs → create_worktree(dir, name)` runs `git worktree add -b cortex/<slug> ../<repo>-<slug>` from the repository's current HEAD and returns `(folder, branch)`. It is called by `commands/code_commands.rs → chat_create_worktree` through `folders.rs → create_approved_worktree`, which first checks the source is an approved Code folder (R1.4).
- `chat/send.ts` calls `chat_create_worktree` before the first message, then sends the message with `workdir` set to the new folder. The conversation does not exist until `turn/engine.rs → open_conversation` builds it from the `TurnRequest`; `chat_send` has already checked the folder with `check_new_chat` (an approved folder, or a worktree git lists for one: `folders.rs → admitted`).
- `cortex-store`'s `Conversation` has `workdir: Option<String>` and nothing about git.
- `workspace.rs → changes(dir)` builds the Alterações panel's data from `git diff HEAD` plus untracked files; `chat_code_changes(conversation_id)` returns it; `chat/changes.ts → openChanges` draws it, with a Unified/Split switch, "Commit all" and "Pull request".
- `chat/chat-view.ts` caches the change count for the header (`changeCount`; `-1` hides Changes and Terminal when the folder is not a git repository).
- `toolkit/terminal.rs → Terminals` holds background commands per conversation, started in its folder.

## Goals / Non-Goals

**Goals:** a recorded base, a branch diff, a removal that cannot lose work without the user saying so; shapes that R3.2 (Tarefa), R3.6 (checkpoints), R3.7 (line comments) and R3.8 (cleanup) reuse rather than replace.

**Non-Goals:** see the proposal's Out of scope.

## Decisions

### D1. The record: `Conversation.worktree`

`cortex-store` (`store.rs`) gains

```rust
pub struct Worktree {
    /// The main checkout of the repository the worktree belongs to.
    pub repo: String,
    pub branch: String,
    /// The commit the branch started from: the left side of the Ramo diff.
    pub base_commit: String,
    /// The folder was removed with "Remover worktree"; the branch is kept.
    pub removed: bool,
}
// Conversation:
#[serde(default, skip_serializing_if = "Option::is_none")]
pub worktree: Option<Worktree>,
```

exported to TypeScript (ts-rs). A plain struct, not a Tarefa: R3.2 introduces `code_task_id` and the Tarefa entity with `base_branch`, `base_commit`, `branch` and a repository id (report 08 §5.2); these three fields move there, and the conversation keeps only the link. Until then the conversation is the only thing that outlives the turn. No migration (proposal rule): older conversations have no record and simply get no Ramo mode.

Layer: `cortex-store` (below every `chat/` layer).

### D2. The backend works out the record, once, when the chat is created

`toolkit/code/workspace.rs → worktree_record(dir) -> Option<Worktree>` (layer 1, `toolkit/`):

1. `git rev-parse --git-dir` and `--git-common-dir`; when they are the same folder, `dir` is a main checkout, not a linked worktree: `None`.
2. `repo`: the first entry of `git worktree list --porcelain` (git always lists the main worktree first).
3. `branch`: `git rev-parse --abbrev-ref HEAD` (`HEAD` when detached, recorded as such).
4. `base_commit`: `git merge-base HEAD <repo's HEAD>`; if that fails (unrelated histories, a bare main repository), the worktree's own HEAD.

`turn/engine.rs → open_conversation` gives a new conversation its folder through `workspace.rs → set_workdir(chat, dir)`, which sets `workdir` and calls `worktree_record` (in `toolkit/` rather than inline, which also keeps `engine.rs` under the 800-line limit `measure-plan.py` checks). This one rule covers both cases the roadmap names:

- *A chat creates a worktree*: the worktree was made a moment earlier from the repository's HEAD, so the merge-base is that commit, exactly what `create_worktree` branched from.
- *A chat uses an existing worktree* (the user chose a worktree folder as the Code folder): the merge-base with the main checkout's current branch is where the branch diverged, which is what a reviewer wants to see.

Why not have `chat_create_worktree` return the base and the page send it back with the first message: the page would then name a commit the backend stores and later diffs and removes against. R1.4's rule is that the page names, the backend decides; working it out from git keeps that rule and needs no new field in `TurnRequest`. `chat_send` has already admitted the folder before `open_conversation` runs, so a folder the user did not approve never gets a record.

The git calls are a few local `rev-parse`s, the same cost as `code::prompt`, which the same turn already runs.

### D3. Ramo mode: one diff function, two ranges

`workspace.rs`: the body of `changes(dir)` becomes `diff_against(dir, range, untracked)`; `changes(dir)` passes `HEAD` (or the index when there is no commit) and includes untracked files, as today; the new `branch_changes(dir, base)` passes `<base>...HEAD` and no untracked files. The three-dot range diffs the merge-base of `base` and HEAD against HEAD, so a branch that was rebased onto a newer base still shows only its own commits. Both return the same `Changes` struct, so the page draws them with the same code.

`chat_code_changes(conversation_id, mode)` takes `mode: ChangesMode` (`uncommitted` | `branch`, a closed set, so an enum; default `uncommitted` when absent). It loads the conversation, and returns `Changes` with a new field `worktree: Option<Worktree>` copied from the conversation, so the panel knows whether to offer Ramo and "Remover worktree" without a second call. `branch` without a recorded (and not removed) worktree is an error.

R3.6 adds "Último turno" as a third `ChangesMode` (a diff between two checkpoint refs) and R3.7 comments on lines of the `branch` diff; both reuse `diff_against`.

### D4. Removal: `toolkit/code/worktrees.rs`

New module `toolkit/code/worktrees.rs` (layer 1, `pub(crate)` like `branch_changes`, to stay under the plan's count of public functions), so `workspace.rs` stays about reading a folder and R3.8's cleanup and restore join removal here.

```rust
pub enum Removal {
    /// Removed; `snapshot` names the ref holding the uncommitted changes, if there were any.
    Removed { snapshot: Option<String> },
    /// Not removed: this much work is not safe elsewhere. Remove again with `confirmed`.
    AtRisk { uncommitted: u32, unpushed: u32 },
}
pub fn remove_worktree(dir: &str, record: &Worktree, confirmed: bool) -> Result<Removal, ChatError>
```

Steps:

1. **Guard the main checkout.** `dir` must be listed by `git -C <record.repo> worktree list --porcelain` and must not be its first entry (the main worktree); otherwise `ChatError::Invalid`. Paths are compared canonical. This is the only folder `git worktree remove` is ever given.
2. **Measure the risk.** `uncommitted`: lines of `git status --porcelain` in `dir` (tracked changes and untracked files; ignored files are not work). `unpushed`: `git rev-list --count HEAD --not <base_commit> --remotes`, the branch's commits that no remote has. Without a remote every branch commit counts: they exist only on this computer, and the warning says so.
3. **Refuse unless confirmed.** If either count is non-zero and `confirmed` is false, return `AtRisk` and change nothing.
4. **Keep the uncommitted changes.** If `uncommitted > 0` (so confirmed), write them to a commit without touching the branch, the index or the working tree: with a temporary index file (`GIT_INDEX_FILE`), `read-tree HEAD`, `add -A`, `write-tree`, `commit-tree <tree> -p HEAD`, then `update-ref refs/cortex/archive/<branch> <commit>` (a second removal of the same branch name gets `-2`, `-3`…). The snapshot's author and committer are "Cortex" so it works without a git identity and does not pass as the user's commit. If any step fails, stop with the error: nothing is removed. Report 08 §5.3 point 8 asks for exactly this snapshot so R3.8's "Restaurar" can always bring the work back.
5. **Remove and prune.** `git -C <repo> worktree remove [--force] <dir>` (`--force` only after a confirmed snapshot), then `git -C <repo> worktree prune`. The branch is never deleted: its commits stay reachable from `refs/heads/<branch>`.

Commits: never deleted, in every path. Main checkout: never named to `worktree remove`, and the snapshot runs in `dir` only.

### D5. The command: `chat_remove_worktree(conversation_id, confirmed)`

In `commands/code_commands.rs`, thin:

- refuses while the chat is answering (`ChatState::is_running`): the model could be writing in the folder;
- stops the chat's running background commands (`Terminals::list` + `stop`), which hold the folder open (on Windows a running process prevents deleting it);
- calls `remove_worktree` on a blocking thread; on `Removed`, sets `worktree.removed = true` and saves the conversation;
- returns `Removal` to the page (exported with ts-rs).

`workdir` is left as it was. The chat stays a Code chat in the list and keeps its history; its folder no longer exists, so `admitted` refuses it and its tools get no folder access (R1.4's scope, unchanged), and the header hides Alterações and Terminal (the existing `changeCount = -1` path). Pointing the chat at the main checkout instead would give it write access the user never granted to that chat. R3.8's "Restaurar" recreates the folder from the kept branch.

Permissions: `scripts/generate-commands.py` adds the command to the code commands' permission, which only the main window has. Sandboxing: these are git commands the user started with a click, not model actions; the model has no tool that removes a worktree.

### D6. The panel

`chat/changes.ts → openChanges(conversationId, folder, onRemoved)`:

- A second segmented switch, **Uncommitted | Branch** ("Por confirmar | Ramo"), shown only when `changes.worktree` is present and not removed. The mode is not remembered across chats (each opens on Uncommitted, today's view). In Branch mode the commit box is hidden (there is nothing to commit), the empty state reads "No commits on this branch yet.", and the title shows `folder · branch · since <short base>`.
- A **Remove worktree** button (danger style) in the header actions of a worktree chat. Click → a confirmation that says the folder is deleted and the branch and its commits stay → `chat_remove_worktree(confirmed: false)`. On `atRisk`, a second, danger confirmation names the counts in whole sentences (`plural()`), says the commits stay on the branch and the uncommitted changes are kept in a snapshot but leave the folder, and only its button sends `confirmed: true`. On `removed`, a toast, the panel closes, and `onRemoved` makes `chat-view.ts` drop its cached change count and redraw the header.

All new strings are whole sentences in the catalogue, translated into pt (European, "tu"), es, fr, de and ar; the counts use `plural()`.

### Platforms

git is invoked through `std::process::Command` with `-C <dir>`, as the rest of `toolkit/code/` does (with `CREATE_NO_WINDOW` on Windows through the shared `git()` helper). Paths are compared after `canonicalize` (on Windows that yields `\\?\` paths on both sides, so comparison stays like for like). The temporary index file lives in the system temporary folder. No platform is left out.

## Risks / Trade-offs

- **Merge-base guesses wrong for a reused worktree** whose branch already merged into the main checkout's branch: the Ramo diff is then empty. Acceptable until R3.2 records the base branch explicitly.
- **`--remotes` counts any remote**: a commit pushed to a fork counts as pushed. That matches "not lost", which is what the warning is about.
- **Snapshot refs accumulate** under `refs/cortex/archive/`. R3.8 owns keeping the most recent N and pruning the rest.
- **A removed worktree's chat cannot work in its folder.** Visible (no Alterações, no Terminal); fixed by R3.8's restore.

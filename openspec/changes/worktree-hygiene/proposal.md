# Proposal: worktree-hygiene

## Why

Roadmap phase **R3 (Código)**, package R3.1, the first of the phase. Source: report 08 §7, phase 0 ("Higiene"), with §5.3 (points 1, 4 and 8) and §8 for the risks.

A Code chat can already start in a git worktree of its own ("In a new worktree, on its own branch", `toolkit/code/workspace.rs → create_worktree`), but report 08 §2.2 lists what is missing:

- **Nothing is remembered.** The chat stores only its folder (`workdir`). The repository the worktree came from, its branch and the commit it started from are lost, so nothing can show "what this branch did" or clean up after it.
- **There is no cleanup.** A worktree, once made, stays beside the repository forever unless the user runs `git worktree remove` by hand.
- **Committed work disappears from review.** The Alterações (Changes) panel shows only `git diff HEAD`: after a commit, the branch's work is no longer visible anywhere in the app.

The rest of R3 (tasks, sidebar, environment, checkpoints, line comments, PR and merge) builds on these three facts: a recorded base, a branch diff and a safe removal.

## What Changes

- **The conversation remembers its worktree.** When a new Code chat starts in a folder that is a linked git worktree (one the chat just created, or one the user chose), the backend records in the conversation the main repository's folder, the branch and the base commit. The backend works these out from git; the page does not send them.
- **"Ramo" (Branch) mode in Alterações.** Beside the existing working-tree view ("Por confirmar", uncommitted), a second mode shows `git diff <base>...HEAD`: every commit the branch made since its base. Offered only in a chat with a recorded worktree.
- **"Remover worktree".** An action in the Alterações panel of a worktree chat. It deletes the worktree's folder and prunes it from git; the branch and its commits stay in the repository. If the worktree has uncommitted changes or commits not on any remote, it refuses and the page shows a warning that names what is at risk; only after the user confirms that warning does it remove the worktree, first keeping the uncommitted changes in a snapshot commit under `refs/cortex/archive/`. It never touches the main checkout.
- Two backend commands (one new, one extended) with their permissions; strings in five languages.

## Capabilities

### New Capabilities

- `code/worktrees`: what a Code chat records about its worktree, the branch review mode, and the safe removal.

### Modified Capabilities

None. `permissions/session-scope` is unchanged: removing a worktree leaves the chat with a folder that no longer exists, which the scope already refuses.

## Impact

- Rust: `crates/cortex-store/src/store.rs` (a `worktree` field on `Conversation`), `src/chat/toolkit/code/workspace.rs` (record, branch diff), new `src/chat/toolkit/code/worktrees.rs` (removal), `src/chat/turn/engine.rs` (record on a new chat), `src/chat/commands/code_commands.rs`, `src/handlers.rs`, `permissions/commands.toml` (generated).
- Webview: `chat/changes.ts`, `chat/chat-view.ts`, generated `core/generated/ipc.ts` and `commands.ts`.
- Stored format: a new optional field on conversations; no migration (proposal rule: no users yet).
- No network call: removal and diffs are local git commands. Linux, macOS and Windows alike (git is called the same way on all three; paths come from git itself).

## Out of scope

- The Repositório and Tarefa entities, `code_task_id`, worktrees in an app folder instead of beside the repository, and the sidebar grouped by repository (R3.2, R3.3). R3.2 moves the record this change adds into the Tarefa.
- Restoring a removed worktree, deleting the branch, automatic cleanup after a merge, and reconciliation of worktrees deleted by hand (R3.8).
- "Último turno" diff between checkpoints, reverting a file or hunk (R3.6), line comments in the branch diff (R3.7).
- Untracked files in the Ramo mode: it is the committed branch only; the uncommitted view keeps showing the rest.
- Recording a base for a Code chat that works in the main checkout of a repository (no worktree): its branch has no recorded starting point, and guessing one is R3.2's job (the repository's base branch).
- Search filtered by project and per-conversation roots, also listed in report 08 phase 0: the roots part was done in R1.4; the search part belongs to R4.

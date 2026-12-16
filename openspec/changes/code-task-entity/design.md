# Design: code-task-entity

## Context

On `master` at `14e5b8d` (R3.1 merged):

- `toolkit/code/workspace.rs → create_worktree(dir, name)` runs `git worktree add -b cortex/<slug> ../<repo>-<slug>` from HEAD. `commands/code_commands.rs → chat_create_worktree` calls it through `folders.rs → create_approved_worktree` (the source must be an approved Code folder, R1.4).
- `chat/send.ts`, before a new Code chat's first message with the worktree switch on, calls `chat_create_worktree` and sends the message with the new folder as `workdir`. `chat_send → check_new_chat` admits it (a worktree git lists for an approved folder) and `turn/engine.rs → open_conversation` builds the conversation, where `workspace.rs → set_workdir` records `Conversation.worktree {repo, branch, baseCommit, removed}` (`cortex-store`).
- `chat_code_changes` returns that record in `Changes.worktree`; the panel offers Branch mode and "Remove worktree" (`chat_remove_worktree` → `worktrees.rs → remove_worktree`, which refuses with unsaved work unless confirmed and keeps a snapshot under `refs/cortex/archive/`).
- `turn/scope.rs → scope_for` grants a chat's `workdir` read, write and shell when `folders.rs → admitted` accepts it; nothing else gives a chat a folder.
- `tools/connectors/filesystem.rs → app_directories` makes every app folder (config, data, local data, cache, log) unreachable to the file tools, even inside a session root.

## Goals / Non-Goals

**Goals:** the two entities and their seven commands, shaped so R3.3–R3.12 add fields and states rather than replace them; task creation as one backend command; worktrees in an app-owned folder that the task's tools can still use; archive and restore without losing work; R3.1's record moved into the task; a minimal list.

**Non-Goals:** see the proposal's Out of scope.

## Decisions

### D1. The entities (`toolkit/code/tasks.rs`, layer 1)

```rust
pub struct Repo {
    pub id: String,                       // uuid
    pub path: String,                     // the main checkout, canonical
    pub name: String,                     // its folder name
    pub default_branch: Option<String>,   // origin/HEAD's branch, else the branch checked out when added
    pub remote: Option<String>,           // origin's URL, else the first remote's
    pub added_at: DateTime<Utc>,
}
pub enum TaskState { Active, Archived }   // R3.3 and R3.8 add running, needs input, PR open, merged, orphan
pub struct CodeTask {
    pub id: String,                       // `code_task_id`, uuid
    pub repo_id: String,
    pub title: String,
    pub branch: String,                   // cortex/<slug>
    pub base_branch: Option<String>,      // the branch `base_commit` was taken from
    pub base_commit: String,              // the left side of the Branch diff
    pub worktree: String,                 // the folder
    pub state: TaskState,
    pub conversations: Vec<String>,       // the first is the task's own chat
    pub snapshot: Option<String>,         // ref of the uncommitted work kept at the last archive
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}
```

All exported to TypeScript (ts-rs), `camelCase`. `conversations` is a list because R3.10 (another agent on the same task) and a chat started in a task's worktree (D6) both add one; the first is the chat the list opens.

Files (report 08 §5.2): `chat/repos.json` (the list) and `chat/repos/<repo_id>/tasks/<task_id>.json` (one per task, so two tasks never write the same file), through `cortex-store`'s `read_json`/`write_json` (sealed with encryption at rest). `repos.json` is changed under `cortex_store::file_lock::hold`, read-change-write, like the audit log. A task is found by id by looking in each repository's folder (a handful of repositories).

`Conversation` (`cortex-store`) loses `worktree` and the `Worktree` struct, and gains `code_task_id: Option<String>`, also on `ConversationSummary` (for R3.3's grouping). The name is `code_task_id` because `task_id` is the scheduled task (report 08 §5.2).

### D2. The app-owned worktree folder

`settings.rs → worktrees_dir(app) = app_local_data_dir()/worktrees`. A task's worktree is `<worktrees_dir>/<repo slug>-<first 8 of repo id>/<task slug>`; the repository part keeps two repositories with the same folder name apart. Local data rather than data, because on Windows the data folder roams with the profile and a worktree with `node_modules` must not. Linux: `~/.local/share/<id>/worktrees`; macOS: `~/Library/Application Support/<id>/worktrees`; Windows: `%LOCALAPPDATA%\<id>\worktrees`.

That folder is inside the app's own folders, which the file tools refuse (`app_directories`). The file connector gets a second list, **open places inside the protected ones**: `worktrees_dir`. A path is protected when it is under a protected folder and not under an open place, compared canonical, so a symbolic link from a worktree into the app's data still resolves into the protected part and is refused. Being open lifts only the "Cortex's own data" refusal: which worktree a chat reaches is still its session scope (D4), so one task's chat cannot reach another task's worktree.

The command guardrail `turn/tools.rs → protected_places` (a change that names the config folder needs approval) is left as is. On Linux and Windows the config folder and the local data folder differ, so it never fires for a worktree. On macOS both are `Application Support/<id>`, so a write tool call that names a task's file by its absolute path asks for approval; relative paths (the tools start in the worktree) do not. Narrowing the guardrail safely (it is a substring check, and `worktrees/../` must stay guarded) is left for later; asking more is the safe side.

### D3. One command creates a task

`chat_task_create(repo_id, title) -> CodeTask` → `tasks.rs → create_task(config, worktrees_dir, code_folders, repo_id, title)`:

1. Load the repository; refuse unless its folder is still an approved Code folder (`folders.rs → check_worktree_source`, as `chat_create_worktree` did); refuse an empty title.
2. Base: the default branch's local tip (`refs/heads/<default_branch>`) when it exists, else HEAD; a repository with no commit is refused. No `git fetch` (no network call the user did not ask for).
3. `workspace.rs → create_worktree(repo, parent, name, base)`: slug from the title through `support::names::slug` (five words; a date when empty), branch `cortex/<slug>` and folder `<parent>/<slug>`, `-2`, `-3`… while either exists; `git worktree add -b <branch> <folder> <base>`. The old `create_worktree(dir, name)` beside the repository, `create_approved_worktree` and `chat_create_worktree` go.
4. A new conversation: id uuid, title = the task's title, `workdir` = the worktree, `code_task_id`; saved.
5. The task, `Active`, with that conversation; saved. If 4 or 5 fails, the worktree and its new, empty branch are removed again (`worktree remove --force`, `branch -D`), so a failed creation leaves nothing behind.

The session scope (R1.4) follows from 4: `scope_for` admits the worktree because git lists it for the approved repository (`RootOrigin::Worktree`: read, write, shell). The page sends a repository id and a title, never a folder, a branch or a permission; the global folder list is not touched.

`chat/send.ts`: with the worktree switch on, the first message no longer calls `chat_create_worktree`; it calls `chat_repo_add(path: workdir)` (idempotent, D5) and `chat_task_create`, then sends the message to the task's conversation (which exists, so `check_new_chat` and `open_conversation` take it as it is).

### D4. Archive and restore (`worktrees.rs`)

`chat_task_archive(task_id, confirmed) -> Removal` (the same `Removal` as R3.1): refuses while any of the task's conversations is answering, stops their background commands (as `chat_remove_worktree` did), then `tasks.rs → archive_task`:

- folder already gone (deleted by hand): `git worktree prune`, archived, nothing at risk;
- otherwise R3.1's `remove_worktree(dir, record, confirmed)` unchanged: `AtRisk` changes nothing; `Removed { snapshot }` sets `Archived` and records the snapshot ref.

The branch is never deleted. The conversations keep their history and their `workdir`; the folder no longer exists, so the scope grants nothing (R3.1's "stays readable").

`chat_task_restore(task_id) -> CodeTask` → `restore_task`: refuses unless `Archived`, the repository is still approved and the branch still exists; `git worktree prune`; the folder is the old path, or a `-2`… sibling if something is there now; `worktrees.rs → restore_worktree`: `git worktree add <folder> <branch>`, then, when the snapshot's parent is still the branch tip, `read-tree -u --reset <snapshot>` and `reset -q`: the files are as they were at archive time, the index is HEAD's, new files are untracked again. If the branch moved on since, the snapshot is left in its ref and the task keeps naming it. State `Active`; each conversation's `workdir` is set to the folder.

`chat_remove_worktree` goes: the Changes panel's button becomes "Archive task" and calls `chat_task_archive`.

### D5. Repositories

`chat_repo_add(path) -> Repo` → `add_repo(config, code_folders, picked, path)`: the folder must be inside an approved Code folder or chosen in the folder picker in this run (`folders.rs`, the R1.4 rules); `git rev-parse --show-toplevel` gives the checkout, which must be a main checkout (a linked worktree is refused) and must itself be inside an approved folder or picked. Already added (same canonical path): the existing record is returned. The command then approves the checkout itself as a Code folder when it is not already listed, so the worktrees git lists for it are admitted (`admitted` asks git in each approved folder; a parent folder that is not a repository lists none). Approving a Code folder grants no chat anything by itself (R1.4).

`chat_repo_list() -> Vec<Repo>`; `chat_task_list(repo_id?) -> Vec<CodeTask>`, newest first.

`chat_repo_remove(repo_id)` → `remove_repo`: refused with an error naming the count while any task is `Active`; otherwise the record and its tasks' files go. Nothing in git or on disk outside `chat/repos*` is touched; the archived tasks' branches stay in the repository; their conversations stay (their `code_task_id` then finds nothing, and they read as ordinary Code chats).

### D6. The R3.1 record moves into the task

`workspace.rs`: `Worktree { repo, branch, base_commit }` stays as the plain result of `worktree_record(dir)` (no `removed`, no TypeScript export). `set_workdir(config, chat, dir)` sets the folder and, when it is a linked worktree, `tasks.rs → join_task`: an active task whose worktree is that folder gains the conversation; otherwise the repository (found by path, or added from git without a new approval, since `chat_send` admitted the folder) gets a new task for it, titled after the branch, with the record's base. Either way the conversation gets `code_task_id`. Failure is logged and the chat goes on without a task, as before R3.1.

`chat_code_changes` reads the conversation's task (when active) for Branch mode and returns it as `Changes.task` (replacing `Changes.worktree`).

### D7. Commands and permissions

Seven commands in `commands/code_commands.rs`, thin, declared `pub(crate)` (the generator accepts it, and the plan counts public functions in `chat/`): `chat_repo_add`, `chat_repo_list`, `chat_repo_remove`, `chat_task_create`, `chat_task_list`, `chat_task_archive`, `chat_task_restore`. `scripts/generate-commands.py` puts them in the code commands' permission, which only the main window has. Git work runs on a blocking thread.

Sandboxing: every command is a click by the user; the model has no tool for them. Git is run with fixed arguments; paths come from the backend's records and from git, never from the page except the repository path in `chat_repo_add`, which passes the R1.4 checks.

### D8. The minimal list (`chat/code-tasks.ts`)

On the Code home, below the composer: each repository (name, path, default branch; "New task", "Remove repository") with its active tasks (title opens the task's chat; branch; "Archive") and, folded, its archived tasks ("Restore"). Below: an "Add" button for each approved Code folder not yet added (`get_app_settings → code_folders`), and "Add a repository…" (the folder picker, then the approval question the Code home already asks, then `chat_repo_add`). "New task" asks for a title and calls `chat_task_create`; the conversation list is refreshed. The archive flow (confirmation, then the at-risk warning with counts through `plural()`) moves from `changes.ts` into this module and both use it. "Remove repository" with active tasks is refused in the page with a whole sentence that names the count (`plural()`), and again by the backend. All new strings in the catalogue, in pt (European, "tu"), es, fr, de and ar.

### Platforms

Git is invoked as in the rest of `toolkit/code/` (`-C <dir>`, `LC_ALL=C`, `CREATE_NO_WINDOW` on Windows). Paths are compared canonical. The worktrees folder per platform is in D2, with the macOS guardrail trade-off. No platform is left out.

## Risks / Trade-offs

- **Disk use** (report 08 §8): each task is a full checkout. Archive frees it; a limit and periodic cleanup are R3.3/R3.8.
- **The worktree is under the app's data**: a reset or an uninstall that deletes that folder deletes unpushed work in active worktrees. The branch commits live in the repository and stay; R3.8's reconciliation marks such tasks orphaned.
- **macOS asks more** (D2).
- **Default branch guessed**: without `origin/HEAD` it is the branch checked out when the repository was added. Shown in the list; choosing another base is a later option.
- **Removing a repository leaves archived branches** in it: deliberate, branches are the user's.

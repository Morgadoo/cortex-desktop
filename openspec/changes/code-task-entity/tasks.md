# Tasks: code-task-entity

## 1. The entities and the store

- [ ] 1.1 `cortex-store`: `Conversation.code_task_id` (and on `ConversationSummary` / the index) replaces `worktree`; the `Worktree` struct leaves the store (design D1)
- [ ] 1.2 New `toolkit/code/tasks.rs`: `Repo`, `TaskState`, `CodeTask` (ts-rs), `chat/repos.json` and `chat/repos/<repo_id>/tasks/<task_id>.json`, load/save/find helpers (design D1)
- [ ] 1.3 `settings.rs → worktrees_dir(app)`; the file connector's open places inside the protected folders (design D2)

## 2. Repositories and tasks

- [ ] 2.1 `add_repo`, `list_repos`, `remove_repo` (design D5)
- [ ] 2.2 `workspace.rs → create_worktree(repo, parent, name, base)` replaces the old one and `create_approved_worktree`; `create_task` with rollback (design D3)
- [ ] 2.3 `worktrees.rs → restore_worktree`; `archive_task`, `restore_task` (design D4)
- [ ] 2.4 `set_workdir(config, chat, dir)` + `join_task`: the R3.1 record moves into the task; `chat_code_changes` returns `Changes.task` (design D6)
- [ ] 2.5 Commands `chat_repo_add/list/remove`, `chat_task_create/list/archive/restore`; `chat_create_worktree` and `chat_remove_worktree` removed; run `python3 scripts/generate-commands.py` and `LC_ALL=C bash scripts/generate-types.sh` (design D7)

## 3. Tests (temporary git repositories)

- [ ] 3.1 Two tasks in one repository: separate branches and worktrees, a file changed in one is not in the other, each chat's scope reaches only its own worktree
- [ ] 3.2 Creating a task sets the session scope (write and shell in the worktree, origin Worktree) and leaves the global folder list unchanged; refused for an unapproved repository
- [ ] 3.3 The worktree is under the app's worktrees folder, not inside or beside the repository; the file connector reaches it while the rest of the app's folders, and a symbolic link out of the worktree into them, stay refused
- [ ] 3.4 Archive (with the at-risk refusal, then confirmed) keeps the branch; restore recreates the worktree with the uncommitted change; a worktree deleted by hand archives; a deleted branch refuses restore
- [ ] 3.5 Removing a repository with active tasks is refused; with only archived ones it leaves the repository's files and branches as they were
- [ ] 3.6 Adding: an approved folder is added once (idempotent); a folder neither approved nor picked, and a linked worktree, are refused
- [ ] 3.7 The R3.1 tests follow the record into the task: a chat started in an existing worktree joins or creates its task with the same repository, branch and base

## 4. The interface

- [ ] 4.1 New `chat/code-tasks.ts`: the minimal list on the Code home, "New task", add a repository (approved folders and the picker), open, archive, restore, remove (design D8)
- [ ] 4.2 `chat/send.ts`: the worktree switch creates a task; `chat/changes.ts`: Branch mode and "Archive task" read `Changes.task`, archive through the shared flow
- [ ] 4.3 Run `node scripts/ui-strings.mjs`; translate the new strings into pt (European, "tu"), es, fr, de, ar; counts through `plural()`; `npm run check:i18n` passes

## 5. Verification in the app

- [ ] 5.1 On :99 with a fresh test HOME and a throwaway repository: add the repository, create two tasks, see them listed with their branches and worktrees under the app's folder; screenshots

## 6. Checks

- [ ] 6.1 Run the checks in CONTRIBUTING.md "Before you push", `LC_ALL=C bash scripts/generate-types.sh --check` and `bash scripts/openspec.sh validate code-task-entity --strict`; all pass

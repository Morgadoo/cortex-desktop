# Tasks: worktree-hygiene

## 1. The record

- [x] 1.1 `cortex-store/src/store.rs`: `Worktree { repo, branch, base_commit, removed }` (ts-rs export) and `Conversation.worktree: Option<Worktree>` (design D1)
- [x] 1.2 `toolkit/code/workspace.rs → worktree_record(dir)`: linked worktree check, main repository, branch, merge-base as base (design D2)
- [x] 1.3 `turn/engine.rs → open_conversation`: record it for a new conversation with a folder, through `workspace.rs → set_workdir` (design D2)

## 2. Ramo mode

- [x] 2.1 `workspace.rs`: `changes` split into `diff_against(dir, range, untracked)`; `branch_changes(dir, base)` for `<base>...HEAD`; `Changes.worktree` (design D3)
- [x] 2.2 `ChangesMode` enum; `chat_code_changes(conversation_id, mode)` fills `worktree` and refuses `branch` without a live record (design D3)

## 3. Removal

- [x] 3.1 New `toolkit/code/worktrees.rs`: `Removal`, `remove_worktree(dir, record, confirmed)` with the main-checkout guard, the risk counts, the snapshot under `refs/cortex/archive/`, `worktree remove` and `prune` (design D4)
- [x] 3.2 `chat_remove_worktree(conversation_id, confirmed)`: refuse while answering, stop the chat's background commands, mark the record removed (design D5)
- [x] 3.3 Run `python3 scripts/generate-commands.py` and `LC_ALL=C bash scripts/generate-types.sh`

## 4. Tests (`toolkit/code/tests.rs`, temporary git repositories)

- [x] 4.1 A created worktree's record has the repository, branch and the repository's HEAD as base; a used worktree with its own commits gets the merge-base; the main checkout gets none
- [x] 4.2 Ramo mode shows a committed change and not an uncommitted one; the uncommitted view shows the reverse
- [x] 4.3 Removal is refused with uncommitted changes, and with commits not on a remote, and changes nothing
- [x] 4.4 Removal after confirmation: snapshot ref holds the uncommitted file, folder gone, `git worktree list` no longer lists it, branch and its commits kept
- [x] 4.5 Removal leaves the main checkout's files and its own uncommitted changes untouched; a removal naming the main checkout is refused

## 5. The panel

- [x] 5.1 `chat/changes.ts`: Uncommitted | Branch switch, Branch mode without the commit box, its empty state and title (design D6)
- [x] 5.2 "Remove worktree" button, first confirmation, warning with counts (`plural()`), second call with `confirmed`; `chat/chat-view.ts` redraws the header after removal
- [x] 5.3 Run `node scripts/ui-strings.mjs`; translate the new strings into pt (European, "tu"), es, fr, de, ar; `npm run check:i18n` passes

## 6. Verification in the app

- [x] 6.1 On :99 with a fresh test HOME and a throwaway repository: start a Code chat in a new worktree, make and commit a change, see it in Ramo mode, remove the worktree (through the warning when there is unsaved work), and check the main checkout and branch afterwards; screenshots (done on Linux in Portuguese with claude-haiku-5-5: the record was stored with the repository's HEAD as base; Ramo showed the committed `app.py` while "Por confirmar" was empty; with one untracked file and one unpushed commit the warning named both; after "Remover mesmo assim" the folder was gone and pruned, the branch kept its commit, `refs/cortex/archive/…` held the file, the main checkout was clean, and the header lost Alterações and Terminal. The first screenshot showed the header's controls wrapping, so `chat/code-runs.css` now keeps them on one line and shortens the folder instead. The GTK folder picker does not work on the bare X server: the test approved the folder in the test HOME's settings and set the `workdir` preference from the inspector)

## 7. Checks

- [x] 7.1 Run the checks in CONTRIBUTING.md "Before you push", `LC_ALL=C bash scripts/generate-types.sh --check` and `bash scripts/openspec.sh validate worktree-hygiene --strict`; all pass

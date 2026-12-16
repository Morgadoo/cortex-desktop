# Tasks: worktree-hygiene

## 1. The record

- [ ] 1.1 `cortex-store/src/store.rs`: `Worktree { repo, branch, base_commit, removed }` (ts-rs export) and `Conversation.worktree: Option<Worktree>` (design D1)
- [ ] 1.2 `toolkit/code/workspace.rs → worktree_record(dir)`: linked worktree check, main repository, branch, merge-base as base (design D2)
- [ ] 1.3 `turn/engine.rs → open_conversation`: record it for a new conversation with a folder (design D2)

## 2. Ramo mode

- [ ] 2.1 `workspace.rs`: `changes` split into `diff_against(dir, range, untracked)`; `branch_changes(dir, base)` for `<base>...HEAD`; `Changes.worktree` (design D3)
- [ ] 2.2 `ChangesMode` enum; `chat_code_changes(conversation_id, mode)` fills `worktree` and refuses `branch` without a live record (design D3)

## 3. Removal

- [ ] 3.1 New `toolkit/code/worktrees.rs`: `Removal`, `remove_worktree(dir, record, confirmed)` with the main-checkout guard, the risk counts, the snapshot under `refs/cortex/archive/`, `worktree remove` and `prune` (design D4)
- [ ] 3.2 `chat_remove_worktree(conversation_id, confirmed)`: refuse while answering, stop the chat's background commands, mark the record removed (design D5)
- [ ] 3.3 Run `python3 scripts/generate-commands.py` and `LC_ALL=C bash scripts/generate-types.sh`

## 4. Tests (`toolkit/code/tests.rs`, temporary git repositories)

- [ ] 4.1 A created worktree's record has the repository, branch and the repository's HEAD as base; a used worktree with its own commits gets the merge-base; the main checkout gets none
- [ ] 4.2 Ramo mode shows a committed change and not an uncommitted one; the uncommitted view shows the reverse
- [ ] 4.3 Removal is refused with uncommitted changes, and with commits not on a remote, and changes nothing
- [ ] 4.4 Removal after confirmation: snapshot ref holds the uncommitted file, folder gone, `git worktree list` no longer lists it, branch and its commits kept
- [ ] 4.5 Removal leaves the main checkout's files and its own uncommitted changes untouched; a removal naming the main checkout is refused

## 5. The panel

- [ ] 5.1 `chat/changes.ts`: Uncommitted | Branch switch, Branch mode without the commit box, its empty state and title (design D6)
- [ ] 5.2 "Remove worktree" button, first confirmation, warning with counts (`plural()`), second call with `confirmed`; `chat/chat-view.ts` redraws the header after removal
- [ ] 5.3 Run `node scripts/ui-strings.mjs`; translate the new strings into pt (European, "tu"), es, fr, de, ar; `npm run check:i18n` passes

## 6. Verification in the app

- [ ] 6.1 On :99 with a fresh test HOME and a throwaway repository: start a Code chat in a new worktree, make and commit a change, see it in Ramo mode, remove the worktree (through the warning when there is unsaved work), and check the main checkout and branch afterwards; screenshots

## 7. Checks

- [ ] 7.1 Run the checks in CONTRIBUTING.md "Before you push", `LC_ALL=C bash scripts/generate-types.sh --check` and `bash scripts/openspec.sh validate worktree-hygiene --strict`; all pass

# Tasks: task-pr-merge-cleanup

## 1. Records, PR and CI (layer 1)

- [x] 1.1 `pull_requests.rs`: `CheckState` enum for `Check.state` (same strings), ts-rs on `Check`; `PrStatus.head` from `headRefOid` / `sha` (design D1)
- [x] 1.2 New `toolkit/code/task_pr.rs`: `Forge`, `PrState`, `CiState`, `TaskPr`, `MergeVia`, `Merged`, `MergeMethod`, `PrRoute`, `PrDraft`, `Forges`; `ci_of`; `TaskState::Orphan`, `CodeTask.pr`, `CodeTask.merged` in `tasks.rs` (D1)
- [x] 1.3 `route`, `draft` (title, body from commits and diff stat), `open_pr` (push, gh/glab create, view, compare page fallback), `push`, `refresh_pr`, `merge_pr` through the CLI, `ci_failures` (D2–D6)
- [x] 1.4 `terminal` and `next_poll`: the polling state machine (D4)
- [x] 1.5 `task_runs.rs`: `TaskActivity::{PrOpen, Merged, Orphan}` and `resting` (D9)

## 2. Merge, cleanup, reconciliation (layer 1)

- [x] 2.1 New `toolkit/code/integration.rs`: `merge_locally` (merge-tree, commit-tree, fast-forward or update-ref) (D6)
- [x] 2.2 `cleanup_task` through `archive_task`; `checkpoints.rs → delete_points` (D7)
- [x] 2.3 `reconcile` (orphans, merged outside) and `forget_task`; `restore_task` accepts an orphan (D8)
- [x] 2.4 Tests with temporary repositories, a local bare remote and fake `gh`/`glab` scripts: the drafted body; open through a fake gh (push reached the bare remote, PR recorded); CI polling state machine (backoff, reset on change, stop when terminal); refresh marks merged; "Corrigir CI" message with the log tail; cleanup with uncommitted changes (snapshot kept, branch kept), with unpushed unmerged commits (refused, nothing changed), after merge (branch here and on the remote and checkpoint refs deleted); local merge (merge commit and squash; checked-out main fast-forwarded; conflict refused; dirty worktree refused); orphan detection, restore and forget; merged-outside detection; statuses

## 3. Polling loop and commands

- [x] 3.1 New `automation/pr_watch.rs`: `PrWatches` part, `watch` (D4)
- [x] 3.2 New `commands/code_task_commands.rs`: `chat_task_pr_draft`, `chat_task_pr_open`, `chat_task_push`, `chat_task_unpushed`, `chat_task_pr_refresh`, `chat_task_ci_failures`, `chat_task_merge`, `chat_task_cleanup`, `chat_task_reconcile`, `chat_task_forget`; the same "stop the task's work" steps as `chat_task_archive`; permission in `capabilities/chat.json`; run `python3 scripts/generate-commands.py` and `LC_ALL=C bash scripts/generate-types.sh` (D12)

## 4. The interface

- [x] 4.1 New `chat/task-pr.ts`: draft dialog with push confirmation, the task's PR bar (checks, push, Corrigir CI with `fixCiMessage`, merge with method, cleanup), `cleanupTask`, `reconcileTasks`; `chat/changes.ts` uses them in a task's chat (D10)
- [x] 4.2 `chat/code-status.ts`: badges for the new kinds; `chat/code-tasks.ts`: orphan Restore/Forget, merged Clean up; `shell/main.ts`: reconciliation once, reload on PR statuses
- [x] 4.3 CSS on tokens
- [x] 4.4 `chat/task-pr.test.ts` and `code-status.test.ts`: CI summary, merge methods per route, cleanup lines and messages, the "Fix CI" message and its fences, the new badges
- [x] 4.5 Run `node scripts/ui-strings.mjs`; translate the new strings into pt (European, "tu"), es, fr, de, ar; counts through `plural()`; `npm run check:i18n` passes

## 5. Verification in the app

- [x] 5.1 On :99 with a fresh test HOME, a throwaway repository with a local bare remote and a fake `gh` on PATH: open a PR (draft dialog, push confirmation), CI running then failing then passing, merge, cleanup; a second repository with no remote merged locally and cleaned up; an orphan after deleting a worktree by hand; screenshots (done on Linux in Portuguese, fake gh backed by a local bare remote, commits made by hand in the worktrees: the draft dialog showed the generated title and body, the title was edited, the push was confirmed and reached the bare remote; PR #42 showed CI running, then failing (badge CI a falhar, checks listed, Corrigir CI offered), then passing; merge with a merge commit through the fake gh; Limpar with an uncommitted file kept a snapshot and both branches, Restaurar brought the file back, a commit made after the merge made Limpar refuse with nothing changed, and without it Limpar deleted the branch here and on the remote; the solo repository merged locally (merge commit on its checked-out main) and was cleaned up; after a restart a worktree deleted by hand showed Órfã with Restaurar and Esquecer, and a branch merged by hand showed Integrada with Limpar; Restaurar and Esquecer both worked, the branch stayed. Corrigir CI was not sent: the test profile had only the Claude Code agent program, whose model is not chosen here; its message is covered by `task-pr.test.ts`. Found and fixed on the way: the PR state read "Abrir" (the verb) and check states and the Forget dialog's body were left untranslated)

## 6. Checks

- [x] 6.1 Run the checks in CONTRIBUTING.md "Before you push", `LC_ALL=C bash scripts/generate-types.sh --check` and `bash scripts/openspec.sh validate task-pr-merge-cleanup --strict`; all pass; all pass (the record types moved to `task_pr/types.rs` to keep `task_pr.rs` under 800 lines)

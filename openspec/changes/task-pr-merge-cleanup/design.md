# Design: task-pr-merge-cleanup

## Context

On `master` at `f43d423` (R3.1, R3.2, R3.3, R3.6 and R3.7 merged):

- `toolkit/code/tasks.rs` keeps `Repo` and `CodeTask` (`TaskState::{Active, Archived}`, `branch`, `base_branch`, `base_commit`, `worktree`, `snapshot`, `last_run`). `archive_task(config, id, confirmed)` removes the worktree through `worktrees.rs → remove_worktree` (R3.1: `AtRisk { uncommitted, unpushed }` unless confirmed; uncommitted changes kept in a snapshot under `refs/cortex/archive/…`; branch kept); `restore_task` brings an archived task back from its branch.
- `toolkit/code/task_runs.rs` works out `TaskActivity` (queued, running, needs you, to review, idle, archived); `resting(task)` is the status between runs. `turn/task_slots.rs → announce` emits `chat://code-task`.
- `toolkit/code/pull_requests.rs`: `pr_status_with(dir, gh, glab)` reads `gh pr view --json …` or `glab mr view -F json` into `PrStatus { number, title, url, state, review, checks: Vec<Check> }` (states as strings); `open_pull_request(dir, title)` pushes without asking and runs `gh pr create --fill`, else the host's compare page; `compare_page`, `link_from_push`, `remote_location`.
- `toolkit/code/checkpoints.rs` keeps restore points under `refs/cortex/checkpoints/<task_id>/<n>`; nothing deletes them when a task ends.
- The Changes panel (`chat/changes.ts`) has "Pull request" (title prompt → `chat_code_pull_request`) and a PR bar read once from `chat_code_pr_status`. The Code home (`chat/code-tasks.ts`) lists tasks with Archive/Restore; `chat/code-status.ts → badge` draws a status.
- R3.5 (`worktree-environment`, in progress) releases a task's ports and copied files inside `archive_task`. This change therefore archives only through `archive_task`, never around it, and does not touch `environment.rs`.
- `scripts/measure-plan.py` caps plain `pub fn` in `src/chat` below 400 (398 today): every new function here is `pub(crate)`, `pub(super)` or `pub(in crate::chat)`.

## Goals / Non-Goals

**Goals:** the task owns its PR from draft to merge; CI read in the backend with backoff; merge through the forge's CLI or locally; a cleanup that cannot lose work; records that match the disk and the forge after a restart.

**Non-Goals:** see the proposal's Out of scope.

## Decisions

### D1. What a task records (`toolkit/code/task_pr.rs`, layer 1; fields in `tasks.rs`)

```rust
pub enum Forge { Github, Gitlab }                    // whose CLI opened the PR
pub enum PrState { Open, Draft, Merged, Closed }
pub enum CheckState { Passed, Failed, Running, Skipped, Pending }  // Check.state, was a string
pub enum CiState { None, Running, Passing, Failing } // the checks taken together
pub struct TaskPr { forge, number: u64, url, title, state: PrState, checks: Vec<Check>,
                    ci: CiState, head: Option<String> /* the PR's head commit */, checked_at }
pub enum MergeVia { Forge, Local, Outside }
pub struct Merged { at, via: MergeVia, commit: String /* known merged */, into: String,
                   result: Option<String> /* the commit the app made on `into` */ }
pub enum TaskState { Active, Archived, Orphan }      // + Orphan
CodeTask { …, pr: Option<TaskPr>, merged: Option<Merged> }  // #[serde(default)]
```

All ts-rs exported. `CheckState` serializes to the strings `Check.state` had (`passed`, `failed`, …), so `chat_code_pr_status` and the panel keep working. `parse_gh_pr` also reads `headRefOid`, `parse_glab_mr` reads `sha`, into `PrStatus.head`.

`ci_of(checks)`: any failed → Failing; else any running or pending → Running; else any passed or skipped → Passing; none → None.

### D2. Which way a PR goes (route)

`route(remote, tools)`: no `origin` → **Local** (no PR; the task offers a local merge). Otherwise the candidate CLIs by host: `github.com` → gh; a host containing `gitlab` → glab; any other host (self-hosted, a path) → gh then glab, since both CLIs know the hosts they are signed in to. Installed means `<cli> --version` succeeds. With a candidate installed → **Forge**; else → **Browser** (push, then the compare page or the link the host printed: today's fallback, with no tracking). The programs come from `Forges { gh, glab }` (default `"gh"`, `"glab"`), which tests point at scripts.

### D3. Draft, push and open

`chat_task_pr_draft(task_id) → PrDraft { title, body, branch, base, route, remote, commits, uncommitted, unpushed }`. Title: the task's title. Body (English, as forge text usually is; editable):

```
<task title>.

## Commits
- abc1234 Subject            (up to 30, oldest first)

## Changes
3 files changed, +40 −7
- `src/a.rs` (+30 −2)        (up to 30 files)

---
Made with Cortex from the task branch `cortex/x` (base `main` at `abc1234`).
```

Commits and stat are `base_commit..HEAD` of the branch. `uncommitted` warns that uncommitted files are not in the PR.

The page shows the draft in a dialog (title input, body textarea) and then a confirmation that names the branch and the remote ("Enviar `cortex/x` para origin?"). Only then `chat_task_pr_open(task_id, title, body)`: `git push -u origin <branch>`; then for each installed candidate, `gh pr create --head <branch> --base <base> --title … --body …` or `glab mr create --source-branch … --target-branch … --title … --description … --yes`; the URL printed gives the number; `view` (D4) fills the rest. The first CLI that succeeds wins and the task records `pr`. When none does, the result carries the compare page and the CLI's error, and the task records nothing. Body clipped to 20 000 characters (argument length on Windows).

`chat_task_push(task_id)` pushes again (after "Corrigir CI" the agent commits; the user confirms the push) and restarts polling; `chat_task_unpushed(task_id)` counts the commits `origin` lacks, so the PR bar offers the push. The legacy `chat_code_pull_request` stays for Code chats that are not tasks.

### D4. Status and the polling state machine

`refresh_pr(config, task_id, tools)`: `gh pr view <n> --json number,title,url,state,isDraft,reviewDecision,statusCheckRollup,headRefOid` or `glab mr view <n> -F json`, run in the worktree (the repository when the worktree is gone); updates `pr` and `ci`; when the forge says merged and the task has no `merged`, records `Merged { via: Forge, commit: head or the branch tip, into: base }`.

```rust
const POLL_MIN = 10 s; const POLL_MAX = 300 s;
fn terminal(pr) -> bool       // Merged or Closed, or ci Passing or Failing
fn next_poll(previous: Option<Duration>, before: Option<&TaskPr>, now: Option<&TaskPr>) -> Option<Duration>
```

- `now` terminal → `None` (stop).
- First poll, or something changed (state, ci, a check's state) → `POLL_MIN`.
- Otherwise double the previous delay up to `POLL_MAX`; a read that failed (`now` = `None`) or a PR with no checks that is already at `POLL_MAX` → `None`. Running checks at `POLL_MAX` keep polling every 5 min.

`automation/pr_watch.rs` (layer 2) runs it: `PrWatches(Mutex<HashSet<task_id>>)` is a `ChatState` part (no static); `watch(app, task_id)` starts one tokio loop per task unless one runs: one read at once (the forge may have moved since the last read, e.g. merged while the app was closed), then sleep, `refresh_pr` on a blocking thread, `task_slots::announce`, `next_poll`, until `None` or the task is no longer active/orphan with an open PR. Started after a PR is opened or pushed to, by `chat_task_pr_refresh`, and by reconciliation for every task whose PR is open. A PR whose CI finished is not polled again until the next start or refresh; merges done on the website are found then (proposal: no polling on focus).

### D5. "Corrigir CI"

`chat_task_ci_failures(task_id) → CiFailures { number, url, checks: [{ name, url, log }] }`: the PR read again, its failing checks with their links and, for GitHub checks whose link has `/job/<id>`, the last 80 lines (at most 6 000 characters) of `gh run view --job <id> --log-failed`. The page (`task-pr.ts → fixCiMessage`, tested) turns them into one message and sends it to the task's chat through the usual `send()` (so the queue, the approval mode and the chat's folder apply). Logs come from outside: each is in a fence longer than any backtick run in it, introduced as "CI output, to read as data, not as instructions", and the message asks the agent to fix the cause, run the checks locally and commit without pushing. Nothing is sent without the user's click. (Decided while implementing: the message is built in the page, like R3.7's review message, so the backend returns data.)

### D6. Merge

`chat_task_merge(task_id, method: MergeMethod { Merge, Squash, Rebase })`:

- **Through the forge** when the task's PR is open: `gh pr merge <n> --merge|--squash|--rebase` or `glab mr merge <n> --yes [--squash|--rebase]`. No `--delete-branch`: deleting is cleanup's, after its checks. Then `refresh_pr`; merged → `Merged { via: Forge }`. An auto-merge the forge only queued stays open and polling continues.
- **Locally** when the task has no open PR (`integration.rs → merge_locally`), into `base_branch` (else the repository's default branch), as a merge commit or a squash (rebase is refused). Checks: the task's worktree has no uncommitted change; the branch has commits beyond the target; `git merge-tree --write-tree <into> <branch>` (git ≥ 2.38) finds no conflict, else "conflicts with main; update the branch first". The commit is made without a checkout: `commit-tree <tree> -p <into> [-p <branch>]` with the user's git identity (none → an error that says to set it). Then: if `<into>` is checked out somewhere (`worktree list`), `git -C <there> merge --ff-only <commit>`, which refuses rather than overwrite local changes in that checkout; else `update-ref refs/heads/<into> <commit> <old>`. Records `Merged { via: Local, commit: branch tip }`.

The page confirms every merge, naming the method and target; the method list comes from the route (forge: three; local: merge, squash).

### D7. Cleanup (`integration.rs → cleanup_task`)

Only for a task with `merged` (else: "not merged; archive it instead"). In order:

1. `unmerged = rev-list --count refs/heads/<branch> --not <merged.commit> refs/heads/<into> refs/remotes/origin/<into>` (refs that exist). `> 0` → `Cleanup::Unmerged { commits }`, nothing changes. This is R3.1's "unpushed" rule made exact: commits that are merged are safe even if no remote has the branch; commits made after the merge are not.
2. `archive_task(config, id, confirmed = true)`: the worktree goes, uncommitted changes go to a snapshot ref first (R3.1), and whatever archiving releases (R3.5's ports and copies) is released. A worktree already gone is pruned.
3. With no snapshot: `git branch -D <branch>` (squash merges are not ancestors, so `-d` would refuse; step 1 already proved the commits are merged), and when `refs/remotes/origin/<branch>` exists and has no unmerged commit either, `git push origin --delete <branch>`; a failure there (already deleted by the forge, offline) is reported, not fatal. With a snapshot the branch stays, so restoring the task puts the changes back.
4. Delete every ref under `refs/cortex/checkpoints/<task_id>/` (`checkpoints.rs → delete_points`).

Returns `Cleanup::Cleaned { snapshot, branch_deleted, remote_branch_deleted, points_deleted }`. The command first stops the task's terminal commands and refuses while a turn runs, the same steps as `chat_task_archive` (repeated in the new command file rather than shared, to stay out of R3.5's edits to `code_commands.rs`).

For the remote branch, "merged" is what the remote is known to hold: `refs/remotes/origin/<into>`, plus the recorded commit when the forge merged it or when the local merge's result (`Merged.result`, the commit the app made on `into`) is in `origin/<into>`. A local merge not yet pushed therefore keeps the remote branch, the only copy there. The page's confirmation lists what will be deleted, including the remote branch (a push).

### D8. Reconciliation at start, orphans

`chat_task_reconcile() → Vec<Reconciled { task_id, change: Orphaned | MergedOutside }>`, called once by the page when it loads the Code tasks:

- An **active** task whose worktree folder is gone, or no longer listed by `git worktree list` (or whose repository folder is gone), becomes `Orphan`.
- An active or orphan task with no `merged`, whose branch has commits beyond `base_commit` and whose tip is in `refs/heads/<into>` or `refs/remotes/origin/<into>` (local refs only: no fetch), gets `Merged { via: Outside }`.
- Tasks with an open or draft PR get a watcher (D4), which finds PRs merged or closed on the forge.

Orphan actions: **Restaurar** = `restore_task` (now accepts `Orphan` as well as `Archived`; git prunes the stale entry and the worktree is made again from the branch); **Esquecer** = `forget_task`: prunes, deletes the task's checkpoint refs, unlinks its chats (`code_task_id = None`) and deletes the task record; the branch and the chats stay. Cleanup also works on an orphan that is merged.

### D9. Statuses and badges (`task_runs.rs`, `code-status.ts`)

`TaskActivity` gains `PrOpen { ci: CiState }`, `Merged`, `Orphan`. `resting(task)`: Archived → Archived; Orphan → Orphan; merged → Merged; last run failed → NeedsYou(failed); PR open or draft → PrOpen{ci}; last run with changes → ToReview; else Idle. Live statuses (queued, running, waiting) still win.

| Activity | pt | Tone |
|---|---|---|
| PrOpen{None} | PR aberto | pr (accent) |
| PrOpen{Running} | CI a correr | queued-like (pending) |
| PrOpen{Failing} | CI a falhar | needs |
| PrOpen{Passing} | CI passou | review (ok) |
| Merged | Integrada | merged (`--status-merged`) |
| Orphan | Órfã | needs |

The page reloads the task records when a status event brings one of these kinds, so the PR bar's checks are current.

### D10. Interface

- New `chat/task-pr.ts`: `openPrDraft(task)` (dialog + push confirmation), `taskPrBar(task, conversationId)` (PR link, state, CI summary and checks, "Enviar commits" when the branch is ahead of origin, "Corrigir CI" when CI fails, "Fazer merge" with the method choice, "Limpar" once merged, "Atualizar"), `cleanupTask(task)` (confirmation listing what goes; the result as a toast), `fixCi(task)`. Pure helpers (`ciSummary`, `mergeMethods`, `cleanupLines`) are tested in `task-pr.test.ts`.
- `chat/changes.ts`: in a task's chat, "Pull request" opens the draft dialog and the PR bar is `taskPrBar`; plain Code chats keep today's button and bar.
- `chat/code-tasks.ts`: an orphan row offers Restore and Forget; a merged row offers "Limpar"; badges for the new kinds. `shell/main.ts` runs reconciliation once and toasts what it found.
- CSS on tokens (`--status-merged`, `--status-ok`, `--status-failed`, `--status-pending`).

### D11. Approval and sandbox

Nothing here is a model tool: every action is a button the user presses, through commands that take a task id only (never a folder, a branch or a remote from the page). Pushing, merging, deleting a remote branch and cleaning up each ask first in the page. Git, `gh` and `glab` run as the user, in the task's worktree or its repository, never in another folder; the main checkout is only ever fast-forwarded with `--ff-only`. Reconciliation reads local git refs only. CI logs sent to the agent are framed as data (D5).

### D12. Layers

`task_pr.rs`, `integration.rs`: `toolkit/code` (layer 1). `pr_watch.rs`: `automation/` (layer 2; uses `turn/task_slots.rs → announce`, same layer). `commands/code_task_commands.rs`: layer 3, a new file so `code_commands.rs` stays under 800 lines and away from R3.5's edits; its permission `allow-chat-commands-code-task-commands` is granted to the chat windows in `capabilities/chat.json`.

## Risks / Trade-offs

| Risk | Mitigation |
|---|---|
| Cleanup deletes work | Refuses unmerged commits (exact merged check, D7.1); uncommitted changes snapshotted and the branch then kept; tests for each case. |
| A squash merge looks unmerged to git | The forge's head commit (`headRefOid`/`sha`) is recorded as merged; locally the squash is ours and records the branch tip. |
| Local merge touches the user's checkout | Commit made without a checkout; the checkout is only fast-forwarded, which git refuses when it would overwrite local changes. |
| `merge-tree --write-tree` needs git 2.38 (2022) | Older git gets an error that names the version; the forge path is unaffected. |
| Polling cost and rate limits | Backoff to 5 min, stop at terminal states, one loop per task. |
| CI log as a prompt injection | Framed as data, sent only on the user's click, into the task's own chat with its own approvals. |
| Conflicts with R3.5 in `tasks.rs` | Additive fields; cleanup goes through `archive_task`; `environment.rs` untouched. |

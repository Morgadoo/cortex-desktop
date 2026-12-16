# Proposal: task-pr-merge-cleanup

## Why

Roadmap phase **R3 (Código)**, package R3.8. Source: report 08 §5.3 (the task's life: "PR aberto", "Integrado", "Arquivada"; points 6 PR, 7 merge, 8 cleanup), §7 phase 5 (PR with a generated body, CI polling, "Corrigir CI", merge with `gh`/`glab`/local, automatic cleanup) and §8 (the risk "the task says PR open but it was closed on the forge; the worktree was deleted by hand" → reconciliation at start and the "órfã" state). R3's "Feito quando" asks: "De uma tarefa abre-se o PR, vê-se o CI e faz-se o merge; a limpeza nunca apaga trabalho por guardar (teste)".

After R3.1–R3.3 and R3.6 a task has a branch, a worktree, a status badge and restore points, but its life stops at "Para rever":

- **The PR is not the task's.** The Changes panel's "Pull request" asks for a title, pushes without asking and runs `gh pr create --fill`; the task does not know its PR afterwards, so no badge says "PR aberto" or "CI a falhar", and CI is only read when the panel is open.
- **Nothing merges.** The user leaves the app to merge, and a repository with no forge has no way at all.
- **Nothing cleans up after a merge.** The worktree, the branch (here and on the remote) and the restore points stay until the user archives by hand, and the archive does not know the work is merged, so it warns about "unpushed" commits that are already in the default branch.
- **The app trusts its records.** A worktree deleted by hand still shows as an active task; a PR merged on the website still shows as open.

## What Changes

- **A task knows its pull request** (`CodeTask.pr`: forge, number, URL, state, checks, CI summary, head commit) and whether it was merged (`CodeTask.merged`: when, how, the commit known merged).
- **"Abrir PR"** from a task: the backend drafts a title and body from the task, its commits and the diff stat; the user edits them, and confirms pushing the branch to `origin` before anything leaves the computer. Then `gh pr create` (GitHub) or `glab mr create` (GitLab); with a remote but neither CLI, the host's new-PR page opens as today; with no remote there is no PR and the task offers a local merge.
- **CI polling**: while a task's PR is open and its checks are not finished, the backend reads its status with backoff (10 s doubling to 5 min, faster again when something changes) and stops when the PR is merged or closed or every check has finished. The badge and the PR bar follow live; the checks are listed.
- **"Corrigir CI"**: sends the task's agent one message with the failing checks and the tail of their logs (GitHub: `gh run view --log-failed`), marked as tool output, not instructions.
- **"Fazer merge"**: through the CLI with the method chosen (merge, squash or rebase), or locally into the default branch (merge commit or squash) when the task has no PR. Confirmed first. The local merge refuses conflicts and uncommitted changes, and never touches a dirty main checkout.
- **Safe cleanup after a merge**: archive the task through the archive path (so what archiving releases, such as R3.5's ports, is released), keeping uncommitted changes in a snapshot ref; refuse when the branch has commits that are not merged; delete the branch here and on `origin` only when everything on it is merged and nothing was snapshotted; delete the task's restore point refs.
- **Reconciliation at start**: an active task whose worktree is gone becomes **Órfã**, with "Restaurar" (worktree again from the branch) and "Esquecer" (drop the record; branch and chats stay); a task whose branch is already in the default branch is marked merged ("integrada fora da app") and offered cleanup; open PRs are polled again, which finds PRs merged on the forge.
- **New badges** next to R3.3's: *PR aberto*, *CI a correr*, *CI a falhar*, *CI passou*, *Integrada*, *Órfã*.
- Strings in five languages (European Portuguese with "tu"); CSS on the design tokens.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `code/tasks`: a task's pull request, CI polling, "Corrigir CI", merge, safe cleanup, reconciliation at start, the orphan state and the new badges.

## Impact

- Rust: new `toolkit/code/task_pr.rs` (layer 1: PR draft, open, status, CI state machine, merge through a CLI, the "Corrigir CI" message) and `toolkit/code/integration.rs` (layer 1: local merge, cleanup, reconciliation, forget); `toolkit/code/tasks.rs` (`TaskState::Orphan`, `CodeTask.pr`, `CodeTask.merged`, restore from orphan); `task_runs.rs` (new activities); `checkpoints.rs` (delete a task's points); `pull_requests.rs` (`CheckState` enum); new `automation/pr_watch.rs` (layer 2: the polling loop, a `ChatState` part); `commands/code_commands.rs` (new commands); generated `handlers.rs`, `permissions/commands.toml`, `ipc.ts`, `commands.ts`.
- Webview: new `chat/task-pr.ts` (+ test): the draft dialog, the task's PR bar, merge and cleanup; `chat/changes.ts`, `chat/code-tasks.ts`, `chat/code-status.ts`, `shell/main.ts`; CSS.
- Stored format: `CodeTask` gains `pr` and `merged`; `TaskState` gains `orphan`. No migration (proposal rule: no users yet).
- Network: only what the user starts or set up: a push the user confirms, and `gh`/`glab`, which the user installed and signed in to, for a PR the user opened. Nothing is fetched at start beyond polling PRs already opened from the app. Linux, macOS and Windows alike (git, `gh` and `glab` run the same; scripts in tests are Unix-only and skipped elsewhere).

## Out of scope

- "Atualizar a partir da base" (a rebase done by the agent) and the overlap warning between tasks (report 08 §5.3 point 7, §8): a conflicting local merge is refused with a message.
- The repository board's "PR aberto" and "Integrado" columns (R3.9): it reads the same badges.
- Keeping only the N newest archived tasks and periodic pruning (report 08 §5.3 point 8).
- Reviews (approved, changes requested) as their own badge; the PR bar shows them as today.
- Gitea, Forgejo and Bitbucket CLIs: their remotes keep the compare page, with no tracking.
- Polling while the window is hidden versus focused: polling runs in the backend whatever the window does, with backoff; a refresh on focus is not added.
- A real pull request on GitHub in the tests or the app check: both use a local bare remote and a fake `gh` script.

# Spec Delta: code/tasks

## ADDED Requirements

### Requirement: A pull request is opened from a task with a generated, editable description
From a code task the user SHALL be able to open a pull request whose title and body the app drafts from the task's title, its commits since its base and their diff stat, and which the user can edit before sending. The PR SHALL be opened with `gh` for GitHub or `glab` for GitLab when installed, else through the host's new-pull-request page, and the task SHALL record the PR it opened.

#### Scenario: The drafted body
- **WHEN** the user asks to open a PR for a task with two commits that change three files
- **THEN** the draft's title is the task's title and its body lists both commits and the three files with their added and removed lines

#### Scenario: Through the GitHub CLI
- **WHEN** the user sends the draft, confirms the push, and `gh` is installed and signed in
- **THEN** the branch is pushed, the PR is created with the edited title and body, and the task shows it as open with its number

### Requirement: Pushing asks first, and a repository without a remote merges locally
The app SHALL ask before pushing a task's branch, naming the branch and the remote. When the task's repository has no remote, the app SHALL offer no PR and SHALL offer a local merge into the default branch instead.

#### Scenario: Pushing asks first
- **WHEN** the user sends the edited draft
- **THEN** the app asks to push the branch to the named remote, and nothing is pushed if the user declines

#### Scenario: No remote
- **WHEN** the task's repository has no remote
- **THEN** no PR is offered and the task offers a local merge into its default branch

### Requirement: The CI of a task's PR is polled until it ends
While a task's PR is open and its checks have not finished, the backend SHALL read the PR's state and checks with a delay that starts at 10 seconds, doubles up to 5 minutes, and starts again at 10 seconds when anything changes. It SHALL stop when the PR is merged or closed, when every check has finished, or when a PR with no checks or a failing read reaches the longest delay. The task's badge and its PR bar SHALL show the state and each check.

#### Scenario: Checks running then failing
- **WHEN** a task's PR has a check running and on a later read that check failed
- **THEN** the badge reads "CI a correr", then "CI a falhar", the failing check is listed, and polling stops

#### Scenario: Backoff
- **WHEN** three reads in a row return the same running checks
- **THEN** the delays between them are 10, 20 and 40 seconds

#### Scenario: Merged on the forge
- **WHEN** a read finds the task's PR merged
- **THEN** the task is marked merged and offers cleanup, and polling stops

### Requirement: "Corrigir CI" sends the failures to the task's agent
When a task's CI fails, the user SHALL be able to send the task's chat one message naming each failing check with its link and, where the forge provides it, the end of its log, framed as data rather than instructions. Nothing SHALL be sent without the user's action.

#### Scenario: Fixing a failing check
- **WHEN** the user presses "Corrigir CI" on a task whose check "lint" failed
- **THEN** the task's chat receives a message that names "lint", includes the end of its log and asks the agent to fix the cause

### Requirement: A task is merged through its forge or locally
The user SHALL be able to merge a task after confirming: through the forge's CLI with the method chosen (merge, squash or rebase) when the task has an open PR, or locally into its default branch (merge commit or squash) when it has none. A local merge SHALL be refused when the task's worktree has uncommitted changes or the branch conflicts with the target, and SHALL NOT change a checkout of the target branch except by a fast-forward that git allows.

#### Scenario: Merging the PR
- **WHEN** the user merges a task's open PR with squash and confirms
- **THEN** the forge's CLI merges it with squash and the task's badge reads "Integrada"

#### Scenario: Local merge
- **WHEN** the user merges a task with one commit locally into `main` with a merge commit
- **THEN** `main` gains a merge commit whose second parent is the task's branch, the main checkout on `main` shows the merged files and no uncommitted change, and the task reads "Integrada"

#### Scenario: Conflicts
- **WHEN** the task's branch and `main` changed the same lines
- **THEN** nothing is merged and the user is told the branch conflicts with `main`

### Requirement: Cleanup after a merge never deletes unsaved work
Cleaning up a merged task SHALL archive it through the same path as archiving, keeping uncommitted changes in a snapshot ref first. It SHALL be refused, changing nothing, when the task's branch has commits that are not merged. It SHALL delete the task's branch locally, and on the remote when the remote branch has no unmerged commit, only when everything on it is merged and no snapshot was needed, and SHALL delete the task's restore point refs.

#### Scenario: After a merge
- **WHEN** the user cleans up a task whose branch was merged and whose worktree has nothing uncommitted
- **THEN** the worktree is gone, the branch is deleted here and on the remote, no ref under `refs/cortex/checkpoints/<task>/` is left, and the task is archived

#### Scenario: Uncommitted changes
- **WHEN** the user cleans up a merged task whose worktree has an uncommitted change
- **THEN** a snapshot ref holds the change, the branch is kept, and restoring the task puts the change back

#### Scenario: Commits made after the merge
- **WHEN** the user cleans up a merged task whose branch gained a commit after the merge that is on no remote
- **THEN** nothing is removed or deleted and the user is told one commit is not merged

### Requirement: Tasks are reconciled with the disk and the forge at start
When the app starts, an active task whose worktree folder is gone or no longer listed by git SHALL become orphaned, shown as "Órfã" with the actions restore (the worktree again from the branch) and forget (the task record goes; its branch and chats stay). A task whose branch is already contained in its default branch SHALL be marked merged outside the app and offered cleanup. Tasks with an open PR SHALL be polled again, which finds PRs merged on the forge.

#### Scenario: Worktree deleted by hand
- **WHEN** the user deletes a task's worktree folder outside the app and starts the app
- **THEN** the task reads "Órfã", and restoring it makes the worktree again from its branch

#### Scenario: Forgetting an orphan
- **WHEN** the user forgets an orphaned task
- **THEN** the task leaves the list, its branch is still in the repository and its chat is still listed

#### Scenario: Merged outside the app
- **WHEN** the task's branch was merged into `main` from a terminal and the app starts
- **THEN** the task reads "Integrada" and offers cleanup

### Requirement: Pull request, merge and orphan states have badges
Besides the statuses of R3.3, a task's badge SHALL read "PR aberto", "CI a correr", "CI a falhar" or "CI passou" while its PR is open, "Integrada" once merged and not yet cleaned up, and "Órfã" when its worktree is gone. A running, queued or waiting turn SHALL still show as such.

#### Scenario: A PR with passing checks
- **WHEN** a task's PR is open and all its checks passed
- **THEN** its badge reads "CI passou" in the sidebar and on the Code home

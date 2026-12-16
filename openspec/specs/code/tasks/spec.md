# code/tasks Specification

## Purpose

Defines the Código pillar's repositories and code tasks: what they record, how a task is created, archived and restored, where its worktree lives, and the list that shows them.

## Requirements

### Requirement: Repositories are added by the user
The backend SHALL keep a list of repositories, each with its main checkout's folder, name, default branch and remote. It SHALL add a repository only from a folder inside one the user approved for Code work or chose in the folder picker, SHALL refuse a folder that is not a git repository's main checkout, and SHALL return the existing record when the same repository is added again.

#### Scenario: Adding an approved folder
- **WHEN** the user adds a git repository that is an approved Code folder
- **THEN** it is listed with its name, default branch and remote

#### Scenario: Adding a folder that was never approved
- **WHEN** a repository is added from a folder that is neither approved nor chosen in the picker
- **THEN** nothing is added and the user sees an error

#### Scenario: Adding a worktree as a repository
- **WHEN** the folder given is a linked worktree of another repository
- **THEN** nothing is added and the user sees an error

### Requirement: Removing a repository never touches its work
Removing a repository SHALL be refused while it has active tasks. Otherwise it SHALL forget the repository and its archived tasks, and SHALL leave the repository's files, branches and commits as they were.

#### Scenario: Repository with active tasks
- **WHEN** the user removes a repository that has two active tasks
- **THEN** it is not removed and the page says that two tasks are still active

#### Scenario: Repository with only archived tasks
- **WHEN** the user removes a repository whose tasks are all archived
- **THEN** it leaves the list, and its folder and the archived tasks' branches are unchanged

### Requirement: Creating a task is one backend command
Creating a task SHALL be a single backend command that takes a repository and a title and makes the branch, the worktree and the task's conversation, with the worktree as that conversation's Code folder. The page SHALL NOT name a folder, branch or permission, and the list of folders open to every chat SHALL be unchanged.

#### Scenario: A new task
- **WHEN** the user creates a task "Add a login page" in a repository
- **THEN** a branch `cortex/add-a-login-page` exists, starting at the default branch's tip, with a worktree on it, and the task's conversation can read, write and run commands in that worktree

#### Scenario: Two tasks in one repository
- **WHEN** the user creates two tasks in the same repository and a file is changed in the first task's worktree
- **THEN** each task has its own branch and folder, the second task's folder does not have the change, and the second task's chat cannot reach the first task's folder

#### Scenario: Repository no longer approved
- **WHEN** a task is created in a repository whose folder is no longer an approved Code folder
- **THEN** nothing is created and the user sees an error

### Requirement: Task worktrees live in the app's own folder
A task's worktree SHALL be made in a folder the app owns, under its local data folder, and not inside or beside the repository. The file tools SHALL reach a task's worktree from that task's chat, while the rest of the app's own folders stay out of reach.

#### Scenario: Where the worktree is
- **WHEN** a task is created
- **THEN** its worktree is under the app's `worktrees` folder, and the repository's folder and its parent gain no new folder

#### Scenario: The app's data stays protected
- **WHEN** a task's chat asks to read a file in the app's settings folder, directly or through a symbolic link in its worktree
- **THEN** the call is refused

### Requirement: Archiving a task keeps its branch, and restoring brings it back
Archiving a task SHALL remove its worktree with the same protection as "Remove worktree" (a warning that names unsaved work, and a snapshot of uncommitted changes once confirmed) and SHALL keep its branch and commits. Restoring an archived task SHALL recreate its worktree from the branch, with the uncommitted changes kept at archive time, and make it the task's chat folder again.

#### Scenario: Archive and restore
- **WHEN** the user archives a task whose worktree has a committed and an uncommitted change, confirms the warning, and later restores it
- **THEN** after archiving the folder is gone and the branch keeps the commit; after restoring the folder is back on the branch with the uncommitted change in place, and the task's chat can work in it again

#### Scenario: Worktree deleted by hand
- **WHEN** the user archives a task whose worktree folder no longer exists
- **THEN** the task is archived and git no longer lists the worktree

#### Scenario: Branch deleted
- **WHEN** the user restores a task whose branch was deleted
- **THEN** nothing is created and the user sees an error

### Requirement: The Code home lists repositories and their tasks
The Code pillar's home SHALL list the added repositories with their active tasks, and their archived tasks folded away, and SHALL offer to add a repository, create a task, open a task's chat, archive, restore and remove a repository.

#### Scenario: Two tasks listed
- **WHEN** the user adds a repository and creates two tasks in it from the Code home
- **THEN** both tasks are listed under the repository with their branches, and clicking one opens its chat

### Requirement: Each task has a status worked out by the backend
The backend SHALL give every code task one status: queued with its position, working (a turn of its chat is running), needs you (a turn waits for an approval or an answer, or the last run failed), to review (the last run finished and the worktree has uncommitted changes or commits since its base), inactive, or archived. How the last run ended SHALL be kept with the task, so the status survives a restart.

#### Scenario: A task working
- **WHEN** a message is sent to a task's chat and its turn starts
- **THEN** the task's status is working

#### Scenario: Waiting for an approval
- **WHEN** a task's turn asks the user to approve a command
- **THEN** the task's status is needs you, and it is working again once the user answers

#### Scenario: Finished with changes
- **WHEN** a task's turn finishes after writing a file in its worktree
- **THEN** the task's status is to review, also after the app restarts

#### Scenario: Finished without changes
- **WHEN** a task's turn finishes and its worktree has no change and no commit since its base
- **THEN** the task's status is inactive

#### Scenario: A failed run
- **WHEN** a task's turn ends with an error
- **THEN** the task's status is needs you, marked as failed

### Requirement: Status changes reach the window as events
The backend SHALL emit an event with a task's new status whenever it changes: when its turn is queued or moves in the queue, starts, waits for an approval or an answer, resumes, finishes, fails or is cancelled, and when the task is created, archived or restored. It SHALL offer every task's current status in one call, for a window that opens later. The window SHALL NOT poll for statuses.

#### Scenario: A badge changes live
- **WHEN** the sidebar shows a task as inactive and a message is sent to its chat
- **THEN** its badge reads working without any reload, and to review when the turn finishes with changes

#### Scenario: A window opened later
- **WHEN** the window reloads while a task's turn waits for an approval
- **THEN** the task's badge reads needs you

### Requirement: A limit on tasks running at once, with a queue
The backend SHALL run at most the number of task turns set in the advanced setting "Code tasks running at once" (default 3, from 1 to 10). A message sent to a task's chat beyond the limit SHALL wait in a first-in, first-out queue, with its position shown, and SHALL start by itself when a running task turn finishes, fails or is cancelled. Cancelling a queued turn SHALL take it out of the queue. Chats that are not code tasks SHALL NOT be limited.

#### Scenario: Limit of one
- **WHEN** the limit is 1, a task's turn is running, and messages are sent to a second and then a third task
- **THEN** the second task shows queued at position 1 and the third at position 2, and neither turn starts

#### Scenario: A slot frees
- **WHEN** the running turn finishes, fails or is cancelled
- **THEN** the second task's turn starts and the third task moves to position 1

#### Scenario: Cancelling a queued turn
- **WHEN** the user cancels the second task's queued turn
- **THEN** it leaves the queue without starting, and the third task moves up

#### Scenario: Raising the limit
- **WHEN** two turns are queued and the user raises the limit by one
- **THEN** the first queued turn starts at once

#### Scenario: A plain chat
- **WHEN** the limit is reached and the user sends a message in a chat that is not a code task
- **THEN** its turn starts at once

#### Scenario: The setting is advanced
- **WHEN** the user opens Settings with "Show advanced options" off
- **THEN** "Code tasks running at once" is not shown; with it on, Tools and access shows it set to 3

### Requirement: The Code sidebar lists tasks by repository
Under Code, the sidebar SHALL list each repository as a header that folds and unfolds, showing its count of active tasks, with its active tasks under it, each with its title and its status badge (A trabalhar, Precisa de ti, Para rever, Inativa, or queued with its position). Archived tasks SHALL be hidden until the user opens the repository's archived row. Code chats that belong to no task SHALL be listed under "No repository". The Code home's list SHALL show the same badges.

#### Scenario: Two repositories
- **WHEN** one repository has two active tasks and one archived, and another has one active task
- **THEN** the sidebar shows both repositories with counts 2 and 1, three task rows with badges, and no archived task until "Archived (1)" is opened

#### Scenario: Folding a repository
- **WHEN** the user folds a repository's header and restarts the app
- **THEN** the repository's tasks stay hidden and its count stays shown

#### Scenario: A Code chat with no task
- **WHEN** a Code chat works in a repository's main checkout
- **THEN** it is listed under "No repository"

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

### Requirement: A run's end records what it changed
When a task's run ends, the backend SHALL count, in the task's worktree against the task's base, the files changed and the lines added and removed, committed or not, new files included, and SHALL keep the count with how the run ended. The task's status, as listed for a window and as sent in status events, SHALL carry the task's last run with its count.

#### Scenario: Counting a run's changes
- **WHEN** a task's run commits one changed file and leaves a new, uncommitted file of 5 lines
- **THEN** the task's last run records 2 files and at least 5 added lines, and the status event that follows carries it

#### Scenario: A run with no worktree
- **WHEN** a task's run ends and its worktree cannot be read by git
- **THEN** the run's end is recorded without a count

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

### Requirement: A run's end records what it changed
When a task's run ends, the backend SHALL count, in the task's worktree against the task's base, the files changed and the lines added and removed, committed or not, new files included, and SHALL keep the count with how the run ended. The task's status, as listed for a window and as sent in status events, SHALL carry the task's last run with its count.

#### Scenario: Counting a run's changes
- **WHEN** a task's run commits one changed file and leaves a new, uncommitted file of 5 lines
- **THEN** the task's last run records 2 files and at least 5 added lines, and the status event that follows carries it

#### Scenario: A run with no worktree
- **WHEN** a task's run ends and its worktree cannot be read by git
- **THEN** the run's end is recorded without a count

### Requirement: A code task keeps its model and shows its usage
Opening a code task's chat SHALL bring back the model the task last ran with, as long as that model is still offered; only choosing another model in the task's chat SHALL change it. The task's header SHALL show the model, the tokens used and the cost, in simple and advanced mode.

#### Scenario: A model used in another chat
- **WHEN** the user ran a task with one model, then used another model in a plain chat, and opens the task's chat again
- **THEN** the composer shows the task's model, and the next message runs with it

#### Scenario: The header
- **WHEN** a code task's chat is open
- **THEN** its header shows the model's name, the tokens in thousands and the cost when the provider prices it

### Requirement: A code task's turn has its own limits
A code task's turn SHALL be allowed up to 200 model steps, and SHALL stop when it spends $2 or runs for 30 minutes, by default; a chat that is not a code task SHALL keep 24 steps. When a limit is reached, the last step SHALL be asked for a summary of what is done and what is left, without tools. The three limits SHALL be an advanced setting.

#### Scenario: A long task
- **WHEN** a code task needs 60 steps to finish
- **THEN** the turn does not stop at step 24

#### Scenario: The budget is spent
- **WHEN** a code task's turn has cost more than its cost limit
- **THEN** the next step is its last, and the assistant summarises instead of calling tools

### Requirement: A code task's prompt says how to work
A code task's system prompt SHALL include short working rules (at most about 300 tokens): finish what was asked, search then read by line, edit with exact copied text and never repeat a failed call, run the project's checks with the shell tool when it is offered, and end with a summary that never claims a failed change.

#### Scenario: Without the shell
- **WHEN** the shell tool is not offered to a code task
- **THEN** the rules do not tell the model to run commands

### Requirement: Work states use one vocabulary in every view
The window SHALL name a code task's state with one of six words, defined in one place and used by the Code sidebar, the Code page, the board, Today and Activity: Na fila, A trabalhar, Precisa de ti (including a decision after a limit), Para rever, Concluída, Interrompida. Every badge SHALL have a tooltip that says what it means, and every count badge SHALL say what it counts.

#### Scenario: A task never sent a message
- **WHEN** a task was created and no message was sent to it
- **THEN** its badge reads "Na fila" in every view, never "Inativa"

#### Scenario: A failed run
- **WHEN** a task's last turn ended with an error
- **THEN** its badge reads "Interrompida", not "Precisa de ti"

#### Scenario: The Agents badge
- **WHEN** one task waits for an approval and two tasks are to review
- **THEN** the Agents badge shows 1, and its tooltip says it counts work waiting for the person, including approvals, answers and decisions after a limit

#### Scenario: A stopped attempt survives a window restart
- **WHEN** the person restarts the app after a hard task limit before any file changed
- **THEN** that attempt appears once under Needs you in Activity, never also as Completed, and the board and Today agree on the limit reason
- **AND** opening it shows the original limit value even if the person has changed the settings for the next turn

#### Scenario: Other work remains visible
- **WHEN** an earlier successful attempt in the same conversation and a terminal run with the same title exist alongside a stopped task
- **THEN** neither independent result is hidden or assigned the stopped task's status

### Requirement: A task waits while any of its cards is open
A code task SHALL be "Precisa de ti" while any approval card of its chat is open, whichever check asked (the chat's mode or the untrusted-content gate), and SHALL go back to working only when the last one is answered. A card SHALL wait as long as the chat's own cards (15 minutes) and SHALL be answered only by its buttons, by stopping the turn, or by that wait running out; opening another task or page SHALL NOT answer it.

#### Scenario: Two cards at once
- **WHEN** a task's turn asks two approvals in the same step and one is answered
- **THEN** the task is still "Precisa de ti", and it is "A trabalhar" once the second is answered

#### Scenario: The untrusted-content card
- **WHEN** a task's chat read a command's output and its next call asks on the untrusted-content card
- **THEN** the task's badge reads "Precisa de ti" while the card is open

#### Scenario: Working in another task
- **WHEN** a task's card is open and the person works in another task for five minutes
- **THEN** the card is still open and the call has not been refused

### Requirement: A background task that starts waiting says so
When a task starts waiting for an approval or an answer and its chat is not on screen, the window SHALL show a toast naming the task and what it waits for; when the window is not focused and finish notifications are on, the app SHALL also show a system notification.

#### Scenario: Waiting in the background
- **WHEN** the person is on the board and a task asks for an approval
- **THEN** a toast says "«Task» precisa de ti: está à espera da tua aprovação."

### Requirement: Each chat keeps its own model and mode
A model or Code mode picked in a saved chat SHALL be that chat's; the composer SHALL show the chat's own when the chat opens. A model or mode picked where no chat is open SHALL be the one new chats start with.

#### Scenario: Two tasks, two models
- **WHEN** the person picks Claude Haiku in task A and Mistral in task B, then opens task A
- **THEN** the composer shows Claude Haiku, and task A's next message runs with it

#### Scenario: Asking first in one task
- **WHEN** the person sets task A to "Pergunta antes de editar" and task B is in Automático
- **THEN** task B's edits run without a card

### Requirement: Branch and folder names keep accented letters as plain ones
A task's branch and worktree folder names SHALL turn accented Latin letters into plain ones (á→a, ç→c, ß→ss, œ→oe) instead of dropping them.

#### Scenario: An accented title
- **WHEN** the person creates the task "Adicionar função de IVA"
- **THEN** its branch is `cortex/adicionar-funcao-de-iva`

### Requirement: The queue explains its limit
A queued task's badge SHALL read "Na fila · N", and its tooltip SHALL say its place, that it starts when one finishes, the limit of tasks at once and that the limit changes in Settings.

#### Scenario: A fourth task
- **WHEN** three tasks are working with the limit at 3 and a fourth is sent a message
- **THEN** its badge reads "Na fila · 1" and its tooltip says "máximo 3 em simultâneo, muda em Definições"

### Requirement: Tasks that changed the same file are told
A task's Changes SHALL list, above the diff, each other active task of the same repository that changed one of the same files, with the files, as a note that does not block anything.

#### Scenario: Two tasks edit one file
- **WHEN** tasks A and B both changed `src/prices.py` and the person opens A's Changes
- **THEN** a note reads "Esta tarefa e «B» mudaram o mesmo ficheiro: src/prices.py."

### Requirement: A new task opens its chat
Creating a task SHALL open its chat, ready for its first message.

#### Scenario: Creating a task
- **WHEN** the person creates a task from "Nova tarefa"
- **THEN** the task's chat is open and its row is selected in the sidebar

### Requirement: Pull request, merge and orphan states use the work words
While a task's pull request is open, its badge SHALL read "PR aberto", "CI a correr", "CI a falhar" or "CI passou", with a tooltip that starts with "Para rever"; once merged and not yet cleaned up it SHALL read "Concluída", and when its worktree is gone "Interrompida". A running, queued or waiting turn SHALL still show as such.

#### Scenario: A PR with passing checks
- **WHEN** a task's PR is open and all its checks passed
- **THEN** its badge reads "CI passou" in the sidebar and on the Code home

#### Scenario: Merged
- **WHEN** a task's PR was merged
- **THEN** its badge reads "Concluída"

### Requirement: Creating a task shows its progress
While a new task's worktree is being prepared, the New task dialog SHALL stay open with its create button disabled and showing that the task is being prepared, and SHALL NOT close on Escape or a click outside it. When the task exists the dialog SHALL close and its chat SHALL open; when creation fails the dialog SHALL close and the error SHALL be shown.

#### Scenario: A slow worktree
- **WHEN** the person creates a task in a repository whose worktree takes seconds to prepare
- **THEN** the dialog shows "Preparing task…" until the task's chat opens

### Requirement: A commit leaves a receipt
After a commit from the Changes panel, the panel SHALL show the commit's short hash and message, and, for a task with no pull request, a way to view the branch.

#### Scenario: First commit of a task
- **WHEN** the person commits all changes of a task that has no pull request
- **THEN** the panel shows "Committed <hash>: <message>" and a "View branch" button

### Requirement: The Run by hint matches the runner
The hint under "Run by" SHALL describe Cortex's sandbox when Cortex runs the task and the external agent's own tools and permissions when an external agent does, and SHALL follow the selection as it changes.

#### Scenario: Cortex chosen
- **WHEN** the New task dialog opens with Cortex selected
- **THEN** the hint says Cortex works in its own sandbox with the person's approval mode

### Requirement: Turn charges include cached reads and delegated work
Code turns SHALL keep the USD 2 default cap, with Continue renewing it one turn at a time. Personal and estimated prices SHALL charge cached reads at ten percent of input unless explicitly priced. Worker totals SHALL count once towards the parent budget.

#### Scenario: Worker reaches the cap
- **WHEN** a worker finishes with enough estimated spend to exhaust the parent's remaining budget
- **THEN** the parent counts its tokens and estimate and forces the next step to summarise

### Requirement: A forced final step leaves an actionable stop
The conversation SHALL explain a forced final step and the active task SHALL show Needs you even with changes. Estimated charges SHALL be identified with access to model prices.

#### Scenario: Continue after a turn limit
- **WHEN** the person chooses Continue after a cost, time or step stop
- **THEN** a fresh turn resumes the saved work and clears the stop marker

#### Scenario: Monthly budget exhausted
- **WHEN** the agent runs out of monthly funds
- **THEN** the stop links to its budget and offers no Continue action

### Requirement: Compatible JSON edits are omitted from same-file notes
Changes SHALL omit shared JSON paths when both tasks make compatible edits to top-level object keys or distinct string catalog entries relative to a common base. It SHALL retain other shared paths and omit a task only when no shared paths remain.

#### Scenario: Independent translations and catalog entries
- **WHEN** two active tasks add different keys to one translation object and different strings to its catalog
- **THEN** neither file triggers a note

#### Scenario: Incompatible edits
- **WHEN** two tasks give a key different values or one deletes a key the other edits
- **THEN** Changes still lists that file

#### Scenario: Comparison is uncertain
- **WHEN** a shared file is unreadable, invalid JSON, an unsupported shape or a non-JSON file
- **THEN** Changes still lists it

### Requirement: Delegated workers share the turn's remaining budget
The workers of a code turn's `delegate` call SHALL draw on what the parent turn has left in money and time, not on caps of their own. Each worker call SHALL add to the parent's visible total when it completes. Once the shared money is spent, no worker or parent model call SHALL start, so a turn exceeds its cap by at most the calls already in flight, one per worker.

#### Scenario: Two parallel workers cross the cap
- **WHEN** two workers with fixed prices together spend what the parent had left
- **THEN** both workers and the parent stop without another model call, and the turn records a cost stop

### Requirement: A money stop needs no paid answer and states the real spend
When a turn's money is gone, it SHALL end with a fixed translated answer and the limit notice without calling the model. The cost notice SHALL state the actual spend when it exceeds the cap. A time or step stop with money left SHALL keep its summary step.

#### Scenario: Overshoot is shown
- **WHEN** a turn with a USD 1.00 cap has spent USD 1.50 at its stop
- **THEN** the notice reads that the cap was reached and USD 1.50 was spent, and Continue is offered

### Requirement: A turn warns at 80% of its cost cap
A code turn SHALL add one translated notice the first time its spend reaches 80% of its cost cap while below the cap.

#### Scenario: Passing 80% once
- **WHEN** a turn's spend passes 80% of its cap and keeps working below the cap
- **THEN** exactly one warning notice appears in the conversation

### Requirement: A turn stopped at a limit waits for the person
After a cost, monthly, time or step limit stop, the page SHALL neither request follow-ups nor send queued messages automatically. The follow-up command SHALL return no suggestions without calling a model. The existing limit card SHALL remain the only limit notice.

#### Scenario: Messages are waiting
- **WHEN** a turn reaches a limit with messages queued
- **THEN** all messages remain visible in order and the person can send the next one

#### Scenario: No messages are waiting
- **WHEN** a turn reaches a limit with suggestions enabled and the queue empty
- **THEN** no follow-up request is made

#### Scenario: Normal completion
- **WHEN** a turn succeeds without a limit stop
- **THEN** the next unpaused message goes automatically, or with an empty queue eligible follow-ups are requested

### Requirement: Completion needs a substantive answer and evidence for edits
A task SHALL persist an unverified reason. It SHALL show Needs you for an empty answer, an announcement alone, a textual imitation of a tool call or failed tests, and To review with the reason when the evidence for source-code edits is incomplete. The app's check SHALL come before the test commands the assistant ran. Edits to documents, settings or other non-source files SHALL need no test.

#### Scenario: An announcement alone
- **WHEN** the final answer is “Let me check the file:”
- **THEN** the task needs the person and explains that only an announcement was made

#### Scenario: Tests fail
- **WHEN** a turn edits source files, no app check runs and the last test command fails
- **THEN** the task needs the person and explains that the tests failed

#### Scenario: The app check disagrees with the assistant's run
- **WHEN** a turn edits source files, the assistant's last test command passes and the app check fails
- **THEN** the task needs the person and explains that the tests failed

#### Scenario: The check could not be completed
- **WHEN** a turn edits source files and the app check times out
- **THEN** the task is To review and its badge says that the check was not completed

#### Scenario: The tests changed
- **WHEN** a turn edits source files and the tests pass, but an existing test changed since the task began
- **THEN** the task is To review and its badge says that the tests changed

#### Scenario: Tests are missing
- **WHEN** a turn edits source files, the task has no check and the turn runs no test command
- **THEN** the task is To review and its badge says that no test was run

#### Scenario: Documentation edit
- **WHEN** a turn edits only Markdown files and runs no test
- **THEN** the task is To review without a note

#### Scenario: An ordinary closing
- **WHEN** the final answer is “Let me know if you need anything else.” or JSON that names no offered tool
- **THEN** the answer is not treated as an announcement or a tool call

#### Scenario: Read-only review
- **WHEN** a turn answers a question without changing files or running tests
- **THEN** the answer can be verified without a diff or tests

### Requirement: Immediate task replies
The composer SHALL target the created task's conversation independently of list refresh and queue state.

#### Scenario: Creation with a slow refresh
- **WHEN** a person sends while the task is queued and summaries have not loaded
- **THEN** the message goes to the returned conversation with task isolation intact

### Requirement: Review source edits
Task review SHALL omit Git-ignored untracked output and untracked files under target, node_modules and dist while retaining tracked edits.

#### Scenario: Mixed build directory
- **WHEN** a build changes a tracked file and creates an untracked sibling under dist
- **THEN** only the tracked edit appears in the change list

### Requirement: Interactive limits warn by default
Interactive tasks and chats SHALL default to Warn when no policy is stored. Advanced settings SHALL offer Stop. New task defaults SHALL be 200 steps, USD 2 and no timer. Warn SHALL record translated notices at multiples of active thresholds and continue until the lower of five step intervals and 1000 steps, where the normal limit stop applies.

#### Scenario: Spending continues
- **WHEN** a task crosses USD 2 and USD 4 on successive calls
- **THEN** each crossing records the spend and how to cancel, and the task can finish normally

#### Scenario: Step ceiling
- **WHEN** a task configured for 300 steps keeps calling tools
- **THEN** it warns at 300, 600 and 900 and stops at 1000

#### Scenario: Continue after changing limits
- **WHEN** the person opens Change limits from a turn stop and disables a threshold
- **THEN** Continue SHALL use the current settings, with zero disabling each threshold and the 1000-step safety ceiling still in force

### Requirement: Hard limits remain binding
Stop, scheduled and unattended turns SHALL keep the existing stops. Monthly and shared budgets SHALL remain hard even in Warn. Only real limit stops SHALL trigger the existing quiet state.

#### Scenario: Shared money is gone
- **WHEN** delegated workers exhaust the parent's remaining money
- **THEN** no further paid call starts in the batch or parent

### Requirement: Repeated calls are visible
The guard SHALL warn the person and nudge the model on the fifth consecutive identical tool call regardless of result, retaining the existing identical failure stop.

#### Scenario: Successful loop
- **WHEN** the same read succeeds five times in a row
- **THEN** the fifth result includes a note to change course and the conversation records a warning

### Requirement: Code task status follows repository history
Listing tasks SHALL trigger a rate-limited check per repository of the local and origin default branches. A failed fetch SHALL leave local checks available. A non-empty task SHALL count as merged if its tip is reachable, all its stable patches are present since the base, or the default advanced and matches all changed paths. Detection SHALL leave local branches and worktrees untouched.

#### Scenario: Another branch delivers the work
- **WHEN** a squash or rebase delivers the task under a different branch name
- **THEN** its badge shows integration with date and short commit and it leaves To review

#### Scenario: Work is closed
- **WHEN** the task branch disappears or a PR for its tip closes without merging and no integration is found
- **THEN** the task shows Closed, while archived tasks remain archived

### Requirement: Loops stop independently of budget warnings
The turn SHALL nudge once per streak, record each nudge in local traces, then stop with a translated explanation and a resumable `loop` limit if the pattern persists. Existing conversations SHALL still load.

#### Scenario: Repeated action
- **WHEN** a tool repeats with the same trimmed arguments, including successful calls
- **THEN** call 3 nudges and call 6 stops, counting polling calls only while results match

#### Scenario: Repeating cycle
- **WHEN** two or three actions and their results repeat for 12 calls
- **THEN** the guard nudges and stops after six more matching calls

#### Scenario: No progress
- **WHEN** calls change no files, start no new commands and read nothing new
- **THEN** call 40 without progress nudges and call 80 stops

#### Scenario: Announcements
- **WHEN** consecutive answers only announce work without calling tools
- **THEN** answer 2 nudges and answer 4 stops

### Requirement: One continuation per limit stop
Continue SHALL show the effective renewed limits, disable immediately with progress and resume the same work at most once per stop.

#### Scenario: Two windows or repeated activation
- **WHEN** two requests target one saved stop, including during startup
- **THEN** only one attempt may start, retaining the worktree, edits and context without replaying prior sends

#### Scenario: A late retry after a second stop
- **WHEN** an earlier request arrives after the resumed work stops again
- **THEN** it cannot consume the new stop or trigger a charge

#### Scenario: No monthly balance
- **WHEN** the monthly allowance is exhausted before continuation
- **THEN** no paid call starts

### Requirement: Guided task review
The Changes panel SHALL show diff totals, check state and a primary next action. It SHALL disable integration for unsaved work and offer an explanation and Save changes. Save SHALL supply an editable message and use a temporary identity when Git lacks one, explaining this once. Failures SHALL offer localized recovery without Git output.

#### Scenario: Dirty task in branch view
- **WHEN** a task has unsaved files and the user views committed work
- **THEN** integration stays disabled and saving requires no typing

#### Scenario: Review ready
- **WHEN** a clean task is ready to integrate
- **THEN** the panel identifies the destination, permits integration in one click and keeps method selection available

#### Scenario: Review needs changes
- **WHEN** review comments await delivery
- **THEN** the user can request changes from the task agent

#### Scenario: Review fails
- **WHEN** reading or applying the changes fails
- **THEN** a translated card offers retry

### Requirement: A stopped task explains the decision
The task SHALL distinguish cost, time, step and monthly stops from cancellation, failure, a warning and a pending approval. The conversation SHALL show the saved reason and value separately from the effective limits for Continue. It SHALL NOT invent an unavailable historical value or expose a confidential conversation's title or text in the overview.

#### Scenario: The next turn has different limits
- **WHEN** a task stops after an estimated USD 1.50 on a USD 1.00 cap and the person disables the cost cap
- **THEN** the old notice retains both amounts and the estimate label, but the next turn's preview has no cost cap
- **AND** reopening does not start work until the person chooses Continue, which resumes the original task once

#### Scenario: A step or time stop
- **WHEN** the person reopens a task stopped at ten steps or a one-minute limit
- **THEN** the saved notice identifies the correct unit and threshold and offers Continue

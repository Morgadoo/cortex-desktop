# code/board Specification

## Purpose

A board per repository that shows its code tasks in columns by status, updated live, so the user sees at a glance what is queued, working, waiting for them, ready to review or done.

## Requirements

### Requirement: Each repository has a task board
The app SHALL offer, for each repository of the Código pillar, a board page with the columns Na fila, A trabalhar, Precisa de ti, Para rever and Concluídas/Integradas, each with its count of tasks. It SHALL open from the repository's header in the Código sidebar and from the repository's section on the Código home.

#### Scenario: Opening the board from the sidebar
- **WHEN** the user presses the board button on a repository's header in the Código sidebar
- **THEN** the board of that repository opens, with its five columns, and the Código pillar stays selected

#### Scenario: Opening the board from the Código home
- **WHEN** the user presses "Board" on a repository's section of the Código home
- **THEN** the board of that repository opens

### Requirement: The board follows status events
The board SHALL move a card when the task's status event arrives, without a reload and without polling.

#### Scenario: A turn finishes
- **WHEN** the board shows a task in A trabalhar and its turn finishes with changes
- **THEN** the card moves to Para rever and shows the change count

### Requirement: Cards show what the task did and offer its actions
A card SHALL show the task's title, branch, status badge, the time of its last activity and, once a run has ended, the number of files changed with the lines added and removed. When the task has a pull request, the card SHALL show its number and the state of its checks. It SHALL offer opening the task's chat, its Changes panel, and the task's actions for its state: archiving it, cleaning it up once merged, restoring it when archived, and restoring or forgetting it when orphaned.

#### Scenario: A card with a pull request
- **WHEN** a task has an open pull request whose checks are running
- **THEN** its card is in Para rever and shows the pull request's number and how many checks are running

#### Scenario: A card after a run
- **WHEN** a task's last run changed two files, adding 12 lines and removing 3
- **THEN** its card shows "2 files", "+12" and "−3", its branch and its badge, and buttons to open the chat, Changes and Archive

### Requirement: Archived tasks are hidden until asked for
The board SHALL hide archived tasks and offer a switch with their count that shows them in Concluídas/Integradas, each with Restore in place of Archive.

#### Scenario: Showing archived tasks
- **WHEN** a repository has two active tasks and one archived, and the user turns on "Show the archived task"
- **THEN** the archived task appears in Concluídas/Integradas, and turning the switch off hides it again

### Requirement: The board works from the keyboard
Cards SHALL be reachable with the arrow keys (up and down within a column, left and right to the nearest column with cards, Home and End within a column), with one card in the tab order, a visible focus ring, and a label naming the task and its status. Enter SHALL open the focused card's chat.

#### Scenario: Moving across columns
- **WHEN** the first card of A trabalhar has the focus and the user presses the right arrow key while Precisa de ti is empty and Para rever has a card
- **THEN** the focus moves to the card in Para rever, and Enter opens its chat

### Requirement: A task's column is its work state
Each active task SHALL sit in the column of its work state (capability `code/tasks`, "Work states use one vocabulary in every view"): Na fila, A trabalhar, Precisa de ti, Para rever, Concluída, and Interrompida, which SHALL be shown only while it holds a task. Each column's heading SHALL have a tooltip that says what it holds. The board SHALL NOT let the user move a task to another column.

#### Scenario: Three tasks in three states
- **WHEN** a repository has one task whose turn is running, one waiting for an approval and one whose last run finished with changes
- **THEN** the board shows them in A trabalhar, Precisa de ti and Para rever, one in each

#### Scenario: No dragging
- **WHEN** the user tries to drag a card to another column
- **THEN** the card does not move

#### Scenario: Nothing interrupted
- **WHEN** no task of the repository failed or lost its worktree
- **THEN** the board shows no Interrompida column

### Requirement: Pull request states sit in Para rever, a merge in Concluída
A task whose pull request is open SHALL sit in Para rever whatever its checks say, its badge showing them. A merged task SHALL sit in Concluída, and an orphan task in Interrompida with Restore and Forget.

#### Scenario: A failing check
- **WHEN** a task's pull request is open and one of its checks fails
- **THEN** its card stays in Para rever and its badge reads "CI a falhar"

#### Scenario: Merged and orphaned
- **WHEN** one task is merged and another's worktree is gone
- **THEN** the first is in Concluída and the second in Interrompida, with Restore and Forget

### Requirement: Explicit repository selection
Code SHALL require folder selection before sending and distinguish duplicate repository names by parent.

#### Scenario: Cancel folder selection
- **WHEN** the user sends without a folder and cancels selection
- **THEN** the draft and mode remain and no chat starts

#### Scenario: Compact board
- **WHEN** a repository opens
- **THEN** the header reveals the path only on hover and long branch names use ellipses

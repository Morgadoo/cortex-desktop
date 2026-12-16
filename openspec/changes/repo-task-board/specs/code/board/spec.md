# Spec Delta: code/board

## ADDED Requirements

### Requirement: Each repository has a task board
The app SHALL offer, for each repository of the Código pillar, a board page with the columns Na fila, A trabalhar, Precisa de ti, Para rever and Concluídas, each with its count of tasks. It SHALL open from the repository's header in the Código sidebar and from the repository's section on the Código home.

#### Scenario: Opening the board from the sidebar
- **WHEN** the user presses the board button on a repository's header in the Código sidebar
- **THEN** the board of that repository opens, with its five columns, and the Código pillar stays selected

#### Scenario: Opening the board from the Código home
- **WHEN** the user presses "Board" on a repository's section of the Código home
- **THEN** the board of that repository opens

### Requirement: A task's column is its status
Each active task SHALL sit in the column of the status the backend works out: queued or inactive in Na fila, working in A trabalhar, needs you (approval, question or failed run) in Precisa de ti, to review in Para rever. The board SHALL NOT let the user move a task to another column. Pull request statuses SHALL be placed as follows: a pull request open with checks none, running or passing in Para rever; checks failing in Precisa de ti; merged in Concluídas; an orphan task in Precisa de ti.

#### Scenario: Three tasks in three states
- **WHEN** a repository has one task whose turn is running, one waiting for an approval and one whose last run finished with changes
- **THEN** the board shows them in A trabalhar, Precisa de ti and Para rever, one in each

#### Scenario: No dragging
- **WHEN** the user tries to drag a card to another column
- **THEN** the card does not move

### Requirement: The board follows status events
The board SHALL move a card when the task's status event arrives, without a reload and without polling.

#### Scenario: A turn finishes
- **WHEN** the board shows a task in A trabalhar and its turn finishes with changes
- **THEN** the card moves to Para rever and shows the change count

### Requirement: Cards show what the task did and offer its actions
A card SHALL show the task's title, branch, status badge, the time of its last activity and, once a run has ended, the number of files changed with the lines added and removed. It SHALL offer opening the task's chat, its Changes panel, and archiving it (restoring it when archived).

#### Scenario: A card after a run
- **WHEN** a task's last run changed two files, adding 12 lines and removing 3
- **THEN** its card shows "2 files", "+12" and "−3", its branch and its badge, and buttons to open the chat, Changes and Archive

### Requirement: Archived tasks are hidden until asked for
The board SHALL hide archived tasks and offer a switch with their count that shows them in Concluídas, each with Restore in place of Archive.

#### Scenario: Showing archived tasks
- **WHEN** a repository has two active tasks and one archived, and the user turns on "Show archived (1)"
- **THEN** the archived task appears in Concluídas, and turning the switch off hides it again

### Requirement: The board works from the keyboard
Cards SHALL be reachable with the arrow keys (up and down within a column, left and right to the nearest column with cards, Home and End within a column), with one card in the tab order, a visible focus ring, and a label naming the task and its status. Enter SHALL open the focused card's chat.

#### Scenario: Moving across columns
- **WHEN** the first card of A trabalhar has the focus and the user presses the right arrow key while Precisa de ti is empty and Para rever has a card
- **THEN** the focus moves to the card in Para rever, and Enter opens its chat

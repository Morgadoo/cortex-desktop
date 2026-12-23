# code/pillar Specification

## Purpose

Código as its own space in the app: its home page, the human labels of its modes, its compact chat header, and where external agents and imported sessions live.

## Requirements

### Requirement: The Código home is a space of its own
The Code pillar's home SHALL show the title "Code" with a line on what the space is for, and three actions in view: Add a repository, New task and Import sessions. Below them it SHALL list the repositories with their tasks and status badges (capability `code/tasks`), then offer a quick session in a folder with the message box, then the external agents (ACP).

#### Scenario: Opening Code
- **WHEN** the user chooses Code with one repository holding two tasks
- **THEN** the page shows "Code", the actions Add a repository, New task and Import sessions, the repository with its two tasks and their badges, the quick session and the external agents

#### Scenario: Typing on the Code home
- **WHEN** the user types a message on the Code home with a folder chosen and sends it
- **THEN** a Code session starts in that folder, as before

### Requirement: New task on the Código home asks for the repository when needed
New task SHALL ask for the task's title in the only repository, SHALL first ask which repository when there are several, and SHALL be disabled, saying a repository is needed, when there is none.

#### Scenario: New task with two repositories
- **WHEN** the user presses New task with two repositories added
- **THEN** a menu asks which repository, and choosing one asks for the task's title

#### Scenario: New task with no repository
- **WHEN** no repository has been added
- **THEN** New task is disabled and its tooltip says to add a repository first

### Requirement: Modes have human labels with a one-line explanation
The mode pill and its menu SHALL name the four approval modes in plain words, each with a one-line explanation of who decides what: Auto as "Does it all", Accept edits as "Edits on its own", Plan as "Only plans" and Ask as "Asks before editing". The modes' behaviour, order and keyboard shortcuts SHALL NOT change.

#### Scenario: The mode menu
- **WHEN** the user opens the mode menu
- **THEN** it lists Does it all, Edits on its own, Only plans and Asks before editing, each with its line, numbered 1 to 4 in that order

#### Scenario: Portuguese
- **WHEN** the interface language is Portuguese
- **THEN** the pill reads "Faz tudo", "Edita sozinho", "Só planeia" or "Pergunta antes de editar"

### Requirement: The Code chat header shows the folder, the title, Changes and Terminal
In a chat with a working folder, the header SHALL show only the folder's name, the title, "Changes (n)" and "Terminal" (the last two only when the folder is a git repository), and a "⋯" menu. Every other control SHALL be in the "⋯" menu: Files, a group for the task's run commands when it has any, and, as the mode allows, Debug, usage, outline, bookmarks, outputs, pin, and Share or export. Chats without a working folder SHALL keep their header.

#### Scenario: Advanced options on
- **WHEN** advanced options are on and a Code chat is open
- **THEN** the bar still shows only the folder, the title, Changes (n), Terminal and ⋯, and ⋯ lists Files, Debug, usage, outline, bookmarks, outputs, pin and Share or export

#### Scenario: A folder without git
- **WHEN** the chat's folder is not a git repository
- **THEN** the bar shows the folder, the title and ⋯, and ⋯ still lists Files

### Requirement: The Code chat header never cuts the folder or title without a tooltip
The folder and the title in a Code chat's header SHALL each stay on one line, end in an ellipsis when they do not fit, and show their full text in a tooltip; the header's controls SHALL keep their size.

#### Scenario: A task with a long title
- **WHEN** a Code task titled with eighty characters, in a folder with a long name, is open in a window 1440 pixels wide
- **THEN** the header shows the folder and the title each on one line ending in "…", Changes (n), Terminal and ⋯, and hovering the title shows it whole

### Requirement: External agents and session import live in Código
The Code home SHALL hold the external agents (ACP) list with adding and removing an agent, and the Import sessions action. Settings SHALL keep its "ACP agents" and "Import coding sessions" entries, each as a short card that says they live in the Code space and opens the Code home.

#### Scenario: From Settings
- **WHEN** the user finds "ACP agents" in the Settings search and presses Open Code
- **THEN** Settings closes and the Code home opens, showing the external agents

#### Scenario: Importing from the Code home
- **WHEN** the user presses Import sessions on the Code home
- **THEN** the list of Claude Code and Codex sessions found on this computer opens, as it did from Settings

### Requirement: The mode pill in Chat and Code
The composer SHALL show the mode pill in Chat and in Code, and not in a project. In Code (a chat with a working folder, or the Code home) the pill SHALL offer the Code modes and a chat SHALL keep the mode its pill shows; elsewhere it SHALL offer the two Chat settings, asking before acting or acting on its own.

#### Scenario: Act on its own
- **WHEN** the user chooses "Act on its own" in Settings → Privacy and sends a message in a chat
- **THEN** the message is sent in the auto mode, where only steps that are hard to undo ask

### Requirement: The mode shortcut
The mode shortcut, Shift+Tab unless changed in Settings, SHALL cycle the modes the pill offers. In Chat, Shift+Tab from an empty message box SHALL move back in the page instead, to a waiting approval card first. A mode changed by the shortcut SHALL be shown on the pill and said to a screen reader.

#### Scenario: A chat
- **WHEN** the user presses Shift+Tab in the empty message box of a chat with no working folder
- **THEN** the focus moves back in the page and the mode does not change

#### Scenario: A chat with something typed
- **WHEN** the user presses Shift+Tab there after typing
- **THEN** the mode changes, the pill shows it and a screen reader is told

#### Scenario: A Code chat
- **WHEN** the user opens a Code chat
- **THEN** the mode pill shows its mode and Shift+Tab cycles it

### Requirement: Repository identity
Código SHALL show the owning project's name and icon when known, otherwise the remote repository name or checkout folder.

#### Scenario: Generic checkout
- **WHEN** an unlinked checkout named repo has a remote ending in garden.git
- **THEN** Código labels it garden

### Requirement: Compact Code home
Code home SHALL show repository names, branch chips and labelled icon actions, with paths and secondary actions available on demand. Tasks SHALL show state by icon and colour, title, relative time and a primary action. Empty lists SHALL offer an icon and a next action.

#### Scenario: Tasks change state
- **WHEN** a task starts waiting for approval
- **THEN** its row moves to Needs you and the nonempty groups show current counts in Needs you, Running, To review, Done order, with Done initially folded

#### Scenario: Inspect a merge
- **WHEN** the person expands a merged task in Done
- **THEN** they can inspect its branch, date and commit, clean up or archive it

### Requirement: Automatic Code session
The composer SHALL ask what to build in the selected folder and put worktree overrides in Advanced.

#### Scenario: First session
- **WHEN** a person sends a first message with Automatic selected
- **THEN** a registered repository gets a new worktree and an ordinary folder stays in place

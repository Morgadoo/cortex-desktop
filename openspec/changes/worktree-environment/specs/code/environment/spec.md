## ADDED Requirements

### Requirement: A repository describes its environment in cortex.json
When a task's worktree is made, the backend SHALL read `cortex.json` (setup commands, run and test commands, port names, env files) from the root of the repository's main checkout, never from the task's worktree. It SHALL refuse a file that is too large or malformed, and then create the task without the configuration and show why.

#### Scenario: A valid configuration
- **WHEN** the repository has a `cortex.json` with setup, run, test, two port names and one env file, and the user creates a task
- **THEN** the task records that configuration and its hash

#### Scenario: A bad configuration
- **WHEN** `cortex.json` has an unknown key, a wrong type, an absolute env path or one with `..`, or a command with a line break or a control character
- **THEN** the task is created without a configuration and its header says why the file was not used

#### Scenario: The model edits the worktree's copy
- **WHEN** the task's chat changes `cortex.json` in the worktree
- **THEN** ▶ Executar still runs the command that was approved for the repository

### Requirement: Ignored files are copied for the task's processes
When a task's worktree is made or restored, the backend SHALL copy from the main checkout the files named in `cortex.json`'s `env` that git does not track, and the files git ignores that `.worktreeinclude` (gitignore-style globs) includes. It SHALL copy only regular files inside the repository, never follow a symbolic link, and stay within size and count limits. The copies SHALL live in the app's own data folder, reachable from the worktree for the task's processes.

#### Scenario: Globs pick the ignored files
- **WHEN** `.worktreeinclude` lists `.env*` and `/config/local.*` and the main checkout has ignored `.env`, `.env.local`, `config/local.json` and `logs/app.log`
- **THEN** the new worktree has the first three and not the log

#### Scenario: A link out of the repository
- **WHEN** an included name is a symbolic link to a file outside the repository
- **THEN** it is not copied

### Requirement: Copied files are kept from the model's tools
The file tools SHALL refuse to read, write or edit a file copied for a task's processes, and search SHALL NOT list it or its content, whether it is named directly, through a symbolic link, through a hard link or with a `..` path. The refusal SHALL say that the file exists without showing its content. The session's folders SHALL be otherwise unchanged.

#### Scenario: Reading the copied .env
- **WHEN** the model in a task's chat asks to read `.env`, `./.env` or `sub/../.env`
- **THEN** each call is refused and the answer says the file exists for the task's commands

#### Scenario: Through a link
- **WHEN** a symbolic link or a hard link to the copied `.env` is in the worktree and the model reads it
- **THEN** the call is refused

#### Scenario: Searching
- **WHEN** the model searches the worktree by the name `.env` or by a word that is only in `.env`
- **THEN** the results do not include the file

#### Scenario: Another chat reaches the worktrees folder
- **WHEN** on Linux or macOS a chat whose shared folders contain the app's worktrees folder reads a task's `.env`
- **THEN** the call is refused, because the copy lives in the app's protected data

### Requirement: A shell command naming a copied file asks
A shell or background command whose text names a file copied for the task's processes SHALL ask the user in every approval mode, with the reason shown, and SHALL be refused in a run nobody watches.

#### Scenario: A shell command names it
- **WHEN** the model runs `cat .env` in full auto mode
- **THEN** the user is asked first, with the reason shown

### Requirement: Setup runs only after the user approves the commands
Commands from `cortex.json` (setup, run and test) SHALL run only after the user approved the repository's configuration in a dialog that shows every command as it will run. Approval SHALL be per repository and tied to the configuration's content: a changed `cortex.json` SHALL ask again. With an approved configuration, a new task's setup SHALL start by itself in the task's terminal.

#### Scenario: First task of a repository
- **WHEN** the user creates the first task in a repository with setup commands
- **THEN** nothing runs, and the header offers "Preparar", which shows the commands before running them

#### Scenario: Approved once
- **WHEN** the user approved the configuration and creates a second task
- **THEN** its setup starts in its terminal without asking

#### Scenario: Changed configuration
- **WHEN** `cortex.json` changes and the user creates another task
- **THEN** its commands wait for approval again

### Requirement: Each task has its own ports
Each active task SHALL reserve its own ports (one per configured name, at least one) from a fixed range, never a port held by another active task or in use on the computer, saved with the task, released when it is archived and reserved again when it is restored. When no port is left, creating the task SHALL fail with a message and leave nothing behind. The task's terminal processes (the user's, the model's, setup, run and test) SHALL get `PORT`, `CORTEX_PORT` and `CORTEX_PORT_<NAME>`.

#### Scenario: Two tasks run at once
- **WHEN** the user creates two tasks and runs ▶ Executar in each
- **THEN** each server gets a different `PORT`

#### Scenario: Released and reserved again
- **WHEN** a task is archived and another is created
- **THEN** the archived task's ports can be given to the new one, and restoring the archived task reserves free ports again

#### Scenario: No ports left
- **WHEN** every port in the range is held
- **THEN** creating a task fails with a message and no worktree or branch is left

### Requirement: ▶ Executar and Testes in a task's header
A task's Code header SHALL offer ▶ Executar and Testes when its configuration has a run or test command, which start that command in the task's terminal with its ports, and SHALL show the task's ports in the Terminal panel.

#### Scenario: Running the project
- **WHEN** the user clicks ▶ Executar in an approved task
- **THEN** the run command starts in the task's terminal in its worktree and the Terminal panel opens with the task's ports shown

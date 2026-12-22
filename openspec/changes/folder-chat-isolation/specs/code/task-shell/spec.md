## ADDED Requirements

### Requirement: Commands of a chat in a Code folder run isolated
In a chat whose folder is an approved Code folder that is not a task's worktree, `run`, `run_code` in Automatic and background commands SHALL run in the same isolation as a code task's: only that folder and the package cache writable, the repository's `.git` readable but not writable, no home folder, no other folder and no network unless the session has it. A folder that holds the app's own data SHALL count as not isolated. A command decided as isolated SHALL run isolated or be refused.

#### Scenario: Tests in the folder
- **WHEN** in a chat with a Code folder the model runs `npm test` and the tests write a report in the folder
- **THEN** the tests run, the report is in the folder, and in Automatic no card is shown

#### Scenario: Another folder
- **WHEN** a script of the project writes to a folder next to the project
- **THEN** the write fails and nothing appears there

#### Scenario: Reading Git
- **WHEN** the model runs `git status`, `git diff` or `git log` in the folder
- **THEN** it gets their output

### Requirement: A chat's command can ask for this computer
In such a chat, `run` and `terminal_start` SHALL take `on_computer`, with which the command runs directly on this computer after the person allows it. A background command that asks for a network SHALL be treated the same. A failure that isolation explains (no network, read-only Git, a program that is not there) SHALL say how to ask for this computer. In a code task `on_computer` SHALL NOT be offered and SHALL have no effect.

#### Scenario: A commit
- **WHEN** the model runs `git commit` in the folder without `on_computer`
- **THEN** no commit is made, and the result says to run it again with `on_computer`

#### Scenario: A commit on this computer
- **WHEN** the model runs `git commit` with `on_computer` and the person allows it
- **THEN** the commit is in the repository, with the person's identity and hooks

#### Scenario: A dev server for the browser
- **WHEN** the model starts a dev server with `on_computer` and the person allows it
- **THEN** the server runs on this computer and the person can open it in the browser

### Requirement: File tools leave Git's own files alone
The Filesystem tools SHALL read but SHALL NOT write a file inside a `.git` folder, named directly or through a link, and the refusal SHALL say that Git's files change with git commands.

#### Scenario: Writing a setting of the repository
- **WHEN** the model writes `.git/config` of a repository in its folder with a file tool
- **THEN** the call is refused and the file is unchanged

#### Scenario: Files that are not Git's own
- **WHEN** the model writes `.gitignore` or `.github/workflows/ci.yml`
- **THEN** the file is written

### Requirement: Isolated commands see the system files they need
Under bubblewrap, the commands of code tasks, of chats in a Code folder and of the renderers SHALL see the same read-only list of programs and system files as `run_code`: of `/etc` the parts that programs read, and of `/opt` the packages with a program on the `PATH`. When the list cannot be made, the command SHALL NOT start.

#### Scenario: Building a project
- **WHEN** a code task runs its tests with Python, Node.js, Cargo or a C compiler installed on this computer
- **THEN** the tools find their libraries, certificates and settings

### Requirement: Commands on this computer get a clean list of variables
A command the model starts on this computer, and the commands of a repository's `cortex.json`, SHALL get only the variables that programs need, from a list of names, those made for the task, and the secrets the person gave the chat's agent. No other variable of the app's environment SHALL reach them.

#### Scenario: A variable of the app
- **WHEN** the app runs with a provider key in its environment and a command on this computer prints its variables
- **THEN** the key is not in the output, and `PATH`, `HOME` and `LANG` are

#### Scenario: Setup of a repository
- **WHEN** the person starts the approved `setup` command of `cortex.json`
- **THEN** it gets the task's ports and env files, and no key of the app's

### Requirement: A disposable container is the isolation of its commands
In a run inside a disposable container, commands SHALL run directly in the container, without a card, with the image's variables but without the app's own and without credentials.

#### Scenario: Installing a package in the container
- **WHEN** a run inside a disposable container installs a package of the image's system
- **THEN** the command runs in the container and later commands find the package

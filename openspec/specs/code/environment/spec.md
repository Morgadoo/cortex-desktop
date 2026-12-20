# code/environment Specification

## Purpose

How each code task gets its own working environment from the repository's configuration: setup, run and test commands, reserved ports, and secret files kept out of what the model can read.

## Requirements

### Requirement: A repository describes its environment in cortex.json
When a task's worktree is made, the backend SHALL read `cortex.json` (setup commands, run and test commands, port names, env files) from the root of the repository's main checkout, never from the task's worktree. It SHALL refuse a file that is too large or malformed, and then create the task without the configuration and show why.

#### Scenario: A valid configuration
- **WHEN** the repository has a `cortex.json` with setup, run, test, two port names and one env file, and the user creates a task
- **THEN** the task records that configuration and its hash

#### Scenario: A bad configuration
- **WHEN** `cortex.json` has an unknown key, a wrong type, an absolute env path or one with `..`, or a command with a line break or a control character
- **THEN** the task is created without a configuration and its header says why the file was not used

#### Scenario: A command that reads differently from what runs
- **WHEN** a command in `cortex.json` holds a bidirectional override or isolate, a zero-width or other invisible format character, or a space other than U+0020
- **THEN** the file is not used, so the approval dialog never shows text that differs from what would run

#### Scenario: The model edits the worktree's copy
- **WHEN** the task's chat changes `cortex.json` in the worktree
- **THEN** ▶ Executar still runs the command that was approved for the repository

### Requirement: Ignored files are copied for the task's processes, outside the worktree
When a task's worktree is made or restored, the backend SHALL copy from the main checkout the files named in `cortex.json`'s `env` that git does not track, and the files git ignores that `.worktreeinclude` (gitignore-style globs) includes. It SHALL copy only regular files inside the repository, never follow a symbolic link, and stay within size and count limits. The copies SHALL live only in the app's own data folder: neither they nor a link to them SHALL be put in the worktree, on any system.

#### Scenario: Globs pick the ignored files
- **WHEN** `.worktreeinclude` lists `.env*` and `/config/local.*` and the main checkout has ignored `.env`, `.env.local`, `config/local.json` and `logs/app.log`
- **THEN** the task's copies hold the first three and not the log, and the worktree holds none of them

#### Scenario: A link out of the repository
- **WHEN** an included name is a symbolic link to a file outside the repository
- **THEN** it is not copied

### Requirement: Only the processes the user starts get the env files' variables
Setup, ▶ Executar, Testes and the commands the user types in the Terminal panel SHALL get the variables of the task's copied env files (read as dotenv), `CORTEX_ENV_DIR` (the folder of the copies) and the task's ports. The commands the model starts SHALL get neither those variables nor that folder, and the model SHALL NOT read or stop the processes the user starts in a task's chat.

#### Scenario: The server reads a key from .env
- **WHEN** the main checkout's `.env` sets `API_KEY` and the user clicks ▶ Executar in the task
- **THEN** the run command sees `API_KEY` with that value

#### Scenario: The model reads the output of Testes
- **WHEN** the model changed the test command's script to print the environment and the user presses Testes
- **THEN** the user sees the output in the Terminal panel, and the model's attempt to read it is refused

#### Scenario: An env file sets PATH
- **WHEN** the task's `.env` sets `PATH`, `LD_PRELOAD` or `NODE_OPTIONS`
- **THEN** the processes do not get those values, and the app logs the names only

#### Scenario: The model starts a command
- **WHEN** the model starts a background command in the task's worktree
- **THEN** it gets the task's ports but not `API_KEY`, not `CORTEX_ENV_DIR`, and finds no `.env` in the worktree

### Requirement: Copied files are kept from the model's tools
The file tools SHALL refuse to read, write or edit a file copied for a task's processes, and search SHALL NOT list it or its content, whether it is named by its path in the app's data, through a symbolic link, through a hard link or with a `..` path. The refusal SHALL say that the file exists without showing its content or its folder. The session's folders SHALL be otherwise unchanged.

#### Scenario: Reading the copied .env
- **WHEN** the model in a task's chat asks to read `.env`, `./.env` or `sub/../.env` in the worktree, or the copy by its path in the app's data
- **THEN** each call fails without showing the content

#### Scenario: Through a link
- **WHEN** a symbolic link or a hard link to the copied `.env` is made in the worktree and the model reads it
- **THEN** the call is refused

#### Scenario: Searching
- **WHEN** the model searches the worktree by the name `.env` or by a word that is only in `.env`
- **THEN** the results do not include the file

#### Scenario: Another chat reaches the worktrees folder
- **WHEN** a chat whose shared folders contain the app's data folder reads a task's copied `.env`
- **THEN** the call is refused, because the copy lives in the app's protected data

### Requirement: Project instruction files are read only from the folder itself
A Code chat's system prompt SHALL include a project instruction file (`AGENTS.md`, `CLAUDE.md`, `.github/copilot-instructions.md`, `VIBE.md`) only when it is a regular file of the chat's folder: not a symbolic link, and not reached through a linked folder. Otherwise the next one in the list is tried.

#### Scenario: AGENTS.md links to a key
- **WHEN** a repository tracks `AGENTS.md` as a link to a file outside the folder, or to a copied `.env`, or it is a hard link to one
- **THEN** the system prompt does not include that file's content

### Requirement: Setup runs only after the user approves the commands
Commands from `cortex.json` (setup, run and test) SHALL run only after the user approved the repository's configuration in a dialog that shows every command as it will run. Approval SHALL be per repository and tied to the configuration's content: a changed `cortex.json` SHALL ask again. With an approved configuration, a new task's setup SHALL start by itself in the task's terminal.

#### Scenario: The dialog says what approval covers
- **WHEN** the approval dialog is shown
- **THEN** it says the approval covers the commands, not the code they run, which the assistant can change before the user presses ▶ Executar or Testes

#### Scenario: The stored commands differ from the approved ones
- **WHEN** a task's stored commands no longer match the approved hash, even with the approved hash stored beside them
- **THEN** they do not run until the user approves them

#### Scenario: First task of a repository
- **WHEN** the user creates the first task in a repository with setup commands
- **THEN** nothing runs, and the header's menu offers "Preparar", which shows the commands before running them

#### Scenario: Approved once
- **WHEN** the user approved the configuration and creates a second task
- **THEN** its setup starts in its terminal without asking

#### Scenario: Changed configuration
- **WHEN** `cortex.json` changes and the user creates another task
- **THEN** its commands wait for approval again

### Requirement: Each task has its own ports
Each active task SHALL reserve its own ports (one per configured name, at least one) from a fixed range, never a port held by another active task or in use on the computer, saved with the task, released when it is archived and reserved again when it is restored. When no port is left, creating the task SHALL fail with a message and leave nothing behind. The task's terminal processes (the user's, the model's, setup, run and test) SHALL get `PORT`, `CORTEX_PORT` and `CORTEX_PORT_<NAME>`.

#### Scenario: An env file sets PORT
- **WHEN** the task's `.env` sets `PORT=3000`
- **THEN** the task's processes still get the task's own `PORT`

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
A task's Code header SHALL offer ▶ Executar and Testes (in its ⋯ menu's run group) when its configuration has a run or test command, which start that command in the task's terminal with its ports and env files' variables, and SHALL show the task's ports in the Terminal panel.

#### Scenario: Running the project
- **WHEN** the user clicks ▶ Executar in an approved task
- **THEN** the run command starts in the task's terminal in its worktree and the Terminal panel opens with the task's ports shown

### Requirement: A new worktree gets the checkout's build folders as clones
When a code task's worktree is made or restored, the app SHALL clone the main checkout's git-ignored `node_modules`, `target` and `.venv` folders, at its top and one level down, into the worktree where it lacks them, sharing blocks with the originals. Where the file system cannot clone, it SHALL copy nothing and leave no partial copy. It SHALL never replace a folder git tracks.

#### Scenario: A Btrfs or APFS disk
- **WHEN** the user creates a task in a repository whose checkout has an ignored `node_modules`
- **THEN** the task's worktree has the same `node_modules` at once, without using more disk

#### Scenario: A file system that cannot clone
- **WHEN** the checkout is on a file system without reflinks
- **THEN** nothing is copied, and the repository's setup from `cortex.json` remains the way to install dependencies

#### Scenario: A tracked folder
- **WHEN** a folder named `target` is tracked by git
- **THEN** the worktree's own copy from git stays as it is

### Requirement: Offline task builds and commits
Linux Bubblewrap task commands SHALL support Git status, diff and commits on the task branch and use installed tools read-only without exposing personal home files, granting network access or allowing writes to other branches.

#### Scenario: Headless verification
- **WHEN** a headless task builds a Cargo project and commits a tested change
- **THEN** the report includes its commits, the checkout is unchanged and only `--keep` retains the branch and worktree

#### Scenario: Untrusted Git state
- **WHEN** a command changes Git metadata
- **THEN** the host verifies objects, connectivity, fast-forward ancestry and gitlinks before publishing the task branch and creates its own index

#### Scenario: Unsupported repository layout
- **WHEN** private Git preparation fails
- **THEN** the command runs without task Git and the task receives one notice

#### Scenario: Review integrity
- **WHEN** a task changes attributes, gitlinks or adds generated or base-ignored files
- **THEN** publication fails, and host review and staging use trusted attributes without external diff or text conversion

#### Scenario: Background writers and private Git storage
- **WHEN** the app counts or displays changes
- **THEN** background jobs keep running and the panel notes when they will stop
- **WHEN** the user commits, opens a PR, pushes or merges
- **THEN** the app waits for task jobs to stop, aborts on timeout and never stages nested repositories as gitlinks
- **AND** command-local Git storage is bounded in the app cache and uses the host identity unless the command overrides it

#### Scenario: Private home
- **WHEN** a task uses a tool from a supported home installation
- **THEN** the binary is read-only and credentials and unrelated directories remain hidden

#### Scenario: Restoring one hunk
- **WHEN** a task supplies attributes selecting a configured filter
- **THEN** restoring a hunk applies the patch to a temporary index, leaves the real index unchanged and ignores the task's and user's attribute files

#### Scenario: Linux CI
- **WHEN** the Rust CI job cannot run Bubblewrap with user namespaces
- **THEN** the required sandbox tests fail instead of skipping silently

### Requirement: Independent dependency copies
Task creation SHALL seed ignored node_modules and Python environments by default on Linux, using independent copies when clones are unavailable, unless disabled for the repository.

#### Scenario: Different filesystems
- **WHEN** a command edits a copied dependency in a new task
- **THEN** the source copy stays unchanged

#### Scenario: Private exclusions
- **WHEN** a dependency contains a file excluded by the repository's private rules or the user's global rules
- **THEN** the task skips that dependency folder and foreground Git commands respect both sets of exclusions

#### Scenario: Disabled
- **WHEN** the user disables copying in advanced repository options
- **THEN** new tasks skip dependency seeding

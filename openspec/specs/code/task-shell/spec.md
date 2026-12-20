# code/task-shell Specification

## Purpose

How code-task commands run isolated in a container, or under bubblewrap, so they can write only to the task's worktree and caches.

## Requirements

### Requirement: A code task's commands run in a rootless Podman container
When the Shell connector runs a command for a session whose shell folder is a code task's worktree, and rootless Podman is reachable, the command SHALL run in a fresh container from the configured image that can write only the worktree, a cache volume and scratch space, and sees no home folder, no other host path and no socket. The worktree SHALL be the session's only shell folder for such a command.

#### Scenario: Writing outside the worktree fails
- **WHEN** a code task's command writes to `~/x`, `/etc/x` or the worktree's `.git` file
- **THEN** each write fails and nothing is written on the host outside the worktree

#### Scenario: Writing inside the worktree works
- **WHEN** a code task's command writes `out.txt` in its working directory
- **THEN** the file is in the worktree on the host, owned by the user

#### Scenario: The home folder is not visible
- **WHEN** a code task's command lists the user's home folder by its host path
- **THEN** the path does not exist in the container

#### Scenario: Another folder as working directory
- **WHEN** a code task's command asks for a working directory outside its worktree, by absolute path or by `..`
- **THEN** the call is refused before anything runs

#### Scenario: The image is missing
- **WHEN** the configured image is not on the computer
- **THEN** it is pulled once before the first command, and the result says so in one sentence

### Requirement: The container is locked down
A code task's container SHALL drop all capabilities, set `no-new-privileges`, keep a read-only root, mount the worktree's `.git` file read-only, limit processes and time, and get an environment built from scratch that holds no variable of the app's own environment.

#### Scenario: The app's environment does not reach the command
- **WHEN** the app runs with a provider key in its environment and a code task's command prints its environment
- **THEN** the key is not in the output

### Requirement: The fallback is bubblewrap, then the host, never silent
When Podman is not reachable (or the image cannot be pulled) and bubblewrap works, a code task's command SHALL run under bubblewrap with the same rules, the network always off. When neither is available it SHALL run as before, behind the existing approval prompt, and the first result for that worktree SHALL say, in one sentence, that commands are not isolated. Every result SHALL name its isolation (`container`, `bubblewrap` or `none`).

#### Scenario: No Podman
- **WHEN** Podman is not reachable and bubblewrap works
- **THEN** the command runs under bubblewrap, writing outside the worktree fails, and the first result says the container was not available

#### Scenario: Neither backend
- **WHEN** neither Podman nor bubblewrap works
- **THEN** the command asks for approval as before, runs on the host, and the first result says once that commands are not isolated

### Requirement: Network and image are settings
The network of a code task's commands SHALL follow the session's network (on only for an agent that allows it) by default, with an advanced setting to turn it always on. With no image named, a code task's commands SHALL use the agent workbench's image when it is built, else a Fedora 44 image pinned by digest; an advanced setting names another. Both settings SHALL be hidden unless "Mostrar opções avançadas" is on and SHALL be translated into the five languages.

#### Scenario: Default network
- **WHEN** a code task with no agent runs a command and the network setting is at its default
- **THEN** the container runs with `--network none`

#### Scenario: Network always on
- **WHEN** the network setting is "always on"
- **THEN** the container runs without `--network none`

### Requirement: Missing build tools are said, not looped on
When a code task's commands run in the plain Fedora image, the first result for that worktree SHALL say once, in one sentence, that build tools are missing and how to get them (build the agent workbench, or name an image). A command that exits 127 in the container or under bubblewrap SHALL carry one hint line in its result saying the tool is not there, not to retry it, and how to fix it.

#### Scenario: The workbench is built
- **WHEN** no image is named and the agent workbench's image is on the computer
- **THEN** the container uses it and no build-tools notice is given

#### Scenario: The workbench is not built
- **WHEN** no image is named and the workbench's image is missing
- **THEN** the plain Fedora image is used and the first result says build tools are missing

#### Scenario: A tool is not found
- **WHEN** a code task's command exits 127 in the container
- **THEN** the result has a hint naming the image and the fix

### Requirement: run_code in a code task runs in its worktree
In a session whose shell folder is a code task's worktree, `run_code` SHALL run as the Shell connector's `run` command in that worktree, with the same isolation, approval and audit, and SHALL NOT run in the chat's own workspace. Outside code tasks `run_code` SHALL be unchanged. The coding session's prompt SHALL tell the model to run tests and programs with `run` in the folder itself, and SHALL name `cortex.json`'s test command when there is a valid one.

#### Scenario: Fixing code with run_code
- **WHEN** in a code task the model runs Python with `run_code` that reads `calc.py` and rewrites it
- **THEN** the program reads and changes `calc.py` in the task's worktree, and the change is in the task's diff

#### Scenario: Writing outside the worktree from run_code
- **WHEN** a code task's `run_code` program writes to another folder of the computer or to `/etc`
- **THEN** each write fails and nothing is written outside the worktree

#### Scenario: The Shell connector is off
- **WHEN** a code task's chat has the Shell connector turned off and the model calls `run_code`
- **THEN** the call is refused with a sentence saying why, and nothing runs in the chat's workspace

### Requirement: Offline commands use this computer's programs when the only image has none
With no image named and the agent workbench not built, a code task's offline command SHALL run under bubblewrap with this computer's programs and the bubblewrap fallback's rules (only the worktree and the cache writable, no home folder, no socket, no network), and the first result for that worktree SHALL say so once. An advanced setting SHALL keep such commands in the container instead.

#### Scenario: Python tests without the workbench
- **WHEN** a code task runs `python3 -m unittest` offline with no image named and no workbench built
- **THEN** the tests run with this computer's Python under bubblewrap, and the result names `bubblewrap`

#### Scenario: The setting keeps the container
- **WHEN** the setting is "only the container image's"
- **THEN** the command runs in the plain container, which says once that build tools are missing

### Requirement: A code task's sandboxed commands ask once per task
The first sandboxed, offline command of a code task SHALL ask, its card SHALL say that a yes covers the task's next commands, and any yes SHALL be kept as a recorded, revocable grant of the task's chat. Later such commands of that chat SHALL run without a card. A command with the network on, one that would run on the host, and one that asks in every mode SHALL still ask. A command run under the grant SHALL run isolated or be refused.

#### Scenario: Running the tests three times
- **WHEN** in "Pergunta antes de editar" a code task runs its tests three times and the user presses Continue on the first card
- **THEN** one card is shown, the grant `task_commands` for that chat is in the grants list and the activity log, and the other runs go ahead

#### Scenario: Network on
- **WHEN** a code task's commands have the network on
- **THEN** each command asks

#### Scenario: A recursive delete
- **WHEN** a task with the grant runs `rm -rf build`
- **THEN** the command asks

#### Scenario: Another task
- **WHEN** a second task runs its first command
- **THEN** it asks, since the grant belongs to the first task's chat

### Requirement: A task command's Git is scoped to its task
In a linked task worktree, a sandboxed foreground command SHALL see the status and diff of its task only, and SHALL be able to restore one file or one part of a file to the task's last commit. Its Git SHALL NOT reach the main checkout, the repository's other branches, paths outside the worktree, or the host's Git configuration, refs and hooks. Only commits on the task branch SHALL leave the command, after the checks of the task Git.

#### Scenario: Status and diff show only the task
- **WHEN** the task has uncommitted edits, the main checkout has its own, and another branch exists
- **THEN** `git status` and `git diff` in the task command list only the task's files, the task's earlier commit is in its history, and `git branch -a` shows only the task branch

#### Scenario: Restore only the unwanted reordering
- **WHEN** a file has an unwanted reordering and a good edit in separate hunks, and the command reverse-applies only the reordering hunk from `git diff`
- **THEN** the file keeps the good edit in its original order, and another file's uncommitted edit stays

#### Scenario: Restore one whole file
- **WHEN** the command runs `git restore` or `git checkout --` on one file
- **THEN** that file matches the task's last commit, and the task's other uncommitted and committed edits stay

#### Scenario: Earlier edit, other branch and main checkout preserved
- **WHEN** the command resets hard, checks out from other branches, and deletes or moves branches
- **THEN** the task branch keeps its earlier commit, the other branches keep their commits, and the main checkout keeps its uncommitted edits and branch

#### Scenario: Paths outside the task are refused
- **WHEN** the command names a path outside the worktree, or points Git at the main repository with `-C`, `--git-dir` or `--work-tree`
- **THEN** the command fails, and nothing outside the worktree is read or changed

#### Scenario: No general access to the host's Git
- **WHEN** the command looks for the host's branches, remotes or worktrees, or writes to the shared objects
- **THEN** it finds only the task branch and a throwaway repository, and the shared objects are read-only

### Requirement: Offline task builds
The shell SHALL direct Cargo output to a task-specific cache outside the checkout and Cortex SHALL provide its pinned OpenSpec CLI with installed development dependencies.

#### Scenario: Two tasks without registry access
- **WHEN** two Cortex tasks with seeded dependencies build and validate offline
- **THEN** they use distinct Cargo targets and the locally installed validator

### Requirement: A command gets the time it needs and keeps its output
The shell tool SHALL stop a command after 120 seconds unless the call's `timeout` gives it longer, up to 30 minutes, and its description SHALL state both. A command stopped at its limit SHALL return an error that says how to give it longer and carries the end of what it had printed on each stream (3,000 characters at most). Its whole process tree SHALL be stopped, as before.

#### Scenario: A test suite that takes three minutes
- **WHEN** the model runs it with `timeout` 300000
- **THEN** the command runs to its end and its output is returned

#### Scenario: A command stopped at its limit
- **WHEN** a command prints progress and is stopped at its limit
- **THEN** the error says it timed out, names the `timeout` argument, and shows the end of the progress it printed

### Requirement: A job left in the background does not hold the call
When a command's shell ends while a process it started still holds the command's output, the call SHALL return within about half a second with the output read so far, that process SHALL be stopped, and the result SHALL say so and how to leave a process running (its output sent to a file). A process that does not hold the command's output SHALL be left alone.

#### Scenario: A server started with an ampersand
- **WHEN** the model runs `server & echo started`
- **THEN** the call returns "started" at once, the server is stopped, and the result says how to leave one running

### Requirement: Writing a new file creates its folders
`fs_write` to a file whose folders do not exist yet SHALL create them, when the path, resolved from its deepest existing folder with links followed, lies inside a folder the session may write to. Otherwise nothing SHALL be created. A path through a link that points nowhere SHALL be refused.

#### Scenario: A file in a new package folder
- **WHEN** the model writes `src/pkg/deep/mod.py` and `src/pkg` does not exist
- **THEN** the folders and the file are created in one call

#### Scenario: A link that leaves the allowed folder
- **WHEN** the path goes through a link inside the allowed folder that points outside it
- **THEN** the write is refused and nothing is created outside

### Requirement: A coding session is told how the project's tests usually run
When the repository's `cortex.json` names no test command, the coding session's prompt SHALL name the usual one for the kind of project the files at the folder's root show (Go, Rust, Node, Python, Maven, Gradle). Where they show none, the prompt SHALL say nothing about tests.

#### Scenario: A Go module
- **WHEN** a coding session starts in a folder with a `go.mod` and no `cortex.json`
- **THEN** its prompt says the tests run with `go test ./...`

#### Scenario: The other kinds
- **WHEN** the folder has a `Cargo.toml`, a `pyproject.toml` (or `pytest.ini`, `tox.ini`, `setup.cfg`, `setup.py`), a `pom.xml` or a `gradlew`
- **THEN** the prompt names `cargo test`, `python -m pytest`, `mvn test` or `./gradlew test`

#### Scenario: A Node package
- **WHEN** the folder's `package.json` has a `test` script and a `pnpm-lock.yaml`
- **THEN** the prompt names `pnpm test` (`yarn test` with a `yarn.lock`, `npm test` otherwise)

#### Scenario: A package with no test script
- **WHEN** the folder's `package.json` has no `test` script
- **THEN** the prompt names no test command

### Requirement: One edit call can make several changes to a file
The file edit tool SHALL accept `edits`, a list of replacements applied in order, each on the text the one before left. If one of them does not match, or matches more than once without `replace_all`, the file SHALL be left as it was and the error SHALL say which edit it was and that none was applied. A call with a single `old_string` and `new_string` SHALL work as before. The coding rules SHALL ask for all the changes to one file in one call, and for a file to be read whole once.

#### Scenario: Three changes to one file
- **WHEN** the model sends three replacements for one file and all match
- **THEN** the file holds the three changes and the result shows the lines around each

#### Scenario: The second of three does not match
- **WHEN** the second replacement's text is not in the file
- **THEN** the file is unchanged and the error names edit 2 of 3

### Requirement: Code tasks use the actual checkout
Desktop and headless Code SHALL identify the repository root, current branch or detached state and default branch from origin HEAD, current branch or first local branch in that order, warning against assuming `main`.

#### Scenario: Detached checkout without a remote
- **WHEN** only a local master branch exists and HEAD is detached
- **THEN** the prompt reports detached HEAD and master as the base

### Requirement: Unexplained empty work gets one more chance
Within the turn limits Code SHALL prompt once on an otherwise accepted unexplained clean ending with unchanged HEAD unless done-check is disabled. Plan mode, scheduled runs, workers, declined actions and interactive turns limited to delegation or background process management are exempt.

#### Scenario: Exploration stops twice
- **WHEN** a task ends twice with no edits and no explanation of why changes are unnecessary
- **THEN** only the first ending triggers the empty-diff note

### Requirement: Tool results fit a bounded reading budget
Code SHALL show both ends of long command output with an omission notice and paginate long text reads.

#### Scenario: Long build log
- **WHEN** a command exceeds the model view budget
- **THEN** the model sees the beginning and final diagnostics

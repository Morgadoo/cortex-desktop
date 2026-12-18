## ADDED Requirements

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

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

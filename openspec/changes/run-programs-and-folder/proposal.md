## Why

R3, code runs. A run under bubblewrap should be described by one short sentence that holds on every Linux system: a run sees the programs and system files it needs, and its own folder. Code tasks and animations already follow such a list; runs in chats, routines and agents follow the same one.

## What Changes

- A run's view is a closed list, built on the system folders that a code task's commands get: the programs, the parts of `/etc` they read, the packages of `/opt` in use, Homebrew, the interpreters, the workspace and the agent's home.
- The list follows the links that Fedora Silverblue, Bazzite and NixOS use, so programs are found under their usual names.
- Interpreters from pyenv, nvm, uv, Conda or a virtual environment come with their own installation, and npm and pip keep working in an agent's environment.
- If the list cannot be made, the run does not start. The check for bubblewrap makes the same mounts as a run.

## Capabilities

### Modified Capabilities

- `permissions/session-scope`: what a run sees.

## Impact

`chat/toolkit/sandbox.rs`, the new `chat/toolkit/sandbox/mounts.rs`, and `cortex-machines::task_shell`, whose list of system folders becomes public. No new dependency, setting or text in the interface.

Out of scope: the workbench container and the commands of code tasks, which have their own lists; macOS and Windows, which have no bubblewrap and ask before every run.

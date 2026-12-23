## Why

R1.4 and R3. A person who presses Stop expects that nothing of the command goes on, whatever moment it is. The same holds for a time limit and for quitting Cortex.

## What Changes

- Stop, a time limit, quitting Cortex and a crash of Cortex end an isolated command and everything it started, also when the command is only just starting.
- An isolated command starts only once Cortex knows which process to stop.
- This holds for the shell tool, background commands, `run_code` and animations, under bubblewrap, and for the containers of one command in Podman.
- After Stop, a background command is shown as stopped once its last process is gone. One that ends by itself is shown as ended once its last lines are there.

## Capabilities

### Modified Capabilities

- `code/task-shell`: what Stop, a time limit, quitting and a crash do to an isolated command.

## Impact

`cortex-machines::task_shell` (new `keeper.rs`; `empty_git.rs` loses its own watch), `support/child.rs`, the shell connector, the terminals, `run_code`, animations and the workbench's containers. No new dependency and no new text in the interface.

Linux only: the app isolates no command on macOS and Windows, where commands are stopped as before.

Out of scope: commands on this computer without isolation, which keep their process group and what they were told to leave running; the agents' own machines, which outlive a command by design; building or downloading an image.

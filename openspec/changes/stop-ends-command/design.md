## Context

Bubblewrap makes the sandbox's first process and then lets it start. Everything inside ends when that first process does. Podman's client asks for a container that is no child of the client. In both cases the process that the app started is not the one to end.

## Decisions

**A keeper for each isolated command.** `cortex_machines::task_shell::Keeper` is one value that ends the command: when it is told to stop, when it is dropped (a turn the person stops drops its call), and, with no code of the app running, when the app ends. For the last one a small `sh` waits beside the command on a pipe that only the app holds open. The kernel closes the pipe when the app is gone, however it went.

**Bubblewrap: the command waits at a gate.** Bubblewrap has `--info-fd`, which says the number of the sandbox's first process, and `--block-fd`, which holds that process until a byte arrives, before it leaves the process group it was started in.

1. The keeper's `sh` starts first and leads a process group of its own. Bubblewrap starts in that group.
2. The app reads the number, checks that this process is in that group, holds it (`pidfd`), and tells the `sh` the number with the time the process started.
3. Then it opens the gate.

Before the gate opens everything is in the group, so ending the group ends it all, also a process that is only waiting. After that, ending the first process ends everything inside. The app stops by the held process and by a group whose leader is its own child, so neither number can have become another program's. The `sh` compares the start time before it uses the number, and ignores the signals that ask it to end. It holds the gate too, so that the end of the app cannot open it.

**Podman: the container is removed for as long as its client lives.** The client is started through an `sh` that leaves a companion beside it and then becomes the client. When the companion is told to stop, or the pipe closes, it removes the container by its name until the client has ended, and once more after that. The client is not ended halfway: the container's runtime would then stay, waiting for a client that is gone. The companion runs where Podman runs, so it is the same from a toolbox. After 200 tries it ends a client that does not answer.

**What was considered instead.**

- Bubblewrap's `--die-with-parent` alone, which stays as a second line: it holds only from the moment that both processes have asked for it.
- `--json-status-fd` and then ending the first process, without a gate: the command can run before the app has read the number.
- A process group alone: `--new-session` takes the first process out of it. Without `--new-session`, a command could signal the processes outside that share the group.
- A gate in the `sh` that checks the place inside: the sandbox would still wait after a crash, and `run_code` and animations have no such `sh`.
- A cgroup scope for each command: it needs a systemd session, and does not end with the app.
- A process namespace of the app's own around bubblewrap: systems that restrict user namespaces allow them to bubblewrap only.

**Layers.** `keeper.rs` is in the `cortex-machines` crate beside bubblewrap's and Podman's arguments, and uses only what the crate already has. `support/child.rs` gives a command what the keeper needs. Approval and the sandbox's rules do not change.

## Cost

One `sh` and one thread wait while a command runs. On a computer in use, a command in bubblewrap that does nothing takes 9 to 11 ms without the keeper, and about 1 ms more with it. Podman takes over 150 ms to start one, and removes it in about 0.2 s after Stop.

## Risks / Trade-offs

- A container that is just starting when Stop is pressed can run its command for the time one removal takes, about a tenth of a second. Under bubblewrap the command does not start.
- `pidfd` needs Linux 5.3. The systems that Cortex supports are newer.
- If something else ends the keeper's `sh`, a crash of the app right then is covered only by `--die-with-parent`, and a container by its own time limit. The same holds when the system ends every process of the app's session at once.

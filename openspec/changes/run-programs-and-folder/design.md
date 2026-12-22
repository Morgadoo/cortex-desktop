## Context

`run_code`, the Run button on a snippet and the script tools' authoring all start through `sandbox::run_in`. `cortex_machines::task_shell` holds the list of system folders for code tasks, and `sandbox/render.rs` uses it for animations.

## Decisions

- **One list of system folders.** `sandbox/mounts.rs` (layer 1, `toolkit/`) reads `task_shell::SYSTEM`. It narrows two entries: `/etc` to the parts programs read (linker, certificates, fonts, language, time, names), and `/opt` to the packages with a program on the `PATH`. `task_shell::bwrap_args` itself does not fit, because a run may have the network, has no Git folder or cache, and keeps the user namespaces that some programs need.
- **Paths are followed link by link.** What a path leads to is mounted where it is on the disk and the links are made again. This covers `/usr/local`, `/opt` and `/home` in `/var` (Fedora Atomic), `/nix/store` (NixOS) and a toolbox. Tests lay such systems out in a folder.
- **An interpreter comes with its installation.** Only the parts that hold programs are shown (`bin`, `lib`, `share`, …), and only when the folder is recognisably an installation. An interpreter among the user's own programs in `~/.local/bin` is shown alone, with its standard library.
- **`/run` is empty.** With the network on, the file of name servers is placed at `/etc/resolv.conf`.
- **No second way to start.** An error in the list refuses the run. When the system folders themselves are not found, the computer counts as having no bubblewrap: every run asks, and unattended ones are refused.

## Approval and sandbox

Approval does not change (`code_gate`). A run keeps its time, memory and process limits.

## Risks

- A program that needs a system file which is not on the list does not find it. The list is one constant with its reasons, easy to extend.
- Programs in folders that are neither the system's nor an installation behind the interpreter are not found by a shell script. They can be installed in the agent's environment.

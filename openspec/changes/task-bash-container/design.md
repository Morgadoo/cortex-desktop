## Context

The Shell connector (`src-tauri/src/tools/connectors/bash.rs`, tool `bash.run`) runs `sh -c <command>` on the host, in a folder of the session's scope (R1.4), with the app's whole environment plus the vault secrets granted to the chat's agent. A code task's session (R3.2) has one shell root, its worktree (`RootOrigin::Worktree`), and `SessionScope::network` is `Off` unless the chat's agent allows `code_network`. R6.1 made `cortex-machines`, which finds Podman (here, or the host's through `flatpak-spawn --host` / `distrobox-host-exec`); the workbench keeps the answer in its process-wide `OnceLock`. `run_code` already has a bubblewrap sandbox with a cached probe (`sandbox.rs`).

On the owner's PC: host Podman 6.2.1 rootless, SELinux enforcing; the development toolbox has bubblewrap 0.13.1 and reaches Podman through `flatpak-spawn --host podman`; `registry.fedoraproject.org/fedora:44` is already on the host.

## Goals / Non-Goals

**Goals:** a code task's every command (and argv script) runs where it can write only the worktree and caches, sees no home folder, no other host path and no socket, and gets no secret it was not granted; the fallback is stated, never silent.

**Non-Goals:** `run_code` and the workbench; git inside the container; Docker; a toolchain image; macOS and Windows isolation.

## Decisions

### D1. Which commands are isolated
A call is a code task's when its session has a shell root with origin `Worktree`. Then the worktree is the **only** shell root for that call: the folders open to every chat (Settings → Permissions) are left out, so the model cannot escape the container by asking for a `workdir` elsewhere. Other sessions (ordinary chats, Code chats in a folder that is not a task worktree, settings tests) run exactly as today.

### D2. Backends, in order
1. **Podman** (rootless), through the workbench's cached prefix (made `pub(crate)`; no new static).
2. **bubblewrap**, through `sandbox.rs`'s cached probe (made `pub(crate)`).
3. **None**: today's path, behind today's approval prompt (`ToolPolicy::Ask`).
The result JSON gains `isolation: "container" | "bubblewrap" | "none"`. A `notice` (one sentence) is added the first time, per connector instance and worktree, that a task's commands use the fallback or none, that the image is being downloaded, or that the network the session allows is off under bubblewrap. The notices are remembered in a field of `BashConnector` (no static).

### D3. The Podman command (pure, `cortex_machines::task_shell::podman_args`)
`run --rm --init --interactive=false --pull=never --userns=keep-id --cap-drop=all --security-opt no-new-privileges --read-only --pids-limit 4096 --http-proxy=false --log-driver none --timeout <s> --name cortex-task-<random> [--network none] --volume <wt>:<wt>:z [--volume <wt>/.git:<wt>/.git:ro] --volume cortex-task-cache:/cache:U --env-file <0600 file> --workdir <cwd> <image> sh -c <command>` (or the script's argv).
- `--userns=keep-id`: files written in the worktree belong to the user.
- `--read-only` (Podman adds tmpfs on `/tmp`, `/var/tmp`, `/run`): nothing outside the worktree, the cache and scratch tmpfs is writable.
- `:z` keeps SELinux confinement (the workbench uses `label=disable`; here the labels stay). Podman skips relabelling a tree already labelled: measured 1.9 s the first time on 40 000 files, 0.3 s after.
- `--http-proxy=false`: Podman would otherwise copy the host's proxy variables (which can hold credentials). `--log-driver none`: output is not kept in the host's journal (it can echo secrets).
- `--timeout`: Podman itself stops the container when the time is up; the connector also runs `podman rm --force --ignore <name>` when its own limit fires.
- The environment file is written with mode 0600 in the app's cache folder and removed after the run, so values never appear in a process list.

### D4. The bubblewrap command (pure, `task_shell::bwrap_args`)
`--unshare-all --unshare-user --disable-userns --die-with-parent --new-session --cap-drop ALL`, `/usr` and `/etc` read-only, `/bin`, `/sbin`, `/lib`, `/lib64` as the host has them (symlinks or read-only binds), optional `/opt` and `/nix` read-only, `--dev /dev`, `--proc /proc`, tmpfs on `/tmp`, `/var/tmp`, `/run`, the worktree read-write, its `.git` file read-only, `<app cache>/task-shell` at `/cache`, `--chdir <cwd>`, `--remount-ro /`. Not `--ro-bind / /` as `run_code` does: that keeps `/run/user/<uid>` (the Podman and bus sockets: a read-only mount does not stop `connect()`) and the home folder's parents. Network is **always** off under bubblewrap: without a network namespace, abstract Unix sockets (X11, some buses) of the host are reachable, and "no socket of any kind" wins; the one-time notice says so when the session allowed the network. The process gets only the built environment (`env_clear`).

### D5. The environment
Built from nothing: `PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin`, `HOME=/nonexistent` (no home: `~/x` fails), `LANG=C.UTF-8`, `TERM=dumb`, `CI=1`, and the caches: `XDG_CACHE_HOME=/cache/xdg`, `CARGO_HOME=/cache/cargo`, `npm_config_cache=/cache/npm`, `PIP_CACHE_DIR=/cache/pip`, `UV_CACHE_DIR=/cache/uv`, `GOMODCACHE=/cache/go/mod`, `GOCACHE=/cache/go/build`; `XDG_CONFIG_HOME`/`XDG_DATA_HOME` on `/tmp`. Plus the vault secrets the user granted to the chat's agent (`chat::vault::current()`), as today, since the user chose them by name for the agent's commands; nothing else from the app's environment (which holds the provider keys loaded at start). The host fallback (D2.3) keeps today's environment unchanged, as asked ("run as today").

### D6. Paths
The mount source is the canonical worktree; the working directory is resolved and checked under it exactly as today (`resolve_workdir`: canonical path, `starts_with` the canonical root, UNC refused), so `..` and symlinks are resolved before the check. A path with `:`, `,` or a control character is refused for the container (Podman's `--volume` syntax splits on `:`; a crafted name could add a mount); the error says so. Symlinks inside the worktree that point outside resolve inside the container's own filesystem, where the host's files are not. The worktree's `.git` file is mounted read-only over itself, so a command cannot point it at a crafted git folder whose `core.fsmonitor` the app's own host-side `git` would run.

### D7. The image
Default `registry.fedoraproject.org/fedora:44@sha256:e0424fff30d20f5f27be631a340380aec495eee8779858b6c636f588ba642329` (the multi-architecture index, read with `skopeo inspect` on 2026-12-17): the base of the workbench and of the agent machines (report 07 §5.1), about 190 MB, already on many Fedora hosts. Checked with `podman image exists`; when missing, pulled once with `podman pull` (10-minute limit) before the first run, with a notice. A failed pull falls back to bubblewrap with the reason. The image name is validated (no whitespace or control characters, no leading `-`).

### D8. The owner's rule: default plus a setting
Two advanced settings in Ferramentas, saved with the code tasks' settings (`chat/code-tasks.json`):
- "Rede dos comandos das tarefas": **follow the agent's setting** (default; offline unless the agent allows the network) or always on. The report says "rede configurável" without a default; the default keeps today's `SessionScope` rule.
- "Imagem dos comandos das tarefas": the pinned image by default; any image the user names.

### D9. Layers and files
- `cortex-machines/src/task_shell.rs` (core crate, no Tauri): `TaskShell` spec, `podman_args`, `bwrap_args`, `check_mount_path`, `check_image`, `ensure_image` over a `Runner` trait, `DEFAULT_IMAGE`, `CACHE_VOLUME`. Separate file so R6.2's edits to the crate do not collide.
- `tools/connectors/bash/isolation.rs` (app crate, tools module): choosing the backend, the env file, running, notices.
- `chat/toolkit/code/task_runs.rs` (toolkit, layer 1): the two settings.

## Approval and sandboxing

Approval does not change: `bash.run` keeps `ToolPolicy::Ask` and the composer's approval modes. Isolation is added under it. Without either backend, nothing changes except the one-sentence notice.

## Risks / Trade-offs

- The default image has no compilers or git: commands that need them fail with "command not found" until the user names a richer image. Honest and visible; a Cortex task image is a follow-up.
- Git in the container reports no repository (D1 non-goal); the model is told in the tool description.
- A shared cache volume is shared between tasks (one task's `cargo` registry is another's); the caches hold downloads, not the user's files.
- `--userns=keep-id` + `--init` need Podman ≥ 4; older Podman fails and the error is shown.

## Security review

Filled in after the review (task 5).

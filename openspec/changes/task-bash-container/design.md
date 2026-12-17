## Context

The Shell connector (`src-tauri/src/tools/connectors/bash.rs`, tool `bash.run`) runs `sh -c <command>` on the host, in a folder of the session's scope (R1.4), with the app's whole environment plus the vault secrets granted to the chat's agent. A code task's session (R3.2) has one shell root, its worktree (`RootOrigin::Worktree`), and `SessionScope::network` is `Off` unless the chat's agent allows `code_network`. R6.1 made `cortex-machines`, which finds Podman (here, or the host's through `flatpak-spawn --host` / `distrobox-host-exec`); the workbench keeps the answer in its process-wide `OnceLock`. `run_code` already has a bubblewrap sandbox with a cached probe (`sandbox.rs`).

On the owner's PC: host Podman 6.2.1 rootless, SELinux enforcing; the development toolbox has bubblewrap 0.13.1 and reaches Podman through `flatpak-spawn --host podman`; `registry.fedoraproject.org/fedora:44` is already on the host.

## Goals / Non-Goals

**Goals:** a code task's every command (and argv script) runs where it can write only the worktree and caches, sees no home folder, no other host path and no socket, and gets no secret it was not granted; the fallback is stated, never silent.

**Non-Goals:** `run_code` and the workbench (except the socket fix S6 below); git inside the container; Docker; a toolchain image; macOS and Windows isolation.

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
`--unshare-all --unshare-user --disable-userns --die-with-parent --new-session --cap-drop ALL`, `/usr` and `/etc` read-only, `/bin`, `/sbin`, `/lib`, `/lib64` as the host has them (symlinks or read-only binds), optional `/opt` and `/nix/store` read-only (the store only: `/nix/var` holds the Nix daemon's socket), `--dev /dev`, `--proc /proc`, tmpfs on `/tmp`, `/var/tmp`, `/run`, the worktree read-write, its `.git` file read-only, `<app cache>/task-shell` at `/cache`, `--chdir <cwd>`, `--remount-ro /`. Not `--ro-bind / /` as `run_code` does: that keeps `/run/user/<uid>` (the Podman and bus sockets: a read-only mount does not stop `connect()`) and the home folder's parents. Network is **always** off under bubblewrap: without a network namespace, abstract Unix sockets (X11, some buses) of the host are reachable, and "no socket of any kind" wins; the one-time notice says so when the session allowed the network. The process gets only the built environment (`env_clear`).

### D5. The environment
Built from nothing: `PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin`, `HOME=/nonexistent` (no home: `~/x` fails), `LANG=C.UTF-8`, `TERM=dumb`, `CI=1`, and the caches: `XDG_CACHE_HOME=/cache/xdg`, `CARGO_HOME=/cache/cargo`, `npm_config_cache=/cache/npm`, `PIP_CACHE_DIR=/cache/pip`, `UV_CACHE_DIR=/cache/uv`, `GOMODCACHE=/cache/go/mod`, `GOCACHE=/cache/go/build`; `XDG_CONFIG_HOME`/`XDG_DATA_HOME` on `/tmp`. Plus the vault secrets the user granted to the chat's agent (`chat::vault::current()`), as today, since the user chose them by name for the agent's commands; nothing else from the app's environment (which holds the provider keys loaded at start). The host fallback (D2.3) keeps today's environment unchanged, as asked ("run as today").

### D6. Paths
The mount source is the canonical worktree; the working directory is resolved and checked under it exactly as today (`resolve_workdir`: canonical path, `starts_with` the canonical root, UNC refused), so `..` and symlinks are resolved before the check. A path with `:`, `,` or a control character is refused for the container (Podman's `--volume` syntax splits on `:`; a crafted name could add a mount); the error says so. Symlinks inside the worktree that point outside resolve inside the container's own filesystem, where the host's files are not. The worktree's `.git` file is mounted read-only over itself, so a command cannot point it at a crafted git folder whose `core.fsmonitor` the app's own host-side `git` would run.

### D7. The image
Chosen in this order (`task_shell::choose_image`):
1. The image the user named in the setting.
2. Else the **agent workbench's** image (`localhost/cortex-workbench:<hash>`, `workbench.rs`) when it is built: the code environment the person already set up (Node.js and npm, Python with its libraries, git, shell tools). It is looked for with `podman image exists`, never built or pulled here.
3. Else `registry.fedoraproject.org/fedora:44@sha256:e0424fff30d20f5f27be631a340380aec495eee8779858b6c636f588ba642329` (the multi-architecture index, read with `skopeo inspect` on 2026-12-17; the workbench's own base, about 190 MB), pulled once with `podman pull` (10-minute limit) when missing, with a notice. It has no build tools, so the first result in a task says once, in one sentence, that build tools are missing and names the two fixes: build the agent workbench (Settings → Agents → Agent workbench) or name an image (Settings → Tools → Container image for code task commands).

A command that exits 127 (not found) in the container or under bubblewrap gets one `hint` line in its result: the tool is not in the image, do not retry, and the same two fixes. That keeps the model from looping on `npm`/`cargo` it cannot have. A failed pull falls back to bubblewrap with the reason. The image name is validated (no whitespace or control characters, no leading `-`). The workbench has no Rust toolchain: `cargo` still needs an image the user names.

### D8. The owner's rule: default plus a setting
Two advanced settings in Ferramentas, saved with the code tasks' settings (`chat/code-tasks.json`):
- "Rede dos comandos das tarefas": **follow the agent's setting** (default, stored as `agent`; offline unless the agent allows the network) or always on (`always`). The report says "rede configurável" without a default; the default keeps today's `SessionScope` rule.
- "Imagem dos comandos das tarefas": empty by default (automatic: the workbench's image when built, else the pinned Fedora); any image the user names.

### D9. Layers and files
- `cortex-machines/src/task_shell.rs` (core crate, no Tauri): `TaskShell` spec, `podman_args`, `bwrap_args`, `check_mount_path`, `check_image`, `ensure_image` over a `Runner` trait, `DEFAULT_IMAGE`, `CACHE_VOLUME`. Separate file so R6.2's edits to the crate do not collide.
- `tools/connectors/bash/isolation.rs` (app crate, tools module): choosing the backend, the env file, running, notices.
- `chat/toolkit/code/task_runs.rs` (toolkit, layer 1): the two settings.

## Approval and sandboxing

Approval does not change: `bash.run` keeps `ToolPolicy::Ask` and the composer's approval modes. Isolation is added under it. Without either backend, nothing changes except the one-sentence notice.

## Risks / Trade-offs

- Without the workbench built, the plain image has no compilers, Node.js or git: the task says so once and each not-found command carries a hint with the fix. The workbench has Node.js and Python but no Rust or C toolchain.
- Git in the container reports no repository (D1 non-goal); the model is told in the tool description.
- A shared cache volume is shared between tasks (one task's `cargo` registry is another's); the caches hold downloads, not the user's files.
- `--userns=keep-id` + `--init` need Podman ≥ 4; older Podman fails and the error is shown.

## Security review

A careful review of the diff by hand, checked with real runs on Podman 6.2.1 and bubblewrap 0.13.1, then an independent review of the branch diff in the `/security-review` format (a separate agent given the code, not these findings), which reported no finding at confidence 8 or more after re-running the bubblewrap layout. Findings and what was done:

| # | Area | Finding | Outcome |
|---|---|---|---|
| S1 | Mount escape | A worktree path with `:` or `,` would be split by `--volume` (a crafted folder name could add a mount or `rw` option). | Fixed: `check_mount_path` refuses `:`, `,`, control characters, relative paths and `.`/`..`; test `paths_that_could_escape_are_refused`. |
| S2 | Symlinks | `.git` replaced by a symlink (e.g. to `~/.ssh/id_ed25519`) would be followed by the read-only bind and mounted into the container. | Fixed: a `.git` link refuses the command (`TaskShell::check`); test. The worktree and working directory are canonical before mounting, so a link in the path is resolved first; a link inside the worktree pointing out resolves inside the container's filesystem, where host files are not. |
| S3 | `..` | A `workdir` of `..`, an absolute path elsewhere, or a link out of the worktree. | Already refused by `resolve_workdir` (canonical path must start with the canonical root); for task sessions the worktree is now the only root, so a global shell folder is not a way out either. Test `a_task_command_runs_only_in_its_worktree`. |
| S4 | Host git as a way out | A command could rewrite the worktree's `.git` file to point at a crafted git folder whose `core.fsmonitor` the app's own host-side `git` (Changes, checkpoints) would then run. | Fixed: `.git` mounted read-only over itself (both backends); real tests check the write fails and the file is unchanged. Hooks and config live in the main repository's git folder, which is not mounted. |
| S5 | Privileges | No `--privileged`, `--cap-add`, `--device`, `--pid/--ipc/--uts=host`, `--group-add`, `seccomp=unconfined` or `label=disable`. | Asserted by `the_container_is_locked_down_and_sees_only_the_worktree`. `--cap-drop=all` (CapEff 0 checked in a real run), `no-new-privileges`, default seccomp, SELinux kept (`:z`), `--userns=keep-id`, `--read-only`, `--pids-limit`. bubblewrap: `--cap-drop ALL`, `--disable-userns`, `--new-session`, `--die-with-parent`. |
| S6 | Sockets | `run_code`'s bubblewrap (`--ro-bind / /`) leaves `/run/user/<uid>` visible; a read-only mount does not stop `connect()`, and a real run reached the Podman API socket from inside (a container with the home folder mounted would follow). | Pre-existing, outside this change's code but the same threat: fixed with `--tmpfs /run/user` in `run_code`'s sandbox (test `a_run_cannot_reach_the_users_sockets`). The task sandbox binds only system folders, so `/run`, `/var`, `/home` are absent; its network is always off, so the host's abstract sockets are not reachable either. The Nix store is bound without `/nix/var` (daemon socket). The container mounts no socket. |
| S7 | Environment | Host commands inherit the app's environment, which holds provider keys loaded at start; Podman copies the host's proxy variables by default (can hold credentials). | Fixed for task commands: the environment is built from nothing (D5) plus the vault secrets the user granted; `--http-proxy=false`; values go through a 0600 env file in the app's cache, removed after each run, never on a command line; `--log-driver none` keeps output (which may echo a secret) out of the journal. Tests check no `API_KEY` reaches the command. The host fallback keeps today's environment, as asked. |
| S8 | Leftovers | A command past its limit: killing `podman run` (or `flatpak-spawn`) does not always stop the container. | Fixed: `podman rm --force --time 0` on timeout, plus Podman's own `--timeout` as a backstop; the real test checks no `cortex-task-` container is left. |
| S9 | Image | A user-set image name starting with `-` would be read as an option. | Fixed: `check_image` on save and before use. The default is pinned by digest and runs with `--pull=never`, so an upstream change never reaches a task unseen. |
| S10 | Network on | With the network on (agent allows it, or the setting), the container reaches the LAN and services the host binds on all addresses (`host.containers.internal`); services bound to the host's loopback were not reachable in a real test (Podman 6.2.1, pasta). | Accepted: that is what "network on" means; the default is off. |
| S11 | Resources | No memory or CPU limit on the container. | Accepted for now, as the workbench; a runaway command is stopped by its time limit (at most 120 s). Follow-up. |
| S12 | Untrusted content | The worktree's files (`.vscode/`, `.envrc`, `.gitattributes`) are as untrusted as before; isolation does not change what the user's own tools do with them. | Unchanged; `cortex.json` is still read from the main checkout (R3.5). |

## Verification in the app

On a private Xvfb with a throwaway profile, a code task (Claude Haiku 5.5) ran `echo hello > ~/x; echo exit=$?` and `echo inside > inside.txt && cat inside.txt`: the first printed `/nonexistent/x: No such file or directory`, `exit=1`; the second wrote `inside.txt` in the worktree (Changes (1)); no `x` appeared in the profile's or the owner's home. Run twice: with the host's Podman reachable (`isolation: container`, no notice) and, where the journey's private session bus kept `flatpak-spawn` from the host, under the fallback (`isolation: bubblewrap`, with the one-time sentence "Podman is not available, so this task's commands run under bubblewrap instead of a container."). No container was left.

A second check after the image change, with the workbench image built (4.94 GB, 7 min 20 s): `node --version` printed v22.23.4 in the container, and `cargo --version` exited 127 with the hint naming the image and the fix. There was no build-tools notice, because the workbench was in use. The real Podman test covers the plain image's one-time notice.

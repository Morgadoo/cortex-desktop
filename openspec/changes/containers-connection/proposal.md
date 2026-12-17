## Why

Roadmap phase **R6 (Agentes)**, package R6.1, from report 07 §7 phase F0 ("Preparar") and the module layout in §6.9. R6 gives each agent a machine of its own, a Podman (or Docker) container with a screen. Before any machine can exist the app needs one place that knows whether a container engine is there, and the R6 "Feito quando" asks that "Ligações mostra 'Podman … pronto' com um clique". Today Podman is detected only inside `workbench.rs`, for `run_code`, and computer use is wired to the user's own screen with no seam for another one.

## What Changes

- **New crate `cortex-machines`** (no Tauri, like `cortex-kernel`). Its first module, `detect`, finds the container engine: Podman or Docker, its version, rootless or not, the socket, and whether it answers. Three ways are tried, as report 07 §5 orders them: the engine's socket (`CONTAINER_HOST`, `DOCKER_HOST`, `$XDG_RUNTIME_DIR/podman/podman.sock`, `/run/podman/podman.sock`, `/var/run/docker.sock`, Docker Desktop's sockets), the plain CLI (`podman`/`docker version --format json`), and the host's CLI from inside a Flatpak, toolbox or distrobox (`flatpak-spawn --host`, `distrobox-host-exec`). Parsing is pure and tested on captured outputs; a status mapping turns what was found into one state and one next step.
- **`workbench.rs` uses the crate** for its Podman candidates and the "does it answer" check. Its behaviour does not change: the same candidates in the same order, the same check, kept once per process as before.
- **A `Screen` trait in `computer.rs`** (capture, act, the window in front) with `HostScreen`, today's code, as its only implementation. `computer::run` goes through it. No behaviour changes; R6.4 adds a machine's screen.
- **The Ligação "Podman / Docker"** in Ligações → Apps, status only: engine, version, rootless, socket, and the state "Pronto", "Não está a correr" or "Não instalado", with one next step in one sentence (verify; how to start it; how to install it on this system; or, inside a Flatpak, how to give the app the socket). A "Verificar" button checks again. Detection runs only when Ligações opens or the person presses Verificar, never at app start. Nothing is installed and no service is started.
- **One advanced setting**, "Motor de contentores": Automático (Podman first, the default), Podman, or Docker, for computers that have both. Shown only with "Mostrar opções avançadas".
- An entry `containers` in `webview/shared/connector-catalog.json`.

## Capabilities

### New Capabilities

- `connections/containers`: detecting the container engine and the status-only Ligação "Podman / Docker".

### Modified Capabilities

None.

## Impact

- New `src-tauri/crates/cortex-machines/` (`lib.rs`, `detect.rs`, `parse.rs`, `status.rs`, fixtures under `tests/fixtures/`); a workspace member; `typescript` feature added to the app's and to `scripts/generate-types.sh`.
- `src-tauri/src/chat/toolkit/workbench.rs` (candidates from the crate), `src-tauri/src/chat/toolkit/computer.rs` (the trait).
- New `src-tauri/src/tools/connectors/containers.rs` (the preference file and the blocking detection off the async runtime); two commands in `chat/commands/tools_commands.rs`.
- Interface: `webview/pages/app/pages/connections/containers.ts`, `core/containers.ts` (pure view model, tested), a style file; strings in five languages.
- No new dependency, no network call: the socket is a local Unix socket, the commands are `version` and `info`.

## Out of scope

- Machines themselves: the image (R6.2), their lifecycle (R6.3), the machine's screen (R6.4), the live view (R6.5).
- bollard and the full Engine trait (report 07 F2); the runtimes list (crun, krun, runsc), which Podman reports as configured, not installed.
- Docker contexts other than `DOCKER_HOST`, TCP or SSH engine addresses, and Windows named pipes: on Windows the CLI is used.
- Changing the Flatpak manifest to reach the host's Podman: the next step tells the person the one `flatpak override` that does it (an owner decision to make it default).
- Installing an engine or starting its service.

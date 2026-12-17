## Context

Report 07 §6.9 puts machine logic in a new crate with no Tauri, `cortex-machines`, and its §7 phase F0 asks for three things first: the detection out of `workbench.rs`, a `Screen` trait in `computer.rs`, and a status-only Ligação. On the owner's PC the host has Podman 6.2.1 rootless with `podman.socket` enabled; `/usr/bin/docker` is Podman's emulator. Cortex's own development toolbox has no `podman`, but it can reach the host's socket at `/run/user/1000/podman/podman.sock` and the host's CLI through `flatpak-spawn --host`.

## Goals / Non-Goals

**Goals:** one detection for every later R6 package; the Ligação with one clear next step; no behaviour change in the workbench or in computer use.

**Non-Goals:** creating containers, bollard, the Engine trait (F1/F2); installing or starting anything.

## Decisions

### D1. The crate `cortex-machines` (layer: core crate, no Tauri)
- `parse.rs`: pure functions over captured text: the CLI's `version --format json` (Podman's `Client.APIVersion` or a "Podman" component means Podman, so `podman-docker`'s emulation is Podman), the socket's `/version` and `/info` (`SecurityOptions` has `name=rootless`), and failure output ("Cannot connect", "Is the docker daemon running", "podman machine") that means installed but not running.
- `detect.rs`: the environment read once (`Env`: XDG runtime dir, home, `CONTAINER_HOST`, `DOCKER_HOST`, Flatpak or container), the candidates in order, and the probes. Socket probes speak HTTP/1.0 over `std::os::unix::net::UnixStream` with an 8-second limit (a socket-activated Podman starts its service on the first request) (no HTTP client, no new dependency). CLI probes run with a 5-second limit and stdin closed. Only `version` and `info` run.
- `status.rs`: pure mapping of the probes and the preference to one `ContainersStatus` with a `NextStep`.
- std, serde and serde_json only; `typescript` feature for the window's types. Blocking by design: the app calls it with `spawn_blocking`.

### D2. Order of detection
Per engine, Podman then Docker under Automático (the preferred one first otherwise): sockets (`CONTAINER_HOST`/`DOCKER_HOST` when `unix://`, then the engine's usual sockets), then the CLI, then the host's CLI (`flatpak-spawn --host`, `distrobox-host-exec`) when inside a Flatpak (`/.flatpak-info`) or a container (`/run/.containerenv`, `/run/.toolboxenv`). The first ready engine of the preferred kind wins and detection stops. A host-bridge command that fails without the engine's own "cannot connect" text (no portal, no such program on the host) counts as absent, not as a stopped engine. A socket that names the other engine (a `DOCKER_HOST` pointing at Podman) counts as what it says it is. Report 07 §5 orders sockets first; contexts other than `DOCKER_HOST` are left out (non-goal).

### D3. The workbench keeps its behaviour
The crate exposes `podman_prefixes(find, in_container)` (the same candidates: `podman` on PATH, then `flatpak-spawn --host podman` and `distrobox-host-exec podman` inside a toolbox or distrobox) and `answers(prefix)` (the same `version --format {{.Client.Version}}` with all output discarded). `workbench.rs` keeps its `OnceLock` and `find_program`, and keeps Flatpak out of its own container test, exactly as before.

### D4. `Screen` in `computer.rs`
`#[async_trait] trait Screen { capture() -> PNG; act(action, at, input) -> text; active_window() -> String }`, `pub(crate)`. `HostScreen` holds today's code unchanged. `run` keeps its signature and calls `run_on(&HostScreen, …)`; the point mapping (screenshot pixels to screen pixels) stays outside the trait, so a machine's screen gets it for free. The X11/macOS branch computed the point inside each action; it is now computed before `act` for the same actions (click, double click, right click, move, and scroll with x), so errors and their order are the same.

### D5. The Ligação is a card, not a registered connector
It gives the model no tools (report 07 §6.1: "é infraestrutura"), so it does not join the tool registry, where it would get an enable switch and a tool count. It is a card in Ligações → Apps, after the connectors, like "Calendars and contacts", drawn when the Apps group is drawn (the page opening). The catalog gets a `containers` entry (category `device`) so the catalogue lists every built-in Ligação. App side: `src-tauri/src/tools/connectors/containers.rs` (the preference file `machines/containers.json`, plain JSON, and `status(config_dir)` on a blocking thread); commands `chat_containers_status` and `chat_containers_set_preference` in `chat/commands/tools_commands.rs` (27 commands there after this).

### D6. The next step
- Ready: "Verificar" only.
- Not running: Docker on Linux "sudo systemctl start docker"; Docker on macOS/Windows "Abre o Docker Desktop"; Podman on macOS/Windows "podman machine start"; Podman on Linux through a dead socket only "systemctl --user enable --now podman.socket". The app shows the command; it never runs it.
- Not installed: Linux "sudo dnf install podman" or "sudo apt install podman"; macOS Podman Desktop or `brew install podman`; Windows Podman Desktop (WSL2). Inside a Flatpak: `flatpak override --user --filesystem=xdg-run/podman io.github.morgadoo.cortex-desktop`, then Verificar.

### D7. The owner's rule: default plus a setting
Which engine to use when both exist is a real choice: Automático (Podman first, rootless by default, what C7 and the workbench use) is the default, and "Motor de contentores" (Automático / Podman / Docker) is an advanced setting on the card, shown only with "Mostrar opções avançadas". It affects only this detection now; R6.3 reads the same preference.

## Approval and sandboxing

Detection runs only `podman|docker version --format json` and `info --format …`, read-only, with no shell, closed stdin and a time limit, and reads two local socket endpoints (`GET /version`, `GET /info`). Nothing reaches the network, nothing is started or installed, and the person triggers it by opening Ligações or pressing Verificar. Computer use is unchanged: the same approval gate and per-app rules.

## Platforms

Linux: all three ways. macOS: sockets (`DOCKER_HOST`, `~/.docker/run/docker.sock`) and the CLI (Podman's machine through its CLI). Windows: the CLI only; named pipes are left out (no Unix sockets in std there).

## Risks / Trade-offs

- A CLI that hangs → 5-second limit, then the process is killed and the probe counts as not running.
- Inside the Flatpak the default manifest sees neither the socket nor the host: the card says how to grant it rather than the manifest granting container control to every install (owner decision, recorded in the report).

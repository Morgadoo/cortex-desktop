## Why

Roadmap phase **R6 (Agentes)**, package R6.2, from report 07 §5.1 (the "cortex-desktop" image) and §7 phase F1, and decision **C7** in `docs/reports/DECISOES.md` ("Imagem própria no Linux; Cua mais tarde"). R6 gives each agent a machine of its own: a container with a screen the agent drives and the person watches. Every machine runs the same image, so before R6.3 can create one, the app needs that image and a way to build it on the person's computer. R6.1 already finds Podman; nothing yet describes or builds the machine.

## What Changes

- **A Containerfile for the machine**, `src-tauri/assets/desktop/Containerfile`, with the two small scripts it copies: Fedora 44 (the workbench's base, so they share layers), TigerVNC's `Xvnc` on display `:1` at 1280×800, openbox, Chromium, and the tools a screen is driven and read with (`xdotool`, ImageMagick's `import`, `xprop`, `wmctrl`). It runs as a non-root user `agent` and holds no secrets. VNC listens on the container's own loopback only.
- **`chat/toolkit/machines/image.rs`**: the image's tag is a hash of the Containerfile and the files it copies (`localhost/cortex-desktop:<hash>`); a build runs only when that tag is missing, only when asked, and reports its progress as events (`chat://machine-image`: each build step, then the outcome); the full output goes to a log file.
- **Two commands**, `chat_machine_image_status` and `chat_machine_image_build`, the explicit request R6.3 will make. Nothing builds or checks the image at app start.
- `workbench.rs` lends its Podman command (R6.1's detection) instead of a second one.

## Capabilities

### New Capabilities

- `agents/machine-image`: the agent machine's image, its tag, and building it on request.

### Modified Capabilities

None.

## Impact

- New `src-tauri/assets/desktop/` (`Containerfile`, `start-desktop.sh`, `browser.sh`).
- New `src-tauri/src/chat/toolkit/machines/` (`mod.rs`, `image.rs`), layer 1 (toolkit); `workbench.rs` exposes its Podman command to the toolkit.
- Two commands in `chat/commands/tools_commands.rs`; generated commands and types.
- No new dependency. Building downloads the Fedora base and its packages from Fedora's registry and mirrors: a network call the person starts, like the workbench's build. The image takes about 1.4 GB on disk.
- No interface yet: R6.3 shows the machine's state on the agent page. No new user-facing strings.

## Out of scope

- Creating, starting, stopping or destroying machines, `Agent.machine`, the limit of two, the network switch (R6.3).
- The machine's screen for computer use (R6.4), the live view, a VNC socket and per-session password (R6.5).
- Docker as the build engine: the build uses Podman, as the workbench does and report 07 F1 says; Docker comes with bollard in F2. Windows and macOS: Podman machine there is untested and the screen tools are X11; C7 sends those platforms to Cua later.
- A panel (tint2 is not packaged in Fedora 44), LibreOffice, a file manager, and AT-SPI.

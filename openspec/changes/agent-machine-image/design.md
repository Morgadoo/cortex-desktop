## Context

Report 07 §5.1 describes the image; §6.9 places its build in `chat/toolkit/machines/image.rs` "with the workbench's pattern: tag = hash of the Containerfile"; C7 chose an image of Cortex's own on Linux. R6.1 put engine detection in `cortex-machines` and kept the workbench's Podman command (`workbench::podman()`, a prefix found once per process). On the owner's PC the host has rootless Podman 6.2.1; the development toolbox reaches it through `flatpak-spawn --host podman`.

## Goals / Non-Goals

**Goals:** an image that builds and starts with a working screen and browser; a tag that changes exactly when what goes into the image changes; a build that runs only on request, skips when the image exists, and reports progress.

**Non-Goals:** running machines (R6.3), the screen as a computer-use target (R6.4), streaming (R6.5), Docker (F2).

## Decisions

### D1. The image (`assets/desktop/`)
- Base `registry.fedoraproject.org/fedora:44`, as the workbench: they share base layers, and dnf gives every package without third-party repositories. Not pinned by digest: report 07 does not ask for it, the workbench does not, and a rebuild after a recipe change picks up the base's security updates (`--pull=missing` keeps the base a person already has).
- Packages (no weak dependencies): `tigervnc-server-minimal` (Xvnc), `openbox`, `xterm`, `chromium`, `xdotool`, `ImageMagick` (`import`), `xprop`, `wmctrl`, DejaVu and Noto fonts, `procps-ng`. No panel: Fedora 44 has no tint2.
- A user `agent` (uid 1000, home `/home/agent`); the image ends with `USER agent`. R6.3 runs it with `--userns=keep-id`, so files the agent writes come back owned by the person.
- `start-desktop.sh` (`/usr/local/bin/cortex-desktop`, the default command): Xvnc `:1` at `CORTEX_SCREEN` (1280x800 by default), depth 24, `-localhost -rfbport 5900 -SecurityTypes None`; waits for the X socket; starts openbox and, unless `CORTEX_BROWSER=0`, Chromium; lives as long as Xvnc; traps TERM so `podman stop` ends it at once. No password because nothing outside the container can reach its loopback (R6.3 starts it with `--network none`); R6.5 replaces this with a Unix socket and a per-session password.
- `browser.sh` (`/usr/local/bin/cortex-browser`): Chromium with `--no-sandbox` (its sandbox needs user namespaces, which a container without capabilities does not give: without the flag its zygote fails, checked on the real image; the container is the sandbox), `--test-type` (hides the warning bar that flag brings), `--disable-dev-shm-usage`, no first-run, `--password-store=basic`, the profile in the agent's home, and `GDK_DISABLE=gl`: GTK 4 otherwise looks for OpenGL ES, which the image leaves out (no GPU), and libepoxy aborts Chromium.
- No secrets, keys or tokens: the agent's loop runs on the host (report 07 §5.2).

### D2. The tag (`toolkit/machines/image.rs`, layer 1)
`localhost/cortex-desktop:<12 hex>`: SHA-256 over each file that goes into the build context (the Containerfile and the two scripts), each as its name, its length and its bytes, in a fixed order, so moving a byte between files or renaming one also changes it. The files are compiled in (`include_str!`), so the tag is known without disk or engine. Pure `tag_for(files)`, tested.

### D3. Building
`ensure(runner, dir, on_event)`:
1. No Podman → `Unavailable` (nothing runs).
2. `podman image exists <tag>` succeeds → `Ready`, no build.
3. Otherwise write the three files into `chat/machines/image/` (the build context), run `podman build --pull=missing --tag <tag> --file <dir>/Containerfile <dir>`, write every line to `build.log` there, and send a `Step { step, total, instruction }` event for each `STEP n/m:` line Podman prints. Success → `Ready`; failure → `Failed` with the log's last lines.
A `Finished { status }` event closes every request. The engine is behind a small `Runner` trait (run and say whether it succeeded; run and stream lines) so the skip path and the command line are tested with a fake; the real one is `workbench::podman()`, R6.1's detection, not a second copy.

### D4. State and concurrency
The last known status lives in `state.part::<MachineImage>()` (no new static), like the workbench's `Bench`. A second request while a build runs returns `Building` at once instead of starting another.

### D5. Commands and events
`chat_machine_image_status` (checks `image exists`, runs Podman, only when called) and `chat_machine_image_build` (emits `chat://machine-image` with `ImageEvent`, returns the final `ImageStatus`), in `chat/commands/tools_commands.rs` next to the workbench's. Both thin. No caller in the window yet: R6.3 calls them from the agent page. Types exported with ts-rs.

### D6. The owner's rule: default plus a setting
Nothing in this package is a choice the person makes: the image, its tag and when it is built follow from C7 and report 07. The screen size and whether Chromium opens are environment variables of the image, so R6.3 can give them per-agent settings without a new image. No setting is added here.

## Approval and sandboxing

Building runs only `podman image exists` and `podman build` with fixed arguments, no shell, stdin closed, and only on an explicit request (a command the window calls when the person asks for a machine). It downloads Fedora's base image and packages, a network call the person starts, as the workbench's build already does. The image holds no secrets. Nothing runs inside it in this package; when R6.3 runs it, the container is the boundary (rootless, `--cap-drop=all`, `no-new-privileges`, no network by default).

## Platforms

Linux: Podman, here or on the host from a toolbox or distrobox. macOS and Windows: `workbench::podman()` finds no Podman there (Linux only), so the status is `Unavailable`; C7 leaves those platforms to Cua later.

## Risks / Trade-offs

- Image size (1.44 GB measured) and a first build of a few minutes → only on request, with progress events, and `--pull=missing` and layer caching make later builds quick.
- `--no-sandbox` in Chromium → the container is the sandbox (rootless, no capabilities, no network); a page that escapes Chromium lands in an unprivileged container with nothing of the person's.
- VNC without a password → reachable only on the container's loopback; R6.5 adds the socket and password before anything outside the container connects.

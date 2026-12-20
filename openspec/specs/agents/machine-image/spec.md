# agents/machine-image Specification

## Purpose

How the agent machine image is described, tagged by the hash of its recipe and built only on request.

## Requirements

### Requirement: The agent machine has its own image
The app SHALL ship the recipe of the agent machine's image: a Linux desktop served over VNC on display `:1` at 1280×800 by default, with a window manager, Chromium, and tools to drive and capture the screen (`xdotool`, `import`, `xprop`, `wmctrl`). The image SHALL run as a non-root user and SHALL contain no secrets, keys or tokens. VNC SHALL listen only inside the container.

#### Scenario: The image starts with a screen and a browser
- **WHEN** a container is started from the built image
- **THEN** Xvnc listens on the container's loopback, the display `:1` exists, and Chromium runs as the non-root user

#### Scenario: No secrets in the image
- **WHEN** the recipe and the files it copies are read
- **THEN** none holds a key, password or token

### Requirement: The image's tag follows its recipe
The image's tag SHALL be a hash of the recipe and every file it copies, so the same recipe always gives the same tag and any change to one of those files gives a new tag.

#### Scenario: Stable tag
- **WHEN** the tag is computed twice from the same files
- **THEN** both are equal and have the form `localhost/cortex-desktop:<12 hex digits>`

#### Scenario: A changed recipe makes a new image
- **WHEN** one byte of the recipe or of a copied file changes
- **THEN** the tag changes

### Requirement: The image is built only on request, only when missing
The app SHALL build the image only when asked (never at app start), SHALL skip the build when an image with the current tag exists, and SHALL report the build's progress, step by step and then its outcome, as events the window can show. While a build runs, a second request SHALL NOT start another. Without Podman it SHALL report that the image is unavailable and run nothing.

#### Scenario: The image exists
- **WHEN** a build is requested and the engine says an image with the current tag exists
- **THEN** no build runs and the status is ready

#### Scenario: Building
- **WHEN** a build is requested and the image is missing
- **THEN** the build runs with the current tag, each step is reported as it starts, and the outcome is reported at the end

#### Scenario: Not at app start
- **WHEN** the app starts
- **THEN** no image check or build runs

### Requirement: Machine image cleanup respects installation ownership
The app SHALL label each new machine image with a stable hash derived from the installation's data directory, without exposing the path in the label. Only after a successful build SHALL it attempt to remove other tags in `localhost/cortex-desktop` with the same installation label. It SHALL never force removal.

#### Scenario: Several installations share Podman
- **WHEN** a build succeeds and the repository contains the current tag, an older tag from this installation, one from another installation and one without a label
- **THEN** the app requests removal only of the older tag from this installation

#### Scenario: A stopped machine needs the image
- **WHEN** Podman refuses to remove an owned image used by a stopped machine
- **THEN** the image stays and the new build remains ready

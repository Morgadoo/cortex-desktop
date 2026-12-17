# Tasks: agent-machine-image

## 1. The image

- [x] 1.1 `assets/desktop/Containerfile`, `start-desktop.sh`, `browser.sh` (design D1)

## 2. Building it

- [x] 2.1 `toolkit/machines/{mod,image}.rs`: files, `tag_for`/`image_tag` (D2), `Runner` with the real one from `workbench::podman()`, `build_args`, `ensure` with step events and the log (D3), `MachineImage` state (D4)
- [x] 2.2 Tests: the tag is stable and changes with the recipe; the build command line; "tag exists, skip the build" and a build's events with a fake runner; a second request while building; no secrets in the assets
- [x] 2.3 Commands `chat_machine_image_status`, `chat_machine_image_build` with the `chat://machine-image` event (D5); generated commands and types

## 3. Real run

- [x] 3.1 Build the image through `ensure` on the host's Podman (ignored test), start a container, check that Xvnc listens and Chromium runs, take a screenshot inside it; record the size; remove the container (and the image if over 2 GB); log the host change

## 4. Checks

No new user-facing strings: the window shows nothing new until R6.3.

- [x] 4.1 The checks of CONTRIBUTING.md "Before you push", `LC_ALL=C bash scripts/generate-types.sh --check`, and `bash scripts/openspec.sh validate agent-machine-image --strict`

## Context

`e2e/user-journeys/run.sh` and `suite.sh` already drive whatever `CORTEX_APP` names, on a throwaway home. `e2e/release-smoke/smoke.py` already proves a first start, a chat and an answer from the package's own `llama-server`, but blocks the network only on Windows and macOS.

## Decisions

**D1. A package is one executable to drive.** `e2e/package-smoke/run.sh PACKAGE` turns the package into a `CORTEX_APP` and runs the same steps for both: the AppImage itself (with `APPIMAGE_EXTRACT_AND_RUN=1`, so no FUSE is needed), or a small launcher that runs `flatpak run` with the throwaway home and the test variables passed through.

**D2. Reuse before writing.** The essential journeys (`first-run`, `everyday`, `projects`, `one-app`, `app-storage`, `app-mouse`) and `suite.sh` run unchanged. `smoke.py` gives the welcome, chat and local-model phases.

**D3. Drawn, not only present.** The diagram and the app made in a chat are judged by what is inside their frame or element: nodes of the diagram, text of the app. A blank frame fails. The test model gains a reply with a diagram.

**D4. The network is off for the app alone.** The local-model phase runs the app in its own network namespace (`unshare --user --net`), after first showing that a request from inside it fails.

**D5. Older and newer data.** A folder without `data-format.json` must be renamed, intact byte for byte, with the notice shown; one with a version above the app's must be left untouched, with the dialog shown and the app closed ([data formats](../../../docs/data-formats.md)).

**D6. Recovery rehearsed.** A migration that fails restores from `data-backups/`; a person's own way back (the set-aside folder put back, a deleted chat restored) is followed once and recorded.

**D7. One result file per package.** `OUT/<package>.md`: file name, size, SHA-256, commit, where it was built, each step with pass, fail or not run and why. For a locally built AppImage it says that the one to hand over comes from CI.

**D8. Nothing is installed on the owner's system.** The Flatpak bundle is built by CI (`flatpak.yml`, run by hand). To run it here, a Flatpak installation of its own (`FLATPAK_USER_DIR` under `~/.cache`) with its own Flathub remote and only the GNOME 51 runtime, a temporary home and a virtual display. Before the first use it is shown that the person's `~/.local/share/flatpak` and menus do not change; removing it is deleting that folder.

## What this computer can build

| Package | Can it | Note |
|---|---|---|
| AppImage | yes | linked against the development container's glibc (newer than the oldest supported Ubuntu), so a local one proves the procedure and is not the file to hand over; that one comes from `release.yml`'s Linux job |
| Flatpak | no (no `flatpak-builder`, no GNOME SDK) | built by `flatpak.yml` in CI; run here as in D8 |

## Risks

- WebDriver into a Flatpak is untried: the automation connection has to cross the sandbox. If it cannot, the Flatpak gets the steps that need no driver, and the rest is written down as not run.
- The local model needs a small GGUF downloaded to a scratch folder.

## Context

`e2e/user-journeys/run.sh` and `suite.sh` already drive whatever `CORTEX_APP` names, on a throwaway home. `e2e/release-smoke/smoke.py` already proves a first start, a chat and an answer from the package's own `llama-server`, but blocks the network only on Windows and macOS.

## Decisions

**D1. A package is one executable to drive.** `e2e/package-smoke/run.sh PACKAGE` turns the package into a `CORTEX_APP` and runs the same steps for both: the AppImage itself (with `APPIMAGE_EXTRACT_AND_RUN=1`, so no FUSE is needed), or a small launcher that runs `flatpak run` with the throwaway home and the test variables passed through.

**D2. Reuse before writing.** The essential journeys (`first-run`, `everyday`, `projects`, `one-app`, `app-storage`, `app-mouse`, `reset`) and `suite.sh` run unchanged. `smoke.py` gives the welcome, chat and local-model phases.

**D3. Drawn, not only present.** The diagram and the app made in a chat are judged by what is inside their frame or element: nodes of the diagram, text of the app. A blank frame fails. The test model gains a reply with a diagram.

**D4. The network is off for the app alone.** The local-model part runs in its own network namespace (`unshare --user --net`), where only this computer's loopback exists, after first showing that a request from inside it fails. The model is the tiny GGUF that the release smoke test pins, put where a download would leave it. `smoke.py` gained the phase with no model, the AppImage's own `llama-server` (found inside the file, and in the log at the path it was unpacked to) and, on Linux, stopping the driver's whole process group: an AppImage's app is a child of what the driver starts, and one left running took the next start's place.

**D5. Older and newer data.** A folder without `data-format.json` must be renamed, intact byte for byte, with the notice shown; one with a version above the app's must be left untouched, with the dialog shown and the app closed ([data formats](../../../docs/data-formats.md)).

**D6. Recovery rehearsed.** After the refusal of newer data, the same data opens again once its manifest is as this version wrote it; a deleted chat restored is in the everyday suite; the folder set aside is shown to be a complete copy, file by file. A migration restored from `data-backups/` cannot be rehearsed on a package until a format has a second version.

**D7. One result file per package.** `OUT/<package>.md`: file name, size, SHA-256, commit, where it was built, each step with pass, fail or not run and why. For a locally built AppImage it says that the one to hand over comes from CI.

**D8. Nothing is installed on the owner's system.** The Flatpak bundle is built by CI (`flatpak.yml`, run by hand). To run it here, a Flatpak installation of its own (`FLATPAK_USER_DIR` under `~/.cache`) with its own Flathub remote and only the GNOME 51 runtime, a temporary home and a virtual display. Before the first use it is shown that the person's `~/.local/share/flatpak` and menus do not change; removing it is deleting that folder.

## What this computer can build

| Package | Can it | Note |
|---|---|---|
| AppImage | yes | linked against the development container's glibc (newer than the oldest supported Ubuntu), so a local one proves the procedure and is not the file to hand over; that one comes from `release.yml`'s Linux job |
| Flatpak | no (no `flatpak-builder`, no GNOME SDK) | built by `flatpak.yml` in CI; run here as in D8 |

## Proof that the package checks can fail

On 23/12/2026, on a debug build: the diagram's source broken, the old folder adopted instead of set aside, and the "newer" manifest written at the current version. The diagram, both checks of the old folder and the refusal failed, each saying what it waited for.

## Results on the current code

A local AppImage (165 MiB) of the current code passed every part: six journeys, the sixteen everyday cases, the package checks, and with the network cut off both the honest "no model" card and a local answer from the package's own `llama-server`.

## Found

With Private on and no local model, the card says "Use the local model, or turn off Private" while the model button says "No local model", and neither offers a way to get one.

The build server does not receive the gitignored `src-tauri/llama.cpp/`, so a package that carries it is built with `CORTEX_LOCAL=1`.

In the Flatpak (`evidence/flatpak-result.md`) no sandbox can be made: a command asks every time, and a yes gives it the home folder, the network and the keyring. Code does not work, as the runtime has no `git`.

## Risks

- WebDriver drives the app inside its Flatpak: the automation connection is over the network, which the Flatpak shares. The run's session bus needs a Flatpak portal, which the launcher starts.

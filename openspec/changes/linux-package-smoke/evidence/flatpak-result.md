# Flatpak proof on the current code

## The package

- File: `Cortex.flatpak`, 45 MiB
- SHA-256: `887ecc9efb8e62db7c7f10d96b58427715ff623e6b43f8bbb7a0fc571929ca88`
- Commit: `f2a868e38`. Built by CI (`flatpak.yml`, run 51239577716), on the GNOME 51 runtime.
- Run in a Flatpak installation made for the proof (design D8). The listing of the person's own Flatpak installation, app data and menus was the same before and after.
- WebDriver drives the app inside its Flatpak (`e2e/package-smoke/flatpak-app.sh`). The virtual display has no tray host.

## Journeys and package checks

| Step | Result |
|---|---|
| first-run | pass |
| everyday | pass |
| projects | pass |
| one-app | pass |
| app-storage | pass |
| app-mouse | pass |
| everyday suite | 15 of 16: `keyboard-decline` fails, as the repository cannot be added (no `git`) |
| package (app and diagram drawn, pre-v1 folder kept, newer format refused and reopened) | pass |

Also: the package's `llama-server` answered a chat completion inside the Flatpak with the network off. That is the server alone, not the app's local-model flow.

## Isolation, asked of the running app (`run.sh package-isolation`)

A file in the home folder stands for the person's own files. The model is the test stand-in.

| Asked | AppImage | Flatpak |
|---|---|---|
| Code in a chat (`run_code`) | A card asks. Runs under bubblewrap, shown as "sandboxed" | A card asks: "it runs on this computer without a sandbox". Runs in the app's own Flatpak sandbox |
| The same after "Always allow" | A card asks again, with the judge's words; with the stand-in judge this proves nothing about a real one | A card asks again, "without a sandbox": the gate asks whatever was allowed |
| Shell switched on for one folder (off by default), a script run in a chat | A card asks. Unsandboxed: reads and writes the home folder, outside the allowed one | A card asks. Reads and writes the home folder, outside the allowed one; reaches the session bus |
| A command in a code task | A card asks when it names files outside the folder. Under bubblewrap the home folder is not there | No code task can be made |
| A script whose command line says nothing, in a code task | No card, under bubblewrap: the home folder is not there, the network is off | No code task can be made |

What the Flatpak sandbox gives a command, run there directly:

- the whole home folder, read and write (`--filesystem=home`), and the network;
- the keyring: a secret stored by another program was read from a command inside (`--talk-name=org.freedesktop.secrets`);
- no bubblewrap and no user namespace ("No permissions to create a new namespace"), no Podman, and `flatpak-spawn --host` is refused.

So the only guard around a command in the Flatpak is the card.

Code does not work in the Flatpak: the GNOME runtime has no `git` (nor `node`, `gh`, `make`, a compiler). Adding a repository answers "This folder is not a git repository.", which is not the reason. Connectors started with `npx` cannot start either.

## Options

1. **Say it honestly and keep asking.** `run_code` already asks every time. To correct: the message about `git`; the "Always allow" button, which changes nothing there; and the texts in Settings that speak of a basic sandbox and of isolated commands (read in the code, not seen on screen). Small. The guard stays one click, and a yes gives the command the home folder and the keyring.
2. **A sub-sandbox through the Flatpak portal** (`flatpak-spawn --sandbox --no-network --sandbox-expose-path=WORKSPACE`), no new permission. Tried: no home folder, no network, no keyring, writes reach only the folder given, a workspace in the app's data works, and `python3`, `bash` and `bwrap` are there. Cost: a third sandbox backend for chat runs and code tasks, with its limits, stopping and environment, and `git` and `node` have to come with the package for Code to work. A work package of its own.
3. **The `org.freedesktop.Flatpak` permission** to run commands on the host. It takes away the Flatpak's containment altogether: a command, or anything that talks the assistant into one, runs as the person. Not advised.

Recommendation: hand ordinary people the AppImage. Offer the Flatpak only after option 1, saying that it asks before every run and has no Code, and until option 2 is built.

## Not proved

- The app's local-model flow (download, choose, answer) inside the Flatpak.
- A tray icon, notifications, sound, the microphone, a Wayland window, the GPU, `flatpak update`.
- The person's real keyring and portals, and other distributions' Flatpak versions.
- Whether a real model's judge lets a Shell command run without a card (both packages): the stand-in always asks.

## Found on the way

In the GNOME 51 runtime, GTK loads icons through the Flatpak portal. Without one on the session bus the app is stopped by GTK the first time it needs a missing-image icon. Desktop sessions have the portal; a bare session bus does not, and the proof starts one.

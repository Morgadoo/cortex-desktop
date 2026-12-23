## Why

The build that works in development is not the one a person installs. While preparing a test version, the release build did not start without the tray icon's library and showed the apps made in a chat as blank; every journey runs on a debug build. Package V1.3L of the plan (roadmap phase R12, review of 19/12, sections 5 and 22) asks for the installation that will be handed over to be proved before versão pessoal 1.

## What Changes

- One procedure that takes a built Linux package, AppImage or Flatpak, and proves it on a clean, throwaway profile: the essential journeys and the everyday suite on the packaged app, a diagram and an app made in a chat drawn on screen, a start with no tray icon, a data folder from before v1 kept, a newer data format refused with a message, and a recovery from backup.
- Without a local model the app says honestly what is missing; with one, it answers after a restart with the network off.
- One result file per package: what was built, from which commit, what passed, what failed and what was not run.

## Out of scope

- Building the final packages: they wait for the security fixes under review.
- Publishing, tagging or signing anything.
- Windows and macOS (V1.3, deferred: Linux only for now).
- The owner's own test version from a release binary (V1.5, V1.6).

## Impact

A new `e2e/package-smoke/` and `docs/releasing.md`. No change to the app unless a check finds a defect, which gets its own commit.

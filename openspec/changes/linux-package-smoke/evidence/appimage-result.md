# Package proof: local AppImage, 23/12/2026

- File: cortex_0.6.0-beta.3_amd64.AppImage, 165M
- SHA-256: 03ea64e77522ffa2430bc3e4e4f42056bf5bda9116aaf2e7af1b60a2255d4c61
- Commit: 5e0952d1a
- Built: local, development container
- A package built outside CI proves the procedure; the one to hand over comes from CI.
- Every step ran with no tray host: the virtual display has none, so no tray icon could be shown.

| Step | Result | Time | Log |
|---|---|---|---|
| first-run | pass | 14 s | first-run.log |
| everyday | FAIL | 143 s | everyday.log |
| projects | pass | 51 s | projects.log |
| one-app | pass | 35 s | one-app.log |
| app-storage | pass | 39 s | app-storage.log |
| app-mouse | pass | 41 s | app-mouse.log |
| everyday-suite | pass | 45 s | everyday-suite.log |
| package | pass | 52 s | package.log |
| no-network | pass | 0 s | no-network.log |
| local | pass | 50 s | local.log |

## Not run

- A migration restored from data-backups: no format has a second version yet.

## The one failed step

In this run two steps of `everyday` about the line shown while a reply is awaited failed. The cause was neither the app nor the steps: the temporary folder, where the run's throwaway profile lives, hit its per-user quota. The app's log at that moment has `could not write .../chat/conversations/<id>.json: Disk quota exceeded (os error 122)`, followed by `chat turn failed` for both messages those steps send, and the picture of the first of the two steps is an empty file. The app kept the unsent text in the message box. `everyday` alone, run again with room, passed all 20 steps, as it had in an earlier run.

Since then the procedure keeps its temporary files in a folder of its own, removed at the end (each run had been leaving the unpacked AppImage, over half a gigabyte, behind), and its result says when a failed step ran with no room.

## Also

The journeys and the package checks drive the app through WebDriver with the English interface, on a virtual X11 display.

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

In this run two steps of `everyday` about the line shown while a reply is awaited failed ("the wait opens at once and the shared thought arrives in the same place", with no message, and "a service that does not answer is said in the wait", which did not find the line in 10 s). The same file had passed all of `everyday` in an earlier run, and passed all 20 steps when `everyday` alone was run again right after this one. So the failure is intermittent; its cause was not found.

## Also

The journeys and the package checks drive the app through WebDriver with the English interface, on a virtual X11 display.

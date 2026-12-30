# Package proof: AppImage from CI, 30/12/2026

- File: cortex_0.6.0-beta.3_amd64.AppImage, 144M
- SHA-256: 15451d0f7c396c7e581dd088a813b29b525520c4f3224b940c7ec38dc81adc23
- Commit: 204669a04
- Built: CI, Release smoke run 52760956615, ubuntu-22.04
- Driver: WebKitWebDriver 2.50.4-0ubuntu0.22.04.1
- A package built outside CI proves the procedure; the one to hand over comes from CI.
- Every step ran with no tray host: the virtual display has none, so no tray icon could be shown.

| Step | Result | Time | Log |
|---|---|---|---|
| first-run | pass | 13 s | first-run.log |
| everyday | pass | 314 s | everyday.log |
| projects | pass | 55 s | projects.log |
| one-app | pass | 49 s | one-app.log |
| app-storage | pass | 56 s | app-storage.log |
| app-mouse | pass | 42 s | app-mouse.log |
| reset | pass | 129 s | reset.log |
| everyday-suite | pass | 71 s | everyday-suite.log |
| package | pass | 93 s | package.log |
| no-network | pass | 0 s | no-network.log |
| local | pass | 44 s | local.log |

## Not run

- A migration restored from data-backups: no format has a second version yet.

## Before this run

Two earlier runs failed for reasons outside the package:

- The `WebKitWebDriver` of the computer was newer than the WebKit in the package, so no step saw the page. CI now gives the driver that belongs to it.
- `app-storage` closed a hidden window of the web view instead of the app's, and `local` read the Private card before it knew which models are here. Both checks are corrected.

This is a candidate, built before the version is tagged. The final package is proven the same way.

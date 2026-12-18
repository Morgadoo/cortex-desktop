## Why

The plan's package **V1.3** (section "Versão pessoal 1" of `docs/plano-de-implementacao.md`), from finding F4 of the independent audit of 18/12, and blocker 4 of `docs/versao-pessoal-1.md`: the installers for Windows (NSIS and MSI) and macOS (DMG) have never been opened. CI compiles the Windows- and macOS-only code, and R5.12 (`bundle-llama-server`) put `llama-server` in every package, but only the Linux `.deb` and AppImage were installed and run. The Windows archive's unpacking, the macOS resource folder, the Intel Mac's source build, the ad hoc signature and Gatekeeper were all unchecked. Versão pessoal 1 must not be tagged until a fresh install on each system shows the welcome, answers a chat, and runs Privado without a network (decision F2: nothing is tagged before v1, so the release workflow cannot be the test).

It belongs to the work before v1 (the plan's V1 track); it checks roadmap R5.12's promise on the systems R5.12 could not reach.

## What Changes

- **A workflow, `.github/workflows/smoke.yml` ("Release smoke").** It runs by hand (`workflow_dispatch`) and on pull requests labelled `smoke`, never on tags or pushes to master, and publishes nothing. For Windows x64, macOS on Apple silicon and macOS on Intel it builds the installers as the release workflow does (`fetch-llama-server.mjs`, then `tauri build` with `tauri.llama.conf.json`), without update packages, which need the signing key. It uploads them with their sizes. A second job installs them: the MSI silently, checked for its `llama-server` and removed; then the NSIS installer with `/S`; the DMG opened and the app copied to a folder of Applications, with the quarantine flag of a browser download and the Gatekeeper verdict written down. It then drives the installed app. A manual run can reuse an earlier run's installers to repeat the checks without building.
- **The smoke test, `e2e/release-smoke/smoke.py`.** Three phases, each on an empty profile:
  - `welcome`: nothing set up, so the welcome opens by itself;
  - `chat`: the user journeys' test model (`mock_model.py`) as the OpenAI service answers a message;
  - `private`: Privado on, with a tiny GGUF (SmolLM2 135M, pinned by URL and SHA-256) in place of Qwen3.5 0.8B, which only `llama-server` runs. The network is blocked for the app and its server. The app's log must name the package's own `llama-server`, the answer must come back, and the test service, still set up and reachable, must get nothing.
  
  On Windows it drives the app through `tauri-driver` and Edge's WebDriver, matched to the WebView2 runtime. On macOS, where WKWebView has no WebDriver, it uses the accessibility tree (`e2e/release-smoke/ax.swift`, which finds web elements by their CSS classes) and System Events for typing. The network is blocked by a Windows firewall rule per program, and on macOS by `sandbox-exec` with `e2e/release-smoke/offline.sb`. Each block is checked on `curl` first.
- **The app logs which `llama-server` it starts** ("local model server for <model>: <path>"). The smoke test reads it, and a bug report about a built-in model needs it.
- **Fixes the smoke runs find** (listed in the tasks), such as `fetch-llama-server.mjs` unpacking the Windows zip with Git's GNU tar in a Git Bash shell, which broke the Windows build of the release workflow.
- `docs/releasing.md` says how to run it and that it must be green before v1. The plan row V1.3 and blocker 4 record the result.

## Capabilities

### New Capabilities

- `quality/release-smoke`: what the smoke test builds, installs and checks on Windows and macOS, and when it runs.

### Modified Capabilities

None.

## Out of scope

- Linux packages: R5.12 installed and ran the `.deb` and the AppImage offline, and the Flatpak has its own workflow. The smoke test runs on Linux against a build for local use, but CI runs it only on Windows and macOS.
- Signing with paid certificates and notarisation (blocker 5, the owner's decision). The macOS run records Gatekeeper's verdict on the ad hoc signature and does what a person's "Open Anyway" does. It cannot click that dialog.
- Publishing, tagging or changing the release workflow's triggers (decision F2).
- Windows on ARM and Linux ARM64 packages, which the release workflow does not build.
- A walk through the app by a person (V1.4).
- No data or settings migrations: the smoke test only writes profiles of its own on throwaway runners.

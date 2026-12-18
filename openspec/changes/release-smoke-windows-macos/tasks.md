# Tasks: release-smoke-windows-macos

## 1. The app

- [x] 1.1 `sidecar::start` logs `local model server for <model>: <path>` before each start (D7)

## 2. The smoke test

- [x] 2.1 `e2e/release-smoke/smoke.py`: profiles per phase, the test model, the tiny model in place of Qwen3.5 0.8B, the three phases and their checks, screenshots, logs and `summary.txt`; refuses to run outside CI without `CORTEX_SMOKE_THROWAWAY_HOME`
- [x] 2.2 Its WebDriver driver (Windows, and Linux for local runs) and its macOS driver
- [x] 2.3 `e2e/release-smoke/ax.swift`: count, text, press, focus, front and dump by CSS class chain (D3)
- [x] 2.4 `e2e/release-smoke/offline.sb`: the macOS network block (D5)
- [x] 2.5 Run locally on Linux against the debug build with `llama-server` next to it: the three phases pass

## 3. The workflow

- [x] 3.1 `.github/workflows/smoke.yml`: manual and `smoke`-labelled pull requests only, nothing published; plan, build and smoke jobs; installers and sizes as artifacts; `installers_from_run` (D1)
- [x] 3.2 Windows: MSI installed, checked and removed (D2); NSIS with `/S`; Edge's WebDriver matched to WebView2; firewall rules checked on curl; the smoke test
- [x] 3.3 macOS: the DMG with a browser's quarantine flag, copied out; `gatekeeper.txt`; the flag removed (D6); `ax` compiled; the sandbox checked on curl; the smoke test
- [x] 3.4 actionlint

## 4. Fixes the runs found

- [x] 4.1 `fetch-llama-server.mjs` unpacks with the system's bsdtar on Windows, not Git's GNU tar (test)
- [x] 4.2 `fetch-llama-server.mjs` reads the llama.cpp licence from a CRLF checkout (test)
- [x] 4.3 Plan row R5.17: headless runs cannot use built-in models
- [x] 4.4 Windows: Edge's WebDriver reaches WebView2 through the machine policy (D3)
- [x] 4.5 macOS: a sandbox profile that blocks on macOS 15, the system's Python, and the answer read without `div`s (D3, D5)

## 5. Runs

- [x] 5.1 Windows passes: the welcome, the chat, Privado offline on the bundled server
- [x] 5.2 macOS on Apple silicon passes
- [x] 5.3 macOS on Intel passes
- [x] 5.4 The screenshots and sizes downloaded and looked at

## 6. Documentation and checks

- [x] 6.1 `docs/releasing.md`: how to run it, and that it must be green before v1
- [x] 6.2 Plan V1.3 and `versao-pessoal-1.md` blocker 4 updated with the result
- [x] 6.3 No new user-facing strings (nothing to translate)
- [x] 6.4 CONTRIBUTING "Before you push", `scripts/check-network.py`, actionlint, `openspec validate release-smoke-windows-macos --strict`

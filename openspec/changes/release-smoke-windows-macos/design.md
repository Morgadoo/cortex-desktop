## Context

- `.github/workflows/release.yml` builds macOS (Apple silicon and Intel), Windows and Linux on a tag push and publishes the result. Decision F2 forbids any tag before versão pessoal 1, so it cannot be used to test the installers.
- `ci.yml` compiles the Windows and macOS code (`platforms` job), but bundles and runs nothing there. The user journeys (V1.1) run only on Linux, on the debug build, through `tauri-driver` and WebKitWebDriver.
- R5.12 puts `llama-server` in each package's resources (`tauri.llama.conf.json`, `scripts/fetch-llama-server.mjs`). `runtime::bundled` looks for it from the executable's folder: `llama.cpp\` next to it on Windows, `Contents/Resources/llama.cpp/` on macOS. Only the Linux `.deb` and AppImage were installed and run offline.
- The app had no log line saying which `llama-server` it started, so "the bundled copy was used" could only be inferred.
- Built-in models are installed when `<local data>/models/<id>/.complete` exists. `server::connect` runs a model on `llama-server` when `runtime::obtain` finds one. `local-models` (candle) is off in release builds, so a model with `llama` set in the catalog (Qwen3.5) runs on nothing else.

## Goals / Non-Goals

**Goals:** build the real installers on Windows and macOS without publishing; install them as a person does; on a fresh profile check the welcome, a chat with the test model, and Privado offline on the bundled server; keep screenshots, logs and sizes; fix the small bugs this finds.

**Non-Goals:** Linux packages (done in R5.12), paid signing and notarisation (blocker 5), a person's walk through the app (V1.4), changing the release workflow's triggers.

## Decisions

### D1. Its own workflow, two jobs, installers kept between runs

`smoke.yml` has three jobs. `plan` turns the `platforms` input into the matrix. `build` makes the installers. `smoke` installs and drives them on a fresh runner of the same system. It runs on `workflow_dispatch` and on pull requests labelled `smoke` (on the labelling and on later pushes), never on tags or master, so it can never touch the `updater` release. The build follows `release.yml`: the pinned toolchain plus the target, `rust-cache`, `npm ci`, `fetch-llama-server.mjs --target`. The configuration is written from `tauri.github.conf.json` with `createUpdaterArtifacts` off, because update packages need the signing key and nothing is published. Then `tauri build --config <smoke> --config tauri.llama.conf.json`. The installers and a size table go to an artifact. A manual run's `installers_from_run` reuses an earlier run's artifact (`download-artifact` with `run-id`), so a change to the checks costs minutes rather than a 30-minute build per system.

Matrix: `windows-latest` (x86_64), `macos-latest` (Apple silicon), `macos-15-intel` (x86_64, where `llama-server` is built from source, R5.12 D3).

Considered: a `workflow_dispatch` input on `release.yml` that skips publishing. Rejected: one mistake in its conditions publishes a manifest every beta reads (F2), and the release job has no install or run steps.

### D2. The MSI gets a numeric version

The app's version is `0.6.0-beta.3`, and an MSI's version cannot carry a pre-release part, so `release.yml` makes no MSI for pre-releases. The smoke configuration sets `bundle.windows.wix.version` to the numbers only (`0.6.0`), as the v1 release's will be, so the MSI that v1 ships is built and installed now. The MSI is installed with `msiexec /i /qn`, checked for `llama.cpp\llama-server.exe` (which must run `--version`), and removed. The full run uses the NSIS installer (`/S`, per user, in `%LOCALAPPDATA%\Cortex`), which is the one the updater uses.

### D3. Driving the app: WebDriver on Windows, the accessibility tree on macOS

**Windows**: `tauri-driver` 2.2.0 (as the journeys) with Edge's WebDriver. The driver must match the WebView2 runtime, which the runner image updates on its own schedule. The workflow reads the runtime's version from the registry and downloads that driver from `msedgedriver.microsoft.com`. Edge's WebDriver starts the app with two WebView2 environment variables: a user data folder, which WebView2 honours, and extra browser arguments with `--remote-debugging-port=0`, which it does not. wry always passes its own `AdditionalBrowserArguments` (`--disable-features=msWebOOUI,…`), and those replace the variable. The first run failed with "DevToolsActivePort file doesn't exist", and the WebView2 process's command line had no debugging port. WebView2's machine policy `HKLM\SOFTWARE\Policies\Microsoft\Edge\WebView2\AdditionalBrowserArguments` (value name `cortex-desktop.exe`) is added to the app's arguments, so the workflow sets `--remote-debugging-port=0` there, on the throwaway runner only. The app is unchanged. Changing it to merge the variable would need the same arguments on all seven webview builders, since WebView2 refuses a second environment with other options in the same data folder. The checks use the same CSS classes as the journeys (`.welcome`, `textarea.composer-input`, `.turn-assistant .markdown`, `.send-btn.stop`).

**macOS** has no WebDriver for WKWebView (`tauri-driver` supports Linux and Windows only). The options were:

| Option | Why not, or why |
|---|---|
| `cortex-desktop -p` (headless) | No window, so no welcome. It also cannot run a built-in model: the model folder is set in the window's `setup`, which headless runs never reach (see "Found"). |
| The local API (`/v1/chat/completions`) | Off by default, and its token lives in the keychain. It answers through the model layer, not the chat the person sees. |
| AppleScript clicks at screen coordinates and `screencapture` | Brittle with window placement and scaling, and it cannot read text, so it cannot assert anything. |
| **The accessibility tree** | WebKit exposes every web element with its CSS classes (`AXDOMClassList`), its text (`AXValue` of static text) and the `AXPress` and `AXFocused` actions. |

So `e2e/release-smoke/ax.swift`, compiled on the runner with `swiftc`, answers `count`, `text`, `press`, `focus`, `front` and `dump` for a descendant chain of class selectors, matched right to left as CSS does. `smoke.py`'s `MacApp` uses the same selectors as the Windows driver. WebKit leaves plain `div`s out of the tree, so the answer's `.turn-assistant .markdown` is not there. On macOS the answer is the text after the last sent message (`.bubble-text`), up to the answer's own buttons; it has finished once its Regenerate button is there. The window is ready when the web area is there (an empty `.sidebar` group can be left out too). Typing goes through System Events (`keystroke`, then Return), and screenshots through `screencapture`. GitHub's macOS images grant `bash` and `osascript` Accessibility, Apple Events to System Events, and Screen Recording in their TCC database (`configure-tccdb-macos.sh` in actions/runner-images). A failed step also keeps the whole tree (`*.ax.txt`).

### D4. The phases and their profiles

Each phase deletes the app's folders (settings, local data, logs and, on macOS, WebKit's data and caches) and writes a profile: `diagnostics.json` with update checks off, `data-format.json` at version 1 (else a release build sets the folder aside as made before v1), and `chat/providers.json`:

- `welcome`: the OpenAI service's address pointing at the test model, not enabled, so nothing is set up and the welcome opens (`shouldShowWelcome`);
- `chat`: the service enabled with `test-model` and `OPENAI_API_KEY` in the environment, as the `everyday` journey does;
- `private`: the same service enabled and reachable, `profiles.private` on, `defaultModel: local/qwen3.5-0.8b`, and the tiny GGUF copied to `models/qwen3.5-0.8b/model.gguf` with `.complete`. Qwen3.5 has `llama` set in the catalog, and candle is not in the release build, so only `llama-server` can answer. The service being set up makes the last check meaningful: anything that escaped Privado (the message, a title) would reach the test model.

The model is SmolLM2 135M Instruct Q4_K_M (Apache-2.0, 105 MB), from `bartowski/SmolLM2-135M-Instruct-GGUF` at commit `09816acd…`. The workflow refuses it unless its SHA-256 is the pinned one. `llama-server` loads it with the model's own template (`--jinja`), whatever the catalog entry says.

The private phase passes when the log line names the package's server (resolved to the same file as the one found next to the executable), "local model server ready" follows, a finished answer shows with no error card, the log has no "downloading llama.cpp", and the test model got no request.

### D5. Blocking the network for the app

- **Windows**: the firewall's profiles are turned on with outbound allowed by default, and a block rule per program is added for the installed `cortex-desktop.exe` and its `llama.cpp\llama-server.exe`. The Windows firewall does not filter loopback, so the test model and the server's own port stay reachable. The rule is checked first on a copy of `curl.exe` with the same rule: `https://github.com` must fail and a local HTTP server must answer.
- **macOS**: `pf` cannot match a process, and blocking the runner's own traffic would cut it off from GitHub. `sandbox-exec -f e2e/release-smoke/offline.sb` gives the app a Seatbelt profile that denies outgoing connections except to `localhost` and local sockets. Bazel's macOS profile, which also allows `network*` for a `local ip` of `localhost`, let curl reach github.com on macOS 15: an outgoing socket's local side matches there, so the profile allows only by the remote address. `sandbox-exec` replaces itself with the app, so the pid is the app's, and `llama-server` inherits the profile. Checked first on `curl` the same way. WebKit's helper processes are started by launchd, outside the profile. The page reaches only the app's own protocols (its content security policy), and the model calls are the Rust process's.

### D6. Gatekeeper and quarantine

The runner downloads the DMG as an artifact, which leaves no quarantine flag, so the workflow adds the flag a browser leaves (`com.apple.quarantine` `0081;…;Safari;`) before mounting it, and the copied app inherits it. `gatekeeper.txt` keeps the flag, `codesign --verify --deep --strict` of the bundle, the bundled server's signature and `spctl --assess`. An ad hoc signature is expected to be rejected by `spctl`. A person allows it once with right-click → Open (macOS 14) or System Settings → Privacy & Security → Open Anyway (macOS 15). No runner can click that, so the workflow then removes the flag, which is what that permission amounts to. Signing with a Developer ID and notarising stay blocker 5.

### D7. The log line

`sidecar::start` logs `local model server for <model>: <path>` before each start. It is the first thing a bug report about a built-in model needs (a package's copy, a downloaded one or a developer's `CORTEX_LLAMA_SERVER`), and it is how the smoke test proves the package's copy ran. Paths are local and already appear in the "could not start" error, so nothing new leaves the computer (the log is local; diagnostics are opt-in).

## Layers

The log line is in `chat/models/local_models/sidecar.rs` (the engine layer of `docs/architecture.md`). `e2e/release-smoke/` and the workflow are test tooling outside the app. `scripts/fetch-llama-server.mjs` is build tooling.

## Approval and sandboxing

The app runs no new command, reads no new file and lets no model act differently. The smoke test runs only on throwaway CI runners. It refuses to run elsewhere unless `CORTEX_SMOKE_THROWAWAY_HOME` says the HOME is a throwaway one, because it deletes the app's profile folders. It writes no keys outside the runner's own keychain or credential store.

## Settings

No behaviour of the app changes, so there is no default and alternative to offer as a setting.

## Risks / Trade-offs

- **Runner time.** About 30 minutes per system to build, plus 10 to smoke. The Intel source build of `llama-server` adds about 10. Reusing installers keeps reruns short.
- **Accessibility on macOS images.** If a future image stops granting Accessibility to `bash`, `ax` exits with "may not use accessibility" and the step fails with that reason.
- **Edge's WebDriver downloads** depend on `msedgedriver.microsoft.com` serving the runtime's exact version. If it ever does not, the runner's preinstalled driver (`$EdgeWebDriver`) is the fallback to try.

## Found

What the runs found, and what was done:

- `fetch-llama-server.mjs` unpacked the Windows zip with whatever `tar` was first on `PATH`. In the workflows' `shell: bash` on Windows that is Git's GNU tar, which reads `D:\…` as a remote host ("Cannot connect to D: resolve failed"). The release workflow's Windows build would have failed the same way. Fixed: on Windows the script calls `%SystemRoot%\System32\tar.exe` (bsdtar, which reads zip), with a test.
- `fetch-llama-server.mjs` read the llama.cpp licence with a regex that expects LF, and Git on Windows checks `THIRD-PARTY-NOTICES.md` out with CRLF ("THIRD-PARTY-NOTICES.md has no llama.cpp licence"). Fixed by reading it with LF line ends, with a test. The release workflow had the same failure ahead of it.
- Edge's WebDriver could not reach the app's WebView2 (D3): the WebView2 machine policy carries the debugging port on the runner. The app is unchanged.
- On the Intel macOS image, a server started by the tool cache's Python took no connections on 127.0.0.1 while one started by `/usr/bin/python3` did, so the macOS jobs use the system's Python 3.9. The scripts need nothing newer.
- `cortex-desktop -p --model local/<id>` cannot run a built-in model: `local_models::init` is called only in the window's `setup`, so a headless run says "The model folder is not set up yet." Recorded as a plan row; not needed by the smoke test.

## Results

All three systems passed every step on the same commit's installers: the welcome on an empty profile, the test model's answer, and with Privado on and the network blocked, an answer from SmolLM2 135M on the package's own `llama-server`, which the log names, with nothing sent to the test service.

| System | Run | Installers |
|---|---|---|
| Windows (windows-latest) | 50351915555 | NSIS 30.1 MB, MSI 46.7 MB |
| macOS Apple silicon (macos-latest) | 50361859679 | DMG 34.6 MB |
| macOS Intel (macos-15-intel) | 50361874006 | DMG 32.9 MB |

`spctl` rejects the ad hoc signed app, as expected (D6); `codesign --verify --deep --strict` passes. The bundled `llama-server` is linker-signed ad hoc on Apple silicon and not signed on Intel, where it is built from source; notarising (blocker 5) has to sign it.


## Context

- R5.2 made `llama-server` the runtime of the built-in chat models. `local_models/runtime.rs` finds the binary (a `CORTEX_LLAMA_SERVER` path, then a copy next to the app, then one downloaded into the data folder) and, when none is there, downloads the pinned archive from llama.cpp's GitHub release, checked against `llama-release.json` (tag, asset name and SHA-256 per platform).
- Only the Flatpak carries the binary: its manifest downloads the same archives (a test checks the URLs and checksums against the pin) and puts them in `/app/lib/cortex-desktop/llama.cpp/`.
- The release workflow (`.github/workflows/release.yml`) builds macOS arm64 and x64, Windows x64 and Linux x64 (`.deb`, `.rpm`, AppImage) with `tauri-action`, on a config it writes from `tauri.github.conf.json`.
- llama.cpp's release `b13382` has Vulkan archives for Linux and Windows x64, a Metal archive for macOS arm64, and **no macOS x64 archive** (only an xcframework, which has no server).

## Goals / Non-Goals

**Goals:** every package has the pinned server; the app uses it before anything else; one pin; build-time checksum; a fresh offline install runs Privado with a local model.

**Non-Goals:** other backends, Linux ARM64 packages, macOS notarisation, bundling a model (see the proposal).

## Decisions

### D1. Resources from a separate config, filled by a script

`scripts/fetch-llama-server.mjs` (Node, which every runner and developer already has) puts the server in `src-tauri/llama.cpp/` (ignored by git). `src-tauri/tauri.llama.conf.json` maps that folder into the bundle's resources and is passed with a second `--config` only where the folder exists: the release workflow and a developer who wants a full package.

Why not in `tauri.conf.json`: `tauri-build` copies resources on every `cargo build` and fails when one is missing, so every developer, CI job and test would need the 30 MB download first. Why resources and not `externalBin` sidecars: a sidecar is one file copied next to the main binary (on Linux into `/usr/bin`), but `llama-server` needs about thirty libraries beside it (it finds them through `RUNPATH $ORIGIN`, `@rpath`/`@loader_path`, or Windows' own folder), and it loads its processor and Vulkan backends from its own folder at run time. A resource folder keeps them together on every platform.

Where Tauri puts resources, and so where the app looks (`runtime::bundled`, from the executable's folder, without an `AppHandle`, since `locate` is called from places that have none):

| Package | Executable | Server |
|---|---|---|
| `.deb`, `.rpm`, AppImage | `<prefix>/bin/cortex-desktop` | `<prefix>/lib/cortex/llama.cpp/` (the Linux product name is `cortex`) |
| Flatpak | `/app/bin/cortex-desktop` | `/app/lib/cortex-desktop/llama.cpp/` (its manifest, unchanged) |
| macOS | `Cortex.app/Contents/MacOS/` | `Contents/Resources/llama.cpp/` |
| Windows, and `target/<profile>/` | `<dir>/cortex-desktop.exe` | `<dir>/llama.cpp/` |

These come before the downloaded copy, so a bundled server always wins; `obtain` downloads only when `locate` finds none.

### D2. What the script keeps

The server, every shared library in the archive (`.so*`, `.dylib`, `.dll`) and the licence files; not the thirty other tools. Installers copy symbolic links as duplicate files, so each library is written once, under the name the loader asks for: the names pointing at one file, minus the bare development name (`libllama.so`, `libllama.dylib`), shortest first (`libllama.so.1`, `libllama.1.dylib`). Checked against the archives' `NEEDED` entries (Linux) and `@rpath` install names (macOS). The Windows archive has no llama.cpp licence file, so the script writes the MIT text from `THIRD-PARTY-NOTICES.md`. A `VERSION.txt` names the archive and its checksum.

Considered: dropping the libraries of other tools (`libllama-cli-impl.so` and the like, 1.3 MB on Linux). Rejected: a rule by name would break silently the day the server needs one.

### D3. One pin, with a source build for Intel Macs

`llama-release.json` stays the one pin. It gains `source`: the repository, the tag's commit (`6d44fea…`) and the platforms built from it (macOS x86_64). On those the script fetches that commit, checks `git rev-parse HEAD` against the pin, and builds only the `llama-server` target with CMake: static (`BUILD_SHARED_LIBS=OFF`), no OpenSSL or curl (the server runs offline), no Metal (Intel Macs have no Apple GPU; their AMD cards gain little in llama.cpp), `GGML_NATIVE=OFF` so it runs on every Intel Mac. The runtime's download ignores `source`: nothing can be built on a person's computer, so an Intel Mac without the bundled copy has no `llama-server`, as before.

Considered: leaving Intel Macs without a local runtime (they would lose Privado's local models in the packages); an older tag that still had an x64 archive (two versions of the server to test). `--from-source` forces the source build on any platform, which is how it was tested on Linux.

### D4. System libraries on Linux

The Linux archive needs `libgomp`, OpenSSL 3 and, for the card, the Vulkan loader from the system. `tauri.llama.conf.json` adds `libgomp1` and `libssl3 | libssl3t64` to the `.deb`'s dependencies (`libgomp`, `openssl-libs` to the `.rpm`'s) and recommends `libvulkan1`/`vulkan-loader`: without the loader `llama-server` still runs on the processor. Its `recommends` repeat the keyring of `tauri.conf.json`, because a config merge replaces lists. The AppImage relies on the same libraries being on the system, as the download did.

### D5. Network

No new destination. With the bundled copy the app never asks GitHub for the runtime; the `docs/network.md` row now says the download is a fallback. The build-time download runs in CI and on a developer's computer, not in the app, so `check-network.py` does not list it.

## Layers

`runtime.rs` stays in `chat/models/local_models` (the engine layer of `docs/architecture.md`); no new module. The script and config are build tooling.

## Approval and sandboxing

The change runs no new command in the app. `llama-server` is started as before (R5.2: 127.0.0.1 only, a key per start, offline mode, no inherited `LLAMA_*` variables). The binary's origin is now the package itself, which the person installed.

## Risks / Trade-offs

- **Package size.** About 64 MB more unpacked on Linux (the Vulkan backend is 13.6 MB, one processor backend per CPU family about 1.5 MB each). Noted in `docs/releasing.md`.
- **macOS Gatekeeper.** An ad-hoc-signed app's nested executable may be checked when first run from a quarantined download. The Apple silicon binary is already ad-hoc signed by its linker. V1.3 (`release-smoke-windows-macos`) opens the DMG on a Mac and runs Privado; if Gatekeeper refuses, the fix is to sign the folder with the app (`codesign` in the workflow).
- **Unverified on Windows and macOS here.** The script's Windows (`tar -xf` on a zip) and macOS paths and the source build's flags run only in the release workflow; V1.3 checks them. The Linux path, the deb and the AppImage were built and run offline (tasks 4).

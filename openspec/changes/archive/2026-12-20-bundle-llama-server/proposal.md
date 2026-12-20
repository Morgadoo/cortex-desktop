## Why

Roadmap phase **R5**, package **R5.12** `bundle-llama-server`, from decision **B6** in `docs/reports/DECISOES.md` (report 05 §6: include `llama-server` in the app, a bigger package, rather than require Ollama) and blocker 4 of `docs/versao-pessoal-1.md`.

Today only the Flatpak carries `llama-server`. The `.deb`, `.rpm`, AppImage, Windows and macOS packages download it from llama.cpp's GitHub release the first time a built-in model runs (R5.2). So a person who installs Cortex, downloads a model and then goes offline, or who installs on a computer with no network and copies a model in, cannot use Privado. The promise of Privado is "on this computer"; the first message should not depend on GitHub.

## What Changes

- **Every package carries the pinned `llama-server`.** The release workflow runs a new script, `scripts/fetch-llama-server.mjs --target <triple>`, before `tauri build`. It reads the one pin, `llama-release.json` (already shared by the runtime's download and, through a test, by the Flatpak manifest), downloads the release archive for the target, refuses it unless its SHA-256 matches, and keeps the server, its shared libraries and the licences in `src-tauri/llama.cpp/`. A new config, `src-tauri/tauri.llama.conf.json`, puts that folder in the package's resources and adds the system libraries the server needs to the `.deb` and `.rpm` dependencies.
- **The backend per platform is R5.2's:** Vulkan on Linux x64 and Windows x64, Metal on Apple silicon. llama.cpp publishes no build for Intel Macs, so the pin gains a `source` entry (the tag's commit) and the script builds a static, processor-only `llama-server` from it there.
- **The app looks for its own copy first**, in each package's resource folder (`/usr/lib/cortex/llama.cpp/` for `.deb`, `.rpm` and AppImage, `Contents/Resources/llama.cpp/` on macOS, next to the executable on Windows, `/app/lib/cortex-desktop/llama.cpp/` in the Flatpak). The download stays only as the fallback for a development build or an install that lost the folder. With a bundled copy no request goes to GitHub.
- `THIRD-PARTY-NOTICES.md` is now in every package's resources and names the bundled build; `docs/network.md`'s download row says it is a fallback; `docs/releasing.md` explains the step and the size.
- Developers run the same script: `node scripts/fetch-llama-server.mjs`, then `npx tauri build --config src-tauri/tauri.llama.conf.json`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `models/local-runtime`: every package includes the binary (was: only the Flatpak); the download becomes a fallback.

## Out of scope

- Publishing a release or pushing a tag (decision F2: nothing is tagged before versão pessoal 1). The packages are checked by V1.3 `release-smoke-windows-macos`, which opens them on Windows and macOS.
- Other llama.cpp backends (CUDA, ROCm, SYCL): R5.2 chose Vulkan and Metal, and the CUDA archives are 200 MB or more.
- Linux ARM64 `.deb`/AppImage: the release workflow builds Linux only for x86_64. The Flatpak keeps its ARM64 build.
- Signing and notarising `llama-server` on macOS: the app itself is signed ad hoc until the owner decides on certificates (blocker 5).
- Bundling a model: the models stay a download the person chooses.

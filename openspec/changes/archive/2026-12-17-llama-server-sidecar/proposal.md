# Proposal: llama-server-sidecar

## Why

Roadmap phase **R5 (Modelos)**, package R5.2. Report 05 §6.1 (llama.cpp's `llama-server` is the runtime to embed as a sidecar, Vulkan build, MIT) and §9 phase 1 (a sidecar managed by Cortex, reusing `local_models/server.rs` and `downloads.rs`; tools and vision when the model supports them; context ≥ 32K). Decision **B6**: include `llama-server` in the app rather than require Ollama. The canonical vision §2: "Motor local: `llama-server` (Vulkan) incluído na app; Ollama e LM Studio como fornecedores externos; candle só para Whisper".

Today the built-in chat models run on candle: processor only, 8K context, no tools, no vision, and only three architectures (report 05 §2.3). "Privado (no computador)" is only useful with Ollama or another local server installed by hand. The phase's first "done when" line is that Privado works on a new install without Ollama.

## What Changes

- **A managed `llama-server` process** for the built-in chat models (`local/<id>`): started on first use, bound to 127.0.0.1 on a random free port, with an API key generated for each start (passed in the environment, not the command line), health-checked before use, restarted with back-off after a crash, stopped when the app exits, and killed with the app on Linux even if the app is killed. One model at a time; asking for another restarts the process with it.
- **Tools, vision and a 32K context** for built-in chat models when they run on `llama-server`: the model list marks them `tools: true` with a 32 768-token window, the turn offers them the normal tools and prompt, and a model whose files include a projector (`mmproj.gguf`) is started with it.
- **Getting the binary** (B6): the Flatpak ships the pinned Vulkan build in the bundle. Other builds (deb, rpm, AppImage, macOS, Windows, `cargo run`) download the same pinned release from llama.cpp's GitHub release on first use (when the user downloads a built-in chat model or first chats with one), check its SHA-256 and unpack it into the app's data folder. The URL and checksum are constants in the code; there is no network call at startup and no telemetry.
- **Model downloads** (`downloads.rs`) resume an interrupted file and check each weight file's pinned SHA-256; a mismatch deletes the file and fails the download.
- **candle stays as the fallback** for chat when `llama-server` cannot be obtained (offline before the first download, an unsupported platform), as today. Whisper and the embedder stay on candle (R5.6 and R8.7 move them).
- Third-party notices: `THIRD-PARTY-NOTICES.md` with llama.cpp's MIT licence; the Flatpak installs the licence next to the binary.
- The Built-in models card says where the engine comes from. One changed string, in five languages.

## Capabilities

### New Capabilities

- `models/local-runtime`: the managed `llama-server` process (start, health, crash and restart, stop, no orphans), its port and key, getting the binary (bundled or pinned download with checksum), verified and resumable model downloads, and what built-in models can do on it (tools, vision, context).

### Modified Capabilities

None. `models/profiles` already lets Privado use `local/<id>` models; this change makes them work without Ollama.

## Impact

- New `src-tauri/src/chat/models/local_models/sidecar.rs` (the process supervisor) and `local_models/runtime.rs` (finding or downloading the binary), with `sidecar/tests.rs` and a fake server script `src-tauri/tests/fixtures/fake-llama-server.py`.
- `local_models.rs`: `Entry.files` gains a pinned SHA-256 per weight file; `LocalModels` holds the sidecar; `models()` reports tools and context by runtime.
- `local_models/downloads.rs`: resume, checksum, one verified-fetch helper shared with the runtime download.
- `local_models/server.rs::connect`: the sidecar first, candle as fallback.
- `turn/engine.rs`: a built-in model on `llama-server` keeps its tools and the normal prompt.
- `app.rs`: stop the sidecar on exit.
- `flatpak/io.github.morgadoo.cortex-desktop.yml`: a `llama-cpp` module from the pinned release archive (x86_64).
- `THIRD-PARTY-NOTICES.md` (new), `webview/pages/app/settings/models.ts` (one string), `src-tauri/i18n/*.json`.

## Out of scope

- Hardware detection, the device fallback chain and the start-up test (R5.3); the hardware-profile catalogue and new models, including the `mmproj` downloads for Equilibrado (R5.4); the GPU memory manager (R5.5); embeddings and reranking on `llama-server` (R5.6).
- The optional CUDA build (report 05 §6.1): Vulkan only.
- Putting the binary inside the deb, rpm, AppImage, macOS and Windows bundles: CI has no step for it. The design specifies the release-pipeline step; until it exists, those builds download the pinned release on first use.
- Removing candle chat (R8.7).
- Data migrations: none (rule "Sem migrações"). Models already downloaded keep working; their weights are not re-verified.

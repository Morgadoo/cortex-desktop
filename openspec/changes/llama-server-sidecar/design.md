# Design: llama-server-sidecar

## Context

`master` at `e9db3607` (R0–R4 merged):

- `chat/models/local_models.rs` (layer 1, `models/`) is the built-in runtime: a `CATALOG` of chat (GGUF + `tokenizer.json`), speech and embedding models, downloaded from Hugging Face into `<app local data>/models/<id>/`, a `.complete` marker when done. Chat runs on candle, on the processor, behind a small OpenAI-compatible endpoint on 127.0.0.1 (`local_models/server.rs`); `connect()` points the `llamacpp` provider at it. `models()` lists installed chat models as `local/<id>` with `tools: false` and an 8K window.
- `turn/engine.rs` gives a `local/` model a short brief and clears its tools.
- `local_models/downloads.rs` has no resume and no checksum; a cancelled or broken download starts again from zero.
- `LOCAL_MODELS` is the module's one process-wide state (listed in `scripts/check-statics.py`).
- `profiles.rs` (R2.4): with Privado on, the three profiles pick among the models on this computer, `local/<id>` included.
- `flatpak/…yml` builds the Flatpak from the deb on the GNOME 51 runtime; `.github/workflows/flatpak.yml` builds it in CI (x86_64).
- llama.cpp publishes prebuilt `llama-server` builds per platform and backend on each GitHub release, with SHA-256 digests. Pinned here: **b13382** (2026-12-16). The Linux archives hold one folder with `llama-server`, the libraries it loads (`RUNPATH $ORIGIN`) and `LICENSE`. They need `libvulkan.so.1`, `libssl.so.3`, `libgomp.so.1` from the system, which the GNOME runtime and current distributions have.

## Goals / Non-Goals

**Goals:** built-in chat models served by `llama-server` with tools, vision when a projector is present and a 32K context; a supervised process that cannot be reached by other local programs and does not outlive the app; the binary in the Flatpak and fetched from a pinned, checksummed URL elsewhere; resumable, verified model downloads; Ollama and the OpenAI-compatible providers untouched.

**Non-Goals:** see the proposal's Out of scope.

## Decisions

### D1. Bundled in the Flatpak, a pinned download elsewhere (B6)

B6 and report 05 §6.1 say to include the Vulkan `llama-server` in the app. The Flatpak gets a `llama-cpp` module whose source is the pinned release archive (`type: archive`, `sha256`, `only-arches`), installed into `/app/lib/cortex-desktop/llama.cpp/` with its licence in `/app/share/licenses/…`. CI's Flatpak job builds it with no new step.

The deb, rpm, AppImage, macOS and Windows bundles have no step to fetch and place a binary, and Tauri's `externalBin` would make every `cargo build` fail without it. Until the release pipeline adds one (below), those builds download the same pinned release on first use. "First use" is a user action on a built-in chat model: downloading one in Settings, or sending a message to one. Nothing is fetched at start-up, and nothing is sent but the GET for the archive.

`runtime.rs` looks for the binary in this order:

1. `CORTEX_LLAMA_SERVER` (a path; for development and the tests).
2. Bundled: `<exe dir>/../lib/cortex-desktop/llama.cpp/llama-server[.exe]` (the Flatpak's `/app/lib/…`; where the release step will put it for deb and rpm), and `<exe dir>/llama.cpp/` (Windows, macOS `Contents/MacOS`).
3. Downloaded: `<app local data>/runtimes/llama.cpp-b13382/llama-server[.exe]`.

The pins live in one file, `local_models/llama-release.json` (tag; per platform: asset name, SHA-256), read by the Rust code with `include_str!`. A test checks that the Flatpak manifest's URL and `sha256` match it, so the two cannot drift. Pinned platforms: Linux x86_64 and aarch64 (Vulkan), macOS aarch64 (Metal), Windows x86_64 (Vulkan). Others (macOS x86_64) have no pin: the built-in chat stays on candle there.

The URL is `https://github.com/ggml-org/llama.cpp/releases/download/<tag>/<asset>`, built from constants; no setting or variable changes it (unlike `CORTEX_MODELS_URL` for models). The archive is fetched to a `.part` file with its SHA-256 computed while it streams; a mismatch deletes it. It is unpacked into `llama.cpp-<tag>.part/` (tar.gz with the `tar` crate, which refuses paths outside the folder; zip with `enclosed_name`), the folder holding `llama-server` is found, and renamed into place, so a half-unpacked runtime is never used.

**Release pipeline step (left to do, not in CI):** before `tauri build`, fetch the pinned asset for the target, verify it against `llama-release.json`, unpack it into `src-tauri/llama.cpp/`, and add it to the bundle: `bundle.linux.deb.files` / `rpm.files` → `/usr/lib/cortex-desktop/llama.cpp/`, `bundle.macOS.files` and `bundle.resources` (Windows) → next to the executable. Signing on macOS must cover the binary and its dylibs. With the step in place, D1's lookup finds the bundled copy and the download is never needed.

*Rejected:* building llama.cpp from source in the Flatpak (needs the Vulkan shader compiler in the SDK and ~10 minutes per build; the prebuilt build is the one upstream tests); downloading on first use everywhere (B6 chose to include it).

### D2. The process: `local_models/sidecar.rs`

`Sidecar` is a field of `LocalModels`, so no new `static`. `Sidecar::ensure(binary, model) -> Endpoint { port, key }` returns a ready server for the model, starting or restarting it as needed; calls are serialised by a `tokio::sync::Mutex`.

Start:

- **Port:** bind `127.0.0.1:0`, read the port, close it, pass `--host 127.0.0.1 --port <p>`. If the process exits before it is healthy (the port was taken in between), try again with a new port, up to three times.
- **Key:** 32 random bytes, hex, new for each start. Passed as `LLAMA_API_KEY` in the child's environment, not on the command line (another user can read `/proc/<pid>/cmdline`, not `/proc/<pid>/environ`). Every other `LLAMA_*` variable is removed from the child's environment, so nothing in the user's shell can change the host, open the web UI or the peer-to-peer tunnel.
- **Arguments:** `--model <dir>/model.gguf --alias <id> --ctx-size 32768 --parallel 1 --jinja --no-webui --offline`, and `--mmproj <dir>/mmproj.gguf` when that file exists. Layers and device are left to `llama-server`'s automatic fit (R5.3 and R5.5 choose the device and the memory).
- **Health:** `GET /health` every 200 ms until it answers 200, up to 120 s (loading a 7B model on a processor). `/health` needs no key; everything else does.
- Output goes to a ring of its last 40 lines, logged on failure and quoted in the error the user sees.

Supervision: a task per running server polls the child (`try_wait` every 250 ms; the child sits in a `std::sync::Mutex` so the exit hook can kill it synchronously). If the child exits and nobody asked it to stop, the endpoint is withdrawn and the server is started again after a back-off of 1, 2, 4, 8, 16 s (capped at 30 s), with a new port and key. A server that stayed up 60 s resets the count. After five crashes in a row the sidecar gives up and reports the last output; the next `ensure` tries afresh.

Stop and no orphans:

- `Sidecar::stop()` (async) and `Sidecar::shutdown()` (sync, for `RunEvent::Exit`) end the supervisor and kill the child, then wait for it.
- The child handle kills and reaps the process when dropped.
- **Linux:** `PR_SET_PDEATHSIG(SIGKILL)` in `pre_exec`, so the server dies with the app even when the app is killed. The death signal follows the thread that spawned the child, so the child is spawned from the supervisor's async task (a runtime worker thread, alive as long as the app), never from `spawn_blocking`.
- **macOS and Windows:** the exit hook and the drop. A hard-killed app on those can leave the server running until logout; it listens only on 127.0.0.1 and needs a key it no longer has. Noted as a follow-up (a job object on Windows).

One model at a time: `ensure` for another model stops the current server first. Unloading after idle time belongs to R5.5.

### D3. Connecting and what the model can do

`server::connect("local/<id>")`:

1. Find the binary (D1 steps 1–3, no network). If missing and the platform is pinned, download it (a user action: they are sending a message to a built-in model). If that fails, log it and fall back to candle.
2. `sidecar.ensure(id)`, then the `llamacpp` provider with `base_url = http://127.0.0.1:<port>/v1` and the key.

`models()` reports `tools: true` and `context_window: 32768` when the binary is present (a file check), else today's candle values. `turn/engine.rs` keeps the tools and the normal prompt for a `local/` model when `local_models::on_llama_server()` says so; only the candle path keeps the short brief and no tools. Vision: the picker learns nothing new here (the catalogue has no projector until R5.4); a model folder with `mmproj.gguf` is started with it, so images reach it through the normal OpenAI image parts.

Downloading a built-in chat model also fetches the runtime when it is missing, so the first message does not wait for it.

### D4. Verified, resumable downloads

`Entry.files` becomes a list of `ModelFile { repo, path, name, sha256: Option<&str> }`. Every weight file (`.gguf`, `.safetensors`) carries its SHA-256 from Hugging Face's LFS record; small JSON files (`tokenizer.json`, `config.json`) have none, since Hugging Face keeps no SHA-256 for them.

One helper, `fetch_verified(client, url, dest, sha256, progress, cancelled)`, used by model files and the runtime archive:

- Writes to `<dest>.part`. If it exists, sends `Range: bytes=<len>-`; a `206` appends (the bytes already there are hashed first), a `200` starts over.
- Cancelling keeps the `.part` (so the next download resumes); deleting the model removes it.
- At the end, a pinned checksum must match, else the `.part` is deleted and the error says the file did not match. Then it is renamed into place.

### D5. Where the code goes (layers)

All new code is in `chat/models/` (layer 1): `local_models/runtime.rs`, `local_models/sidecar.rs`, `local_models/sidecar/tests.rs`, changes in `downloads.rs`, `server.rs`, `local_models.rs`. `turn/engine.rs` (layer above) calls one new `pub(crate)` function. `app.rs` calls `local_models::shutdown()`. New items are `pub(crate)` or narrower (the `chat` public-function budget).

### D6. Approval and sandbox

The sidecar runs no command a model or a user chooses: the binary is either the bundled one or the pinned, verified download, and the arguments are fixed. It listens only on 127.0.0.1 with a per-start key, with `--offline` (no model downloads of its own), no web UI and a scrubbed environment. Tool calls a local model makes go through the turn's normal approval, as for any provider.

### D7. Testing

- `sidecar/tests.rs` drives `Sidecar` against `src-tauri/tests/fixtures/fake-llama-server.py`, a 60-line Python HTTP server that reads `--host`, `--port` and `LLAMA_API_KEY`, answers `/health`, checks the key on `/v1/*`, records its arguments and environment to a file, and exits on `POST /crash`. Tests: start and health; the key is required, is new on each start, is not in the arguments; `LLAMA_*` from the parent is not passed on; crash → restart with a new pid, port and key; repeated crashes give up; stop and `shutdown` leave no process (`/proc/<pid>` gone, `kill(pid, 0)` fails); dropping the sidecar kills the child; asking for another model restarts. Unix only (`#[cfg(unix)]`); Python 3 is on every CI runner.
- `downloads` tests against a local axum server: a good file with its checksum; a bad checksum is refused and nothing is left; resume after a cut (Range honoured, and a server that ignores Range); cancel keeps the `.part`.
- `runtime` tests: the release URL is the pinned GitHub one for each pinned platform and nothing else; the Flatpak manifest matches the pins; unpacking a tar.gz with a path outside the folder is refused; lookup order.
- The app on :99 with a real `llama-server` and Qwen 2.5 0.5B: a local chat answers and a tool call works.

### D8. R5.1's provisional defaults (follow-up, not in this change)

R5.1 (merged while this change was in progress) fixed provisional defaults per profile (`local_models::provisional_default`: Qwen3.5-4B, Qwen3.5-9B, Gemma 4 26B-A4B) and made `pick_local` prefer an installed model that matches them. None of them is in `CATALOG`, since candle could not load them. With this change a `local/<id>` model runs on `llama-server`, so these families can run once they are in the catalogue. Adding them is left to **R5.4 `hardware-profile-catalog`**, which owns the catalogue and its per-hardware tiers, because it needs: their GGUF files and SHA-256 pins (2.5–16 GB, which cannot be downloaded and checked here), the `mmproj` for Equilibrado, and a guard so that candle is not offered as the fallback for architectures it cannot load (a `needs_llama_server` flag on the entry). The download path (`download` → `fetch_verified`, the runtime fetched with the first chat model) and the run path (`connect` → `Sidecar::ensure`) need no change for them.

## Risks / Trade-offs

- [The prebuilt build needs `libssl.so.3`, `libgomp.so.1` and `libvulkan.so.1`] → present on the GNOME runtime and current distributions; when missing, the start fails with the loader's message, logged and shown, and the chat falls back to candle on the next try only if the binary is absent; a broken binary is reported, not hidden.
- [Prebuilt binaries are from the llama.cpp CI, not reproducible here] → pinned by SHA-256, from the project's own release; the same trust as the Flatpak's other archive sources.
- [Vulkan on a computer with no GPU driver] → `llama-server` falls back to the processor backend in the same archive.
- [Restarting changes the port and key] → a request in flight fails as a dropped connection; the next turn reconnects through `ensure`.
- [32K context memory on a small computer] → the KV cache of a 7B model at 32K is about 1.8 GB; R5.3/R5.4 choose models by hardware.

# Tasks: llama-server-sidecar

## 1. Verified, resumable downloads

- [x] 1.1 `local_models.rs`: `ModelFile { repo, path, name, sha256 }` in place of the tuples; pinned SHA-256 for every `.gguf` and `.safetensors` in `CATALOG` (D4)
- [x] 1.2 `downloads.rs`: `fetch_verified` (`.part`, Range resume, streaming SHA-256, cancel keeps the part); `download` uses it; `remove` deletes parts (D4). Tests against a local axum server: good file; bad checksum refused and nothing left; resume with Range; a server that ignores Range; cancel keeps the part

## 2. The binary

- [x] 2.1 `local_models/llama-release.json` (tag b13382; pinned assets and SHA-256 per platform) and `local_models/runtime.rs`: lookup order, release URL from constants, download with `fetch_verified`, unpack tar.gz/zip into `.part` and rename (D1). Tests: URL per pinned platform; unpinned platform has none; lookup order with `CORTEX_LLAMA_SERVER`; unpacking refuses a path outside the folder; the Flatpak manifest matches the pins
- [x] 2.2 `flatpak/…yml`: the `llama-cpp` module (x86_64 and aarch64 archives, licence); `THIRD-PARTY-NOTICES.md` with llama.cpp's MIT licence (D1)

## 3. The process

- [x] 3.1 `local_models/sidecar.rs`: `Sidecar` in `LocalModels`; `ensure` (port, key, arguments, scrubbed environment, health), supervision with back-off and give-up, `stop`, `shutdown`, drop kills, Linux death signal (D2)
- [x] 3.2 `tests/fixtures/fake-llama-server.py` and `sidecar/tests.rs`: start and health; key required, new per start, not in the arguments; `LLAMA_*` not inherited; crash → restart with new pid, port and key; repeated crashes give up; stop, shutdown and drop leave no process; another model restarts (D7)

## 4. Wiring

- [x] 4.1 `server::connect` uses the sidecar (download the runtime if missing, candle as fallback); `download` of a chat model fetches the runtime; `models()` reports tools and 32K on `llama-server`; `turn/engine.rs` keeps tools for it; `app.rs` shuts the sidecar down on exit (D3)
- [x] 4.2 The Built-in models card's text says where the engine comes from; `node scripts/ui-strings.mjs`, translations (pt with "tu", es, fr, de, ar), `npm run check:i18n`

## 5. Checks

- [ ] 5.1 In the running app on :99 (fresh HOME, private D-Bus, Secret Service mock): download Qwen 2.5 0.5B into the test home, Privado on, a local chat answers and a tool call works; no `llama-server` left after quitting; screenshots; delete the downloads
- [ ] 5.2 The checks in CONTRIBUTING.md "Before you push", `LC_ALL=C bash scripts/generate-types.sh --check` and `bash scripts/openspec.sh validate llama-server-sidecar --strict`

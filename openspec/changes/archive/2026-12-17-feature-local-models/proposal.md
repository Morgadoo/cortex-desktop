## Why

Roadmap phase **R8 (Emagrecer)**, package R8.7, from report 02 §4.3 ("Modelos embutidos (candle) … *feature* `local-models` (pesa no binário e na compilação)") and §5.4 phase 7 (the optional features "desligadas no build simples"), and the canonical vision §3: "Motor local: `llama-server` (Vulkan) incluído na app …; candle só para Whisper". Report 05 §6 says the same: keep candle "só para Whisper e, opcionalmente, *embeddings* BERT".

Since R5.2 and R5.4 every built-in chat model runs on the managed `llama-server`, and the profile models are never sent to candle. Yet every build still compiles candle's chat engine (the batched Qwen 2 port, the Llama and Qwen 3 loaders, the request queue and its own OpenAI-compatible endpoint) for one case: a computer where `llama-server` cannot be had, running an older model with no tools and an 8K window. MiniLM, a candle BERT embedder, is the other candle model besides Whisper; harrier on `llama-server` has been the default since R5.6.

## What Changes

- A Cargo feature `local-models` in `src-tauri/Cargo.toml`, **off by default**. It compiles candle's chat engine (`local_models/candle_chat/`: generation, the batched Qwen 2 port moved from `chat/models/batched_qwen2.rs`, the candle endpoint, the short brief for it) and the MiniLM embedder (`local_models/embedding.rs`).
- **Whisper stays in every build.** Dictation (the composer's microphone and dictation anywhere) is a core feature of the voice pillar, so `candle-core`, `candle-nn`, `candle-transformers` and `tokenizers` stay ordinary dependencies and `speech.rs` is not gated.
- Without the feature: built-in chat models run only on `llama-server`; where it cannot be had they are not offered for chat, and a turn that names one stops with the reason (as R5.4 already does for the profile models). MiniLM is not offered in Built-in models nor as an embedding preset, and a saved MiniLM setting falls back to keyword search with a note. The device test has no candle endpoint to measure.
- The window learns the feature through `window.cortexFeatures` (R8.8's `core/features.ts`).
- CI: the existing clippy pass with the optional features also enables `local-models` (no new pass); a test step runs the local-models tests with the feature only when `local_models` files change.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `models/local-runtime`: without `llama-server`, built-in chat models fall back to candle only in a build with `local-models`; built-in speech-to-text is in every build.
- `grounding/semantic-retrieval`: MiniLM is offered only in a build with `local-models`.

## Impact

- Rust: `src-tauri/Cargo.toml`; `chat/models/local_models.rs`, `local_models/{server,downloads,tests}.rs`, new `local_models/candle_chat.rs` and `local_models/candle_chat/` (moved `generation.rs`, `batched_qwen2.rs`, the candle half of `server.rs`); `local_models/device/probe.rs`; `chat/models/mod.rs`, `chat.rs`; `chat/turn/engine.rs` (one gated block); `chat/grounding/embeddings.rs`; `webview.rs`.
- Webview: `core/features.ts` (+ test), `settings/models.ts`.
- `.github/workflows/ci.yml`, `docs/architecture.md`, plan row R8.7, `track.md`.
- A smaller default binary; the dependency count does not change, because Whisper needs the same crates. Nothing changes on disk: downloaded MiniLM files stay, listed only by a build that runs them.

## Out of scope

- The other optional features of R8 (R8.5 `self-improvement`, R8.6 `chat-platforms`).
- Replacing Whisper on candle with whisper.cpp or `ort` (report 06), or a streaming speech model.
- Turning the feature on in release or Flatpak builds; a build that wants candle's chat fallback passes `--features local-models`.
- Deleting a stored MiniLM setting or downloaded files (no migrations until the first release).

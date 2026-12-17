## 1. Cargo feature and Rust gating

- [x] 1.1 Add `local-models = []` to `src-tauri/Cargo.toml` (off by default; Whisper keeps the candle crates as ordinary dependencies) (design D1)
- [x] 1.2 Move `generation.rs`, `batched_qwen2.rs` and the candle half of `server.rs` into `local_models/candle_chat/`, gated with `embedding.rs` and the `LocalModels` fields they use (design D1)
- [x] 1.3 Without the feature: `chat_ready`, `connect`, `models`, the engine's short brief, the device test's candle branch, MiniLM's `built`/`offered`/`list`, and `embed_via`'s candle branch (design D2, D3)
- [x] 1.4 Tests: candle-only tests move to `candle_chat/tests.rs`; new tests check that built-in chat needs `llama-server` and MiniLM is not offered exactly when the feature is off, and that Whisper's audio path works in both builds

## 2. Window

- [x] 2.1 `webview.rs` `features_script()` names `local-models`; `core/features.ts` and its test; `settings/models.ts` hides the MiniLM preset without it (design D4)

## 3. CI and docs

- [x] 3.1 `ci.yml`: the optional-features clippy pass also enables `cortex/local-models`; a `local` output and a test step with the feature (design D5)
- [x] 3.2 `docs/architecture.md` names the feature; plan row R8.7 and `track.md`, with the binary-size difference (design D6)

## 4. Checks

- [x] 4.1 Run the checks in CONTRIBUTING.md "Before you push", plus clippy and the local-models tests with `--features cortex/local-models`, `LC_ALL=C scripts/generate-types.sh --check`, and `bash scripts/openspec.sh validate feature-local-models --strict`; all pass
- [x] 4.2 In the app (default build, own Xvfb, fresh HOME): Privado and the local model menus still work on `llama-server`, dictation is offered, and a real Whisper transcription runs

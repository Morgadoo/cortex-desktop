## Context

`chat/models/local_models.rs` (layer 1, models) is the built-in runtime. After R5.2–R5.6 it holds four kinds of local model:

- Chat (GGUF): run by the managed `llama-server` (`sidecar.rs`, binary from `runtime.rs`). `server::connect` falls back to candle (`generation.rs`, `chat/models/batched_qwen2.rs`, and the axum endpoint with its queue in `server.rs`) when no binary can be had; R5.4's guard (`chat_ready`) already keeps the profile models off candle. When a built-in model is on candle, `turn/engine.rs` swaps the system prompt for `server::brief` and drops the tools. The device test (`device/probe.rs → configured`) measures candle's endpoint when no `llama-server` is here.
- Embedding: harrier on `llama-server` (the default), MiniLM on candle (`embedding.rs`, BERT).
- Reranker: on `llama-server`.
- Speech: Whisper on candle (`speech.rs`), the "Built-in" engine of the composer's microphone and of dictation anywhere.

`candle-core`, `candle-nn`, `candle-transformers` and `tokenizers` are ordinary dependencies; R8.8 added `media-extra`, `window.cortexFeatures` and `core/features.ts`.

## Goals / Non-Goals

**Goals:** a `local-models` feature, off by default, holding everything candle does except Whisper; a default build that does not offer what it lacks; Whisper and dictation unchanged in every build; CI catching a break either way at almost no cost.

**Non-Goals:** replacing Whisper's engine; the other R8 features; changing how `llama-server` serves chat.

## Decisions

### D1. Whisper stays in every build; the feature holds candle's chat engine and MiniLM

The canon (§3) says "candle só para Whisper", and the task options were: gate all of candle (Whisper too) or only its LLM part. Dictation is a core feature (pillar 7, "Voz que conversa"; the composer's microphone; dictation anywhere, offered to everyone), and the canon keeps candle precisely for it, so Whisper is always compiled. Consequently the four crates stay non-optional: Whisper uses `candle-core`, `candle-nn`, `candle-transformers::models::whisper` and `tokenizers`. The saving is code, not dependencies (D6).

Behind `local-models`:

- candle's chat engine, gathered in a new folder `local_models/candle_chat/` (layer 1, models): `generation.rs` (moved), `batched_qwen2.rs` (moved from `chat/models/`, where only `generation.rs` used it), and `endpoint.rs`, the candle half of `server.rs` (the axum endpoint, the queue `Place`, `completions`, `brief`). `server.rs` keeps `connect` and `serve`, which are `llama-server`'s.
- MiniLM (`embedding.rs`): report 05 §6 allows keeping BERT on candle, but the canon wins ("só para Whisper"), harrier is the default since R5.6, and keeping MiniLM would keep a second candle model path in the simple build.

`LocalModels` fields used only by these (`embedder`, `loaded`, `pending`, `queued`) and the endpoint's port are gated with them. No user setting: this is a build choice, and a build without the code cannot offer it (the owner's "default plus a setting" rule is about behaviour in doubt, which this is not).

### D2. Without the feature, built-in chat needs `llama-server`

- `chat_ready(e, served)` becomes `kind == Chat && (served || CANDLE_CHAT && e.llama.is_none())`, with `CANDLE_CHAT = cfg!(feature = "local-models")`. So `models()` lists no built-in chat model where `llama-server` cannot be had, and Privado's pick (which reads that list) does not choose one.
- `connect` on a runtime failure: with the feature, as today (refuse the profile models, else candle); without, every model stops with "{name} runs only on llama.cpp's server, which could not be had on this computer: {reason}", the message R5.4 already uses.
- `engine.rs`'s short-brief block and `local_models::on_llama_server` are compiled only with the feature: without it a built-in model is always on `llama-server` and gets the normal prompt and tools.
- `device/probe.rs → configured`: the `local` vendor branch (candle's endpoint) is gated; without the feature a built-in model with no binary reaches `run_test`'s other arm and fails with the reason above.
- `downloads.rs`: a chat download still tries to fetch the runtime; the comment that says the model "still answers on candle" becomes true only with the feature. A failure there still does not fail the download (the runtime is tried again at first use).
- `ChatError::copy_for_another`, used only by candle's batching, is gated with it.
- Unreachable since R5.4, removed: nothing else. The old Qwen 2.5/3 and SmolLM2 models stay in the catalog because `llama-server` runs them too; the retired Llama 3.2 entries stay usable while downloaded (on `llama-server`).

### D3. MiniLM is not offered without the feature

`local_models::built(e)` is false for a candle-only embedding entry (`Kind::Embedding` and not `served_retrieval`) when the feature is off. `offered` and `list` use it, so Built-in models neither lists nor downloads MiniLM (`download` already refuses what is not offered). `grounding/embeddings.rs → embed_via`'s candle branch is gated; without the feature it returns "MiniLM L6 (embeddings) is not part of this build; choose harrier or another embedding model in Settings.", which library search already turns into keyword results with a note. The window drops the "Built-in (MiniLM)" preset unless `hasFeature('local-models')`.

### D4. The window

`webview.rs → features_script` adds `"local-models"` under the feature; `core/features.ts`'s `Feature` type gains it. Only `settings/models.ts`'s embedding presets read it: the chat models and Built-in models lists come from the backend, already filtered (D2, D3). Dictation and the Whisper models need no change.

### D5. CI: no new pass

R8.8 added one clippy pass with `cortex/media-extra`. Features are additive and independent, so the same pass now enables both: `--features cortex/test-utils,cortex/media-extra,cortex/local-models`. That is still one check build of the `cortex` crate, so `local-models` adds no CI pass. A `local` output of the `changes` job, true when `chat/models/local_models*` or `chat/grounding/embeddings*` change, runs `cargo test -p cortex --features cortex/test-utils,cortex/local-models --lib -- local_models embeddings build_features` only then.

### D6. What it saves

The dependency graph does not change (D1). The saving is the gated code (about 1 900 lines: generation 548, batched Qwen 2 342, the candle endpoint ~240, MiniLM 119, and their tests) and the machine code the linker no longer keeps (quantized Llama/Qwen 3, BERT, the candle endpoint). Measured on Linux (debug build, stripped): 196.0 MB without the feature, 199.7 MB with it (−3.7 MB, −1.9 %); `cargo tree` lists 916 packages either way. Recorded in `track.md`.

### D7. Layers, platforms and safety

All new and moved modules stay in layer 1 (`chat/models`); `check-layers.py` is unchanged. Linux, macOS and Windows behave alike: the feature only removes code. No new command, network call, process, file access or setting; nothing runs commands or lets a model act. The loopback candle endpoint is no longer opened in the default build.

## Risks / Trade-offs

- A computer where `llama-server` cannot run (no Vulkan and no CPU build for its platform) loses built-in chat in the default build. Mitigation: the CPU build of `llama-server` is fetched on every supported platform, Ollama and LM Studio remain, and a build can enable `local-models`.
- A user who chose MiniLM gets keyword search until they pick harrier. No users yet (no migrations rule).

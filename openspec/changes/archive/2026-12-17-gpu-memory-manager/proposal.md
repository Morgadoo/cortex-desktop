# Proposal: gpu-memory-manager

## Why

Roadmap phase **R5 (Modelos)**, package R5.5, a prerequisite of R7 (Voz). Report 05 §6.4: the owner's RTX 500 has 3 789 MiB usable; Rápido takes 3.5 GB (measured), local voice ~2.7 GB, so they do not fit together. The report's rule: **one owner of the graphics card at a time**, kept by a small memory manager in Cortex that adds up what each component asked for and unloads before loading. Decision **C5** and the canonical vision ("Um dono da placa gráfica de cada vez") confirm it: in voice mode the card goes to transcription and the fast conversation model, and Rápido moves to the processor. Report 05 §6.2: when a device fails to load (driver, out of memory), Cortex tries the next in the chain (the processor) and shows a discreet notice.

R5.2 put the built-in chat models on a managed `llama-server` (one process, one model). Nothing yet stops R5.6's embedding and reranker servers, R5.7's Decisor (Laya) or R7's voice models from loading on a card the chat model already fills, and a server that runs out of card memory crashes five times before giving up.

## What Changes

- **A GPU memory manager** (`local_models/gpu.rs`) with a small API for every component that loads a model: `load(request, loader)` with the owner (chat, embedding, reranker, Decisor, speech-to-text, voice conversation), the model and its estimated card memory; `pin(owner)` while it is answering; `release(owner)` when it stops by itself. Requests are taken one at a time. Before a model goes on the card, the manager unloads the current holders it would not fit beside, lowest rank first; small models share the card when they fit. A holder that is pinned (a chat turn in progress) is never unloaded; a holder of a higher rank is not unloaded for a lower one (voice above chat, chat above the Decisor and the search models). When the model cannot go on the card, it is placed on the processor.
- **Free card memory** read from the system where it can be: `/sys/class/drm/card*/device/mem_info_vram_{total,used}` (AMD on Linux) and `nvidia-smi` (NVIDIA on Linux and Windows). Where it cannot (macOS, Intel), the rule is applied strictly: nothing shares the card. Sizes are estimates from the catalogue (weights, a 32K context, buffers, the projector when present).
- **The chat sidecar goes through it.** Starting or switching the built-in chat model asks the manager first; the server is started on the card or, with `--device none`, on the processor. A server whose output says it ran out of card memory is not restarted five times: it fails at once, and the manager loads the model again on the processor.
- **The person is told** in the conversation, once per load, when the answer runs on the processor because the card had no room: one sentence, in five languages. A chat that asks for a different built-in model while another chat is still answering with the current one gets a clear error instead of stopping that answer.
- A chat turn on a built-in model pins the chat model until the turn ends.

## Capabilities

### New Capabilities

- `models/gpu-memory`: one owner of the graphics card at a time, ranks and pinning, sharing when models fit, serialised loads, the processor as the fallback, and what the person is told.

### Modified Capabilities

None in `openspec/specs/`. The `models/local-runtime` capability of `llama-server-sidecar` (not archived yet) is extended by this change's design, not rewritten.

## Impact

- New `src-tauri/src/chat/models/local_models/gpu.rs` (the manager and the probe) and `gpu/tests.rs`.
- `local_models.rs`: `LocalModels` holds the manager (no new static); `gpu()` for the other packages; `turn_hold`.
- `local_models/sidecar.rs`: a placement per start (`--device none --n-gpu-layers 0` on the processor); out of memory gives up at once.
- `local_models/server.rs::connect`: the sidecar through the manager.
- `local_models/downloads.rs`: deleting the running model releases its slot.
- `turn/engine.rs` and `turn/engine/steps.rs`: a turn holds the pin and shows the notice.
- `tests/fixtures/fake-llama-server.py`: can run out of card memory.
- `webview/pages/app/chat/transcript.ts` (the two sentences, so the catalogue translates them), `src-tauri/i18n/*.json`.

## Out of scope

- Hardware detection, the device chain beyond "card, else processor", the start-up test and the settings screen (R5.3); per-profile measured sizes and the hardware catalogue (R5.4); moving to a smaller model on failure (the report's chain goes to the processor; the backup model of Providers still covers a failure on the processor).
- Calling the manager from the embedding, reranker, Decisor and voice code: those packages (R5.6, R5.7, R7) call this API.
- The candle runtime: it runs on the processor only and does not touch the card.
- Data migrations: none (rule "Sem migrações").

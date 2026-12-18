## Why

Roadmap phase **R5 (Modelos)**, package R5.11, from the canonical vision §3 ("Decisor: Laya local primeiro, Kev-4B para dúvidas, Haiku 5.5 na cloud"), report 05 §4.4–§4.5 and the "Cânone §3" row of `docs/reports/DECISOES.md`. R5.7 shipped the Decisor with a stand-in local tier: whatever generative chat model the app happens to serve, read through a grammar and first-token log probabilities. The canon names a real decision model, Laya, for that tier.

Laya was checked against current sources on 2026-12-17:

- `convaiinnovations/laya-multilingual` (Hugging Face): a non-autoregressive decision model, mmBERT-base encoder with a decision head, 322M parameters, 100+ languages including Portuguese, **Apache-2.0** ("free for any use").
- `ggml-org/Laya-GGUF` @ `83d83a17`: the official llama.cpp conversion, `Laya-Q8_0.gguf`, 449,397,728 bytes, SHA-256 `ac6a51fd…`.
- llama.cpp PR #29818 (merged 2026-10-02, commit `a4cb4c61`) added `POST /v1/systemone` for laya, julia-1, lev, openjev and kev. The `llama-server` Cortex pins (b13382, 2026-12-16) is 2,021 commits after it. No `ort` or candle is needed.
- Kev-4B (`jaredpalmer/kev-4b`, `ggml-org/Kev-4B-GGUF`): Apache-2.0, Qwen3.5-4B with a LoRA and decision head, 3.03 GB at Q4_K_M, same endpoint, **English only**. Measured here as a candidate for the "doubts" tier; not shipped by this change (see design D7).

## What Changes

- Laya multilingual joins the built-in model catalogue as a new kind, **Decision**, pinned by revision, SHA-256 and size, downloadable from Built-in models like the retrieval models.
- The Decisor's local tier gains a second reader: `/v1/systemone` on a `llama-server` of its own that serves Laya on the processor. The R5.7 reader (grammar and first-token log probabilities on the chat model already served) stays, as the default and as Laya's fallback.
- An advanced setting **"Modelo do Decisor"** (per computer): the local chat model (default, R5.7's reader), Laya ("faster, less accurate"), or off (no local tier). In five languages. The default follows the measurement (design D9): Laya and a Laya-first cascade were both right less often than R5.7's reader.
- The local tier refuses any address that is not on this computer, so with Privado (#135) on no decision text can leave through it.
- A labelled test set of decisions and an ignored measuring test that compares Laya with R5.7's reader on it; the results go to `docs/modelos-locais-medicoes.md`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `models/decisor`: the local tier prefers a native decision model on `/v1/systemone`, keeps the generative reader as its fallback, follows a per-computer setting and only talks to this computer.
- `models/local-catalog`: the catalogue has a decision model, pinned like the others.

## Impact

- `src-tauri/src/chat/models/decisor/` (`local.rs`, new `systemone.rs`, tests, the test set and its measuring test).
- `src-tauri/src/chat/models/local_models/` (`catalog.rs`, `sidecar.rs` mode, `local_models.rs` the Decisor's server, `device.rs` the stored choice, `downloads.rs`).
- One command (`chat_set_decisor_model`), one advanced card in Settings → Modelo, the Decision heading in Built-in models; new strings in five languages; generated types.
- Callers of the Decisor (routing, approvals, the agent wizard) are unchanged: they already build the tier through `SidecarSource`.
- Platforms: Linux, macOS and Windows alike; the Decisor's server is the same `llama-server` binary, on the processor.

## Out of scope

- Kev-4B or lev as a "doubts" tier, and `score`/`noul` question types.
- Fine-tuning Laya on the decision log (report 05 §4.5 c), and Laya's own conformal sets.
- Downloading Laya without the person asking: it is offered, not fetched (local-first: no network call the user did not set up).
- Wiring new callers (voice R7.6, R9).

## Why

Roadmap phase **R5 (Modelos)**, package R5.1, from report 05 §9 point 6 and §5.4, and decisions A8 and C4. The speeds of the candidate local models were measured on the owner's PC (P3, PR #24), but the numbers live only inside report 05, the default local models are still chosen by size alone, and the European Portuguese blind test that decision C4 asks for has no kit. Only the owner can judge that test, so this change prepares it and sets provisional defaults rather than picking a winner.

A second gap from R0 (track.md): models served by an OpenAI-compatible gateway (`openai/claude-sonnet-5-5` through the owner's gateway) are not in the model catalog under that vendor, so the app treats them as models that cannot reason. The thinking level is hidden and Inteligente never asks them to think.

## What Changes

- A table of the measured speeds in `docs/` (model, size, quantisation, tokens/s, RAM/VRAM, context, source), with gaps marked as not measured.
- A blind European Portuguese test kit in `scripts/pt-pt-test/`: about 16 short prompts, a script that runs each candidate through any OpenAI-compatible endpoint, a shuffled and anonymised answer sheet with its key kept apart, a scorer, and a README in Portuguese for the owner. Nothing runs or downloads by itself.
- Provisional Privado defaults per profile in one place in `local_models.rs` (Rápido Qwen3.5-4B, Equilibrado Qwen3.5-9B, Inteligente Gemma 4 26B-A4B), marked provisional until C4. With Privado on, a profile prefers an installed model that matches its default before falling back to the size rule.
- A model that a gateway serves under an OpenAI-compatible vendor takes its maker's catalog entry (reasoning, tools, context, name) when the vendor's own catalog does not list it.
- track.md: C4 waits for the owner, with the kit's path.
- **Added 2026-12-17:** the owner delegated C4. An automated blind test (an LLM judge on the shuffled sheet, plus a count of Brazilian marks, new `markers` command) put Gemma 4 12B and AMALIA-9B ahead of Qwen3.5-9B; Equilibrado on this PC's tier becomes Gemma 4 12B with Qwen3.5-9B as the alternative (design D6), and the defaults stop being provisional.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `models/profiles`: Privado prefers the default models; gateway models reason where their maker's model does.
- `models/local-catalog`: this PC's tier gets Gemma 4 12B for Equilibrado, Qwen3.5-9B as the alternative.

## Impact

- `src-tauri/src/chat/models/local_models.rs` (the defaults, next to `CATALOG`), `profiles.rs` (`pick_local`), `providers.rs` (catalog lookup).
- New `docs/modelos-locais-medicoes.md` and `scripts/pt-pt-test/`.
- No new user-facing strings, no settings change, no new network call: the test script calls only the endpoint the owner passes it.

## Out of scope

- Downloading or running the new models: the built-in runtime cannot load `qwen35` or `gemma4` yet; that is R5.2 (`llama-server` sidecar). Offering them for download per hardware is R5.4.
- Hardware tiers (4, 8, 16 GB), measurements on a 16 GB laptop, and the small-model test (Qwen3.5-2B vs LFM3-1.7B vs Granite 4.2 3B) from §9 point 6: they need machines and downloads this change does not have.
- Reasoning levels per model in the picker (the picker shows only whether a model reasons).

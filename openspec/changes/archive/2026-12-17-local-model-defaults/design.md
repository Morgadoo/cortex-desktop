## Context

- P3 measured four models with `llama-bench` on the owner's PC (report 05 §5.4). Report 05 §7.3 recommends Rápido = Qwen3.5-4B, Equilibrado = Qwen3.5-9B, Inteligente = Gemma 4 26B-A4B for that PC, and AMALIA-9B as a PT-PT option.
- Decision C4 (default model for European Portuguese: Qwen3.5 · Gemma 4 · AMALIA-9B) recommends a short PT-PT test first. Only the owner can judge it.
- `profiles::pick_local` picks local models by size only (smallest, middle, largest).
- `providers::supports_reasoning` and `custom_model` look up `vendor/id` in rig's built-in catalog. The owner's gateway is the `openai` vendor with a custom base URL; `openai/claude-sonnet-5-5` is not a catalog row, so it counts as not reasoning. rig's OpenAI wire sends a reasoning effort for a model its catalog does not list (it refuses nothing), and the gateway accepted `reasoning_effort` for `claude-haiku-5-5` on both Chat Completions and Responses (checked with three short calls; `high` produced reasoning tokens).
- R5.2 is editing `local_models/server.rs` and `downloads.rs` in parallel.

## Goals / Non-Goals

**Goals:** the measurements in the repo; a kit the owner can run and score blind; provisional defaults in one place; gateway models that reason are treated as such.

**Non-Goals:** choosing the PT-PT winner; downloading or running models; hardware tiers (R5.4); the runtime (R5.2).

## Decisions

### D1. The defaults are data next to `CATALOG`

`local_models.rs` gets `ProfileDefault` (a family such as `qwen3.5` or `gemma4`, and a size in billions) and `provisional_default(profile)`, one exhaustive `match` with the model name in a comment per arm, and a doc comment that says the defaults are provisional until C4 and where the numbers come from. Layer: `chat::models`, the same as `profiles.rs`, which already uses `local_models`.

The models are not added to `CATALOG`: the built-in runtime (candle) cannot load them, and offering a download that cannot run breaks "never promise what the app does not do". R5.4 replaces `CATALOG` with hardware profiles and reads the same defaults.

### D2. Matching an installed model to a default

A local model matches a default when its id, lowercased with `-`, `_`, `:`, `/` and spaces removed, contains the family, and the size `profiles::size` reads from the id equals the default's. This matches `qwen3.5:4b` (Ollama), `Qwen3.5-4B-Q4_K_M` (llama.cpp), `gemma4:26b` and `gemma-4-26b-a4b`, and not `qwen3.5:2b` or `qwen3.5-14b`.

`pick_local` order: the user's choice; then an installed model matching the profile's default; then the size rule as today. The existing scenarios keep passing.

Alternative rejected: exact ids. Each local server names the same model differently.

### D3. Gateway models take their maker's catalog entry

A new `providers::catalog_spec(reference)` returns the catalog row for `vendor/id`; when there is none, the row with the same id at the first of a short list of makers (`anthropic`, `openai`, `gcp.gemini`, `mistral`, `xai`, `deepseek`, `moonshot`, `zai`, `ollama`). `supports_reasoning` and `custom_model` use it. `connect` still connects through the user's vendor, so requests go to the gateway as before; only what the app believes about the model changes.

This covers the models the gateway rule allows: `claude-sonnet-5-5` and `claude-haiku-5-5` (Anthropic rows, effort levels low to max) and `qwen3.8` (Ollama row, reasons). It also gives them their real names and context windows in the picker. No new static: rig's built-in catalog is already one.

Alternative rejected: a hand-written list of gateway ids in Cortex. It would go stale with every new model.

### D4. The test kit

`scripts/pt-pt-test/` (Python 3 standard library only, so it runs anywhere without installing anything):

- `prompts.json`: 16 prompts in five groups (everyday register, formal writing, tu/você, PT-PT vs PT-BR vocabulary, a summary), each with what to look for.
- `ptpt_test.py run --endpoint URL --model ID [--label NAME] [--key-env VAR]`: sends every prompt to `/chat/completions`, temperature 0.3, and writes `answers/<label>.json`. It never starts or downloads a model.
- `ptpt_test.py sheet [--seed N]`: reads every `answers/*.json`, shuffles the candidates per prompt, names them A, B, C…, writes `folha.md` (the sheet, with a score column per answer) and `chave.json` (prompt and letter → model), kept apart.
- `ptpt_test.py score`: reads the filled `folha.md` and `chave.json` and prints the total and average per model.
- `test_ptpt_test.py`: `unittest` with a fake OpenAI-compatible server on 127.0.0.1: `run` records the answers, `sheet` hides model names and is reproducible with a seed, the key maps back, `score` totals per model.
- `README.md` in Portuguese: what to run, how to score (1 to 5 on naturalness of European Portuguese), and where to record the result (DECISOES C4 and track.md).

Answers and the sheet are written to `scripts/pt-pt-test/out/`, ignored by git.

### D5. The measurements table

`docs/modelos-locais-medicoes.md` copies the best configuration per device from report 05 §5.4, with the source (llama.cpp b12977, `llama-bench -p 512 -n 128 -r 3`, 16/12/2026) and "não medido" where nothing was measured (RAM, the context limits beyond 8K and 16K, the models only estimated).

### D6. Closing C4 with an automated blind test (2026-12-17)

The owner delegated C4 and nobody grades by hand, so the test was automated and is recorded as such. Two readings: an LLM judge (claude-sonnet-5-5 through the gateway) grades `folha.md` with the README's 1–5 rubric without the key, twice with different shuffles; and `ptpt_test.py markers` counts Brazilian marks per answer. `run` now saves after each answer and resumes, because a busy computer made single answers time out.

Result (`docs/modelos-locais-medicoes.md`): AMALIA-9B 4.53, Gemma 4 12B 4.50, Qwen3.5-9B 3.91, Qwen3.5-4B 3.31. AMALIA and Gemma are close, but AMALIA reads no images and was not trained for tool calls, and Equilibrado must read images (R5.4), so Gemma 4 12B becomes Equilibrado's default on this PC's tier; Qwen3.5-9B, faster and smaller, is the alternative in "Modelo local de cada perfil" (owner's rule: default plus a setting). Only the 32 GB row changes: on 16 GB, an 8 GB card and Apple 16 GB the 9B stays first, since the 12B would not fit the card or would be slow on a processor alone. Rápido stays Qwen3.5-4B (it was graded but has no PT-PT rival of its size).

## Risks / Trade-offs

- [The defaults are not installable yet] → they only steer the choice among models already on the computer; once R5.2/R5.4 land, they also decide what is offered.
- [A maker's row may not match what the gateway does] → reasoning is only requested where the maker's model reasons, and rig sends nothing the user did not ask for; a gateway that rejects an effort shows the provider's error, as any provider error.
- [Name matching could pick a different finetune of the same family and size] → acceptable for a default; the user's choice always wins.
- [The C4 grades come from a model, not a person] → recorded as automated; the kit stays so the owner can grade the same sheet by hand and change the table if the result differs.
- [Gemma 4 12B is slower than Qwen3.5-9B on this PC (larger, dense)] → Qwen3.5-9B stays one click away as the alternative.

## Platforms

All the code is platform-independent; the kit needs Python 3 (Linux and macOS have it; Windows users install it or run it from WSL). The README says so.

## Follow-ups

- Gemma 4 12B's speed was not measured on this PC; measure it with `llama-bench` and add it to `docs/modelos-locais-medicoes.md`.

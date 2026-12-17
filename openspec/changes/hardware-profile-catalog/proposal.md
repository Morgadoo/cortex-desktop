## Why

Roadmap phase **R5 (Modelos)**, package R5.4, from report 05 §7.2 (the hardware → models table), §3.7 (small models for weak computers, the 4 GB and 8 GB tiers) and §9 phase 2 ("substituir `CATALOG` por perfis …; descarga do *mmproj* com o *Equilibrado*"). Today the built-in runtime offers a flat `CATALOG` of older models (Qwen 2.5, Qwen 3, SmolLM2) that no profile names. R5.1 chose provisional defaults per profile (Qwen3.5-4B, Qwen3.5-9B, Gemma 4 26B-A4B) that are not in the catalogue, R5.3's screen "Este computador consegue correr" judges a provisional ladder, and with "Privado (no computador)" on, nothing tells the person which model this computer should download for each profile.

It also closes three follow-ups in `track.md`:
- R5.2 D8: catalogue entries, with SHA-256 pins, for R5.1's defaults, and a guard so candle is never the fallback for a model it cannot load.
- R5.3: the provisional ladder gives way to the table.
- R5.6: review the source of harrier's GGUF (a community conversion).

## What Changes

- **Catalogue entries for the profile models** (all Apache-2.0, GGUF, Q4_K_M): Qwen3.5 0.8B, 2B, 4B and 9B, Gemma 4 12B and 26B-A4B, MiniCPM5-15B-A2.5B, Qwen3.6-35B-A3B. Each file carries its SHA-256 and byte size read from Hugging Face's file metadata, and the repository revision it was read at; downloads fetch that revision. The models that can be Equilibrado carry their vision projector (`mmproj`). Existing entries get their byte sizes too.
- **The hardware → models table** replaces the flat choice: a tier is read from the detected hardware (4 GB, 8 GB, 16 GB, 32 GB of memory; a graphics card with 8 GB or 16 GB of its own; Apple Silicon with 16, 32 or 64 GB), and each tier names, per profile, the recommended model and the alternatives the report leaves open, plus the context the server starts with. A tier with no model for a profile (Inteligente on 4 and 8 GB) shows "Não disponível neste computador" and uses the cloud with Privado off, as R5.3's screen already says.
- **Equilibrado brings vision**: downloading the Equilibrado model for this computer also fetches its `mmproj`, so images work with no separate model.
- **Privado picks the hardware's model**: with Privado on and no model chosen by hand, each profile uses this computer's table model when it is downloaded (or the same model on a local server), and the screen and the model menu offer to download it (asking first above 5 GB). It runs on the managed `llama-server` with the tier's context.
- **Candle guard**: the new models run only on `llama-server`; where that cannot be had they are not listed for chat, and a message names the reason instead of falling back to candle.
- **One new advanced setting** ("Modelo local de cada perfil", owner's rule of 2026-12-17): where the report names two models for a tier (16 GB Inteligente: MiniCPM5-15B-A2.5B or Gemma 4 12B; 32 GB and GPU tiers: Gemma 4 vs Qwen3.6-35B-A3B), the recommended one is used and the alternative can be chosen per profile. Kept per computer, beside the device choice.
- **R5.3's screen** judges the table's model for each profile instead of the provisional ladder, and shows its download size with a Download button.
- **harrier stays on `mradermacher/harrier-oss-v1-0.6b-GGUF`**: neither Microsoft nor ggml-org publish a GGUF of it (checked on Hugging Face 2026-12-17); the pin and its revision are recorded.

## Capabilities

### New Capabilities

- `models/local-catalog`: the built-in models catalogue, its pins, the hardware → models table, and how Privado uses it.

### Modified Capabilities

None. The R5.3 capability `models/local-device` is not archived yet; its screen keeps its requirements and is fed by the table.

## Impact

- New `src-tauri/src/chat/models/local_models/catalog.rs` (the entries, moved out of `local_models.rs`, with sizes, revisions, projectors and the llama-only flag) and `local_models/device/table.rs` (tiers, table, picks), with tests.
- Changes in `local_models.rs` (listing, candle guard, context), `downloads.rs` (pinned revision and sizes, the projector), `server.rs` (context, guard), `device.rs` (verdicts from the table, stored hardware and choices), `device/probe.rs`, `profiles.rs` (Privado's pick), two commands in `providers_commands.rs`, one advanced setting in `settings/schema.rs`.
- Interface: `settings/this-computer.ts` and `core/this-computer.ts` (size, download, the advanced choice), the Privado row of the model menu; strings in five languages.
- No new crate, no new process-wide state. Network: only the downloads the person starts, from Hugging Face, as today.

## Out of scope

- Qwen4-35B-A3B (Apple Silicon ≥ 64 GB in §7.2): its Q4 file is split in two and 35 GB; Qwen3.6-35B-A3B takes that cell until the runtime is checked with it.
- MLX builds for Apple Silicon (§7.2 names them; the bundled `llama-server` runs the same GGUF on Metal).
- The embedding and Decisor columns of §7.2 (harrier-270m on weak computers, Laya, Kev-4B): R5.6 and R5.7 own them.
- Fixing the defaults for good: they stay provisional until decision C4 (the owner's blind PT-PT test).
- Downloading or running the multi-GB models in CI or in this change's checks; the `--n-cpu-moe` placement of mixtures (R5.5).
- A quantisation choice (Q4_K_M vs Q5_K_M): the reports fix Q4_K_M for every tier, so it is not offered.

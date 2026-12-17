# Design: hardware-profile-catalog

## Context

`master` at `f5a7c902`:

- `chat/models/local_models.rs` (layer 1) holds `CATALOG`: chat models for candle and `llama-server` (Qwen 2.5 0.5B/1.5B/7B, Qwen 3 4B, SmolLM2), MiniLM, harrier, Qwen3-Reranker and Whisper. A `ModelFile` has a repo, a path, the saved name and a SHA-256 for weights; downloads fetch `resolve/main/<path>` and ask Hugging Face for sizes with a HEAD.
- R5.1 `provisional_default(profile)` (family and size: Qwen3.5-4B, Qwen3.5-9B, Gemma 4 26B-A4B) steers `profiles::pick_local` among models already on this computer. It is provisional until C4.
- R5.2 `sidecar.rs` starts `llama-server` with `--ctx-size 32768` and `--mmproj <dir>/mmproj.gguf` when that file exists; `server::connect` falls back to candle when no binary can be had.
- R5.3 `device.rs` builds the fallback chain, judges each profile against a provisional `ladder` and stores the manual device and the last test in `models/device.json` (local data folder, not synced). Detection runs only when the screen opens or the test runs.
- R5.5 `gpu.rs` places the chat model; R5.6 serves harrier and the reranker on the processor.

Hugging Face file metadata was read on 2026-12-17 through `GET /api/models/<repo>` (the revision) and `GET /api/models/<repo>/tree/<revision>?expand=1` / `POST …/paths-info/<revision>` (size and LFS SHA-256). No model file was downloaded to obtain a pin.

## Goals / Non-Goals

**Goals:** the §7.2 table as tested pure data; every offered file pinned by SHA-256, size and revision; Equilibrado with vision; Privado choosing, offering and running this computer's model; candle never asked to load what it cannot; the report's open choices as one advanced setting.

**Non-Goals:** see the proposal's Out of scope.

## Decisions

### D1. Modules and layers

All in layer 1 (`chat::models`), children of `local_models` so they reach the models root and the sidecar without widening visibility:

- `local_models/catalog.rs`: `Entry`, `ModelFile`, `LlamaChat`, `CATALOG`, `RETIRED`, moved from `local_models.rs` (which was at 617 lines and would pass 800 with the new entries).
- `local_models/device/table.rs`: `Tier`, the table, `tier()`, `Pick`, `picks()`. Pure.
- Commands (layer 3, thin): `chat_download_profile_model`, `chat_set_profile_model` in `providers_commands.rs`.

New items are `pub(crate)` or narrower (the `chat` public-function budget is at ~396).

### D2. The pinned files

Q4_K_M everywhere (report 05 §3, §5.4, §7.3), from the repositories the R5.1 measurements used (Unsloth), except MiniCPM5, whose maker publishes the GGUF. The projector is the F16 `mmproj` (llama.cpp's usual precision; BF16 is slower on some backends, F32 twice the size).

| Entry id | Repo @ revision | File | Bytes | Projector (bytes) |
|---|---|---|---|---|
| `qwen3.5-0.8b` | `unsloth/Qwen3.5-0.8B-GGUF` @ `6ab46149` | `Qwen3.5-0.8B-Q4_K_M.gguf` | 532 517 120 | — |
| `qwen3.5-2b` | `unsloth/Qwen3.5-2B-GGUF` @ `f6d5376b` | `Qwen3.5-2B-Q4_K_M.gguf` | 1 280 835 840 | `mmproj-F16.gguf` (668 227 264) |
| `qwen3.5-4b` | `unsloth/Qwen3.5-4B-GGUF` @ `e87f1764` | `Qwen3.5-4B-Q4_K_M.gguf` | 2 740 937 888 | `mmproj-F16.gguf` (672 423 616) |
| `qwen3.5-9b` | `unsloth/Qwen3.5-9B-GGUF` @ `3885219b` | `Qwen3.5-9B-Q4_K_M.gguf` | 5 680 522 464 | `mmproj-F16.gguf` (918 166 080) |
| `gemma-4-12b` | `unsloth/gemma-4-12b-it-GGUF` @ `fc034cff` | `gemma-4-12b-it-Q4_K_M.gguf` | 7 121 861 440 | `mmproj-F16.gguf` (175 115 840) |
| `gemma-4-26b-a4b` | `unsloth/gemma-4-26B-A4B-it-GGUF` @ `c099eb48` | `gemma-4-26B-A4B-it-UD-Q4_K_M.gguf` | 16 947 541 728 | `mmproj-F16.gguf` (1 193 058 784) |
| `minicpm5-15b-a2.5b` | `openbmb/MiniCPM5-15B-A2.5B-GGUF` @ `b88a7997` | `MiniCPM5-15B-A2.5B-Q4_K_M.gguf` | 9 115 883 936 | — (text only) |
| `qwen3.6-35b-a3b` | `unsloth/Qwen3.6-35B-A3B-GGUF` @ `a483e9e6` | `Qwen3.6-35B-A3B-UD-Q4_K_M.gguf` | 22 134 528 992 | — (never Equilibrado) |

The full revisions and SHA-256 are in `catalog.rs`, one comment per entry naming the repo and revision. The sizes match report 05 §3.1 and the R5.1 measurements (2.74 GB, 5.68 GB, 16.95 GB).

`ModelFile` gains `bytes` (0 for the small JSON files, which have no LFS record) and `revision` (`main` for the entries pinned before, which keep working; the full commit for the new ones). Downloads fetch `resolve/<revision>/<path>`, so a later push to the repository cannot turn a good pin into a refused download; a pinned size also replaces the HEAD request for that file. The existing entries' pins were re-read and match; their sizes are added.

### D3. Tiers and the table

`tier(hw, device)` reads the hardware stored by the last detection and the device in use (R5.3's chain):

1. A dedicated card in use with ≥ 16 GB of its own: `Gpu16`; ≥ 8 GB: `Gpu8`. A smaller card (this PC's 4 GB RTX 500) does not make a tier: the memory does.
2. Apple Silicon: ≥ 56 GB `Apple64`, ≥ 24 GB `Apple32`, ≥ 12 GB `Apple16`; less falls to the memory tiers.
3. Total memory: < 6 GB `Ram4`, < 12 GB `Ram8`, < 24 GB `Ram16`, else `Ram32`. Memory not detected: `Ram8`, the cautious guess.

The bands sit between the nominal sizes because the detected total is less than the label (a "16 GB" laptop reports ~15.3 GB; this PC's 32 GB reports 30).

| Tier | Rápido | Equilibrado (+ visão) | Inteligente (recommended, then alternative) | Context |
|---|---|---|---|---|
| `Ram4` | Qwen3.5-0.8B | Qwen3.5-2B, if it fits | — | 16K |
| `Ram8` | Qwen3.5-2B | Qwen3.5-4B | — | 16K |
| `Ram16` | Qwen3.5-2B | Qwen3.5-9B | MiniCPM5-15B-A2.5B, Gemma 4 12B | 32K |
| `Ram32` | Qwen3.5-4B | Qwen3.5-9B | Gemma 4 26B-A4B, Qwen3.6-35B-A3B | 32K |
| `Gpu8` | Qwen3.5-4B | Qwen3.5-9B | Gemma 4 12B, Qwen3.6-35B-A3B | 32K |
| `Gpu16` | Qwen3.5-4B | Gemma 4 12B | Gemma 4 26B-A4B | 32K |
| `Apple16` | Qwen3.5-2B | Qwen3.5-9B | MiniCPM5-15B-A2.5B, Gemma 4 12B | 32K |
| `Apple32` | Qwen3.5-4B | Gemma 4 12B | Gemma 4 26B-A4B, Qwen3.6-35B-A3B | 32K |
| `Apple64` | Qwen3.5-9B | Gemma 4 26B-A4B | Qwen3.6-35B-A3B | 32K |

The rows are §7.2's, in its order (the first named is the recommended one). Two adjustments, both noted in the table's comment: Qwen4-35B-A3B (`Apple64`) is out of scope, so Qwen3.6-35B-A3B takes its place; §7.2's 16 GB Rápido alternative LFM3-1.7B is not offered, since §3.7 says to check its licence first. `Ram32` is this PC's tier and gives R5.1's provisional defaults (a test ties them), which stay provisional until C4. The 4 GB and 8 GB contexts are smaller so the KV cache leaves room for the system. §3.7 budgets 8K, but the app check showed the chat's instructions and tools alone take about 8.2K tokens (a turn on an 8K server failed with "exceeds the available context"), so 16K is the floor; Qwen3.5's hybrid attention keeps it under 0.5 GB.

Equilibrado always comes with its projector: every Equilibrado cell is a model that has one (a test checks it).

### D4. Verdicts on the screen

`device::verdicts` judges, for each profile, the model the table picks here (the person's alternative when set): fits in memory (the R5.3 rule: file + projector + 0.5 GB ≤ 70% of free memory + a dedicated card's memory), then the speed estimate. There is no ladder down any more: a model that does not fit or is too slow is "Não disponível neste computador", as §3.7 says for 4 GB ("se couber; senão cloud"). For a profile the tier has no model for, the verdict names the smallest model any memory tier gives that profile (MiniCPM5-15B-A2.5B for Inteligente) and the free memory it needs, so the screen keeps saying "precisa de N GB".

`ProfileVerdict` gains the entry id, the download size (with the projector for Equilibrado), whether it is downloaded, and whether the tier offers alternatives.

### D5. Privado

`profiles::resolve` with Privado on uses `pick_private(profile, settings, models, here)`, where `here` is the table's answer for this computer:

1. The person's model for the profile (`settings.local`), as before.
2. `here` unknown (no detection stored and none possible): `pick_local`, unchanged.
3. The tier has no model for the profile: none, so the turn stops with "not available on this computer; turn off Privado to use the cloud".
4. The table's model, when downloaded (`local/<id>`), or the same family and size on a local server (`qwen3.5:4b` on Ollama).
5. Otherwise `pick_local` among what is there, so someone with only an older model keeps a working Privado while the screen offers the download.

`here` comes from the hardware stored in `models/device.json` by the last detection; when none is stored, Privado detects once and stores it (a user action, never at start). `pick_local` and its tests are unchanged. The Decisor's local tier (`decisor/routing.rs`, R5.8) uses `pick_private` with the stored detection only (routing never detects), so it agrees with the profile. `ProfilesView` gains `here`, the table's model per profile with its size and whether it is downloaded, for the model menu's offers; the startup test's model (`local_choice`) is Rápido's `pick_private`.

### D6. Downloading a profile's model

`download_profile(root, profile)` takes the table's entry for the profile and downloads its files, plus the projector for Equilibrado (`mmproj.gguf`, which `llama-server` gets through `--mmproj`). A model already downloaded without its projector (as Rápido somewhere else) gets only the projector. The window asks before more than 5 GB (§7.2). Progress goes through the existing `local-model-progress` event. Downloading from the Built-in models list is unchanged (no projector).

### D7. Candle guard

`LlamaChat` on an entry marks a model only `llama-server` runs (Qwen3.5, Gemma 4, MiniCPM5 and Qwen3.6 architectures; candle's quantized loaders cover Qwen 2/3 and Llama). Where no `llama-server` can be had, `models()` leaves such a model out of the chat list and `connect` refuses it with "needs llama.cpp's server, which could not be had: …" instead of starting candle. The download no longer needs a `tokenizer.json` for them (the GGUF holds it).

### D8. The alternatives as an advanced setting

Owner's rule (2026-12-17): when several options are valid, ship the recommended one and let the person choose. Report §7.2 names two models for some cells. One advanced setting, `local-model-per-profile` ("Modelo local de cada perfil"), in the Model section next to "Dispositivo dos modelos locais": per profile, a choice between "Recomendado: X" and the tier's alternatives; profiles with one option show it without a choice. It is kept per computer in `models/device.json` (`choices`), like the device, because the options depend on the hardware; a stored choice that the current tier does not offer is ignored. Choosing a specific downloaded model for a profile is still the existing "Model profiles" setting (`settings.local`), which wins over the table.

### D9. Storage

`device::Stored` (`models/device.json`) gains `hardware: Option<Hardware>` (the last detection, written by the screen and the test) and `choices: BTreeMap<Profile, String>`. No migration: missing fields default (serde `default`).

### D10. harrier's source (R5.6 follow-up)

Hugging Face was searched on 2026-12-17: Microsoft publishes only the safetensors (`microsoft/harrier-oss-v1-0.6b`), and ggml-org, Unsloth and Microsoft have no GGUF repository of it. The GGUFs are community conversions; `mradermacher/harrier-oss-v1-0.6b-GGUF` is the most downloaded and the Q8_0 that report 05 §6.4 budgets. It stays, now with its revision (`d79decec…`) and size; the SHA-256 pin means a replaced file is refused, not used. To revisit if ggml-org publishes one.

### D11. Approval and sandbox

Nothing here runs a command a model or a person chooses. Downloads are the person's action (a button), from the pinned repository revision, checked against the pinned SHA-256 before use. The server is R5.2's, with fixed arguments; only `--ctx-size` now follows the tier.

### D12. Platforms

The table and the downloads are the same on Linux, macOS and Windows. Apple Silicon has its own tiers (unified memory, Metal); an Intel Mac uses the memory tiers. Detection per platform is R5.3's.

### D13. Testing

- `table` tests with simulated hardware: no GPU at 4, 8, 16 and 32 GB, unknown memory, cards with 4, 8 and 24 GB, Apple at 8, 16, 32 and 64 GB; every cell's model is offered and Equilibrado has a projector; `Ram32` matches `provisional_default`; alternatives and a stale choice.
- Catalogue: every weight file has a SHA-256, a size and a revision; sizes agree with `size_mb`; URLs use the revision; the candle guard.
- Verdicts: the R5.3 tests move from the ladder to the table (same scenarios: 4 GB, 8 GB, no GPU Inteligente not available, needs-GB).
- Privado (fakes): `pick_private` with simulated hardware and fake model lists; a profile download plan (files and projector) and a fake `llama-server` started for the picked model with `--mmproj` and the tier's context.
- Window: `this-computer.test.ts` for size, download offers and the alternatives' options.
- App check on a private Xvfb with a fresh HOME: the screen on this PC, then Privado and the model it offers; at most one model of ≤ 1 GB downloaded and run, then deleted.

## Risks / Trade-offs

- [The table is §7.2's estimate, not measured on 4, 8 or 16 GB computers] → each choice is a row of one table with tests; R5.1's measurements cover only this PC; §9 point 6 (a 16 GB laptop) is still open.
- [Pinned revisions can be deleted upstream] → the download fails with the server's answer; the pin is updated in one place.
- [Stored hardware can be stale (memory added)] → it is refreshed whenever the screen opens or the test runs; the tier uses totals, which change rarely.
- [MiniCPM5 is recommended for 16 GB Inteligente although it does not declare Portuguese] → it is §7.2's first choice and much faster on a processor (2.5B active); Gemma 4 12B is one setting away, and C4 may change it.

App check (task 5.2): the model menu offers a profile's model only when it fits the free memory the last detection found (`HereModel.fits`), so a computer with little free memory is not offered a download that "Este computador consegue correr" already marks as not available.

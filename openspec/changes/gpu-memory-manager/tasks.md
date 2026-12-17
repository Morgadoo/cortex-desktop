# Tasks: gpu-memory-manager

## 1. The manager

- [x] 1.1 `local_models/gpu.rs`: `Owner`, `Placement`, `Request`, `Vram`, `Probe`; the pure `plan` (D3); `GpuMemory::load` (serialised, unload callbacks, processor retry on out of memory), `pin`, `release`, `turn_hold`'s notice; `out_of_memory`; `chat_estimate_mb` (D2, D3, D5, D7)
- [x] 1.2 The system probe: sysfs `mem_info_vram_*` and `nvidia-smi`, parsed by functions the tests feed (D4)
- [x] 1.3 `gpu/tests.rs` with fake sizes, a fake card and fake loaders: two that do not fit → the first unloaded; two that fit share; no eviction while pinned; the owner's own pinned model refused; ranks; no reading → one owner; concurrent loads serialised and the card never exceeded; out of memory → processor, notice once; probe parsing

## 2. The sidecar through it

- [x] 2.1 `sidecar.rs`: placement per start (`--device none --n-gpu-layers 0`), reuse only for the same model and placement, out of memory gives up at once (D6)
- [x] 2.2 `LocalModels` holds the manager; `gpu()`; `server::connect` loads the chat model through it; deleting the running model releases the slot (D1, D6)
- [x] 2.3 Fake server can run out of card memory; sidecar tests: processor arguments; out of memory fails at once; the chat path through the manager falls back to the processor

## 3. The turn

- [x] 3.1 `TurnSteps` holds the turn's pin; the notice in the conversation (D7)
- [x] 3.2 The sentences in `transcript.ts`, `node scripts/ui-strings.mjs`, translations (pt with "tu", es, fr, de, ar), `npm run check:i18n`; a Rust test that the wording matches

## 4. Checks

- [x] 4.1 In the running app on :99 (fresh home, private D-Bus, mock keyring): Qwen 2.5 0.5B (491 MB) and SmolLM2 1.7B (1.06 GB) downloaded from Settings, runtime 76 MB fetched by the app; Rápido then Equilibrado in one chat (the log shows the 0.5B unloaded before SmolLM2 loads, no out of memory); a second chat on Rápido while the first streams a long answer shows the translated refusal and the first answer completes; downloads and home deleted
- [x] 4.2 The checks in CONTRIBUTING.md "Before you push", `LC_ALL=C bash scripts/generate-types.sh --check` and `bash scripts/openspec.sh validate gpu-memory-manager --strict`

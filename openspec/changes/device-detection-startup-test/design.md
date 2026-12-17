## Context

- Report 05 §6.2 designs device choice: detection per operating system, a fallback chain, a startup test (probe model, pp512/tg64, extrapolation by size, ✓ ≥ 15 tok/s, "mais lento" 5–15, ✗ below 5 or when it does not fit), a simple screen and an advanced table. §7.2 gives the memory rule: GGUF + KV (8K) at most 70% of the free memory; dedicated VRAM and RAM add up for offloaded models.
- The canonical view §3: "Automático" by default (dedicated card, integrated card only if the test shows a gain, processor always); manual choice in advanced mode; weak computers: Rápido Qwen3.5-2B (0.8B with 4 GB), Equilibrado Qwen3.5-4B, Inteligente cloud or "Não disponível neste computador".
- R5.2 (merged) runs built-in chat models on a managed `llama-server` (`sidecar.rs`): 127.0.0.1, random port, a key per start, automatic fit; "R5.3 and R5.5 choose the device". `runtime::locate` finds the binary without the network.
- R5.1's `provisional_default` names each profile's default (Qwen3.5-4B, Qwen3.5-9B, Gemma 4 26B-A4B); `profiles::pick_local` chooses the Privado model.
- The basic settings level is fixed at fifteen settings (spec `settings/levels`).
- On the owner's PC `llama-server --list-devices` printed `Vulkan0: Intel(R) Graphics (ARL) (23626 MiB, 20622 MiB free)` and `Vulkan1: NVIDIA RTX 500 Ada Generation Laptop GPU (4094 MiB, 3782 MiB free)` (Vulkan build), `CUDA0: …` (CUDA build) and `(none)` (CPU build). These, `nvidia-smi`, `/proc/meminfo` and `/proc/cpuinfo` from that PC are the test fixtures. `vulkaninfo` is not installed there; its fixture follows the `--summary` format of vulkan-tools 1.3/1.4.

## Goals / Non-Goals

**Goals:** detection that never fails; the §6.2 chain as tested pure logic; a short test behind a trait, real through the sidecar; the screen with "Automático" and the advanced manual choice.

**Non-Goals:** the per-hardware model table (R5.4), the memory manager (R5.5), NPU, the other advanced knobs of §6.2.

## Decisions

### D1. Modules and layer

All in layer 1, `chat::models`, as a child of `local_models` so it reaches the sidecar and the models root without widening their visibility:

- `local_models/device.rs`: the types (`Hardware`, `Gpu`, `Device`, `DeviceChoice`, `TestResult`, `ThisComputer`), the chain, the verdicts, the stored file. Pure apart from `load`/`save`.
- `local_models/device/detect.rs`: the sources. Each is a parser of text (tested with fixtures) plus a reader that runs one fixed command or reads one file, with a 5-second limit, returning `None` on any failure.
- `local_models/device/probe.rs`: the `LocalServer` trait, the test, and the two real servers.
- Commands in `commands/providers_commands.rs` (layer 3), thin.

Every item is `pub(crate)` or narrower.

### D2. Detection sources and merging

| What | Linux | macOS | Windows |
|---|---|---|---|
| Memory | `/proc/meminfo` `MemTotal`, `MemAvailable` | `sysctl -n hw.memsize` (free: not detected) | `GlobalMemoryStatusEx` (`windows` crate, feature added) |
| Processor | `/proc/cpuinfo` `model name`; threads from `available_parallelism`; features from `is_x86_feature_detected!` / NEON on aarch64 | `sysctl -n machdep.cpu.brand_string` | `PROCESSOR_IDENTIFIER` |
| Cards | `/sys/class/drm/card*/device` (`vendor`, `device`, `uevent` slot, `mem_info_vram_total`/`_used` for amdgpu), names from `pci.ids` | Apple Silicon from `hw.optional.arm64` (a Metal device with unified memory) | — |
| All | `nvidia-smi --query-gpu=name,memory.total,memory.free,driver_version --format=csv,noheader,nounits`; `vulkaninfo --summary`; `llama-server --list-devices` when the binary is on this computer | same | same |

The cards are merged by name and maker: sysfs gives the list on Linux; `nvidia-smi` adds NVIDIA memory and driver; `vulkaninfo` adds kind and driver; `--list-devices` adds memory and the device name `llama-server` takes (`Vulkan1`, `CUDA0`). With no sysfs (macOS, Windows), the card list comes from the other sources. Kind: `vulkaninfo`'s device type when known; else NVIDIA and AMD with ≥ 2 GiB VRAM are dedicated, an Intel card at PCI slot `00:02.0` and an AMD card with less VRAM are integrated, the rest unknown. An integrated card's memory is the system's, so it never counts as VRAM. Software renderers (`llvmpipe`) are ignored.

Unknown values are `None` and shown as "não detetado". Detection takes well under a second where the commands exist and is cached for the window's session only by the window itself (it asks again when the screen opens).

Running commands: only fixed programs with fixed arguments (`nvidia-smi`, `vulkaninfo`, `sysctl`, the app's own `llama-server`), no shell, no user input, killed after 5 seconds. They read hardware facts and change nothing, so they need no approval.

### D3. The chain (`device::chain`)

From `Hardware` and whether a CUDA build is present (today never: R5.2 ships Vulkan; the argument keeps §6.2's rule testable):

1. Dedicated NVIDIA cards, most memory first → CUDA, else Vulkan.
2. Other dedicated cards (AMD, Intel Arc) → Vulkan.
3. Apple Silicon → Metal.
4. Integrated cards → Vulkan, marked `needs_gain`.
5. The processor, always last.

The NPU is never in the chain. `device::automatic(chain, failed, measured)` returns the first device not marked failed, skipping a `needs_gain` device unless a test measured it faster than the processor. A manual choice wins when the device is still in the chain; a manual choice that disappeared falls back to automatic.

Each device carries the `llama-server` name when `--list-devices` gave one (matched by card name), else `None` (llama-server's own automatic choice); the processor is `none`.

When the bundled `llama-server` listed its devices, a card it did not list is left out of the chain: it cannot use it (found in the app check: inside a container with no NVIDIA Vulkan driver, `nvidia-smi` sees the RTX 500 but `llama-server` lists only the Intel card, and a test "on the RTX" ran on the Intel card). With no list (no runtime yet), every detected card stays.

### D4. Verdicts per profile

Each profile has a short ladder of candidate models: its R5.1 provisional default, then the smaller ones the canonical view names for weak computers (Rápido 4B → 2B → 0.8B; Equilibrado 9B → 4B; Inteligente Gemma 4 26B-A4B only). Sizes are the Q4_K_M files measured in report 05 (0.53, 1.3, 2.7, 5.7, 17.0 GB); Gemma's speed uses its 4B active parameters. R5.4 replaces the ladder with the hardware table.

Memory available to a device: the processor and an integrated card use the free system memory (`MemAvailable`; when unknown, total minus 6 GB); a dedicated card adds its VRAM to that (llama.cpp offloads what does not fit). A model fits when file + 0.5 GB (KV at 8K) ≤ 70% of it.

For each profile the first candidate that fits is taken. Without a test the verdict is "fits" (`Untested`); with a test, speed = measured × probe size ÷ model active size × 0.8 (the measured value itself for the probe's own size), then ✓ ≥ 15, "mais lento" 5–15, ✗ < 5. When no candidate fits, the verdict is `NotAvailable` with the memory the default needs ((file + 0.5) ÷ 0.7, rounded up), and the screen says that with Privado off the profile uses the cloud.

### D5. The startup test

```rust
pub(crate) trait LocalServer {
    /// Whether `endpoint` can be told which device to use.
    fn picks_device(&self) -> bool;
    /// A ready OpenAI-compatible server (`http://127.0.0.1:<port>/v1`, its key, the model id), on `device` when given.
    async fn endpoint(&self, device: Option<&str>) -> Result<ServerEndpoint, ChatError>;
}
```

`probe::run(server, chain, failed)`: for each device in automatic order (or just once, on the server's own choice, when it cannot pick), get the endpoint and send one non-streaming chat completion: a fixed text of about 512 tokens, `max_tokens` 64, temperature 0. Speed is `timings.predicted_per_second` when the server reports it (llama-server), else completion tokens ÷ wall time. A device whose server fails is recorded as failed with its driver, and the next is tried. When the device measured is an integrated card, the processor is measured too, so "Automático" can decide on the gain. The base URL must be a loopback address; any other is refused before a request is made. Each request has a 120-second limit.

Real servers:
- `SidecarServer`: the Rápido model is a built-in `local/<id>` and `runtime::locate` finds `llama-server` (never downloads). `endpoint` is a load request to the graphics card's manager (R5.5) in the chat model's slot, for that device (`gpu::Request::on`), through `server::serve` like a chat. A chat answering keeps the card (the manager's `BUSY`); a card the manager would put on the processor for lack of room is a failure for that card, never a processor speed put down to it. Picks devices.
- `ConfiguredServer`: the Rápido model is on a local provider (Ollama, llama.cpp, LM Studio) or a built-in model without `llama-server` (candle's endpoint): its base URL and key as the chat would use them. Cannot pick devices.

The model is the one Rápido uses with Privado on (`profiles::local_choice`), so the test runs what the person will run. Without a local model the test is not run and the screen says to download one.

Triggers: the screen's "Fazer o teste" / "Repetir teste", and the Privado switch turning on when no test is stored (`chat_device_test` with `only_if_never_run`). Never at app start. The result is stored with the device name, driver and date; the screen offers "Repetir teste" and says the result is old when the device or driver changed.

### D6. Where the choice is used

One way to pick a device, R5.5's: `device::InUse` is the manager's `gpu::Probe`. Before each load it detects the hardware and returns the device in use (manual choice, else "Automático") as a `gpu::Card`: the card's own memory from the detection (dedicated cards only; an integrated card shares the system's) and `llama-server`'s name for it; `None` when the processor is in use, and the manager then places the model on the processor. The manager hands the loader a `gpu::Target` (placement and card name), and `Sidecar::ensure(…, target)` starts `--device <name>` on a card, `--device none --n-gpu-layers 0` on the processor, and restarts a server on another device. R5.6's search models use the same mechanism: `Request::on(Wanted::Processor)` (no card memory, never unloads another owner, logged only when the placement changes) replaced its `on_processor()`. Because cards the runtime does not list are left out of the chain, the manager's memory reading and the card the work runs on are the same card. Local providers the user runs themselves are not changed.

### D7. Storage

`SettingsFile::plain("models/device.json")` under the local data folder (the parent of the models root): `{ choice, test, failed }`. Per computer on purpose: the settings folder can sync to another computer whose hardware differs. No migration (goal.md).

### D8. The screen

`settings/this-computer.ts` draws one card above "Built-in models" (same basic setting, so the basic count stays fifteen): the title "Este computador consegue correr", three rows (profile, model, verdict), "Onde corre: <device> (automático)", what was detected (memory, cards, processor) in a small list, and "Fazer o teste" / "Repetir teste" with progress text. `core/this-computer.ts` turns the IPC view into rows and labels (pure, unit-tested). The advanced setting `device-for-local-models` draws a select: "Automático" and each device of the chain. Colours and spacing come from the theme tokens only.

## Risks / Trade-offs

- [Heuristic card kind without `vulkaninfo`] → only decides integrated vs dedicated for the chain; the test's gain rule covers a wrong guess for integrated cards, and the manual choice covers the rest.
- [Ladder ≠ R5.4's table] → stated in the code; the screen names the model it judged, so nothing is hidden.
- [`--device` names differ by build] → names come from the same binary's `--list-devices`; an unknown name makes the start fail, which the chain records as failed and moves on.
- [The test downloads nothing, so on a fresh install with no local model it cannot run] → the screen says so and links to the download list below it.

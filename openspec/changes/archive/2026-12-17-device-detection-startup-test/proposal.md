## Why

Roadmap phase **R5 (Modelos)**, package R5.3, from report 05 §6.2 and §9 phase 2b, and the canonical view §3 ("Dispositivo: Automático por defeito … Um teste curto no primeiro arranque diz o que o computador consegue correr"). Cortex detects no hardware today: the built-in runtime (now `llama-server`, R5.2) runs wherever llama.cpp's automatic fit puts it, nobody is told what this computer can run, and the R5 "Feito quando" asks for a screen "Este computador consegue correr", a device chosen by "Automático", and Inteligente saying "Não disponível neste computador" on a computer with no graphics card.

## What Changes

- **Device detection** on Linux, macOS and Windows: total and free memory; each graphics card's maker, name, kind (dedicated or integrated), memory and driver; processor name, threads and features (AVX2, AVX-512, NEON…). Sources: `/proc/meminfo`, `/proc/cpuinfo`, `/sys/class/drm`, `pci.ids`, `nvidia-smi`, `vulkaninfo --summary`, the bundled `llama-server --list-devices`, `sysctl` (macOS) and the Windows memory API. Every source is optional: what none can tell is "não detetado". Detection runs only when the screen opens or the test runs, never at app start.
- **The fallback chain** of report 05 §6.2 as pure logic: NVIDIA (CUDA if that build is present, else Vulkan) → other dedicated cards (Vulkan) → Apple Silicon (Metal) → integrated card (Vulkan, only if the test showed a gain over the processor) → processor, always. The NPU is never chosen. A device that failed to load is skipped until its driver changes.
- **The short startup test**: runs the Rápido profile's local model briefly through the local server (about 512 prompt tokens, 64 generated), measures tokens per second, and estimates the other profiles from it (report 05 §6.2 formula). It runs only when the person asks ("Fazer o teste", "Repetir teste") or the first time "Privado" is turned on; never at app start, never over the network. The server is reached through a small trait (address and key); the managed `llama-server` (R5.2) is the real one, and it can be told which device to use (`--device`).
- **The screen** "Este computador consegue correr" at the top of Settings → Modelo → Built-in models (basic level): what was detected, where models run ("Automático" and the device it chose), and per profile ✓, "✓ (mais lento)", or "Não disponível neste computador" with what it needs and that it uses the cloud with Privado off. A manual device choice is a new advanced setting, "Dispositivo dos modelos locais", behind "Mostrar opções avançadas".
- The chosen device and the last test are kept per computer in the local data folder (`models/device.json`), not in the settings folder that sync copies.

## Capabilities

### New Capabilities

- `models/local-device`: detecting this computer's hardware, choosing the device for local models, the startup test, and the screen that shows what the computer can run.

### Modified Capabilities

None. The basic level keeps its fifteen settings: the screen is drawn inside the existing "Built-in models" setting.

## Impact

- New `src-tauri/src/chat/models/local_models/device.rs` with `device/detect.rs`, `device/probe.rs` and tests; fixtures under `src-tauri/tests/fixtures/device/`.
- Small hooks: `sidecar.rs` (`--device`), `server.rs` (passes the chosen device), `profiles.rs` (the Privado model of a profile), three commands in `providers_commands.rs`, one advanced setting in `settings/schema.rs`.
- Interface: `webview/pages/app/settings/this-computer.ts` (the screen), `core/this-computer.ts` (its pure view model, tested), a call from the Privado switch; strings in five languages.
- No new crate. No network call: the test talks only to a server on 127.0.0.1 and refuses any other address.

## Out of scope

- The hardware → models table that replaces `CATALOG` (R5.4). The screen judges the profiles' provisional defaults (R5.1) with the smaller models the canonical view names for weak computers; R5.4 supplies the real per-hardware models.
- The graphics memory manager, one owner at a time (R5.5); layers, threads, context and KV cache settings of the advanced table in §6.2 (later, with R5.4/R5.5).
- Measuring every device in turn: the test measures the device "Automático" picks and, when that is an integrated card, the processor too.
- NPU use (after R7), DXGI/Metal device APIs (the bundled `llama-server --list-devices` covers Windows and macOS cards).
- Running the test at app start, or downloading anything for it.

# Tasks: device-detection-startup-test

## 1. Detection (Rust)

- [ ] 1.1 `local_models/device/detect.rs`: parsers for `/proc/meminfo`, `/proc/cpuinfo`, the drm folder with `pci.ids` names, `nvidia-smi`, `vulkaninfo --summary`, `llama-server --list-devices`; readers with a 5-second limit that return `None` on failure; macOS `sysctl` and the Windows memory API; merging into `Hardware` (design D2)
- [ ] 1.2 Fixtures under `src-tauri/tests/fixtures/device/` captured on the owner's PC (and the `vulkaninfo` summary format); parser tests

## 2. Chain and verdicts (Rust)

- [ ] 2.1 `local_models/device.rs`: `chain`, `automatic`, manual choice with fallback, failed devices, `llama_device` (design D3, D6)
- [ ] 2.2 Verdicts per profile with the ladder and the memory rule (design D4)
- [ ] 2.3 Tests with simulated hardware: no GPU, 4, 8, 16 and 24 GB of VRAM, an integrated card with and without gain, a failed device, Apple Silicon, CUDA build present; Inteligente not available without a GPU

## 3. Startup test (Rust)

- [ ] 3.1 `local_models/device/probe.rs`: the `LocalServer` trait, `run` (loopback only, timings or tokens ÷ time, next device on failure, processor too after an integrated card) (design D5)
- [ ] 3.2 `SidecarServer` and `ConfiguredServer`; `profiles::local_choice`; `Sidecar::ensure_on` with `--device`, and `server::connect` passing the chosen device (design D5, D6)
- [ ] 3.3 Tests against a fake OpenAI-compatible server: speed from `timings`, from usage and time, a failing device falls through, a non-loopback address is refused; sidecar arguments include `--device`
- [ ] 3.4 Storage `models/device.json` (design D7); commands `chat_this_computer`, `chat_device_test`, `chat_set_local_device`; the ts-rs types

## 4. Interface

- [ ] 4.1 `core/this-computer.ts` (rows and labels from the view) with `this-computer.test.ts`
- [ ] 4.2 `settings/this-computer.ts`: the screen above Built-in models; the advanced setting `device-for-local-models` in the schema and its card; the Privado switch runs the test the first time (design D8)
- [ ] 4.3 `node scripts/ui-strings.mjs`; translations in pt ("tu"), es, fr, de, ar; `npm run check:i18n`

## 5. Checks

- [ ] 5.1 In the running app on :99 (fresh HOME, private D-Bus, Secret Service mock): the screen with this PC's detection, the test run, the advanced choice; screenshots
- [ ] 5.2 The checks in CONTRIBUTING.md "Before you push", `LC_ALL=C bash scripts/generate-types.sh --check` and `bash scripts/openspec.sh validate device-detection-startup-test --strict`; plan row and track.md

# Tasks: decisor-laya

## 1. Catalogue and server

- [ ] 1.1 `Kind::Decision` and the `laya-multilingual` entry in `local_models/catalog.rs`, pinned (D1); its download brings the runtime; the catalogue test covers the new kind
- [ ] 1.2 `sidecar::Mode::DECISION` and the Decisor's sidecar in `LocalModels`: `decisor_server()` (ready, or started in the background with a 10-minute pause after a failure), stopped on shutdown and on delete (D2)
- [ ] 1.3 `Stored.decisor` (`DecisorModel`: laya, generative, off) in `device.rs`, in `ThisComputer` with whether Laya is downloaded, and `chat_set_decisor_model` (D4)

## 2. The local tier

- [ ] 2.1 `LocalEndpoint.api` (`Api::Grammar`, `Api::SystemOne`) and `decisor/systemone.rs`: request and reply by option name (D3)
- [ ] 2.2 `SidecarSource` follows the setting: Laya when ready, else the generative reader; off gives none (D4)
- [ ] 2.3 The loopback check in `LocalTier::guess` (D5)
- [ ] 2.4 Tests against a fake `/v1/systemone`: probabilities in option order; a missing option or an error falls through; tier selection for each setting; fallback when Laya is missing; a remote endpoint gets no request; Privado on gives no cloud tier

## 3. Setting in the window

- [ ] 3.1 Schema entry `decisor-model` (Modelo, advanced, Choice) and the card in `settings/this-computer.ts`; the Decision heading in Built-in models; UI test
- [ ] 3.2 Strings: `node scripts/ui-strings.mjs`, translations in pt (tu), es, fr, de, ar

## 4. Test set and measurement

- [ ] 4.1 `decisor/testset.json` and a test that it is well formed; the `#[ignore]` measuring test (D8)
- [ ] 4.2 Measure Laya, R5.7's reader (Qwen3.5-4B) and Kev-4B on this PC: accuracy, agreement, latency p50/p95, RAM, load; write `docs/modelos-locais-medicoes.md`; delete the downloaded files

## 5. Docs and checks

- [ ] 5.1 `docs/architecture.md` (the Decisor's server), track.md and the plan row R5.11
- [ ] 5.2 Run the checks of CONTRIBUTING.md "Before you push", `LC_ALL=C scripts/generate-types.sh --check` and `bash scripts/openspec.sh validate decisor-laya --strict`

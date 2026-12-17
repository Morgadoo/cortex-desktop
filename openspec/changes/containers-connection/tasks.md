# Tasks: containers-connection

## 1. The crate `cortex-machines`

- [x] 1.1 Crate skeleton, workspace member, `typescript` feature (app and `generate-types.sh`)
- [x] 1.2 `parse.rs`: CLI `version --format json`, socket `/version` and `/info`, failure output (design D1); fixtures captured on the owner's PC and Docker's documented format; tests
- [x] 1.3 `detect.rs`: `Env`, socket and CLI candidates in order, probes with time limits, `podman_prefixes` and `answers` for the workbench (D2, D3); candidate-order tests
- [x] 1.4 `status.rs`: probes + preference → `ContainersStatus` and `NextStep` (D6, D7); mapping tests

## 2. Workbench and computer use

- [x] 2.1 `workbench.rs` takes its candidates and check from the crate, with its `OnceLock` kept (D3)
- [x] 2.2 `Screen` trait and `HostScreen` in `computer.rs`; `run` through `run_on` (D4); existing tests green

## 3. The Ligação

- [x] 3.1 `tools/connectors/containers.rs`: preference file, blocking detection; commands `chat_containers_status`, `chat_containers_set_preference`; generated commands and types
- [x] 3.2 `core/containers.ts` (view model) with `containers.test.ts`; `pages/connections/containers.ts` card in Apps; advanced setting; styles on tokens; catalog entry
- [x] 3.3 `node scripts/ui-strings.mjs`; translations in pt ("tu"), es, fr, de, ar; `npm run check:i18n`

## 4. Checks

- [x] 4.1 App check on a private Xvfb (fresh HOME, private D-Bus, keyring mock): the card's status in the toolbox, the socket path, Verificar; screenshots
- [ ] 4.2 The checks of CONTRIBUTING.md "Before you push" and `bash scripts/openspec.sh validate containers-connection --strict`

# Proposal

## Why

R13.38a is R13 capability work under R6 Agents (Agentes) in `docs/reports/VISAO-CANONICA.md` §6. It applies the repeatable measurement principle in `docs/roadmap-agentes.md` §3.0. On 21 December 2026 the owner approved a separate initial non-interactive suite. Fixed inputs and independent grading let developers compare answers across difficulty levels without a live provider or a subjective judge.

## What Changes

- Add a portable Python standard library developer harness in `e2e/cortex-benchmark/`. Export 18 synthetic JSON tasks across six domains and three levels.
- Grade independently supplied JSON answers offline. Report a boolean for every case, including missing and malformed submissions.
- Ship positive and negative controls for every case, automated tests and a local usage guide.

The broader earlier pilot, interactive runs, model orchestration, credential access, candidate code execution and production integration are out of scope.

## Capabilities

### New Capabilities

- `agents/progressive-benchmark` exports fixed tasks and scores untrusted answers reproducibly.

### Modified Capabilities

None.

## Impact

Only developer fixtures, tooling, tests and documentation under `e2e/cortex-benchmark/` are planned. Linux is the first test platform, with macOS and Windows support. No app, UI, translation, runtime dependency, network or telemetry changes.

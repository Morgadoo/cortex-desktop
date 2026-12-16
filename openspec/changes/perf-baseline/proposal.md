# Proposal: perf-baseline

## Why

Roadmap phase **R1 (Base)**, package R1.1. Report 02 §1.7 and §5.4 (phase 0, "Congelar e medir") say a turn re-reads its state from disk and that streaming redraws the whole screen every frame, but nobody has measured either. R1.2 (`turn-state-cache`) and R1.3 (`incremental-streaming-render`) need numbers to start from and a way to show they improved them; track T3 of the plan needs written limits that later pull requests are checked against.

## What Changes

- A **turn measurement** in Rust: how long preparing a turn takes (choosing the tools and assembling the system prompt) and how many files it reads, recorded on every turn in the app's log at `debug` level and produced as a report by an ignored test that runs a scripted turn over a seeded profile.
- A **render measurement** in the interface, off by default and switched on by a local flag: time spent per animation frame, re-renders of the sidebar and of the main view, and translation work per frame, while a synthetic 20,000-character answer streams through the same event path a real answer takes. No model and no network are involved.
- A **reproduction command** for each measurement, plus a WebDriver journey (`e2e/user-journeys/run.sh perf`) that runs the render measurement in the real app on Linux.
- A new document, **`docs/performance.md`**, holding the method, the baseline numbers (machine, commit, date) and the **performance budget** that R1.2, R1.3 and later phases are held to.

## Capabilities

### New Capabilities

- `performance/measurement`: how Cortex measures turn preparation and streaming render, where the numbers are written, and the budget they are checked against.

### Modified Capabilities

None.

## Impact

- Rust: `src-tauri/src/chat/turn/engine.rs` (timing around `tools_for_turn` and `system_prompt` in `run`), a read counter in `src-tauri/crates/cortex-store` (`at_rest::read` and `settings_file::read_json`), a new ignored test under `src-tauri/src/chat/turn/engine/`.
- Interface: new `webview/pages/app/core/perf.ts` and a corpus generator, hooks in `core/state.ts` (`changed`), `shell/main.ts` (the subscriber) and `core/i18n.ts` (counters only).
- Tooling and docs: `e2e/user-journeys/perf.py` and `run.sh`, `docs/performance.md`, a line in `docs/architecture.md` pointing at it.
- No user-visible change; the render measurement is unreachable unless the flag is set. No network call is added.

## Out of scope

- Fixing anything that is measured: that is R1.2 and R1.3.
- Voice latency (measured by R7.2) and model speed (preparation step P3, report 05).
- Continuous benchmarking in CI: CI runners are too noisy for timing limits; CI only runs the read-count test that R1.2 adds.
- Startup time, memory use and bundle size: worth a budget later, not needed by R1.

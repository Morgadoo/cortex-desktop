## 1. Baselines

- [x] 1.1 Run perf_baseline and the streaming replay; record reads, frame percentiles and sidebar counts.
- [x] 1.2 Measure launch, idle RSS, opening 500 messages and resulting RSS, both 200-item pages and the ten most frequent IPC commands on synthetic data; document the sampling window.
- [x] 1.3 Exercise local search across 1,000 notes and 1,000 chats and benchmark initial and single-edit indexing of 5,000 notes with result assertions.
- [x] 1.4 Record bundle bytes, parse times and release binary size with reproduction commands.

## 2. Analysis and fixes

- [x] 2.1 Inspect startup, rendering, storage, retrieval and IPC; rank ten findings with source lines, spans, risks and expected impact in docs/performance-audit-2026-12.md.
- [x] 2.2 Verify each eligible fix with regression coverage and paired measurements in docs/performance.md and separate commits.
- [x] 2.3 Check the R1 audit and deferred rows, Portuguese log and track.md against measure-plan. Confirm no UI strings changed; translate any additions in all five locales.

## 3. Integration

- [x] 3.1 Run strict OpenSpec validation, generation checks, both requested Rust configurations and all CONTRIBUTING.md “Before you push” checks; record outcomes in the local report.

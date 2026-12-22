# Tasks

## 1. Define the suite

- [x] 1.1 Request review of the R13.38a proposal and confirm the boundary with the earlier pilot before implementation.
- [x] 1.2 Define the versioned manifest, public case schema and answer contract in the developer test layer under `e2e/cortex-benchmark/`.
- [x] 1.3 Author three progressively harder synthetic cases in each of the six design domains. Check all 18 IDs, visible rules, tie breaks and nonempty required masks.

## 2. Export and grade offline

- [x] 2.1 Build the portable Python standard library exporter and test that repeated exports match and exclude answers, controls and verifier internals.
- [x] 2.2 Implement separate bounded JSON ingestion and strict validation. Ensure no execution, submitted file access, app, network, credentials, telemetry or model calls.
- [x] 2.3 Implement independent pixel and voxel reference masks, inclusive per-mask 90% IoU checks and mandatory constraints.
- [x] 2.4 Implement exact typed checks for robot routes, animation samples, aggregates and archived fictional source IDs.
- [x] 2.5 Produce deterministic per-case booleans, safe reason codes and complete domain, level and overall totals even for invalid input.

## 3. Verify and document

- [x] 3.1 Run standard library tests on Linux first. Verify hand-checked positive and negative controls for each case through the normal grader, expecting 18/18 and 0/18.
- [x] 3.2 Test exactly 90%, just below it, a missing mask, a low mask hidden by a high average, forbidden cells and single-value exact-output errors.
- [x] 3.3 Test partial and empty runs, duplicate and unknown keys, wrong versions, invalid types, oversized and malformed JSON, inert commands and path references. Assert fixed totals and private, byte-stable reports.
- [x] 3.4 Repeat export, grading and report comparisons on Linux with paths containing spaces and UTF-8 input. macOS and Windows are deferred by the owner's decision of 22 December 2026 to target Linux only.
- [x] 3.5 Document prerequisites, offline commands, separate solver handoff, schemas, scoring, controls, privacy and limitations in the harness README. Confirm production UI strings are unchanged and no translations are needed.
- [x] 3.6 Run `scripts/openspec.sh validate --all --strict` and review the change for unintended files or sensitive content. Done on the merged branch: 166 items passed, the diff against master adds only the 19 benchmark, spec and documentation files, and its privacy scan and image metadata are clean.
- [x] 3.7 Run all checks listed in CONTRIBUTING.md under “Before you push” and record results and any blockers. Linux: 806 web tests and 9 script tests, generated types and commands, gates, fmt, workspace Clippy and 2,296 Rust tests passed with none failing, plus 11 benchmark tests.

# quality/ci-sherpa-link Specification

## Purpose

Keep the Linux Rust job able to link the native speech libraries after its cache is restored.

## Requirements

### Requirement: Resolve native Sherpa libraries after cache restore
The Linux Rust job SHALL refresh the Sherpa native link path before running Cargo and preserve the workspace tests with default features.

#### Scenario: An incomplete extraction survives cache restore
- **WHEN** the extracted Linux static library directory lacks the Sherpa C API archive
- **THEN** the job invalidates that extraction and lets the locked build script reuse its cached package

#### Scenario: A complete extraction survives cache restore
- **WHEN** the static C API archive is present
- **THEN** the job keeps the extraction and refreshes the build script result for the current checkout

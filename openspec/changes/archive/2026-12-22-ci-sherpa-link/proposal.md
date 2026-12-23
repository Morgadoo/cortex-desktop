## Why

In run 656 on master, the Linux Rust tests could not link the static Sherpa C API. A restored Cargo build script result can refer to a missing native library.

## What Changes

- Refresh Sherpa's native search path after cache restore and discard incomplete Linux static extractions before Cargo runs.

## Capabilities

### New Capabilities

- `quality/ci-sherpa-link`: Linux Rust tests retain default local speech support across cache restores.

## Impact

Only the Linux Rust job changes. Test commands, dependencies and other jobs stay unchanged.

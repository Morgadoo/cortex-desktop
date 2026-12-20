## Why

Developing Cortex through its own app on 19/12, a code task reported that `cargo` was missing in its sandbox. The sandbox looks for rustup only in `~/.cargo` and `~/.rustup`. Anyone who installed rustup with `CARGO_HOME` or `RUSTUP_HOME` gets no Rust in their tasks. So does a home reached through a symlink (`/home` → `/var/home`), because every mount must be its own canonical path.

## What Changes

- The offline task sandbox follows `CARGO_HOME` and `RUSTUP_HOME`, when set to an absolute path, before falling back to the home, the same way rustup reads them.
- The home is canonicalized once before the tool paths are built.
- The mounts stay read-only, and credentials stay hidden.

## Impact

- `src-tauri/crates/cortex-machines/src/task_shell/tools.rs`, with a new test.
- Plan row R3.26.

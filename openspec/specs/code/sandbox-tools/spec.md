# code/sandbox-tools Specification

## Purpose

Make installed Rust toolchains available to offline tasks without exposing the rest of the home directory.

## Requirements

### Requirement: Offline task commands find rustup where it is installed
The offline task sandbox SHALL expose Cargo and the Rust toolchains read-only from `CARGO_HOME` and `RUSTUP_HOME` when they are set to absolute paths. Otherwise it SHALL use `.cargo` and `.rustup` in the home, resolved through symlinks.

#### Scenario: rustup installed outside the home
- **WHEN** `CARGO_HOME` and `RUSTUP_HOME` point outside the home and a code task runs `cargo` offline
- **THEN** the sandbox mounts that Cargo binary and those toolchains read-only, and the command finds them

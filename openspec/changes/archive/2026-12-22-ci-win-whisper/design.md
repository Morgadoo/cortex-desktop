## Decision

Cargo reads `src-tauri/.cargo/config.toml` from both platform checks. In whisper-rs-sys 0.15.0 even an empty `WHISPER_DONT_GENERATE_BINDINGS` selects the bundled file. Remove that key in the Windows runner checkout before Cargo runs. Use the runner's LLVM and Cargo's native x86_64-pc-windows-msvc target. Leave the checked-in default for builders without libclang.

The build script does not track changes to the switch. Give Windows a fresh cache key to avoid reusing copied bindings. No application modules, permissions or user data are involved.

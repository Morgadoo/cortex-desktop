## Why

R0.13, master CI 654, Compile (windows-latest): Whisper layout assertions fail with E0080 (12 vs 16 and 208 vs 216 bytes). The bundled bindings assume 64-bit C longs, while Windows x64 uses 32-bit longs.

## What Changes

Let whisper-rs-sys generate bindings for the native Windows MSVC target in the platform job. Keep both compile checks and all layout assertions.

## Out of scope

Linux, macOS and local defaults, release packaging, dependency upgrades and UI changes.

## Capabilities

### New Capabilities

- `quality/windows-whisper`: native speech bindings in Windows CI.

### Modified Capabilities

None.

## Impact

Only the Windows CI checkout and its Rust cache change.

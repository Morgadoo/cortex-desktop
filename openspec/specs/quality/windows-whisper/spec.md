# quality/windows-whisper Specification

## Purpose

Keep the Whisper bindings used on Windows matching the sizes of the Windows C types.

## Requirements

### Requirement: Native Whisper bindings on Windows
The Windows platform job SHALL generate Whisper bindings for the native MSVC ABI and retain the generated layout assertions.

#### Scenario: Compile on Windows x64
- **WHEN** the Windows runner builds the workspace and checks the self-improvement feature
- **THEN** both checks use native bindings without reusing the previous bundled bindings

#### Scenario: Build without libclang
- **WHEN** a Linux development build uses the repository defaults
- **THEN** Cargo still selects the bundled bindings

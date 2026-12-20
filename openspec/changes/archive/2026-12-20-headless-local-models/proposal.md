## Why

R5.17 (Modelos, V1.3 macOS verification, report 05 §6.1): `-p` exits before window setup registers the folder of installed models. Even with Privado on and the model installed, a local prompt fails.

## What Changes

- Register the same local data folder before command-line dispatch on Linux, macOS and Windows.
- Exercise the real prompt command with the existing fake model server.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `models/profiles`: an installed built-in model can answer a private prompt without a window.

## Impact

Shared startup and an offline CLI regression test. No new settings, strings, network destinations or data formats.

## Out of scope

Changing model selection, downloads, tool permissions or the Privado gate.

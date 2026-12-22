## Why

R7.17 (report 06 §2, owner request): people already running Hex locally want to dictate in Cortex without running a second recognizer.

## What Changes

Offer Hex HTTP in advanced audio settings. Check the local adapter for whisper-1 and submit PCM WAV with a dedicated credential. Keep the default and retired `hex` behavior.

## Out of scope

Launching Hex, automatic discovery, cloud recovery and changing built-in recognition.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `settings/speech-engines`: allow explicit Hex HTTP selection.

## Impact

Shared audio settings and Rust dictation on Linux, macOS and Windows; five translations and a loopback destination.

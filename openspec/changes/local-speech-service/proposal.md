## Why

R7.13, owner measurements of 19 December, “Why”: a warm 14.8-second dictation takes 75 seconds. Repeated speech disappears in live guesses.

## What Changes

Offer an opt-in resident transcription process for Cortex and other local clients, with authenticated batch and streaming input, advanced controls and a real-time benchmark. Cloud hosting and training models are out of scope.

## Capabilities

### New Capabilities
- `models/local-speech-service`: authenticated local recognition and incremental dictation.

### Modified Capabilities

## Impact

Adds a Rust workspace binary using whisper.cpp, a voice client, settings and deployment documentation. Existing in-process recognition remains available.

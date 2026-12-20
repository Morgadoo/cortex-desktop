## Why

R7, report 06 §9.1 and the 19 December microphone report: a provider failure loses the transcript and a silent input looks like working dictation.

## What Changes

Prepare local multilingual Whisper on first dictation, show download progress, offer a microphone picker and recover failed cloud recognition locally. Show speech at the caret, preserve repetitions and replace the toolbar with a waveform, Stop and Send during capture.

## Capabilities

### New Capabilities

- `chat/dictation-feedback`: composer recording, provisional words and local recovery.

### Modified Capabilities

None. Existing built-in models stay available.

## Impact

Linux, Windows and macOS: local catalogue, speech routing, composer, audio settings and translations. Out of scope: continuous voice sessions, Nemotron streaming and storing recordings for retry.

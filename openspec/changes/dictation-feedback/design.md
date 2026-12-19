## Context

The provider default checks model availability before recording. A listed endpoint can still reject the final request; the composer forwards the error without recovery. Only local engines show guesses, capped at 30 seconds. The owner’s specific remote error is unknown.

## Goals / Non-Goals

Make chat dictation usable without credentials. R7.4 Nemotron remains a future continuous session engine; this change uses independent Whisper windows and a final pass. No agent actions or audio files.

## Decisions

- The Tauri release overlay enables `local-models` for packaged installs, including its existing Candle chat fallback and MiniLM. Cargo defaults stay unchanged. Without this feature the hardware tiers use the existing full precision models. The binding ships declarations for machines without libclang.
- Layer 1 models: add optional `whisper-rs` 0.16 (whisper.cpp, CMake/C++ and bindgen) under `local-models` for multilingual GGML Q5 Turbo or Base. Reuse device detection, catalogue, egress gate, app data directory, SHA-256 and progress events. Keep Candle available per R8.7, including multilingual models in builds without native bindings. Use auto detection with Portuguese context for Portuguese UI and respect explicit languages.
- Layer 1 multimedia and layer 3 IPC: local by default, reuse installed weights on provider failure. Never send live guesses to a remote service. Only a user starting dictation triggers preparation; Privado still gates downloads.
- Webview: Web Audio analyser, persisted input preference, silence timeout and a scrolling history with a stationary reduced-motion level. Track the provisional range in the native textarea so wrapping, selection and editing stay native. Stop keeps the final text; only explicit Send submits it.
- Poll local speech once a second with one request in flight. Re-read a short growing audio window, replacing its guess by window identity. Append independent windows even when their words match. Bound decoding by token count, not phrase equality.

## Risks / Trade-offs

First use needs network and disk. Show progress before capture. Slow CPUs can lag; bound concurrent guesses and discard stale results. Window boundaries can split words; final recognition uses the whole recording. Native packaging needs verification on all three platforms.

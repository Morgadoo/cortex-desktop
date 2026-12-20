# Design

## Context

`speech_choice::run` clears Candle on native calls. Sherpa constructs a recognizer for each request and Whisper frees the context after each decode. The composer already routes Send and Enter through finish, but passes all recorded audio to final recognition. The Vulkan probe already includes integrated devices.

## Goals / Non-Goals

Bound repeat work and preserve edits across asynchronous completions on Linux, macOS and Windows. Keep provider recognition and the separate speech service outside the local cache.

## Decisions

- **Models layer:** keep a single resident engine in `LOCAL_MODELS` keyed by installed model and resolved target including ordinal. Serialize loading and decoding, resetting utterance state between calls. Use owned handles with deterministic release. A pool would multiply memory use. Reuse a compatible resolved target before probing again because resident weights reduce reported free memory.
- **Lifetime:** register GPU placement with `gpu.rs`, reserve during load and pin through decoding. Invalidation checks the generation; callbacks must avoid acquiring a lock held by a caller awaiting placement. Check monotonic idle time from completion, with configurable ten-minute default and keep-loaded disabling idle expiry. Eviction still observes manager priority. Invalidate on model removal or replacement.
- **Commands and settings:** `chat_speech_warm` resolves installed catalogue entries through existing local paths on a blocking worker. Publish `speech-model-state` (cold, loading, ready, error, actual device label) and return current state for late subscribers. Advanced settings control startup and expiry. Warming grants no microphone permission, arbitrary file access, command execution or network access.
- **Webview voice and composer layers:** keep PCM offsets for speech boundaries, pending finals and open audio. Use local Silero when installed, otherwise energy detection, with 500 ms of trailing silence and a 15 s cap. Every 500 ms preview the open phrase with greedy decoding, reduced Whisper audio context and no timestamps. Allow one outstanding request; prioritize closed phrases and coalesce previews. Display the common word prefix of consecutive hypotheses as stable. Preserve the full open phrase for final accuracy. Commit by audio range, never matching text, so repeated speech survives. Retain failed ranges for retry. Ignore stale results after cancellation or chat changes.
- **Feedback:** style the provisional range separately from committed draft text, with accessible loading and finishing states and reduced-motion indicators. Wait for pending phrase commits before sending once. Keep hold, tap, auto-send and Escape behavior.
- **Builds:** enable native speech by default, scope Vulkan dependencies and probes to Linux defaults and supply Linux shader build prerequisites in CI and release jobs. Keep CPU fallback on all platforms and lightweight builds available. Use actual runtime capabilities for recommendation and installed selection; preserve explicit choices.

## Risks / Trade-offs

- Slow CPU → skip intermediate previews, measure first visible word and stop-to-final separately, cold and warm.
- Background memory pressure → idle expiry, manager eviction and optional startup loading.
- Existing R7.14 first-use text assumes Whisper → reconcile the hardware-based recommendation when archiving the overlapping changes. Preserve verified downloads only after user action.

# Tasks

## 1. Resident recognition

- [ ] 1.1 Separate native loading from inference and share one engine with Candle dispatch. Count loads across repeated and concurrent requests, model changes and device changes in Rust tests.
- [ ] 1.2 Integrate GPU placement and idle release. Test active pins, idle expiry, stale callbacks, keep-loaded and removal with deterministic time.
- [ ] 1.3 Add settings, warm command and state events. Test cold, loading, ready, failure and retry without network access; verify generated commands and types.

## 2. Device selection and packaging

- [ ] 2.1 Align installed selection and first-use advice. Test GPU including integrated cards, NPU and CPU fallback, explicit choices and Parakeet availability.
- [ ] 2.2 Enable native defaults and Linux Vulkan in development and release. Verify Linux features, lightweight builds and macOS and Windows workflow configuration. Document defaults in R7.15 and check plan numbering.

## 3. Composer

- [ ] 3.1 Connect preload triggers and advanced controls. Test startup opt-out, hover, focus, shortcut, ring states, actual device tooltip and recording during loading.
- [ ] 3.2 Implement pause boundaries, bounded greedy previews and ordered commits. Test slow inference, repetitions, long phrases, failed previews, caret edits, cancellation and final audio ranges.
- [ ] 3.3 Show provisional words and finishing progress. Test Send and Enter submit once, Stop keeps text, and hold, tap, auto-send and provider paths still work.
- [ ] 3.4 Regenerate the catalogue and translate all new strings into pt, es, fr, de and ar. Verify with `npm run check:i18n`.

## 4. Integration

- [ ] 4.1 Record first-word and stop-to-final latency cold and warm on CPU and GPU with a real test WAV if available; document missing fixtures or devices in the report.
- [ ] 4.2 Update the Portuguese plan log and track progress. Run strict OpenSpec, local-model feature checks and all checks in CONTRIBUTING.md under Before you push; record results and blockers in the uncommitted report.

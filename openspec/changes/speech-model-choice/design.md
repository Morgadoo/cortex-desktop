## Context

Master picks the first installed speech entry and stores a built-in model id in `stt.model`. Candle remains available in all builds.

## Goals / Non-Goals

Compare identical samples locally on Linux, Windows and macOS. Leave provider transcription and recording history alone.

## Decisions

- Feature-gate Vulkan, CUDA and OpenVINO. Retry on CPU when acceleration fails; compare devices separately so a fallback does not inflate the list of successes.

- Layer 1 models: gate native CPU engines behind `local-models`, use whisper.cpp and sherpa-onnx, and read only installed catalogue files. A user starts each download through existing verified storage. No shell or model actions.
- Layer 1 multimedia: prefer the installed selection, otherwise rank installed models by RAM. Share language handling between dictation, voice and comparison.
- Webview: use microphone permission and one in-memory take. Run installed ids sequentially through a local-only command. Measure elapsed seconds divided by decoded audio duration. Keep the existing save flow.

## Risks / Trade-offs

Native libraries add build dependencies across platforms. Cold starts affect short phrases; explain timing and keep failures per model.

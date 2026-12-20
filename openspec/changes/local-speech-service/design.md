## Context

The built-in engine uses Candle weights and live.ts repeatedly sends growing WAVs.

## Goals / Non-Goals

Bound repeated work on Linux, Windows and macOS. Leave other providers and model training alone.

## Decisions

Use a window-independent Rust service and a narrow engine adapter for compatible local weights. Advanced settings authorize starting a fixed executable as the current user, without a shell or model-controlled paths. Only the service reads its local model and private credential. The voice UI streams PCM to loopback. Segment boundaries come from audio time; compare adjacent hypotheses by position to retain repetitions. Fall back locally on failure.

## Risks / Trade-offs

GPU toolchains vary; keep CPU as the default. Measure latency using paced synthetic speech and a private real-time replay. Keep Whisper timestamp prediction enabled for live speech so it can stop at the end of a sequence. Use a smaller encoder window than file transcription, with enough padding for short utterances. Check for brief dips within words before finalizing a long phrase. Restrict non-loopback listening to explicit CLI opt-in and document transport risks.

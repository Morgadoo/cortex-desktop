## Context

The app names OpenAI models in three places that matter here: `IMAGE_DEFAULTS` and `SPEECH_DEFAULTS` in `chat/multimedia/media.rs` (the "Your chat providers" path, also used by the image tool and the image studio), and the "OpenAI-compatible server" speech-to-text engine in `chat/multimedia/audio.rs`, which sent `whisper-1` whenever no model was set.

### What the provider says (read on 17/12/2026)

- Deprecations page, <https://developers.openai.com/api/docs/deprecations>:
  - `gpt-image-1`: notice 22/4/2026, shutdown **23/10/2026**, replacement "`gpt-image-2.5-sunburst` or `gpt-image-2.5-flare`".
  - `gpt-image-1-mini`, `gpt-image-1.5`, `gpt-image-1.5-2025-12-16`: notice 2/6/2026, shutdown **1/12/2026**, replacement "`gpt-image-2.6-sunburst` or `gpt-image-2.6-flare`".
  - `dall-e-2`, `dall-e-3`: shut down 12/5/2026 (points to the image generation guide).
  - `whisper-1`, `gpt-4o-transcribe`, `gpt-4o-mini-transcribe` (and `-2025-12-15`), `gpt-4o-transcribe-diarize`: notice 26/8/2026, shutdown **26/2/2027**, replacement "`gpt-live-transcribe` or `gpt-transcribe`".
- <https://developers.openai.com/api/docs/models/gpt-image-2.6-flare>: "Fast image generation", `v1/images/generations` and `v1/images/edits` supported, no deprecation note. <https://developers.openai.com/api/docs/models/gpt-image-2.6-sunburst>: "detailed visual work", same endpoints and token prices.
- <https://developers.openai.com/api/docs/guides/image-generation>: Flare "for fast, high-quality everyday image generation"; responses carry `data[].b64_json`.
- <https://developers.openai.com/api/docs/models/gpt-transcribe>: `v1/audio/transcriptions` supported, $0.0045/min.
- <https://developers.openai.com/api/docs/models/gpt-live-transcribe>: only `v1/realtime/transcription_sessions`; `v1/audio/transcriptions` not supported.

Measured against the owner's gateway on 17/12/2026: `gpt-image-1` is refused ("not supported on /v1/images/generations"); `gpt-image-2.6-flare` and `gpt-image-2.5-flare` are listed but not served ("no auth available"); `/audio/transcriptions` answers 404 for every model. So the requests were checked against a fake server (tests below), not live.

## Goals / Non-Goals

**Goals:** OpenAI images work again with no action from the person; voice input with OpenAI keeps working after 26/2/2027; saved retired names move on their own; local aliases stay.

**Non-Goals:** Realtime transcription, the image studio's options for the new models (`complexity`, SVG, GIF), other providers.

## Decisions

### D1. Successors on the same API

`gpt-transcribe` serves `/audio/transcriptions`, the endpoint rig already calls; `gpt-live-transcribe` needs a Realtime transcription session, so it is not used. Both image successors serve `/images/generations` with the `{model, prompt, size}` body rig sends and answer `b64_json`, so no adapter is needed.

### D2. `gpt-image-2.6-flare`

OpenAI names two families. 2.6 is the newer (the replacement for 1.5, itself newer than 1); Flare is the one it describes as fast and for everyday images, which fits a chat that makes an image on request. Sunburst stays one setting away: the image model is already a choice in Settings → Models (the owner's rule "default plus a setting" is met by the existing field, so no new setting).

### D3. Fill in only where the model is known

Like R7.0's `model_for`: the "OpenAI-compatible server" engine fills in `gpt-transcribe` only at `https://api.openai.com`. On a server on this computer an empty model keeps meaning `whisper-1`, the alias local servers answer to (no change for them). Anywhere else the person names the model; before, `whisper-1` was sent and would fail after 26/2/2027 on most servers.

### D4. Replace where read, never on this computer

A new module `chat/multimedia/successors.rs` (layer 1, `multimedia/`, next to `realtime_speech.rs`) holds the successor names, `is_retired_image`, `is_retired_transcription` and `on_this_computer` (moved from `audio.rs`, which now imports it). `media::image_model` and `media::speech_model` read a saved `openai/<retired>` as `openai/<successor>` unless the OpenAI provider's base URL is on this computer; `audio::load` and `audio::normalize` do the same for the speech-to-text engine, unless its address is on this computer. Not a migration: the value is replaced where it is read and the next save writes it.

Nothing here runs commands, reads files or lets a model act; no approval or sandbox applies. Linux, macOS and Windows behave the same.

## Risks / Trade-offs

- A gateway that does not yet serve `gpt-transcribe` fails voice input where `whisper-1` worked until 26/2/2027 → the person can set another model; the date is ten weeks away.
- A server on the local network (not `localhost`) that uses `whisper-1` as an alias gets `gpt-transcribe` → same rule as R7.0; the person sets the model.

## Follow-ups

- `whisper-1` stays an alias on a server on this computer; a server on the local network that uses the alias gets `gpt-transcribe` and needs the model set by hand.

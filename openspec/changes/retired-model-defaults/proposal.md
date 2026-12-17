## Why

Roadmap phase **R7 (Voz)**, a follow-up of **R7.0** `tts-default-replace` (decision A2 in DECISOES.md, report 06 §1 and §5.2), found while R7.0 checked OpenAI's deprecations page. Two more OpenAI defaults in the app are retired:

- **Images:** `gpt-image-1`, still the image default for the OpenAI provider, was **shut down on 23 October 2026**; `gpt-image-1-mini` and `gpt-image-1.5` followed on 1 December 2026, and `dall-e-2`/`dall-e-3` on 12 May 2026. Today "Criar imagem" with OpenAI and no model chosen fails (the owner's gateway answers "Model gpt-image-1 is not supported on /v1/images/generations").
- **Speech to text:** `whisper-1`, `gpt-4o-transcribe` and `gpt-4o-mini-transcribe` (with their dated snapshots and `-diarize`) shut down on **26 February 2027**. The provider engine defaults to `gpt-4o-mini-transcribe`; the "OpenAI-compatible server" engine sends `whisper-1` whenever no model is set, at any address.

## What Changes

- **Image default:** `openai/gpt-image-2.6-flare` instead of `openai/gpt-image-1`. Same `/images/generations` request; only the name changes.
- **Speech-to-text default:** `openai/gpt-transcribe` for the provider engine, and `gpt-transcribe` for the "OpenAI-compatible server" engine with no model when its address is OpenAI's own. Same `/audio/transcriptions` request.
- **No guessing elsewhere:** with no model set, a server on this computer keeps getting `whisper-1` (the alias Speaches, LocalAI and faster-whisper-server answer to); any other server asks for the model ("Set the speech-to-text model in Settings → Audio."), as R0 did for text-to-speech.
- **Retired names move:** a saved retired image or speech-to-text model is read as its successor and written with the new name on the next save, both in the providers file (`openai/…`) and in the audio settings. Not on a server on this computer, where the old name is an alias.
- Placeholders in Settings → Models and Settings → Audio no longer show retired names.

## Capabilities

### New Capabilities

- `models/media-defaults`: which OpenAI image and speech-to-text models the app uses by default and how retired names are replaced.

### Modified Capabilities

None.

## Impact

- Rust: new `chat/multimedia/successors.rs` (successor names, retired-name tests, `on_this_computer` moved from `audio.rs`); `chat/multimedia/media.rs` (`IMAGE_DEFAULTS`, `SPEECH_DEFAULTS`, saved names); `chat/multimedia/audio.rs` (speech-to-text model and saved names).
- Webview: two placeholders in `settings/models.ts`, one in `settings/audio.ts`; `src-tauri/i18n/*.json`.
- Network: none new. The same provider address, the same endpoints.

## Out of scope

- `gpt-live-transcribe` and Realtime transcription sessions (live transcripts stay on this computer, R7).
- The built-in Whisper (candle, R8.7), Hex, Groq, ElevenLabs and xAI: none is affected.
- Data migration: a retired name is replaced where it is read, not migrated.

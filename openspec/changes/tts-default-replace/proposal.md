## Why

Roadmap phase **R7 (Voz)**, package **R7.0** `tts-default-replace`, from decision A2 (DECISOES.md and its 17/12/2026 note) and report 06 §1 and §5.2. OpenAI shuts down `tts-1`, `tts-1-hd` and `gpt-4o-mini-tts` (both dated snapshots too) on **6 January 2027**. R0 stopped the app from guessing `tts-1` for an OpenAI-compatible server, but nothing replaced it, and the "Your chat providers" engine still defaults to `gpt-4o-mini-tts`, which dies the same day. After that date "Ler em voz alta" with OpenAI fails.

OpenAI names `gpt-realtime-2.1-mini` as the replacement for all of them, and that model is **not** served on `/v1/audio/speech`: it only speaks through the Realtime API (WebSocket). So the replacement is a new transport, not a new model name.

## What Changes

- **New default:** `gpt-realtime-2.1-mini` is the OpenAI text-to-speech default wherever the app picked a model itself: the "Your chat providers" engine (`openai/gpt-realtime-2.1-mini` instead of `openai/gpt-4o-mini-tts`) and the "OpenAI-compatible server" engine when its address is OpenAI's own and no model is set.
- **Realtime speech:** a model whose name starts with `gpt-realtime` is spoken through the Realtime API over a WebSocket: one short session, audio only, 24 kHz PCM wrapped as WAV for the page. Any other model keeps `/audio/speech`.
- **Retired names move:** a saved `tts-1`, `tts-1-hd`, `gpt-4o-mini-tts` or `gpt-4o-mini-tts-*` choice is read as `gpt-realtime-2.1-mini` and rewritten in place on the next save. On a server on this computer (`localhost`, `127.0.0.1`, `[::1]`) the name is kept, because Kokoro-FastAPI, Speaches and LocalAI use `tts-1` as an alias of their own model.
- **pt-PT:** the realtime voice gets instructions to read the text word for word, and, when the interface is in Portuguese, to speak European Portuguese as spoken in Portugal and never Brazilian Portuguese. The default voice is `marin` (OpenAI's recommendation); `fable`, `nova` and `onyx`, which the Realtime API lacks, fall back to it.
- **Advanced option (owner rule, 17/12/2026):** "Voice instructions", an advanced setting that replaces the app's instructions, for someone who wants another accent or style. Empty keeps the default.
- The "Your chat providers" engine honours a chosen voice; the voice lists gain `marin` and `cedar`.

## Capabilities

### New Capabilities

- `models/speech-output`: which text-to-speech model and transport the app uses by default, how retired model names are replaced, and the pt-PT instructions.

### Modified Capabilities

None.

## Impact

- Rust: new `chat/multimedia/realtime_speech.rs`; `chat/multimedia/audio.rs` (defaults, retired names, `instructions` setting), `chat/multimedia/media.rs` (`VOICE_DEFAULTS`, provider path), `chat/commands/voice_commands.rs` (`chat_speak` takes the interface language), `settings/schema.rs` (one advanced setting).
- Webview: `voice/audio.ts` (sends the interface language), `settings/audio.ts` (voice for the provider engine, the advanced card); generated types and settings.
- `src-tauri/i18n/*.json` for the new strings.
- Network: the same OpenAI (or configured gateway) address the person set up, now over `wss://…/realtime` instead of `https://…/audio/speech`, only when they press "Ler em voz alta" or have answers read automatically. No new destination.

## Out of scope

- Streaming speech sentence by sentence, the local pt-PT voice (kokoro_tts_eu_pt) and the rest of R7.
- The speech-to-text defaults (`whisper-1`, `gpt-4o-mini-transcribe`, retired on 26/2/2027) and the image default (`gpt-image-1`, already shut down on 23/10/2026): found while checking, recorded in `track.md` for their own packages.
- xAI (`grok-tts`) and ElevenLabs (`eleven_multilingual_v2`): neither is deprecated.
- Data migration: a retired name is rewritten where it is read, not migrated.

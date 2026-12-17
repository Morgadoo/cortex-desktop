## 1. Realtime speech

- [x] 1.1 New `chat/multimedia/realtime_speech.rs`: `is_realtime`, `instructions`, voice fallback, WAV wrapping, and `speak` over the Realtime WebSocket that waits for `session.updated` (design D1, D2, D4)
- [x] 1.2 Tests against a fake WebSocket server: a completed reading gives a WAV of the deltas; a refused session fails before the text is sent; the request carries the key header, voice, speed clamp and instructions

## 2. Defaults and retired names

- [x] 2.1 `media.rs`: `VOICE_DEFAULTS` to `gpt-realtime-2.1-mini`, retired saved voice model replaced, realtime path with the chosen voice and interface language (design D3, D4)
- [x] 2.2 `audio.rs`: retired names replaced in `load` and `normalize` except on a local server; empty model at OpenAI's address defaults to the new model; realtime path; `instructions` setting; voice lists with `marin` and `cedar` (design D3, D5)
- [x] 2.3 `chat_speak` takes `ui_language`; the page sends `interfaceLanguage()`; regenerate commands and types
- [x] 2.4 Tests: default model name; saved `tts-1` and `gpt-4o-mini-tts` replaced; local alias and own choice kept; pt-PT instructions for a `pt` interface and none for `en`; own instructions replace the accent sentence

## 3. Window and strings

- [x] 3.1 Settings → Audio: voice field for the provider engine; model placeholder without retired names; advanced "Voice instructions" card in the schema (design D5)
- [x] 3.2 `node scripts/ui-strings.mjs` and translations in pt, es, fr, de and ar (pt uses "tu")
- [x] 3.3 Plan row R7.0, `track.md` (and the out-of-scope findings: speech-to-text and image defaults)

## 4. Checks

- [x] 4.1 One short real request through the gateway; app check of "Ler em voz alta" on a private Xvfb with a fresh HOME and the mock keyring
- [x] 4.2 Run the checks in CONTRIBUTING.md "Before you push", `LC_ALL=C scripts/generate-types.sh --check` and `bash scripts/openspec.sh validate tts-default-replace --strict`; all pass

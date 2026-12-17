## Context

"Ler em voz alta" goes through `chat_speak` → `audio::speak` with the engine chosen in Settings → Audio. Two engines reach OpenAI:

- `provider` ("Your chat providers"): `media::speak` with `media::voice_model`, whose default is `openai/gpt-4o-mini-tts`, voice `alloy`.
- `openai` ("OpenAI-compatible server"): rig's `/audio/speech` at the base URL the person typed. Since R0 an empty model is an error ("Set the text-to-speech model"), so nothing is guessed.

Both stop working with OpenAI on 6/1/2027.

### What the provider says (read on 17/12/2026)

- Deprecations page, <https://developers.openai.com/api/docs/deprecations>: notice 1/10/2026, shutdown **6/1/2027** for `tts-1`, `tts-1-hd`, `gpt-4o-mini-tts`, `gpt-4o-mini-tts-2025-03-20` and `gpt-4o-mini-tts-2025-12-15`; the recommended replacement for every one is **`gpt-realtime-2.1-mini`**. Fine-tuned versions follow their base model.
- Model page, <https://developers.openai.com/api/docs/models/gpt-realtime-2.1-mini>: endpoints "Realtime `v1/realtime` Supported", "Speech generation `v1/audio/speech` Not supported", "Chat Completions Not supported". Output: text, audio.
- Text-to-speech guide, <https://developers.openai.com/api/docs/guides/text-to-speech>: "`gpt-realtime-2.1-mini` isn't a supported model for `/v1/audio/speech`"; move through the Realtime API; "Voices are currently optimized for English"; "For best quality, we recommend using `marin` or `cedar`"; `fable`, `nova` and `onyx` are not Realtime voices; accent is controlled by prompt (instructions).
- Realtime conversations guide, <https://developers.openai.com/api/docs/guides/realtime-conversations>: `session.update` with `output_modalities: ["audio"]` and `audio.output.{format: {type: "audio/pcm", rate: 24000}, voice}`; a user `message` item with `input_text`; `response.create` (accepts per-response `instructions`); server events `response.output_audio.delta` (base64 in `delta`), `response.output_audio.done`, `response.done` (`response.status`), `error`. Realtime voices: alloy, ash, ballad, coral, echo, sage, shimmer, verse, marin, cedar.
- Realtime WebSocket guide, <https://developers.openai.com/api/docs/guides/realtime-websocket>: `wss://api.openai.com/v1/realtime?model=…`, header `Authorization: Bearer …`, no beta header.
- Others checked: ElevenLabs models page (<https://elevenlabs.io/docs/models>) does not deprecate `eleven_multilingual_v2`; xAI's voice page (<https://docs.grok.com/developers/model-capabilities/audio/voice>) deprecates nothing. The same OpenAI page retires `whisper-1`, `gpt-4o-transcribe` and `gpt-4o-mini-transcribe` on 26/2/2027 and already shut `gpt-image-1` on 23/10/2026: out of scope here, noted in `track.md`.

Measured against the owner's gateway on 17/12/2026 (one short request each): the WebSocket upgrade at `<gateway>/realtime?model=gpt-realtime-2.1-mini` works; a pt sentence came back verbatim as 24 kHz PCM; `audio.output.speed` 1.25 is accepted and 2.0 is refused ("Expected a value <= 1.5"); and **when `session.update` fails, the model answers the text instead of reading it** (in Brazilian Portuguese). That last point shapes D2.

## Goals / Non-Goals

**Goals:** "Ler em voz alta" keeps working with OpenAI after 6/1/2027 with no action from the person; pt-PT accent when the interface is Portuguese; saved retired names move on their own.

**Non-Goals:** streaming, local voices, speech-to-text, the rest of R7.

## Decisions

### D1. The model decides the transport

`realtime_speech::is_realtime(model)`: a model whose name (after any `vendor/`) starts with `gpt-realtime` goes over the Realtime WebSocket; anything else keeps `/audio/speech`. This works for both engines and for a gateway that proxies the Realtime API (the owner's does). Alternative rejected: a separate "OpenAI Realtime" engine, which would be a second place for the same thing.

### D2. One short Realtime session per reading

New module `chat/multimedia/realtime_speech.rs` (layer 1, `multimedia/`, like `audio.rs`). Steps:

1. Connect to `ws(s)://<base>/realtime?model=<model>` (the base URL's scheme `http`→`ws`, `https`→`wss`; default `https://api.openai.com/v1`) with `Authorization: Bearer <key>`, through `tokio-tungstenite` (already a dependency).
2. Send `session.update` (`type: realtime`, `output_modalities: ["audio"]`, PCM 24 kHz, voice, speed clamped to 0.25–1.5, instructions) and **wait for `session.updated`**; an `error` before it fails the reading. Without this wait a refused session makes the model chat back, as measured.
3. Send the text as a user `message` with `input_text`, then `response.create` repeating the instructions (so they hold even if the session's were changed).
4. Collect `response.output_audio.delta` until `response.done`; `error`, a status other than `completed`, a closed socket or 120 s fail the reading. The PCM is wrapped in a 44-byte WAV header and returned as `audio/wav`.

The key never appears in errors or logs; the log gets only the length of the audio and the model. The provider engine passes the speed from Settings → Audio too (it was ignored before). Approval and sandboxing: nothing new runs or reads files; it is the same call the person already set up, over another transport.

### D3. Defaults and retired names

- `media.rs`: `VOICE_DEFAULTS` gets `("openai", "gpt-realtime-2.1-mini")`. `voice_model` reads a saved `openai/<retired>` as `openai/gpt-realtime-2.1-mini`.
- `audio.rs`, engine `openai`: an empty model at OpenAI's own address (`api.openai.com`) uses `gpt-realtime-2.1-mini`; elsewhere it is still asked for (other servers serve their own models). A saved retired name is replaced unless the server is on this computer, where `tts-1` is an alias for the local model (Kokoro-FastAPI, Speaches, LocalAI). A gateway elsewhere is treated as OpenAI: it forwards to OpenAI, which will refuse the old name.
- Retired names: `tts-1`, `tts-1-hd`, `gpt-4o-mini-tts`, `gpt-4o-mini-tts-*`, and fine-tunes `ft:<one of those>…`. The replacement is applied in `audio::load` and `normalize` (so the next save writes it) and in `voice_model`. Not a migration: the value is rewritten where it is read (goal.md: no migrations yet).

### D4. pt-PT: voice and instructions

- Default realtime voice `marin` (OpenAI's best-quality recommendation; no voice is documented as tuned for Portuguese, and the accent comes from instructions). A chosen voice the Realtime API lacks (`fable`, `nova`, `onyx`, or any unknown name) falls back to `marin`.
- `realtime_speech::instructions(ui_language)`: always "read the text aloud exactly as written, word for word, in its own language; do not answer, comment, translate or add anything". When the interface language is `pt` (or `pt-PT`), add "When the text is in Portuguese, speak European Portuguese as spoken in Portugal (Lisbon accent and pronunciation), never Brazilian Portuguese."
- `chat_speak` gains `ui_language: Option<String>`, sent by the page with `interfaceLanguage()`, as `chat_send` and `chat_draft_agent` already do.
- The `provider` engine now honours the voice chosen in Settings → Audio (the field shows for it), and the voice lists put `marin` and `cedar` first.

### D5. Advanced option: voice instructions (owner rule of 17/12/2026)

The accent is a valid choice with alternatives (someone may want Brazilian Portuguese or a style). Default: the app's instructions (D4). Setting: `tts.instructions` (free text, max 1000 chars), "Voice instructions" in a new advanced card in Settings → Modelo, under "Mostrar opções avançadas". When set, it replaces the accent sentence; the word-for-word rule is always kept, because without it the model answers instead of reading. It applies only to realtime voices; the hint says so.

### D6. Platforms

Pure Rust and the existing TLS stack (`rustls-tls-native-roots`): Linux, macOS and Windows alike.

## Risks / Trade-offs

- **A conversational model reading text:** it may still answer or paraphrase now and then. Mitigated by the word-for-word instructions in session and response and by waiting for `session.updated`; measured verbatim on the test sentence. A local pt-PT voice (rest of R7) removes the dependency.
- **Cost:** Realtime audio output costs 20 USD per million audio tokens (model page), close to `gpt-4o-mini-tts`'s 12 USD; same order, no new destination.
- **Long answers:** one response per reading; the 120 s limit stays as before.
- **A LAN TTS server** (e.g. `http://192.168.1.5:8880/v1`) with a saved `tts-1` would have it replaced; the person types the local model's name again. Rare, and the setting shows the new value.

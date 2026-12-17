## 1. Defaults and retired names

- [x] 1.1 New `chat/multimedia/successors.rs`: successor names, retired-name tests, `on_this_computer` moved from `audio.rs` (design D1, D2, D4)
- [x] 1.2 `media.rs`: `IMAGE_DEFAULTS` to `gpt-image-2.6-flare`, `SPEECH_DEFAULTS` to `gpt-transcribe`; saved retired `openai/…` names read as the successor unless the OpenAI provider is on this computer (D4)
- [x] 1.3 `audio.rs`: speech-to-text model filled in only at OpenAI, `whisper-1` kept on this computer, asked for elsewhere; retired names replaced in `load` and `normalize` except on this computer (D3, D4)
- [x] 1.4 Tests: default names; saved retired names replaced; local alias and own choice kept; empty model per address; image and transcription requests against a fake server

## 2. Window, strings and docs

- [x] 2.1 Placeholders in Settings → Models and Settings → Audio without retired names; `docs/feature-parity.md`
- [x] 2.2 `node scripts/ui-strings.mjs` and the changed strings in pt, es, fr, de and ar
- [x] 2.3 `track.md` row

## 3. Checks

- [x] 3.1 One cheap real request through the gateway (not served: fake server instead); app check on a private Xvfb with a fresh HOME and the mock keyring
- [x] 3.2 Run the checks in CONTRIBUTING.md "Before you push", `LC_ALL=C scripts/generate-types.sh --check` and `bash scripts/openspec.sh validate retired-model-defaults --strict`; all pass

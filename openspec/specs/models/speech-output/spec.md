# models/speech-output Specification

## Purpose

Keeps read-aloud on a text-to-speech model that is still served, with Realtime voices that read word for word and a pt-PT accent for a Portuguese interface.

## Requirements

### Requirement: OpenAI text-to-speech defaults to a model that is still served

When the app picks an OpenAI text-to-speech model itself, it SHALL pick `gpt-realtime-2.1-mini`, the replacement OpenAI names for `tts-1`, `tts-1-hd` and `gpt-4o-mini-tts`. This SHALL hold for the "Your chat providers" engine with no voice model chosen, and for the "OpenAI-compatible server" engine with no model set when its address is OpenAI's own. For any other server with no model set, the app SHALL ask for a model instead of guessing one.

#### Scenario: Provider engine with OpenAI set up

- **WHEN** OpenAI is the only usable provider with text-to-speech and no voice model is chosen
- **THEN** the voice model in use is `openai/gpt-realtime-2.1-mini`

#### Scenario: OpenAI address with no model

- **WHEN** the engine is "OpenAI-compatible server" at `https://api.openai.com/v1` with no model set
- **THEN** reading aloud uses `gpt-realtime-2.1-mini`

#### Scenario: Another server with no model

- **WHEN** the engine is "OpenAI-compatible server" at `http://localhost:8880/v1` with no model set
- **THEN** reading aloud fails with a message asking for the model

### Requirement: Retired model names are replaced where they are read

A saved text-to-speech model named `tts-1`, `tts-1-hd`, `gpt-4o-mini-tts`, a dated `gpt-4o-mini-tts-*` snapshot, or a fine-tune of one of them, SHALL be read as `gpt-realtime-2.1-mini`, and the next save SHALL write the new name. A model the person chose that is not retired SHALL be kept. On a server on this computer (`localhost`, `127.0.0.1`, `[::1]`) the saved name SHALL be kept, because local servers use `tts-1` as an alias of their own model.

#### Scenario: Saved tts-1 at OpenAI

- **WHEN** the audio settings hold engine "OpenAI-compatible server", address `https://api.openai.com/v1` and model `tts-1`
- **THEN** loading them gives model `gpt-realtime-2.1-mini`

#### Scenario: Saved provider voice model

- **WHEN** the providers file holds voice model `openai/gpt-4o-mini-tts`
- **THEN** the voice model in use is `openai/gpt-realtime-2.1-mini`

#### Scenario: Local alias kept

- **WHEN** the audio settings hold address `http://localhost:8880/v1` and model `tts-1`
- **THEN** loading them keeps `tts-1`

#### Scenario: Own choice kept

- **WHEN** the audio settings hold model `kokoro` or `gpt-realtime-2.1`
- **THEN** loading them keeps that model

### Requirement: Realtime models read the text through the Realtime API

A text-to-speech model whose name starts with `gpt-realtime` SHALL be spoken through the Realtime API over a WebSocket at the configured address, with audio as the only output; any other model SHALL keep `/audio/speech`. The app SHALL wait for the session to be accepted before sending the text, SHALL fail the reading on an `error` event, a response that does not complete, a closed connection or 120 seconds, and SHALL return the audio as WAV. The API key SHALL NOT appear in any error or log.

#### Scenario: A reading through a Realtime server

- **WHEN** the voice model is `gpt-realtime-2.1-mini` and the server sends audio deltas and then a completed response
- **THEN** "Ler em voz alta" plays a WAV made of those deltas

#### Scenario: Session refused

- **WHEN** the server answers the session update with an `error` event
- **THEN** the reading fails with that error's message and no text is sent

### Requirement: Realtime voices read word for word with a pt-PT accent for a Portuguese interface

Instructions sent to a realtime voice SHALL tell it to read the text exactly as written, without answering, commenting or translating. When the interface language is Portuguese, they SHALL also tell it to speak European Portuguese as spoken in Portugal and never Brazilian Portuguese.

#### Scenario: Portuguese interface

- **WHEN** the interface language is `pt` and an answer is read with a realtime voice
- **THEN** the instructions ask for European Portuguese from Portugal and not Brazilian Portuguese

#### Scenario: English interface

- **WHEN** the interface language is `en`
- **THEN** the instructions ask for word-for-word reading and say nothing about Portugal

### Requirement: The person can replace the accent instructions

An advanced setting, "Voice instructions", SHALL replace the accent part of a realtime voice's instructions when it is not empty. The word-for-word part SHALL always be sent.

#### Scenario: The person's own instructions

- **WHEN** "Voice instructions" holds "Speak slowly with a Brazilian accent" and the interface is `pt`
- **THEN** the instructions contain the word-for-word rule and that text, and not the Portugal sentence

### Requirement: Realtime voices default to marin

The default realtime voice SHALL be `marin`. A chosen voice the Realtime API does not offer SHALL fall back to `marin`.

#### Scenario: Voice not offered by Realtime

- **WHEN** the chosen voice is `nova`
- **THEN** the realtime reading uses `marin`

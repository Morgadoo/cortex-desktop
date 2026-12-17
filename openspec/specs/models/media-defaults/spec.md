# models/media-defaults Specification

## Purpose

Keeps the default OpenAI image and speech-to-text models to ones that are still served, and replaces retired names where they are read.

## Requirements

### Requirement: OpenAI image and speech-to-text defaults are models that are still served

When the app picks an OpenAI image model itself, it SHALL pick `gpt-image-2.6-flare`. When it picks an OpenAI speech-to-text model itself, it SHALL pick `gpt-transcribe`: for the "Your chat providers" engine, and for the "OpenAI-compatible server" engine with no model set when its address is OpenAI's own. With no model set, a server on this computer (`localhost`, `127.0.0.1`, `[::1]`) SHALL get `whisper-1`, and any other server SHALL make the app ask for the model instead of guessing.

#### Scenario: OpenAI provider makes images

- **WHEN** OpenAI is a usable provider and no image model is chosen
- **THEN** the image model in use is `openai/gpt-image-2.6-flare`

#### Scenario: OpenAI provider transcribes

- **WHEN** OpenAI is a usable provider and no speech model is chosen
- **THEN** the speech model in use is `openai/gpt-transcribe`

#### Scenario: OpenAI address with no model

- **WHEN** the speech-to-text engine is "OpenAI-compatible server" at `https://api.openai.com/v1` with no model set
- **THEN** voice input uses `gpt-transcribe`

#### Scenario: Local server with no model

- **WHEN** the speech-to-text engine is "OpenAI-compatible server" at `http://localhost:8000/v1` with no model set
- **THEN** voice input uses `whisper-1`

#### Scenario: Another server with no model

- **WHEN** the speech-to-text engine is "OpenAI-compatible server" at `https://gateway.example/v1` with no model set
- **THEN** voice input fails with a message asking for the model

### Requirement: Retired image and speech-to-text names are replaced where they are read

A saved retired OpenAI image model (`gpt-image-1`, `gpt-image-1-*`, `gpt-image-1.*`, `dall-e-*`) SHALL be read as `gpt-image-2.6-flare`, and a saved retired speech-to-text model (`whisper-1`, `gpt-4o-transcribe*`, `gpt-4o-mini-transcribe*`) as `gpt-transcribe`; the next save SHALL write the new name. A name that is not retired SHALL be kept, and so SHALL any name on a server on this computer, where `whisper-1` is an alias.

#### Scenario: Saved provider image model

- **WHEN** the providers file holds image model `openai/gpt-image-1`
- **THEN** the image model in use is `openai/gpt-image-2.6-flare`

#### Scenario: Saved whisper-1 at OpenAI

- **WHEN** the audio settings hold engine "OpenAI-compatible server", address `https://api.openai.com/v1` and model `whisper-1`
- **THEN** loading them gives model `gpt-transcribe`

#### Scenario: Local alias kept

- **WHEN** the audio settings hold address `http://localhost:8000/v1` and model `whisper-1`
- **THEN** loading them keeps `whisper-1`

#### Scenario: Own choice kept

- **WHEN** the providers file holds image model `openai/gpt-image-2.6-sunburst`
- **THEN** the image model in use is `openai/gpt-image-2.6-sunburst`

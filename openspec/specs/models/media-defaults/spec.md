# models/media-defaults Specification

## Purpose

Keeps the default OpenAI image and speech-to-text models to ones that are still served, and replaces retired names where they are read.

## Requirements

### Requirement: OpenAI image and speech-to-text defaults are models that are still served

When picking an image model for OpenAI's own API, the app SHALL pick `gpt-image-2.6-flare`, never assuming that default on another server. For OpenAI speech-to-text it SHALL pick `gpt-transcribe` in “Your chat providers” and for an “OpenAI-compatible server” at OpenAI's own address. With no model set in the latter engine, loopback (`localhost`, `127.0.0.1`, `[::1]`) SHALL get `whisper-1`; for any other server the app SHALL ask for the model instead of guessing.

#### Scenario: OpenAI provider makes images

- **WHEN** OpenAI is a usable provider at its own address and no image model is chosen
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

At OpenAI's own endpoint a saved retired image model (`gpt-image-1`, `gpt-image-1-*`, `gpt-image-1.*`, `dall-e-*`) SHALL be read as `gpt-image-2.6-flare`. A saved retired speech-to-text model (`whisper-1`, `gpt-4o-transcribe*`, `gpt-4o-mini-transcribe*`) SHALL be read as `gpt-transcribe`. The next save SHALL write the new name. Non-retired names, names on this computer and explicit image aliases on custom servers SHALL be kept.

#### Scenario: Saved provider image model

- **WHEN** the providers file holds image model `openai/gpt-image-1` for OpenAI's own endpoint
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

#### Scenario: Compatible image alias kept

- **WHEN** the user chooses `openai/gpt-image-1` on `https://gateway.example/team/v1`
- **THEN** the service receives `gpt-image-1` at `/team/v1/images/generations` when generation is requested

### Requirement: Chat compatibility does not grant image generation

The app SHALL NOT infer image support from a custom chat address, a key or a model list. Without an image service, explicit image mode SHALL keep the draft, offer the image setting and send nothing. A missing image endpoint or model SHALL NOT cause automatic resubmission or rerouting. The failure card SHALL explain the problem without exposing raw provider output or reporting a successful creation.

#### Scenario: Only a compatible chat service

- **WHEN** a custom chat service is set up without an explicit image model or local image server
- **THEN** ordinary chat remains available without the generation tool and explicit image mode preserves text and attachments with zero sends

#### Scenario: Replaced server

- **WHEN** a different service replaces the address associated with the selected image model
- **THEN** the previous choice does not authorize sending image descriptions to the new server

#### Scenario: Unsupported operation

- **WHEN** the selected image service returns HTTP 404 or 405 for generation
- **THEN** the card links to image settings, does not blame a missing local file and no further image request is sent in that turn, even for a reworded description

#### Scenario: Local image server with custom chat

- **WHEN** the only configured image service is an enabled local image server
- **THEN** image requests use that local server and not the custom chat endpoint

#### Scenario: Private mode blocks remote generation before dispatch

- **WHEN** Private mode is on and the selected compatible provider or image server points outside this computer
- **THEN** the complete batch is blocked before dispatch and the activity log records one denial for the selected host
- **AND** the denial contains neither the prompt, the endpoint path nor the configured model alias

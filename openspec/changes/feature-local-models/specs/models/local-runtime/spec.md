## MODIFIED Requirements

### Requirement: Built-in chat models run on a managed llama-server
When a built-in chat model (`local/<id>`) is used and the `llama-server` binary is available, the app SHALL start `llama-server` with that model, wait until its health check answers, and send the model's requests to it. Only one model SHALL run at a time: using another model SHALL stop the running server and start one with the new model. When the binary cannot be had, a build with `local-models` SHALL use candle; one without SHALL stop the turn with the reason.

#### Scenario: First message to a built-in model
- **WHEN** the user sends a message to `local/qwen2.5-0.5b` and no server is running
- **THEN** the app starts `llama-server` with that model, waits for `/health` to answer, and the answer streams from it

#### Scenario: Another model
- **WHEN** a server runs `qwen2.5-0.5b` and the user sends a message to `local/qwen2.5-1.5b`
- **THEN** the first server is stopped and a new one runs `qwen2.5-1.5b`

#### Scenario: No binary and no network
- **WHEN** the binary is not bundled, not downloaded, the download fails, and the build has `local-models`
- **THEN** the message is answered by the candle runtime and the failure is logged

#### Scenario: No binary in the default build
- **WHEN** the binary cannot be had, `qwen2.5-0.5b` is downloaded, and the build has no `local-models`
- **THEN** the model is not in the chat list, and a turn that names it stops saying it runs only on llama.cpp's server, with the reason

### Requirement: Tools, vision and a 32K context on llama-server
A built-in chat model running on `llama-server` SHALL be listed with tool support and a 32 768-token context window, SHALL be offered the chat's tools and the normal system prompt, and SHALL be started with a 32 768-token context. When the model's folder has a projector file (`mmproj.gguf`), the server SHALL be started with it so the model can read images.

#### Scenario: A tool call on this computer
- **WHEN** Privado is on, the profile uses a built-in model on `llama-server`, and the user asks for something a tool does
- **THEN** the model is offered the tools and its tool call runs through the usual approval

#### Scenario: The candle fallback
- **WHEN** a built-in chat model runs on candle, in a build with `local-models`
- **THEN** it keeps the short brief, no tools and its 8K window

## ADDED Requirements

### Requirement: Candle's chat engine is a build feature
Candle's chat engine (model loading, generation, its request queue and its loopback endpoint) and the MiniLM embedder SHALL be compiled only when the build enables the Cargo feature `local-models`, which SHALL be off by default. The app SHALL build, pass its lints and pass its tests both with and without the feature, and the window SHALL learn whether the build has it from `window.cortexFeatures`.

#### Scenario: The default build
- **WHEN** the app is built without `local-models`
- **THEN** `window.cortexFeatures` does not name `local-models`, and no candle endpoint is opened for chat

#### Scenario: A build with the feature
- **WHEN** the app is built with `--features local-models`
- **THEN** `window.cortexFeatures` names `local-models`, and an older built-in model answers on candle where `llama-server` cannot be had

### Requirement: Built-in speech-to-text is in every build
Whisper, the "Built-in" speech-to-text engine of the composer's microphone and of dictation, SHALL be compiled into every build, with or without `local-models`, and its models SHALL be offered under Built-in models.

#### Scenario: Dictation in the default build
- **WHEN** the app is built without `local-models` and a Whisper model is downloaded
- **THEN** dictation is offered with the Built-in engine, and recorded speech is transcribed on this computer

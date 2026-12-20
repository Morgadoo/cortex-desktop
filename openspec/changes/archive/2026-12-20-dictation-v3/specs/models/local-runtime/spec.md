## MODIFIED Requirements

### Requirement: Candle's chat engine is a build feature
Candle's chat engine (loading, generation, queue and loopback endpoint) and MiniLM embedder SHALL compile only with `local-models`. Default, development and release builds SHALL enable `local-models` and, on Linux, `stt-vulkan`. The app SHALL build and pass lints and tests with and without `local-models`, exposing enabled features via `window.cortexFeatures`.

#### Scenario: The default build
- **WHEN** the app is built with default features
- **THEN** `window.cortexFeatures` names `local-models` and native speech engines are available

#### Scenario: An explicit lightweight build
- **WHEN** the app is built without `local-models`
- **THEN** `window.cortexFeatures` does not name `local-models`, and no candle endpoint is opened for chat

#### Scenario: A build with the feature
- **WHEN** the app is built with `--features local-models`
- **THEN** `window.cortexFeatures` names `local-models`, and an older built-in model answers on candle where `llama-server` cannot be had

#### Scenario: Linux default build
- **WHEN** the app is built for Linux with default features
- **THEN** native speech and Vulkan support are available without extra feature flags

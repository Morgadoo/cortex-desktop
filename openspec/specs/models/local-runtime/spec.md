# models/local-runtime Specification

## Purpose

Defines the built-in local runtime for chat: the `llama-server` process the app manages, how the app gets its binary, how model files are downloaded and verified, and what built-in chat models can do on it.

## Requirements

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

### Requirement: Only the app can reach the server
The server SHALL listen on 127.0.0.1 only, on a free port chosen at each start, and SHALL require an API key generated at random for each start. The key SHALL be passed to the process in its environment, not in its arguments. The process SHALL NOT inherit any `LLAMA_*` variable from the app's environment, and SHALL run without its web interface and in offline mode.

#### Scenario: Another program on the computer
- **WHEN** another local program sends a chat request to the server's port without the key
- **THEN** the server refuses it

#### Scenario: A new key and port on each start
- **WHEN** the server is restarted
- **THEN** it listens on a newly chosen port with a new key, and the old key is no longer accepted

#### Scenario: The user's environment
- **WHEN** the app was started with `LLAMA_ARG_HOST=0.0.0.0` in its environment
- **THEN** the server still listens on 127.0.0.1 only

### Requirement: The server is supervised and never outlives the app
If the server exits without being asked to, the app SHALL start it again after a back-off that doubles from one second up to thirty seconds, and SHALL give up after five crashes in a row, reporting the server's last output. The app SHALL stop the server when it exits; on Linux the server SHALL also be killed when the app is killed.

#### Scenario: A crash
- **WHEN** the server process dies while the app is running
- **THEN** after one second a new server is running and answering its health check

#### Scenario: Crashing again and again
- **WHEN** the server dies five times in a row without staying up a minute
- **THEN** the app stops restarting it and the next request shows the server's last output as the error

#### Scenario: Quitting the app
- **WHEN** the user quits Cortex
- **THEN** no `llama-server` process started by Cortex is left running

### Requirement: Tools, vision and a 32K context on llama-server
A built-in chat model running on `llama-server` SHALL be listed with tool support and a 32 768-token context window, SHALL be offered the chat's tools and the normal system prompt, and SHALL be started with a 32 768-token context. When the model's folder has a projector file (`mmproj.gguf`), the server SHALL be started with it so the model can read images.

#### Scenario: A tool call on this computer
- **WHEN** Privado is on, the profile uses a built-in model on `llama-server`, and the user asks for something a tool does
- **THEN** the model is offered the tools and its tool call runs through the usual approval

#### Scenario: The candle fallback
- **WHEN** a built-in chat model runs on candle, in a build with `local-models`
- **THEN** it keeps the short brief, no tools and its 8K window

### Requirement: Every package includes the binary
Every package of Cortex (the Flatpak, the `.deb`, the `.rpm`, the AppImage, the Windows installers and the macOS app) SHALL include the pinned build of `llama-server` and its libraries: the Vulkan build on Linux and Windows, the Metal build on Apple silicon, and, on Intel Macs, which the pinned release has no build for, `llama-server` built from the pinned commit. The app SHALL use its bundled copy before any downloaded one.

#### Scenario: The Flatpak
- **WHEN** Cortex runs from the Flatpak
- **THEN** it uses the bundled binary and downloads none

#### Scenario: A fresh install with no network
- **WHEN** Cortex is installed from a `.deb`, an AppImage, a Windows installer or a macOS app on a computer with no network, a built-in chat model is in its models folder, and Privado is on
- **THEN** the first message starts the bundled `llama-server` and is answered, and no request goes to GitHub

### Requirement: Without a bundled binary it comes from a pinned, verified release
When the app has no bundled binary (a development build, or an install whose folder was removed), the app SHALL download the pinned llama.cpp release for its platform, only from `https://github.com/ggml-org/llama.cpp/releases/download/<pinned tag>/<pinned asset>`, and only when the user downloads a built-in chat model or sends a message to one. It SHALL refuse the archive unless its SHA-256 matches the pinned value, and SHALL make no network call for the runtime at start-up.

#### Scenario: Start-up
- **WHEN** the app starts
- **THEN** it makes no request to GitHub

#### Scenario: A tampered archive
- **WHEN** the downloaded archive's SHA-256 differs from the pinned value
- **THEN** the archive is deleted, nothing is unpacked, and the error says the file did not match

#### Scenario: A development build
- **WHEN** a build made with a plain `tauri build` or `cargo build` runs a built-in model for the first time
- **THEN** it downloads the pinned release once, verifies it and uses it from then on

### Requirement: Model downloads resume and are verified
A model download SHALL resume an interrupted file from where it stopped when the server supports ranges, and SHALL check every weight file against its pinned SHA-256. A file that does not match SHALL be deleted and the download SHALL fail with a message that says so. Cancelling SHALL keep the partial file so the next download resumes it.

#### Scenario: A cut connection
- **WHEN** a 500 MB download stops at 300 MB and the user downloads the model again
- **THEN** the download asks for the bytes from 300 MB on and finishes with a verified file

#### Scenario: A bad file
- **WHEN** a downloaded weight file's SHA-256 differs from the catalogue's
- **THEN** the file is deleted, the model is not marked installed, and the user sees that the file did not match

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

### Requirement: Built-in speech-to-text is in every build
Whisper, the "Built-in" speech-to-text engine of the composer's microphone and of dictation, SHALL be compiled into every build, with or without `local-models`, and its models SHALL be offered under Built-in models.

#### Scenario: Dictation in the default build
- **WHEN** the app is built without `local-models` and a Whisper model is downloaded
- **THEN** dictation is offered with the Built-in engine, and recorded speech is transcribed on this computer

### Requirement: One pin for every build of llama-server
The tag, the archives' checksums and the commit SHALL be pinned in one file, which the app's fallback download, the release build and the Flatpak manifest share. The release build SHALL refuse a prebuilt archive unless its SHA-256 matches the pin, and a source build unless its commit matches. llama.cpp's MIT licence SHALL be listed in the third-party notices, which every package SHALL include.

#### Scenario: A tampered archive at build time
- **WHEN** the release build downloads an archive whose SHA-256 differs from the pin
- **THEN** the archive is deleted and the build stops with the checksum in the error

#### Scenario: A new llama.cpp version
- **WHEN** a maintainer changes the pinned tag in the pin file but not in the Flatpak manifest
- **THEN** a test fails, naming the Flatpak's archive that no longer matches

#### Scenario: The licences in a package
- **WHEN** a person opens the folder of an installed Cortex
- **THEN** it holds `THIRD-PARTY-NOTICES.md`, which names llama.cpp and its MIT licence, and llama.cpp's own licence file beside the server

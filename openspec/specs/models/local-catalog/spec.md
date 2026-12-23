# models/local-catalog Specification

## Purpose

Which local model each profile uses on each kind of computer, with every model file pinned by hash and revision.

## Requirements

### Requirement: Every built-in model file is pinned
Each weight file the built-in runtime downloads SHALL be listed with its SHA-256 and byte size, read from Hugging Face's file metadata, and with the repository revision they were read at; a download SHALL fetch that revision and SHALL refuse a file whose SHA-256 differs.

#### Scenario: A pinned download
- **WHEN** the person downloads Qwen3.5-4B
- **THEN** the file comes from `unsloth/Qwen3.5-4B-GGUF` at the pinned revision, and it is kept only if its SHA-256 matches the pin

#### Scenario: A catalogue entry without a pin
- **WHEN** a weight file in the catalogue has no SHA-256 or no size
- **THEN** the catalogue test fails

### Requirement: A hardware tier chooses each profile's local model
The app SHALL read a tier from the detected hardware (4, 8, 16 or 32 GB of memory; a graphics card with 8 or 16 GB of its own; Apple Silicon with 16, 32 or 64 GB) and SHALL map each tier and profile (Rápido, Equilibrado, Inteligente) to one recommended model, its quantisation, its context and, for Equilibrado, its vision projector. A tier with no model for a profile SHALL show that profile as "Não disponível neste computador", using the cloud when Privado is off.

#### Scenario: No graphics card, 8 GB
- **WHEN** the computer has 8 GB of memory and no graphics card
- **THEN** Rápido is Qwen3.5-2B, Equilibrado is Qwen3.5-4B with its projector, and Inteligente is not available on this computer

#### Scenario: 4 GB
- **WHEN** the computer has 4 GB of memory
- **THEN** Rápido is Qwen3.5-0.8B, Equilibrado is Qwen3.5-2B when it fits in the free memory, and Inteligente is not available on this computer

#### Scenario: This PC
- **WHEN** the computer has 30 GB of memory and a 4 GB graphics card
- **THEN** the profiles get Qwen3.5-4B, Gemma 4 12B and Gemma 4 26B-A4B, the defaults of R5.1 and decision C4, and Qwen3.5-9B is Equilibrado's alternative

#### Scenario: A graphics card with 8 GB
- **WHEN** the device in use is a graphics card with 8 GB of its own memory
- **THEN** Rápido is Qwen3.5-4B, Equilibrado Qwen3.5-9B and Inteligente Gemma 4 12B

### Requirement: Equilibrado brings vision
Downloading the Equilibrado model for this computer SHALL also download its vision projector, and the model SHALL run with it.

#### Scenario: Downloading Equilibrado
- **WHEN** the person downloads Equilibrado's model on an 8 GB computer
- **THEN** Qwen3.5-4B and its `mmproj` are downloaded, and the server starts with the projector

### Requirement: Privado uses this computer's model
With "Privado (no computador)" on and no model chosen by hand for a profile, the profile SHALL use the table's model for this computer when it is downloaded or served locally, SHALL offer to download it otherwise (asking first above 5 GB), and SHALL run it on the managed `llama-server` with the tier's context.

#### Scenario: Turning Privado on
- **WHEN** Privado is turned on on an 8 GB computer with nothing downloaded
- **THEN** the model menu and the screen "Este computador consegue correr" offer Qwen3.5-2B for Rápido and Qwen3.5-4B for Equilibrado, with their sizes

#### Scenario: The model is downloaded
- **WHEN** Privado is on and Qwen3.5-4B is downloaded on an 8 GB computer
- **THEN** Equilibrado uses `local/qwen3.5-4b`, started by `llama-server` with a 16K context

#### Scenario: A profile the computer cannot run
- **WHEN** Privado is on, the computer has 8 GB, and a turn uses Inteligente
- **THEN** the turn stops saying that Inteligente is not available on this computer and that turning off Privado uses the cloud

### Requirement: Candle is never the fallback for a model it cannot load
A model that only `llama-server` can run SHALL NOT be offered for chat where `llama-server` cannot be had, and connecting to it SHALL fail with a message naming the reason instead of starting candle.

#### Scenario: No llama-server
- **WHEN** the runtime cannot be had on this computer and Qwen3.5-4B is downloaded
- **THEN** the model is not in the chat list, and a turn that names it stops with the reason

### Requirement: The report's alternatives are an advanced setting
Where the table names more than one model for a tier and profile, the recommended one SHALL be used by default, and the advanced setting "Modelo local de cada perfil" SHALL let the person choose an alternative, kept per computer.

#### Scenario: Choosing the alternative
- **WHEN** a 16 GB computer has the advanced setting set to Gemma 4 12B for Inteligente
- **THEN** Inteligente's local model is Gemma 4 12B instead of MiniCPM5-15B-A2.5B

#### Scenario: A choice the hardware does not offer
- **WHEN** the stored choice is a model the current tier does not list for that profile
- **THEN** the recommended model is used

### Requirement: The catalogue has the Decisor's model
The catalogue SHALL offer Laya multilingual as a decision model, one GGUF file pinned like every other weight file (repository, revision, SHA-256, size), downloaded only when the person asks, from Settings → Built-in models, where it is listed under its own heading. Downloading it SHALL also bring the `llama-server` runtime when it is missing.

#### Scenario: Laya's pin
- **WHEN** the catalogue is read
- **THEN** Laya comes from `ggml-org/Laya-GGUF` at a fixed revision, with its SHA-256 and size, as a decision model

#### Scenario: Not fetched on its own
- **WHEN** the Decisor runs and Laya is not on this computer
- **THEN** no download starts

### Requirement: Verified Flash download
The catalogue SHALL pin the community Q4_K_M decision model by source, revision, size and SHA-256 and identify its Apache-2.0 licence.

#### Scenario: Confirmed download
- **WHEN** the person chooses the missing model and confirms the download
- **THEN** the existing installer reports progress and verifies the weights before installation

#### Scenario: No automatic download
- **WHEN** the app starts with Flash selected but missing
- **THEN** no download starts

## ADDED Requirements

### Requirement: The catalogue has the Decisor's model
The catalogue SHALL offer Laya multilingual as a decision model, one GGUF file pinned like every other weight file (repository, revision, SHA-256, size), downloaded only when the person asks, from Settings → Built-in models, where it is listed under its own heading. Downloading it SHALL also bring the `llama-server` runtime when it is missing.

#### Scenario: Laya's pin
- **WHEN** the catalogue is read
- **THEN** Laya comes from `ggml-org/Laya-GGUF` at a fixed revision, with its SHA-256 and size, as a decision model

#### Scenario: Not fetched on its own
- **WHEN** the Decisor runs and Laya is not on this computer
- **THEN** no download starts

## MODIFIED Requirements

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

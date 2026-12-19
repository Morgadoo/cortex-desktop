## Purpose

Give chat users visible evidence of capture and recognition without requiring cloud credentials.

## ADDED Requirements

### Requirement: Local first use and recovery
Chat dictation SHALL prepare verified multilingual Whisper weights with progress on first use and retry failed provider recognition with installed local weights.

#### Scenario: Fresh installation
- **WHEN** dictation starts without a configured engine or weights
- **THEN** the app downloads a model for the hardware, verifies its checksum and keeps speech local

#### Scenario: Provider fails
- **WHEN** the configured provider fails and no local engine is ready
- **THEN** the app explains how to select built-in recognition

### Requirement: Recording feedback
The composer SHALL display input levels, a microphone choice after three seconds of silence and provisional local words during speech.

#### Scenario: Silent input
- **WHEN** the microphone stays silent for three seconds
- **THEN** the user can open the input picker from the warning

#### Scenario: Finalising speech
- **WHEN** the user stops after several provisional captions
- **THEN** only the final transcript is appended once to the existing draft

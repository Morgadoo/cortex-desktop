# chat/dictation-feedback Specification

## Purpose

Give chat users visible evidence of capture and recognition without requiring cloud credentials.

## Requirements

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
- **WHEN** the user stops after several provisional guesses
- **THEN** the final transcript replaces them at the original caret without sending or losing surrounding edits

#### Scenario: Repeated speech
- **WHEN** the speaker repeats a phrase across or within local recognition windows
- **THEN** the composer preserves every occurrence and replaces corrections by audio window

#### Scenario: Recording controls
- **WHEN** recording starts
- **THEN** a scrolling waveform with silence dots (stationary level with reduced motion) fills the toolbar between Add and Stop and Send
- **AND** Enter or Send waits for final recognition before submitting, while Escape removes only provisional text

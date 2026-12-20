# models/local-speech-service Specification

## Purpose

Share a warm local recognizer across applications while preserving the words spoken during live dictation.

## Requirements

### Requirement: Private local transcription
The service SHALL default to loopback, authenticate model, transcription and stream requests and support multipart JSON, verbose JSON and text output.

#### Scenario: Missing credential
- **WHEN** a caller requests a stream without the token
- **THEN** the service rejects the request before processing audio

### Requirement: Live dictation
The service SHALL accept mono 16 kHz PCM and commit matching words across consecutive passes, preserving repetitions in partial and final events.

#### Scenario: Repeated words
- **WHEN** three occurrences of the same phrase agree in consecutive passes
- **THEN** all three remain in order

#### Scenario: Brief dip inside a long utterance
- **WHEN** a speaker pauses briefly within a word after seven seconds and then finishes speaking
- **THEN** the service keeps the word together and never decodes committed samples again at end

#### Scenario: Paced live replay
- **WHEN** a local client streams speech in real time on the reference Vulkan device
- **THEN** previews follow speech roughly every 0.5–1.5 seconds without extending a spoken sequence and the service sends done within three seconds of end

### Requirement: Service lifecycle
Cortex SHALL offer advanced startup, port, credential and idle controls, and retain in-process fallback for local dictation and voice.

#### Scenario: Idle model
- **WHEN** ten minutes pass without use under the default policy
- **THEN** the service releases the model and can reload on demand

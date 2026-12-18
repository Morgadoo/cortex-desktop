# settings/speech-engines Specification

## Purpose

The speech-to-text engines Settings → Audio offers, and what a stored engine the app no longer has becomes.

## Requirements

### Requirement: Speech-to-text offers only engines the app runs or the user configures

Settings → Audio SHALL offer as speech-to-text engines the provider's, the built-in Whisper, an OpenAI-compatible server, ElevenLabs and off. It SHALL NOT offer Hex or ask another dictation app on this computer for its models.

#### Scenario: The engine list

- **WHEN** the user opens the speech-to-text engine list
- **THEN** it has no "Hex" entry

### Requirement: A stored engine that no longer exists stays on this computer

When the stored speech-to-text engine is `hex`, the app SHALL read it as the built-in Whisper with no model chosen, so speech stays on this computer. It SHALL NOT fall back to a cloud engine.

#### Scenario: A former Hex user dictates

- **WHEN** the stored engine is `hex` and the user dictates
- **THEN** the built-in Whisper transcribes the speech, or, with no Whisper downloaded, the app asks the user to download one

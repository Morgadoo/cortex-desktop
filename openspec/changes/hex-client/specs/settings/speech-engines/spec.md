## MODIFIED Requirements

### Requirement: Speech-to-text offers only engines the app runs or the user configures

Settings → Audio SHALL retain the provider, built-in Whisper, OpenAI-compatible server, ElevenLabs and off, and offer Hex HTTP only through advanced options. The default SHALL remain built-in Whisper.

#### Scenario: The engine list
- **WHEN** a person opens audio settings for the first time
- **THEN** Cortex makes no Hex requests and keeps built-in recognition selected

## ADDED Requirements

### Requirement: Local Hex dictation
Cortex SHALL use a dedicated keychain bearer and direct loopback HTTP for Hex without proxies, redirects or cloud recovery.

#### Scenario: Dictate with Hex selected
- **WHEN** GET /v1/models lists whisper-1
- **THEN** POST /v1/audio/transcriptions sends multipart model whisper-1, a PCM WAV file and language auto, pt or en and returns the JSON text

#### Scenario: Incompatible service
- **WHEN** discovery fails or redirects
- **THEN** Cortex reports a failure without uploading the recording

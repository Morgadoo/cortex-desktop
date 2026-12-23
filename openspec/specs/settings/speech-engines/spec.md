# settings/speech-engines Specification

## Purpose

The speech-to-text engines Settings → Audio offers, and what a stored engine the app no longer has becomes.

## Requirements

### Requirement: Speech-to-text offers only engines the app runs or the user configures

Settings → Audio SHALL retain the provider, built-in Whisper, OpenAI-compatible server, ElevenLabs and off, and offer Hex HTTP only through advanced options. The default SHALL remain built-in Whisper.

#### Scenario: The engine list
- **WHEN** a person opens audio settings for the first time
- **THEN** Cortex makes no Hex requests and keeps built-in recognition selected

### Requirement: A stored engine that no longer exists stays on this computer

When the stored speech-to-text engine is `hex`, the app SHALL read it as the built-in Whisper with no model chosen, so speech stays on this computer. It SHALL NOT fall back to a cloud engine.

#### Scenario: A former Hex user dictates

- **WHEN** the stored engine is `hex` and the user dictates
- **THEN** the built-in Whisper transcribes the speech, or, with no Whisper downloaded, the app asks the user to download one

### Requirement: Choose a local speech model
With local models enabled, built-in speech SHALL offer installed and downloadable multilingual models with size, language and speed guidance, use RAM for automatic selection and share the saved choice between dictation and voice. Whisper SHALL use a European Portuguese prompt for Portuguese and respect explicit language codes.

#### Scenario: Explicit choice
- **WHEN** a person saves an installed Parakeet model and restarts
- **THEN** both voice and dictation use Parakeet locally

#### Scenario: Automatic choice
- **WHEN** no model is selected
- **THEN** Cortex selects an installed model according to RAM or requests a download if none exists

### Requirement: Compare installed speech models
Comparison SHALL keep the recording in memory and run each installed speech model in sequence on the same phrase without contacting providers.

#### Scenario: Compare a recording
- **WHEN** the person stops recording a phrase
- **THEN** each successful row shows text, time, real-time factor and a choice action, and a failure leaves the other results available

### Requirement: Prefer acceleration
Automatic inference SHALL try a compatible GPU with sufficient memory, then NPU, then CPU. Advanced settings SHALL allow a device preference and comparisons SHALL identify each successful model and device pair.

#### Scenario: Accelerator failure
- **WHEN** GPU and NPU initialisation fail
- **THEN** dictation continues on CPU and reports CPU

### Requirement: Local Hex dictation
Cortex SHALL use a dedicated keychain bearer and direct loopback HTTP for Hex without proxies, redirects or cloud recovery.

#### Scenario: Dictate with Hex selected
- **WHEN** GET /v1/models lists whisper-1
- **THEN** POST /v1/audio/transcriptions sends multipart model whisper-1, a PCM WAV file and language auto, pt or en and returns the JSON text

#### Scenario: Incompatible service
- **WHEN** discovery fails or redirects
- **THEN** Cortex reports a failure without uploading the recording

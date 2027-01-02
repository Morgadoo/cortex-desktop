## ADDED Requirements

### Requirement: Mistral dictation requires a deliberate action
Cortex SHALL keep local defaults and offer eligible offline models from the configured Mistral connection. It SHALL require explicit selection and a manual recording or destination-approved attachment before sending audio. Private, live guesses, wake detection and automatic actions SHALL send nothing to Mistral.

#### Scenario: Dictate manually
- **WHEN** a person chooses Mistral input and dictates in an open chat
- **THEN** Cortex sends the chosen model and file as multipart to `/v1/audio/transcriptions` with the bound chat key and leaves the returned text in the composer

#### Scenario: Prevent unintended disclosure
- **WHEN** Private is active, a wake phrase arrives, or the credential origin no longer matches
- **THEN** no recording reaches a remote service

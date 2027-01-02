## ADDED Requirements

### Requirement: Mistral read-aloud uses a chosen preset
Cortex SHALL offer eligible speech models separately from dictation, fetch only presets on request with the origin-bound chat connection and preserve explicit selections. Only a manual reading or test outside Private and confidentiality restrictions SHALL send text to Mistral.

#### Scenario: Two pages of presets
- **WHEN** `/v2/audio/voices?type=preset&page_size=50` returns a next page token
- **THEN** Cortex follows it with `page_token`, lists presets from both pages and identifies Gabriela (`voice_480`) as Portuguese without assuming a region

#### Scenario: Play valid MP3
- **WHEN** `/v1/audio/speech` returns binary MP3 or JSON with base64 `audio_data` for the chosen model and `voice_id`
- **THEN** Cortex plays the validated MP3 and rejects malformed or oversized responses without retrying
